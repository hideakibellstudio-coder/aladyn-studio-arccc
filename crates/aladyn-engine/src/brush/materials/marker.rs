//! ARCcC Pillar 1 - Core Level 8: Marker Material (Copic Alcohol Marker)
//! Alcohol dye saturation with StrokeInkLedger glazing and capillary rim edge darkening.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::utils::{clamp, DabInstance, Rect};
use std::f64::consts::PI;

#[derive(Default)]
pub struct MarkerMaterial;

impl MarkerMaterial {
    pub fn new() -> Self {
        Self
    }
}

impl IBrushMaterialEngine for MarkerMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Marker
    }

    fn reach_scale(&self, preset: &BrushPreset) -> f64 {
        let wetness = clamp(
            preset
                .marker_params
                .as_ref()
                .map(|p| p.solvent_wetness)
                .unwrap_or(0.35),
            0.0,
            1.0,
        );
        1.0 + wetness * 0.12
    }

    fn render_dab(
        &mut self,
        dab: &DabInstance,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        let r = dab.radius * self.reach_scale(preset);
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

        let edge_darkening = clamp(
            preset
                .marker_params
                .as_ref()
                .map(|p| p.edge_darkening)
                .unwrap_or(0.45),
            0.0,
            1.0,
        );
        let hardness = clamp(dab.hardness, 0.0, 0.95);
        let hard_threshold_sq = hardness * hardness;
        let inv_soft_span = 1.0 / (1.0 - hardness).max(0.01);

        let src_r = dab.color.r as f64 / 255.0;
        let src_g = dab.color.g as f64 / 255.0;
        let src_b = dab.color.b as f64 / 255.0;
        let min_r = src_r * 0.70;
        let min_g = src_g * 0.70;
        let min_b = src_b * 0.70;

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
                            let t = (dist - hardness) * inv_soft_span;
                            (1.0 - t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0)
                        };

                        let rim = if dist >= 0.75 && dist <= 0.98 {
                            let phase = (dist - 0.75) / 0.23;
                            (phase * PI).sin() * edge_darkening * 0.35
                        } else {
                            0.0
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

                        let strength = ((dab.opacity + rim) * falloff * tip_factor).clamp(0.0, 1.0);
                        if strength <= 0.002 {
                            continue;
                        }

                        let lx = (px - tile_origin_x) as usize;
                        let ly = (py - tile_origin_y) as usize;
                        let p_idx = ly * TILE_SIZE + lx;
                        let byte_idx = p_idx * 4;

                        let mut prev_cov = 0.0f64;
                        let mut base_r = 255u8;
                        let mut base_g = 255u8;
                        let mut base_b = 255u8;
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

                        let fused_cov = prev_cov.max(strength);
                        if let Some(ref mut led) = ctx.ledger {
                            let plane = led.get_or_create_plane(tx, ty);
                            plane.coverage[p_idx] = fused_cov as f32;
                        }

                        let tile_data = ctx.grid.get_or_create_mutable_tile(tx, ty);
                        let b_a = (base_a as f64) / 255.0;

                        if b_a <= 0.001 {
                            tile_data[byte_idx] = dab.color.r;
                            tile_data[byte_idx + 1] = dab.color.g;
                            tile_data[byte_idx + 2] = dab.color.b;
                            tile_data[byte_idx + 3] =
                                clamp((fused_cov * 255.0).round() as i32, 0, 255) as u8;
                        } else {
                            let base_rf = base_r as f64 / 255.0;
                            let base_gf = base_g as f64 / 255.0;
                            let base_bf = base_b as f64 / 255.0;

                            let mult_r = (base_rf * src_r).max(min_r);
                            let mult_g = (base_gf * src_g).max(min_g);
                            let mult_b = (base_bf * src_b).max(min_b);

                            let final_r = base_rf + (mult_r - base_rf) * fused_cov;
                            let final_g = base_gf + (mult_g - base_gf) * fused_cov;
                            let final_b = base_bf + (mult_b - base_bf) * fused_cov;

                            tile_data[byte_idx] =
                                clamp((final_r * 255.0).round() as i32, 0, 255) as u8;
                            tile_data[byte_idx + 1] =
                                clamp((final_g * 255.0).round() as i32, 0, 255) as u8;
                            tile_data[byte_idx + 2] =
                                clamp((final_b * 255.0).round() as i32, 0, 255) as u8;
                            tile_data[byte_idx + 3] = clamp(
                                ((b_a + fused_cov * (1.0 - b_a)) * 255.0).round() as i32,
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
