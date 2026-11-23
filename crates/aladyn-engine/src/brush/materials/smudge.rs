//! ARCcC Pillar 1 - Core Level 8: Smudge Material
//! Semi-Lagrangian 2D spatial pigment transport and conveyor-belt color blending.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::utils::{clamp, lerp, DabInstance, Rect};

const RESERVOIR_RES: usize = 64;

pub struct SmudgeMaterial {
    tip_buffer: Vec<f32>, // 64 * 64 * 4 = 16,384 floats
    has_carried: bool,
    global_alpha: f64,
    last_x: f64,
    last_y: f64,
    has_last_pos: bool,
}

impl Default for SmudgeMaterial {
    fn default() -> Self {
        Self::new()
    }
}

impl SmudgeMaterial {
    pub fn new() -> Self {
        Self {
            tip_buffer: vec![0.0f32; RESERVOIR_RES * RESERVOIR_RES * 4],
            has_carried: false,
            global_alpha: 1.0,
            last_x: 0.0,
            last_y: 0.0,
            has_last_pos: false,
        }
    }

    fn sample_reservoir_bilinear(&self, u: f64, v: f64) -> (f64, f64, f64, f64) {
        let u_clamped = u.clamp(0.0, 1.0);
        let v_clamped = v.clamp(0.0, 1.0);
        let fx = u_clamped * ((RESERVOIR_RES - 1) as f64);
        let fy = v_clamped * ((RESERVOIR_RES - 1) as f64);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(RESERVOIR_RES - 1);
        let y1 = (y0 + 1).min(RESERVOIR_RES - 1);
        let tx = fx - (x0 as f64);
        let ty = fy - (y0 as f64);

        let idx00 = (y0 * RESERVOIR_RES + x0) * 4;
        let idx10 = (y0 * RESERVOIR_RES + x1) * 4;
        let idx01 = (y1 * RESERVOIR_RES + x0) * 4;
        let idx11 = (y1 * RESERVOIR_RES + x1) * 4;

        let b = &self.tip_buffer;
        let r00 = b[idx00] as f64;
        let g00 = b[idx00 + 1] as f64;
        let b00 = b[idx00 + 2] as f64;
        let a00 = b[idx00 + 3] as f64;
        let r10 = b[idx10] as f64;
        let g10 = b[idx10 + 1] as f64;
        let b10 = b[idx10 + 2] as f64;
        let a10 = b[idx10 + 3] as f64;
        let r01 = b[idx01] as f64;
        let g01 = b[idx01 + 1] as f64;
        let b01 = b[idx01 + 2] as f64;
        let a01 = b[idx01 + 3] as f64;
        let r11 = b[idx11] as f64;
        let g11 = b[idx11 + 1] as f64;
        let b11 = b[idx11 + 2] as f64;
        let a11 = b[idx11 + 3] as f64;

        let top_r = lerp(r00, r10, tx);
        let top_g = lerp(g00, g10, tx);
        let top_b = lerp(b00, b10, tx);
        let top_a = lerp(a00, a10, tx);

        let bot_r = lerp(r01, r11, tx);
        let bot_g = lerp(g01, g11, tx);
        let bot_b = lerp(b01, b11, tx);
        let bot_a = lerp(a01, a11, tx);

        (
            lerp(top_r, bot_r, ty),
            lerp(top_g, bot_g, ty),
            lerp(top_b, bot_b, ty),
            lerp(top_a, bot_a, ty),
        )
    }
}

impl IBrushMaterialEngine for SmudgeMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Smudge
    }

    fn on_begin_stroke(&mut self, _preset: &BrushPreset, _context: &mut MaterialRenderContext) {
        self.has_carried = false;
        self.has_last_pos = false;
        self.global_alpha = 1.0;
        self.tip_buffer.fill(0.0);
    }

    fn on_end_stroke(&mut self, _preset: &BrushPreset, _context: &mut MaterialRenderContext) {
        self.has_carried = false;
        self.has_last_pos = false;
        self.global_alpha = 1.0;
    }

    fn render_dab(
        &mut self,
        dab: &DabInstance,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        let r = dab.radius;
        if r <= 0.1 {
            return None;
        }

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

        let mix_ratio = clamp(
            preset
                .smudge_params
                .as_ref()
                .map(|p| p.mix_ratio)
                .unwrap_or(0.75),
            0.05,
            1.0,
        );
        let color_pickup = clamp(
            preset
                .smudge_params
                .as_ref()
                .map(|p| p.color_pickup)
                .unwrap_or(0.55),
            0.05,
            1.0,
        );
        let smudge_stretch = clamp(
            preset
                .smudge_params
                .as_ref()
                .map(|p| p.smudge_stretch)
                .unwrap_or(0.85),
            0.0,
            0.999,
        );

        // Smudge decay along drag distance
        if self.has_last_pos {
            let dist_traveled = (dab.x - self.last_x).hypot(dab.y - self.last_y);
            let half_life_px = 12.0 + smudge_stretch * 220.0;
            let decay = (-dist_traveled / half_life_px).exp();
            self.global_alpha *= decay;
        }
        self.last_x = dab.x;
        self.last_y = dab.y;
        self.has_last_pos = true;

        let hardness = clamp(dab.hardness, 0.0, 0.95);
        let hard_span = hardness * hardness;
        let inv_soft_span = 1.0 / (1.0 - hardness).max(0.01);
        let tip_shape = dab.tip_shape_id.as_deref().and_then(TipShapeId::from_str);

        // First dab: pick up paint directly into reservoir
        if !self.has_carried {
            let read_source = ctx.base_grid.unwrap_or(ctx.grid);
            for vy in 0..RESERVOIR_RES {
                let v = (vy as f64) / ((RESERVOIR_RES - 1) as f64);
                let ry = (v * 2.0 - 1.0) / inv_roundness;
                for vx in 0..RESERVOIR_RES {
                    let u = (vx as f64) / ((RESERVOIR_RES - 1) as f64);
                    let rx = u * 2.0 - 1.0;
                    if rx * rx + ry * ry > 1.0 {
                        continue;
                    }
                    let sample_dx = (rx * cos_a + ry * sin_a) * r;
                    let sample_dy = (-rx * sin_a + ry * cos_a) * r;
                    let sample_x = (dab.x + sample_dx).round();
                    let sample_y = (dab.y + sample_dy).round();

                    let pixel = read_source.read_pixel(sample_x, sample_y);
                    let idx = (vy * RESERVOIR_RES + vx) * 4;
                    self.tip_buffer[idx] = pixel.r as f32;
                    self.tip_buffer[idx + 1] = pixel.g as f32;
                    self.tip_buffer[idx + 2] = pixel.b as f32;
                    self.tip_buffer[idx + 3] = (pixel.a as f32) / 255.0;
                }
            }
            self.has_carried = true;
            self.global_alpha = 1.0;
            return None;
        }

        // PASS 1: Stamp tip reservoir onto canvas
        let start_tx = min_x / (TILE_SIZE as i32);
        let end_tx = max_x / (TILE_SIZE as i32);
        let start_ty = min_y / (TILE_SIZE as i32);
        let end_ty = max_y / (TILE_SIZE as i32);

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
                        let falloff = if dist_sq <= hard_span {
                            1.0
                        } else {
                            let t = (dist - hardness) * inv_soft_span;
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
                        let stamp_alpha =
                            (falloff * tip_factor * mix_ratio * self.global_alpha).clamp(0.0, 1.0);
                        if stamp_alpha <= 0.002 {
                            continue;
                        }

                        let u = rx * 0.5 + 0.5;
                        let v = ry * 0.5 + 0.5;
                        let (carried_r, carried_g, carried_b, carried_a) =
                            self.sample_reservoir_bilinear(u, v);
                        if carried_a <= 0.001 {
                            continue;
                        }

                        let tile_data = ctx.grid.get_or_create_mutable_tile(tx, ty);
                        let lx = (px - tile_origin_x) as usize;
                        let ly = (py - tile_origin_y) as usize;
                        let idx = (ly * TILE_SIZE + lx) * 4;

                        let cur_r = tile_data[idx] as f64;
                        let cur_g = tile_data[idx + 1] as f64;
                        let cur_b = tile_data[idx + 2] as f64;
                        let cur_a = (tile_data[idx + 3] as f64) / 255.0;

                        let eff_src_a = carried_a * stamp_alpha;
                        let out_a = eff_src_a + cur_a * (1.0 - eff_src_a);

                        if out_a > 0.001 {
                            let weight_carried = eff_src_a / out_a;
                            let weight_cur = (cur_a * (1.0 - eff_src_a)) / out_a;
                            tile_data[idx] = clamp(
                                (carried_r * weight_carried + cur_r * weight_cur).round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[idx + 1] = clamp(
                                (carried_g * weight_carried + cur_g * weight_cur).round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[idx + 2] = clamp(
                                (carried_b * weight_carried + cur_b * weight_cur).round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[idx + 3] =
                                clamp((out_a * 255.0).round() as i32, 0, 255) as u8;
                        }
                    }
                }
            }
        }

        // PASS 2: Sequential Conveyor-Belt Dilution (absorb canvas back into tip reservoir)
        let read_grid = &*ctx.grid;
        for vy in 0..RESERVOIR_RES {
            let v = (vy as f64) / ((RESERVOIR_RES - 1) as f64);
            let ry = (v * 2.0 - 1.0) / inv_roundness;
            for vx in 0..RESERVOIR_RES {
                let u = (vx as f64) / ((RESERVOIR_RES - 1) as f64);
                let rx = u * 2.0 - 1.0;
                let dist_sq = rx * rx + ry * ry;
                if dist_sq >= 1.0 {
                    continue;
                }

                let dist = dist_sq.sqrt();
                let falloff = if dist <= hardness {
                    1.0
                } else {
                    let t = (dist - hardness) * inv_soft_span;
                    (1.0 - t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0)
                };

                let sample_dx = (rx * cos_a + ry * sin_a) * r;
                let sample_dy = (-rx * sin_a + ry * cos_a) * r;
                let sample_x = (dab.x + sample_dx).round();
                let sample_y = (dab.y + sample_dy).round();

                let px = read_grid.read_pixel(sample_x, sample_y);
                let pick_rate = (color_pickup * falloff * 0.45).clamp(0.0, 0.85);

                let buf_idx = (vy * RESERVOIR_RES + vx) * 4;
                let old_r = self.tip_buffer[buf_idx] as f64;
                let old_g = self.tip_buffer[buf_idx + 1] as f64;
                let old_b = self.tip_buffer[buf_idx + 2] as f64;
                let old_a = self.tip_buffer[buf_idx + 3] as f64;

                self.tip_buffer[buf_idx] = lerp(old_r, px.r as f64, pick_rate) as f32;
                self.tip_buffer[buf_idx + 1] = lerp(old_g, px.g as f64, pick_rate) as f32;
                self.tip_buffer[buf_idx + 2] = lerp(old_b, px.b as f64, pick_rate) as f32;
                self.tip_buffer[buf_idx + 3] = lerp(old_a, (px.a as f64) / 255.0, pick_rate) as f32;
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
