//! Benchmark-only control snapshot: current Eraser with per-pixel mutable tile lookup restored.
//! All geometry, coverage, texture, and alpha arithmetic are copied from eraser.rs.
//! The only intentional difference is the repeated get_or_create_mutable_tile call.

//! ARCcC Pillar 1 - Core Level 8: Premium Artistic Eraser Engine
//! Subtractive alpha eraser respecting Layer Alpha Lock and Law 12.

use aladyn_engine::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use aladyn_engine::brush::preset::{BrushPreset, EngineType};
use aladyn_engine::brush::tip_shape::{TipShapeEngine, TipShapeId};
use aladyn_engine::canvas::TILE_SIZE;
use aladyn_engine::texture::TextureEngine;
use aladyn_engine::utils::{clamp, DabInstance, Rect};

#[derive(Default)]
pub struct UncachedEraserMaterial;

impl UncachedEraserMaterial {
    pub fn new() -> Self {
        Self
    }
}

impl IBrushMaterialEngine for UncachedEraserMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Eraser
    }

    fn render_dab(
        &mut self,
        dab: &DabInstance,
        _preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        if ctx.alpha_lock {
            return None;
        }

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

        let cos_a = dab.angle_rad.cos();
        // The reference transforms into tip-local coordinates with the inverse angle.
        let sin_a = -dab.angle_rad.sin();
        let roundness = dab.roundness.max(0.01);
        let inv_roundness = 1.0 / roundness;

        let hardness = clamp(dab.hardness, 0.0, 0.98);
        let subpixel_band = if r > 1.0 {
            (1.0 - hardness) * r + 1.0
        } else {
            r
        };
        let hard_span = (r - subpixel_band).max(0.0);
        let hard_span_sq = hard_span * hard_span;
        let inv_soft_span = 1.0 / subpixel_band.max(0.1);

        let has_texture = dab.texture_id != "none" && dab.texture_strength > 0.001;

        let start_tx = min_x / (TILE_SIZE as i32);
        let end_tx = max_x / (TILE_SIZE as i32);
        let start_ty = min_y / (TILE_SIZE as i32);
        let end_ty = max_y / (TILE_SIZE as i32);
        let tip_shape = dab.tip_shape_id.as_deref().and_then(TipShapeId::from_str);

        let is_circular = roundness >= 0.99;
        let r_sq = r * r;

        for ty in start_ty..=end_ty {
            for tx in start_tx..=end_tx {
                if ctx.grid.get_tile(tx, ty).is_none() {
                    continue;
                }

                let tile_origin_x = tx * (TILE_SIZE as i32);
                let tile_origin_y = ty * (TILE_SIZE as i32);
                let x0 = min_x.max(tile_origin_x);
                let x1 = max_x.min(tile_origin_x + (TILE_SIZE as i32) - 1);
                let y0 = min_y.max(tile_origin_y);
                let y1 = max_y.min(tile_origin_y + (TILE_SIZE as i32) - 1);

                for py in y0..=y1 {
                    let dy = (py as f64) + 0.5 - dab.y;
                    let dy_sq = dy * dy;

                    if is_circular && dy_sq >= r_sq {
                        continue;
                    }

                    let (row_x0, row_x1) = if is_circular {
                        let dx_span = (r_sq - dy_sq).sqrt();
                        let rx0 = x0.max(((dab.x + 0.5 - dx_span).floor()) as i32);
                        let rx1 = x1.min(((dab.x - 0.5 + dx_span).ceil()) as i32);
                        if rx0 > rx1 {
                            continue;
                        }
                        (rx0, rx1)
                    } else {
                        (x0, x1)
                    };

                    for px in row_x0..=row_x1 {
                        if let Some(sel) = ctx.selection {
                            if !sel.is_selected(px as f64, py as f64) {
                                continue;
                            }
                        }

                        let (dist_sq, rx, ry) = if is_circular {
                            let dx = (px as f64) + 0.5 - dab.x;
                            // Circular bounds do not rotate an asymmetric tip mask in the TS reference.
                            (dx * dx + dy_sq, dx, dy)
                        } else {
                            let dx = (px as f64) + 0.5 - dab.x;
                            let rx = dx * cos_a - dy * sin_a;
                            let ry = (dx * sin_a + dy * cos_a) * inv_roundness;
                            (rx * rx + ry * ry, rx, ry)
                        };

                        if dist_sq >= r_sq {
                            continue;
                        }

                        let mut coverage = if dist_sq <= hard_span_sq {
                            1.0
                        } else {
                            let dist = dist_sq.sqrt();
                            let t = (dist - hard_span) * inv_soft_span;
                            (1.0 - t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0)
                        };

                        if let Some(ref shape) = tip_shape {
                            if *shape != TipShapeId::Round {
                                let tip_factor = TipShapeEngine::sample_tip(
                                    Some(shape),
                                    rx / r,
                                    ry / r,
                                    dab.hardness,
                                );
                                if tip_factor <= 0.001 {
                                    continue;
                                }
                                coverage *= tip_factor;
                            }
                        }

                        if has_texture {
                            let grain = TextureEngine::sample_paper_grain(
                                px as f64,
                                py as f64,
                                &dab.texture_id,
                                dab.texture_strength,
                            );
                            coverage *= grain;
                        }

                        let erase_fraction = (dab.opacity * coverage).clamp(0.0, 1.0);
                        if erase_fraction <= 0.002 {
                            continue;
                        }

                        let tile_data = ctx.grid.get_or_create_mutable_tile(tx, ty);
                        let lx = (px - tile_origin_x) as usize;
                        let ly = (py - tile_origin_y) as usize;
                        let idx = (ly * TILE_SIZE + lx) * 4;

                        let cur_alpha = tile_data[idx + 3] as f64;
                        if cur_alpha <= 0.5 {
                            continue;
                        }

                        let remaining_alpha = cur_alpha * (1.0 - erase_fraction);
                        tile_data[idx + 3] = clamp(remaining_alpha.round() as i32, 0, 255) as u8;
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
