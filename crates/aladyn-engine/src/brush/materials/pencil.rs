//! ARCcC Pillar 1 - Core Level 8: Pencil Material (Graphite 9H to 9B)
//! Crystalline graphite physics on microscopic paper fibers.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::texture::TextureEngine;
use crate::utils::{clamp, deterministic_noise_2d, DabInstance, Rect};

#[derive(Default)]
pub struct PencilMaterial;

impl PencilMaterial {
    pub fn new() -> Self {
        Self
    }
}

impl IBrushMaterialEngine for PencilMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Pencil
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

        let hardness = clamp(
            preset
                .pencil_params
                .as_ref()
                .map(|p| p.graphite_hardness)
                .unwrap_or(0.5),
            0.0,
            1.0,
        );
        let darkness_cap = 1.0 - clamp(hardness - 0.4, 0.0, 0.6) * 0.70;

        let pressure = clamp(dab.opacity, 0.0, 1.0);
        let threshold = 1.0 - pressure * (0.72 + (1.0 - hardness) * 0.22);
        let tooth_span = 0.32;

        let hard_threshold = clamp(dab.hardness, 0.0, 0.95);
        let inv_soft_span = 1.0 / (1.0 - hard_threshold).max(0.01);
        let hard_threshold_sq = hard_threshold * hard_threshold;

        let texture_id = if dab.texture_id != "none" {
            &dab.texture_id
        } else {
            "charcoal-tooth"
        };
        let texture_strength = dab.texture_strength.max(0.35);

        let start_tx = min_x / (TILE_SIZE as i32);
        let end_tx = max_x / (TILE_SIZE as i32);
        let start_ty = min_y / (TILE_SIZE as i32);
        let end_ty = max_y / (TILE_SIZE as i32);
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

                    for px in x0..=x1 {
                        if let Some(sel) = ctx.selection {
                            if !sel.is_selected(px as f64, py as f64) {
                                continue;
                            }
                        }

                        let dx = (px as f64) + 0.5 - dab.x;
                        let rx = (dx * cos_a - dy_sin_a) * inv_radius;
                        let ry = (dx * sin_a + dy_cos_a) * inv_roundness * inv_radius;
                        let dist_sq = rx * rx + ry * ry;
                        if dist_sq >= 1.0 {
                            continue;
                        }

                        let dist = dist_sq.sqrt();
                        let falloff = if dist_sq <= hard_threshold_sq {
                            1.0
                        } else {
                            let t = (dist - hard_threshold) * inv_soft_span;
                            (1.0 - t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0)
                        };

                        let tip_factor = if let Some(ref shape) = tip_shape {
                            if *shape != TipShapeId::Round {
                                TipShapeEngine::sample_tip(Some(shape), rx, ry, dab.hardness)
                            } else {
                                1.0
                            }
                        } else {
                            1.0
                        };
                        if tip_factor <= 0.001 {
                            continue;
                        }

                        let fiber_height = TextureEngine::sample_paper_grain(
                            px as f64,
                            py as f64,
                            texture_id,
                            texture_strength,
                        );
                        let flake = deterministic_noise_2d(px, py, 777) * 0.15;
                        let effective_height = fiber_height + flake;

                        if effective_height < threshold {
                            continue;
                        }

                        let fiber_contact =
                            ((effective_height - threshold) / tooth_span).clamp(0.0, 1.0);
                        let target_cov =
                            (fiber_contact * falloff * tip_factor * darkness_cap * dab.opacity)
                                .clamp(0.0, 1.0);
                        if target_cov <= 0.002 {
                            continue;
                        }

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

                        let fused_cov = prev_cov.max(target_cov);
                        if let Some(ref mut led) = ctx.ledger {
                            let plane = led.get_or_create_plane(tx, ty);
                            plane.coverage[p_idx] = fused_cov as f32;
                        }

                        let tile_data = ctx.grid.get_or_create_mutable_tile(tx, ty);
                        let b_a = (base_a as f64) / 255.0;

                        if ctx.alpha_lock {
                            if b_a <= 0.001 {
                                continue;
                            }
                            tile_data[byte_idx] = clamp(
                                (base_r as f64 + (dab.color.r as f64 - base_r as f64) * fused_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[byte_idx + 1] = clamp(
                                (base_g as f64 + (dab.color.g as f64 - base_g as f64) * fused_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[byte_idx + 2] = clamp(
                                (base_b as f64 + (dab.color.b as f64 - base_b as f64) * fused_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                        } else if b_a <= 0.001 {
                            tile_data[byte_idx] = dab.color.r;
                            tile_data[byte_idx + 1] = dab.color.g;
                            tile_data[byte_idx + 2] = dab.color.b;
                            tile_data[byte_idx + 3] =
                                clamp((fused_cov * 255.0).round() as i32, 0, 255) as u8;
                        } else {
                            let out_a = fused_cov + b_a * (1.0 - fused_cov);
                            if out_a > 0.0001 {
                                let w_src = fused_cov / out_a;
                                let w_dst = (b_a * (1.0 - fused_cov)) / out_a;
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
