//! ARCcC Pillar 1 - Core Level 8: Inker Material (Nanquim / G-Pen / Maru-Pen)
//! Pure Japanese ink / manga lineart physics with Arte-Final subpixel anti-aliasing.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::utils::{clamp, ColorRGBA, DabInstance, Rect};

#[derive(Default)]
pub struct InkerMaterial;

impl InkerMaterial {
    pub fn new() -> Self {
        Self
    }
}

impl IBrushMaterialEngine for InkerMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Inker
    }

    fn render_dab(
        &mut self,
        dab: &DabInstance,
        _preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        let cos_a = (-dab.angle_rad).cos();
        let sin_a = (-dab.angle_rad).sin();
        let inv_roundness = 1.0 / clamp(dab.roundness, 0.1, 1.0);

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

        let mut paint_color = dab.color;
        if !dab.erase && dab.wet_mix > 0.01 {
            let under = match ctx.base_grid {
                Some(bg) => bg.read_pixel(dab.x.round(), dab.y.round()),
                None => ctx.grid.read_pixel(dab.x.round(), dab.y.round()),
            };
            if under.a > 16 {
                let mix = dab.wet_mix * 0.45;
                let one_minus_mix = 1.0 - mix;
                paint_color = ColorRGBA::new(
                    clamp(
                        (dab.color.r as f64 * one_minus_mix + under.r as f64 * mix).round() as i32,
                        0,
                        255,
                    ) as u8,
                    clamp(
                        (dab.color.g as f64 * one_minus_mix + under.g as f64 * mix).round() as i32,
                        0,
                        255,
                    ) as u8,
                    clamp(
                        (dab.color.b as f64 * one_minus_mix + under.b as f64 * mix).round() as i32,
                        0,
                        255,
                    ) as u8,
                    dab.color.a,
                );
            }
        }

        let start_tx = min_x / (TILE_SIZE as i32);
        let end_tx = max_x / (TILE_SIZE as i32);
        let start_ty = min_y / (TILE_SIZE as i32);
        let end_ty = max_y / (TILE_SIZE as i32);

        let tip_shape = dab.tip_shape_id.as_deref().and_then(TipShapeId::from_str);
        let is_circular = dab.roundness >= 0.99;
        let r_outer = r + 0.5;
        let r_outer_sq = r_outer * r_outer;
        let r_inner = (r - 0.5).max(0.0);
        let r_inner_sq = r_inner * r_inner;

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
                    let dy_sq = dy * dy;

                    if is_circular && dy_sq >= r_outer_sq {
                        continue;
                    }

                    let (row_x0, row_x1) = if is_circular {
                        let dx_span = (r_outer_sq - dy_sq).sqrt();
                        let rx0 = x0.max(((dab.x + 0.5 - dx_span).floor()) as i32);
                        let rx1 = x1.min(((dab.x - 0.5 + dx_span).ceil()) as i32);
                        if rx0 > rx1 {
                            continue;
                        }
                        (rx0, rx1)
                    } else {
                        (x0, x1)
                    };

                    let dy_sin_a = if is_circular { 0.0 } else { dy * sin_a };
                    let dy_cos_a = if is_circular { dy } else { dy * cos_a };

                    for px in row_x0..=row_x1 {
                        if let Some(sel) = ctx.selection {
                            if !sel.is_selected(px as f64, py as f64) {
                                continue;
                            }
                        }

                        let mut coverage = 1.0f64;
                        let mut rx = 0.0f64;
                        let mut ry = 0.0f64;

                        if is_circular {
                            let dx = (px as f64) + 0.5 - dab.x;
                            let dist_sq = dx * dx + dy_sq;
                            if dist_sq >= r_outer_sq {
                                continue;
                            }
                            if dist_sq <= r_inner_sq {
                                coverage = 1.0;
                            } else {
                                let dist = dist_sq.sqrt();
                                let t = r + 0.5 - dist;
                                coverage = t * t * (3.0 - 2.0 * t);
                            }
                            if tip_shape.is_some() && tip_shape != Some(TipShapeId::Round) {
                                rx = dx;
                                ry = dy;
                            }
                        } else {
                            let dx = (px as f64) + 0.5 - dab.x;
                            rx = dx * cos_a - dy_sin_a;
                            ry = (dx * sin_a + dy_cos_a) * inv_roundness;
                            let dist = (rx * rx + ry * ry).sqrt();
                            if dist >= r + 0.5 {
                                continue;
                            }
                            if dist > r - 0.5 {
                                let t = r + 0.5 - dist;
                                coverage = t * t * (3.0 - 2.0 * t);
                            }
                        }

                        if r < 0.5 {
                            coverage *= (r * 2.0).max(0.0);
                        }

                        if let Some(ref shape) = tip_shape {
                            if *shape != TipShapeId::Round {
                                let tip_factor = TipShapeEngine::sample_tip(
                                    Some(shape),
                                    rx / r.max(0.5),
                                    ry / r.max(0.5),
                                    dab.hardness,
                                );
                                if tip_factor <= 0.001 {
                                    continue;
                                }
                                coverage *= tip_factor;
                            }
                        }

                        let src_alpha = (dab.opacity * coverage).clamp(0.0, 1.0);
                        if src_alpha <= 0.002 {
                            continue;
                        }

                        let tile_data = ctx.grid.get_or_create_mutable_tile(tx, ty);
                        let lx = (px - tile_origin_x) as usize;
                        let ly = (py - tile_origin_y) as usize;
                        let idx = (ly * TILE_SIZE + lx) * 4;

                        let dst_r = tile_data[idx];
                        let dst_g = tile_data[idx + 1];
                        let dst_b = tile_data[idx + 2];
                        let dst_a = (tile_data[idx + 3] as f64) / 255.0;

                        if ctx.alpha_lock {
                            if dst_a <= 0.001 {
                                continue;
                            }
                            tile_data[idx] = clamp(
                                (dst_r as f64 + (paint_color.r as f64 - dst_r as f64) * src_alpha)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[idx + 1] = clamp(
                                (dst_g as f64 + (paint_color.g as f64 - dst_g as f64) * src_alpha)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[idx + 2] = clamp(
                                (dst_b as f64 + (paint_color.b as f64 - dst_b as f64) * src_alpha)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                        } else if dst_a <= 0.001 {
                            tile_data[idx] = paint_color.r;
                            tile_data[idx + 1] = paint_color.g;
                            tile_data[idx + 2] = paint_color.b;
                            tile_data[idx + 3] =
                                clamp((src_alpha * 255.0).round() as i32, 0, 255) as u8;
                        } else if dst_r == paint_color.r
                            && dst_g == paint_color.g
                            && dst_b == paint_color.b
                        {
                            if src_alpha > dst_a {
                                tile_data[idx + 3] =
                                    clamp((src_alpha * 255.0).round() as i32, 0, 255) as u8;
                            }
                        } else {
                            let out_a = src_alpha + dst_a * (1.0 - src_alpha);
                            if out_a > 0.0001 {
                                let weight_src = src_alpha / out_a;
                                let weight_dst = (dst_a * (1.0 - src_alpha)) / out_a;
                                tile_data[idx] = clamp(
                                    (paint_color.r as f64 * weight_src + dst_r as f64 * weight_dst)
                                        .round() as i32,
                                    0,
                                    255,
                                ) as u8;
                                tile_data[idx + 1] = clamp(
                                    (paint_color.g as f64 * weight_src + dst_g as f64 * weight_dst)
                                        .round() as i32,
                                    0,
                                    255,
                                ) as u8;
                                tile_data[idx + 2] = clamp(
                                    (paint_color.b as f64 * weight_src + dst_b as f64 * weight_dst)
                                        .round() as i32,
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
