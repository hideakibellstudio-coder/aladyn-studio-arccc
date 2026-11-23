//! ARCcC Pillar 1 - Core Level 8: Dual-Filtering Pyramid Blur Engine
//! Downsample 4x area filter + Bilinear upsample with C1 continuous interpolation.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::utils::{clamp, lerp, DabInstance, Rect};

pub struct BlurMaterial {
    scratch_in_r: Vec<f32>,
    scratch_in_g: Vec<f32>,
    scratch_in_b: Vec<f32>,
    scratch_in_a: Vec<f32>,
    scratch_down_r: Vec<f32>,
    scratch_down_g: Vec<f32>,
    scratch_down_b: Vec<f32>,
    scratch_down_a: Vec<f32>,
}

impl Default for BlurMaterial {
    fn default() -> Self {
        Self::new()
    }
}

impl BlurMaterial {
    pub fn new() -> Self {
        Self {
            scratch_in_r: vec![0.0; 16384],
            scratch_in_g: vec![0.0; 16384],
            scratch_in_b: vec![0.0; 16384],
            scratch_in_a: vec![0.0; 16384],
            scratch_down_r: vec![0.0; 4096],
            scratch_down_g: vec![0.0; 4096],
            scratch_down_b: vec![0.0; 4096],
            scratch_down_a: vec![0.0; 4096],
        }
    }

    fn ensure_capacity(&mut self, sub_size: usize, down_size: usize) {
        if self.scratch_in_r.len() < sub_size {
            let next_sub = sub_size.max(self.scratch_in_r.len() * 2);
            self.scratch_in_r.resize(next_sub, 0.0);
            self.scratch_in_g.resize(next_sub, 0.0);
            self.scratch_in_b.resize(next_sub, 0.0);
            self.scratch_in_a.resize(next_sub, 0.0);
        }
        if self.scratch_down_r.len() < down_size {
            let next_down = down_size.max(self.scratch_down_r.len() * 2);
            self.scratch_down_r.resize(next_down, 0.0);
            self.scratch_down_g.resize(next_down, 0.0);
            self.scratch_down_b.resize(next_down, 0.0);
            self.scratch_down_a.resize(next_down, 0.0);
        }
    }
}

impl IBrushMaterialEngine for BlurMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Blur
    }

    fn render_dab(
        &mut self,
        dab: &DabInstance,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        let r = dab.radius;
        if r <= 0.5 {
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

        let sub_w = (max_x - min_x + 1) as usize;
        let sub_h = (max_y - min_y + 1) as usize;
        let sub_size = sub_w * sub_h;

        let scale = match preset.blur_params.as_ref().map(|p| p.blur_radius) {
            Some(rad) if rad <= 1.0 => 0.50,
            Some(rad) if rad <= 3.0 => 0.25,
            _ => 0.125,
        };

        let down_w = ((sub_w as f64 * scale).ceil() as usize).max(2);
        let down_h = ((sub_h as f64 * scale).ceil() as usize).max(2);
        let down_size = down_w * down_h;

        self.ensure_capacity(sub_size, down_size);

        let paper_bg = ctx.paper_color;
        let read_source = ctx.base_grid.unwrap_or(ctx.grid);

        // 1. Copy canvas pixels into scratch_in (premultiplied)
        for ly in 0..sub_h {
            let py = min_y + (ly as i32);
            for lx in 0..sub_w {
                let px = min_x + (lx as i32);
                let pixel = read_source.read_pixel(px as f64, py as f64);
                let idx = ly * sub_w + lx;

                let mut r_val = pixel.r as f64;
                let mut g_val = pixel.g as f64;
                let mut b_val = pixel.b as f64;
                let mut a_val = (pixel.a as f64) / 255.0;

                if a_val < 0.999 && paper_bg.is_some() {
                    let pbg = paper_bg.unwrap();
                    let alpha_rem = 1.0 - a_val;
                    r_val = r_val * a_val + (pbg.r as f64) * alpha_rem;
                    g_val = g_val * a_val + (pbg.g as f64) * alpha_rem;
                    b_val = b_val * a_val + (pbg.b as f64) * alpha_rem;
                    a_val = 1.0;
                }

                // Premultiply
                self.scratch_in_r[idx] = (r_val * a_val) as f32;
                self.scratch_in_g[idx] = (g_val * a_val) as f32;
                self.scratch_in_b[idx] = (b_val * a_val) as f32;
                self.scratch_in_a[idx] = a_val as f32;
            }
        }

        // 2. Downsample (Area Filter) into scratch_down
        let inv_scale_x = (sub_w as f64) / (down_w as f64);
        let inv_scale_y = (sub_h as f64) / (down_h as f64);

        for dy in 0..down_h {
            let sy0 = (dy as f64 * inv_scale_y).floor() as usize;
            let sy1 = (((dy + 1) as f64 * inv_scale_y).ceil() as usize).min(sub_h);
            for dx in 0..down_w {
                let sx0 = (dx as f64 * inv_scale_x).floor() as usize;
                let sx1 = (((dx + 1) as f64 * inv_scale_x).ceil() as usize).min(sub_w);

                let mut sum_r = 0.0f64;
                let mut sum_g = 0.0f64;
                let mut sum_b = 0.0f64;
                let mut sum_a = 0.0f64;
                let mut count = 0.0f64;

                for y in sy0..sy1 {
                    let y_off = y * sub_w;
                    for x in sx0..sx1 {
                        let idx = y_off + x;
                        sum_r += self.scratch_in_r[idx] as f64;
                        sum_g += self.scratch_in_g[idx] as f64;
                        sum_b += self.scratch_in_b[idx] as f64;
                        sum_a += self.scratch_in_a[idx] as f64;
                        count += 1.0;
                    }
                }

                let d_idx = dy * down_w + dx;
                if count > 0.0 {
                    let inv_count = 1.0 / count;
                    self.scratch_down_r[d_idx] = (sum_r * inv_count) as f32;
                    self.scratch_down_g[d_idx] = (sum_g * inv_count) as f32;
                    self.scratch_down_b[d_idx] = (sum_b * inv_count) as f32;
                    self.scratch_down_a[d_idx] = (sum_a * inv_count) as f32;
                }
            }
        }

        // 3. Bilinear Upsample back onto canvas, modulated by brush falloff
        let blur_mix = clamp(
            preset
                .blur_params
                .as_ref()
                .map(|p| p.blur_strength)
                .unwrap_or(0.8),
            0.05,
            1.0,
        );
        let cos_a = (-dab.angle_rad).cos();
        let sin_a = (-dab.angle_rad).sin();
        let inv_radius = 1.0 / r.max(0.5);
        let inv_roundness = 1.0 / clamp(dab.roundness, 0.1, 1.0);

        let hardness = clamp(dab.hardness, 0.0, 0.95);
        let hard_span = hardness * hardness;
        let inv_soft_span = 1.0 / (1.0 - hardness).max(0.01);
        let tip_shape = dab.tip_shape_id.as_deref().and_then(TipShapeId::from_str);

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

                        let blend_factor =
                            (falloff * tip_factor * blur_mix * dab.opacity).clamp(0.0, 1.0);
                        if blend_factor <= 0.002 {
                            continue;
                        }

                        // Sample downscaled pyramid via bilinear interpolation
                        let rel_x = ((px - min_x) as f64) / ((sub_w - 1).max(1) as f64);
                        let rel_y = ((py - min_y) as f64) / ((sub_h - 1).max(1) as f64);

                        let down_fx = rel_x * ((down_w - 1) as f64);
                        let down_fy = rel_y * ((down_h - 1) as f64);
                        let x_l = down_fx.floor() as usize;
                        let y_l = down_fy.floor() as usize;
                        let x_r = (x_l + 1).min(down_w - 1);
                        let y_r = (y_l + 1).min(down_h - 1);
                        let fx = down_fx - (x_l as f64);
                        let fy = down_fy - (y_l as f64);

                        let idx00 = y_l * down_w + x_l;
                        let idx10 = y_l * down_w + x_r;
                        let idx01 = y_r * down_w + x_l;
                        let idx11 = y_r * down_w + x_r;

                        let bl_r = lerp(
                            lerp(
                                self.scratch_down_r[idx00] as f64,
                                self.scratch_down_r[idx10] as f64,
                                fx,
                            ),
                            lerp(
                                self.scratch_down_r[idx01] as f64,
                                self.scratch_down_r[idx11] as f64,
                                fx,
                            ),
                            fy,
                        );
                        let bl_g = lerp(
                            lerp(
                                self.scratch_down_g[idx00] as f64,
                                self.scratch_down_g[idx10] as f64,
                                fx,
                            ),
                            lerp(
                                self.scratch_down_g[idx01] as f64,
                                self.scratch_down_g[idx11] as f64,
                                fx,
                            ),
                            fy,
                        );
                        let bl_b = lerp(
                            lerp(
                                self.scratch_down_b[idx00] as f64,
                                self.scratch_down_b[idx10] as f64,
                                fx,
                            ),
                            lerp(
                                self.scratch_down_b[idx01] as f64,
                                self.scratch_down_b[idx11] as f64,
                                fx,
                            ),
                            fy,
                        );
                        let bl_a = lerp(
                            lerp(
                                self.scratch_down_a[idx00] as f64,
                                self.scratch_down_a[idx10] as f64,
                                fx,
                            ),
                            lerp(
                                self.scratch_down_a[idx01] as f64,
                                self.scratch_down_a[idx11] as f64,
                                fx,
                            ),
                            fy,
                        );

                        // Demultiply blurred color
                        let (un_r, un_g, un_b) = if bl_a > 0.001 {
                            (bl_r / bl_a, bl_g / bl_a, bl_b / bl_a)
                        } else {
                            (bl_r, bl_g, bl_b)
                        };

                        let tile_data = ctx.grid.get_or_create_mutable_tile(tx, ty);
                        let lx = (px - tile_origin_x) as usize;
                        let ly = (py - tile_origin_y) as usize;
                        let idx = (ly * TILE_SIZE + lx) * 4;

                        let cur_r = tile_data[idx] as f64;
                        let cur_g = tile_data[idx + 1] as f64;
                        let cur_b = tile_data[idx + 2] as f64;
                        let cur_a = (tile_data[idx + 3] as f64) / 255.0;

                        tile_data[idx] = clamp(
                            (cur_r + (un_r - cur_r) * blend_factor).round() as i32,
                            0,
                            255,
                        ) as u8;
                        tile_data[idx + 1] = clamp(
                            (cur_g + (un_g - cur_g) * blend_factor).round() as i32,
                            0,
                            255,
                        ) as u8;
                        tile_data[idx + 2] = clamp(
                            (cur_b + (un_b - cur_b) * blend_factor).round() as i32,
                            0,
                            255,
                        ) as u8;
                        if !ctx.alpha_lock {
                            tile_data[idx + 3] = clamp(
                                ((cur_a + (bl_a - cur_a) * blend_factor) * 255.0).round() as i32,
                                0,
                                255,
                            ) as u8;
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
