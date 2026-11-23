//! ARCcC Pillar 1 - Core Level 8: Standard & Airbrush Material Engine
//! Reference standard rasterizer with Asymptotic Opacity Ceiling, continuous atomized
//! quintic spray profile, and StrokeInkLedger glazing.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::texture::TextureEngine;
use crate::utils::{clamp, DabInstance, Rect};

pub struct StandardMaterial {
    falloff_lut: [f32; 512],
}

impl Default for StandardMaterial {
    fn default() -> Self {
        Self::new()
    }
}

impl StandardMaterial {
    pub fn new() -> Self {
        Self {
            falloff_lut: [0.0; 512],
        }
    }
}

impl IBrushMaterialEngine for StandardMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Standard
    }

    fn on_end_stroke(&mut self, _preset: &BrushPreset, ctx: &mut MaterialRenderContext) {
        if let Some(ref mut ledger) = ctx.ledger {
            ledger.clear();
        }
    }

    fn render_dab(
        &mut self,
        dab: &DabInstance,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        let r = dab.radius;
        let pad = (r + 1.0).ceil();
        let min_x = clamp((dab.x - pad).floor() as i32, 0, ctx.canvas_width as i32 - 1);
        let max_x = clamp((dab.x + pad).ceil() as i32, 0, ctx.canvas_width as i32 - 1);
        let min_y = clamp(
            (dab.y - pad).floor() as i32,
            0,
            ctx.canvas_height as i32 - 1,
        );
        let max_y = clamp((dab.y + pad).ceil() as i32, 0, ctx.canvas_height as i32 - 1);

        if max_x < min_x || max_y < min_y {
            return None;
        }

        let cos_a = (-dab.angle_rad).cos();
        let sin_a = (-dab.angle_rad).sin();
        let inv_radius = 1.0 / r.max(0.5);
        let inv_roundness = 1.0 / clamp(dab.roundness, 0.1, 1.0);
        let hardness = clamp(dab.hardness, 0.0, 0.99);

        let is_soft_airbrush = hardness < 0.5;
        let quintic_power = if is_soft_airbrush {
            (3.0 * (1.0 - 2.0 * hardness)).max(0.5)
        } else {
            1.0
        };
        let subpixel_band = if !is_soft_airbrush {
            if r > 1.0 {
                (1.0 - hardness) * 2.0 * r.max(1.0)
            } else {
                r
            }
        } else {
            0.0
        };
        let hard_span = (r - subpixel_band).max(0.0);
        let inv_soft_span = 1.0 / subpixel_band.max(0.01);

        // Compute 512-entry falloff LUT
        let inv_lut_steps = 1.0 / 511.0;
        for i in 0..512 {
            let norm_d2 = (i as f64) * inv_lut_steps;
            if is_soft_airbrush {
                let one_minus_d2 = (1.0 - norm_d2).max(0.0);
                self.falloff_lut[i] = one_minus_d2.powf(quintic_power) as f32;
            } else {
                let dist = norm_d2.sqrt() * r;
                if dist <= hard_span {
                    self.falloff_lut[i] = 1.0;
                } else {
                    let t = ((dist - hard_span) * inv_soft_span).min(1.0);
                    self.falloff_lut[i] = (1.0 - t * t * (3.0 - 2.0 * t)).max(0.0) as f32;
                }
            }
        }

        let start_tx = min_x / (TILE_SIZE as i32);
        let end_tx = max_x / (TILE_SIZE as i32);
        let start_ty = min_y / (TILE_SIZE as i32);
        let end_ty = max_y / (TILE_SIZE as i32);

        let ceiling = clamp(dab.opacity, 0.01, 1.0);
        let flow = clamp(preset.flow, 0.01, 1.0);
        let has_texture = dab.texture_id != "none" && dab.texture_strength > 0.001;
        let tip_shape = dab.tip_shape_id.as_deref().and_then(TipShapeId::from_str);

        for ty in start_ty..=end_ty {
            for tx in start_tx..=end_tx {
                let tile_origin_x = tx * (TILE_SIZE as i32);
                let tile_origin_y = ty * (TILE_SIZE as i32);
                let x0 = min_x.max(tile_origin_x);
                let x1 = max_x.min(tile_origin_x + (TILE_SIZE as i32) - 1);
                let y0 = min_y.max(tile_origin_y);
                let y1 = max_y.min(tile_origin_y + (TILE_SIZE as i32) - 1);

                if ctx.alpha_lock && ctx.grid.get_tile(tx, ty).is_none() {
                    continue;
                }

                for py in y0..=y1 {
                    let dy = (py as f64) + 0.5 - dab.y;
                    let dy_sin_a = dy * sin_a;
                    let dy_cos_a = dy * cos_a;

                    for px in row_range(x0, x1) {
                        if let Some(sel) = ctx.selection {
                            if !sel.is_selected(px as f64, py as f64) {
                                continue;
                            }
                        }

                        let dx = (px as f64) + 0.5 - dab.x;
                        let rx = (dx * cos_a - dy_sin_a) * inv_radius;
                        let ry = (dx * sin_a + dy_cos_a) * inv_roundness * inv_radius;
                        let norm_d2 = rx * rx + ry * ry;
                        if norm_d2 >= 1.0 {
                            continue;
                        }

                        let lut_idx = ((norm_d2 * 511.0) as usize).min(511);
                        let mut falloff = self.falloff_lut[lut_idx] as f64;
                        if falloff <= 0.0005 {
                            continue;
                        }

                        if let Some(ref shape) = tip_shape {
                            if *shape != TipShapeId::Round {
                                let tip_factor =
                                    TipShapeEngine::sample_tip(Some(shape), rx, ry, dab.hardness);
                                if tip_factor <= 0.001 {
                                    continue;
                                }
                                falloff *= tip_factor;
                            }
                        }

                        let grain = if has_texture {
                            TextureEngine::sample_paper_grain(
                                px as f64,
                                py as f64,
                                &dab.texture_id,
                                dab.texture_strength,
                            )
                        } else {
                            1.0
                        };

                        let lx = (px - tile_origin_x) as usize;
                        let ly = (py - tile_origin_y) as usize;
                        let p_idx = ly * TILE_SIZE + lx;
                        let byte_idx = p_idx * 4;

                        let mut prev_cov = 0.0f64;
                        let mut base_r = 0u8;
                        let mut base_g = 0u8;
                        let mut base_b = 0u8;
                        let mut base_a = 0u8;

                        if let Some(ref mut led) = ctx.ledger {
                            let plane = led.get_or_create_plane(tx, ty);
                            prev_cov = plane.coverage[p_idx] as f64;
                            if prev_cov <= 0.0 {
                                if let Some(t) = ctx.grid.get_tile(tx, ty) {
                                    let v = t.view();
                                    base_r = v[byte_idx];
                                    base_g = v[byte_idx + 1];
                                    base_b = v[byte_idx + 2];
                                    base_a = v[byte_idx + 3];
                                }
                                plane.base_r[p_idx] = base_r;
                                plane.base_g[p_idx] = base_g;
                                plane.base_b[p_idx] = base_b;
                                plane.base_a[p_idx] = base_a;
                            } else {
                                base_r = plane.base_r[p_idx];
                                base_g = plane.base_g[p_idx];
                                base_b = plane.base_b[p_idx];
                                base_a = plane.base_a[p_idx];
                            }
                        } else if let Some(t) = ctx.grid.get_tile(tx, ty) {
                            let v = t.view();
                            base_r = v[byte_idx];
                            base_g = v[byte_idx + 1];
                            base_b = v[byte_idx + 2];
                            base_a = v[byte_idx + 3];
                        }

                        // Asymptotic Opacity Ceiling formula
                        let headroom = (ceiling - prev_cov).max(0.0);
                        let delta_cov = headroom * flow * falloff * grain;
                        let new_cov = (prev_cov + delta_cov).clamp(0.0, ceiling);

                        if let Some(ref mut led) = ctx.ledger {
                            let plane = led.get_or_create_plane(tx, ty);
                            plane.coverage[p_idx] = new_cov as f32;
                        }

                        let tile_data = ctx.grid.get_or_create_mutable_tile(tx, ty);
                        let b_a = (base_a as f64) / 255.0;

                        if ctx.alpha_lock {
                            if b_a <= 0.001 {
                                continue;
                            }
                            tile_data[byte_idx] = clamp(
                                (base_r as f64 + (dab.color.r as f64 - base_r as f64) * new_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[byte_idx + 1] = clamp(
                                (base_g as f64 + (dab.color.g as f64 - base_g as f64) * new_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[byte_idx + 2] = clamp(
                                (base_b as f64 + (dab.color.b as f64 - base_b as f64) * new_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                        } else if b_a <= 0.001 {
                            tile_data[byte_idx] = dab.color.r;
                            tile_data[byte_idx + 1] = dab.color.g;
                            tile_data[byte_idx + 2] = dab.color.b;
                            tile_data[byte_idx + 3] =
                                clamp((new_cov * 255.0).round() as i32, 0, 255) as u8;
                        } else {
                            let out_a = new_cov + b_a * (1.0 - new_cov);
                            if out_a > 0.0001 {
                                let w_src = new_cov / out_a;
                                let w_dst = (b_a * (1.0 - new_cov)) / out_a;
                                tile_data[byte_idx] = clamp(
                                    (dab.color.r as f64 * w_src + base_r as f64 * w_dst).round()
                                        as i32,
                                    0,
                                    255,
                                ) as u8;
                                tile_data[byte_idx + 1] = clamp(
                                    (dab.color.g as f64 * w_src + base_g as f64 * w_dst).round()
                                        as i32,
                                    0,
                                    255,
                                ) as u8;
                                tile_data[byte_idx + 2] = clamp(
                                    (dab.color.b as f64 * w_src + base_b as f64 * w_dst).round()
                                        as i32,
                                    0,
                                    255,
                                ) as u8;
                                tile_data[byte_idx + 3] =
                                    clamp((out_a * 255.0).round() as i32, 0, 255) as u8;
                            }
                        }
                    }
                }
            }
        }

        let damage = Rect::new(
            min_x as f64,
            min_y as f64,
            (max_x - min_x + 1) as f64,
            (max_y - min_y + 1) as f64,
        );
        ctx.grid.mark_damage(damage);
        Some(damage)
    }
}

#[inline(always)]
fn row_range(start: i32, end: i32) -> std::ops::RangeInclusive<i32> {
    start..=end
}
