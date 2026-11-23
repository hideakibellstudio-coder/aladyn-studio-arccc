//! ARCcC Pillar 1 - Core Level 8: Oil Impasto Material
//! High-viscosity pastose oil paint with 3D impasto relief, bristle grooves, and raking specular lighting.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::color::ColorEngine;
use crate::utils::{clamp, DabInstance, Rect};
use std::f64::consts::PI;

// Directional raking light vector from top-left (normalized)
const LIGHT_X: f64 = -0.577;
const LIGHT_Y: f64 = -0.577;
const LIGHT_Z: f64 = 0.577;

// Blinn-Phong halfway vector towards viewer (0, 0, 1) + light
const HX: f64 = LIGHT_X;
const HY: f64 = LIGHT_Y;
const HZ: f64 = LIGHT_Z + 1.0;

#[derive(Default)]
pub struct OilImpastoMaterial;

impl OilImpastoMaterial {
    pub fn new() -> Self {
        Self
    }
}

impl IBrushMaterialEngine for OilImpastoMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::OilImpasto
    }

    fn render_dab(
        &mut self,
        dab: &DabInstance,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        let r = dab.radius;
        let pad = (r + 2.0).ceil();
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

        let theta = dab.angle_rad;
        let cos_a = (-theta).cos();
        let sin_a = (-theta).sin();
        let cos_theta = theta.cos();
        let sin_theta = theta.sin();

        let inv_radius = 1.0 / r.max(0.5);
        let roundness = clamp(dab.roundness, 0.15, 1.0);
        let inv_roundness = 1.0 / roundness;
        let is_chisel = roundness < 0.85;

        let impasto = clamp(
            preset
                .oil_params
                .as_ref()
                .map(|p| p.impasto_depth)
                .unwrap_or(0.65),
            0.0,
            1.0,
        );
        let grooves = clamp(
            preset
                .oil_params
                .as_ref()
                .map(|p| p.bristle_grooves)
                .unwrap_or(0.55),
            0.0,
            1.0,
        );
        let specular = clamp(
            preset
                .oil_params
                .as_ref()
                .map(|p| p.specular_brilliance)
                .unwrap_or(0.45),
            0.0,
            1.0,
        );

        let num_bundles = clamp((r / 3.0).round() as i32, 3, 14);
        let bristle_freq_u = (num_bundles as f64) * PI;

        // Dynamic optical wet color pickup at dab center
        let mut paint_color = dab.color;
        if dab.wet_mix > 0.01 {
            let under = ctx.grid.read_pixel(dab.x.round(), dab.y.round());
            if under.a > 16 {
                paint_color = ColorEngine::mix_linear(dab.color, under, dab.wet_mix * 0.5);
            }
        }

        let src_r = paint_color.r as f64 / 255.0;
        let src_g = paint_color.g as f64 / 255.0;
        let src_b = paint_color.b as f64 / 255.0;

        let start_tx = min_x / (TILE_SIZE as i32);
        let end_tx = max_x / (TILE_SIZE as i32);
        let start_ty = min_y / (TILE_SIZE as i32);
        let end_ty = max_y / (TILE_SIZE as i32);
        let tip_shape = dab.tip_shape_id.as_deref().and_then(TipShapeId::from_str);

        let inv_h = 1.0 / (HX * HX + HY * HY + HZ * HZ).sqrt();
        let half_x = HX * inv_h;
        let half_y = HY * inv_h;
        let half_z = HZ * inv_h;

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
                        let norm_d2 = rx * rx + ry * ry;
                        if norm_d2 >= 1.0 {
                            continue;
                        }

                        let norm_dist = norm_d2.sqrt();
                        let falloff = if norm_dist > 0.85 {
                            let t = (norm_dist - 0.85) / 0.15;
                            1.0 - t * t * (3.0 - 2.0 * t)
                        } else {
                            1.0
                        };

                        let (bristle_phase, _bristle_weight) = if is_chisel {
                            (ry * bristle_freq_u, 0.85)
                        } else {
                            (rx * bristle_freq_u, 0.70)
                        };
                        let bristle_sine = bristle_phase.sin();
                        let bristle_relief = bristle_sine * grooves * 0.40;

                        let base_dome = 1.0 - norm_d2;
                        let dab_height = (base_dome + bristle_relief).max(0.0) * impasto * falloff;

                        let slope_across =
                            bristle_phase.cos() * bristle_freq_u * grooves * 0.25 * falloff;
                        let slope_along = -2.0 * (if is_chisel { rx } else { ry }) * impasto;

                        let (slope_u, slope_v) = if is_chisel {
                            (slope_along, slope_across)
                        } else {
                            (slope_across, slope_along)
                        };

                        // Transform slope to world coordinate frame
                        let norm_world_x = slope_u * cos_theta - slope_v * sin_theta;
                        let norm_world_y = slope_u * sin_theta + slope_v * cos_theta;
                        let inv_len = 1.0
                            / (norm_world_x * norm_world_x + norm_world_y * norm_world_y + 1.0)
                                .sqrt();
                        let nx = norm_world_x * inv_len;
                        let ny = norm_world_y * inv_len;
                        let nz = inv_len;

                        let n_dot_l = (nx * LIGHT_X + ny * LIGHT_Y + nz * LIGHT_Z).max(0.0);
                        let diffuse = 0.55 + 0.45 * n_dot_l;

                        let n_dot_h = (nx * half_x + ny * half_y + nz * half_z).max(0.0);
                        let spec = n_dot_h.powi(16) * specular * 0.65;

                        let tip_factor = if let Some(ref shape) = tip_shape {
                            if *shape != TipShapeId::Round {
                                TipShapeEngine::sample_tip(Some(shape), rx, ry, dab.hardness)
                            } else {
                                1.0
                            }
                        } else {
                            1.0
                        };

                        let target_shade = diffuse + spec;
                        let lx = (px - tile_origin_x) as usize;
                        let ly = (py - tile_origin_y) as usize;
                        let p_idx = ly * TILE_SIZE + lx;
                        let byte_idx = p_idx * 4;

                        let mut prev_height = 0.0f64;
                        let mut prev_shade = 1.0f64;
                        let mut base_r = 0u8;
                        let mut base_g = 0u8;
                        let mut base_b = 0u8;
                        let mut base_a = 0u8;

                        if let Some(ref mut led) = ctx.ledger {
                            let plane = led.get_or_create_plane(tx, ty);
                            prev_height = plane.coverage[p_idx] as f64;
                            prev_shade = plane.shade[p_idx] as f64;
                            if prev_height <= 0.0 {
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
                        }

                        let fused_height = prev_height.max(dab_height);
                        let fused_shade = if dab_height > prev_height {
                            target_shade
                        } else {
                            prev_shade
                        };

                        if let Some(ref mut led) = ctx.ledger {
                            let plane = led.get_or_create_plane(tx, ty);
                            plane.coverage[p_idx] = fused_height as f32;
                            plane.shade[p_idx] = fused_shade as f32;
                        }

                        let tile_data = ctx.grid.get_or_create_mutable_tile(tx, ty);
                        let b_a = (base_a as f64) / 255.0;

                        let lit_r =
                            clamp((src_r * fused_shade * 255.0).round() as i32, 0, 255) as u8;
                        let lit_g =
                            clamp((src_g * fused_shade * 255.0).round() as i32, 0, 255) as u8;
                        let lit_b =
                            clamp((src_b * fused_shade * 255.0).round() as i32, 0, 255) as u8;

                        let stroke_alpha = (dab.opacity * falloff * tip_factor).clamp(0.0, 1.0);

                        if b_a <= 0.001 {
                            tile_data[byte_idx] = lit_r;
                            tile_data[byte_idx + 1] = lit_g;
                            tile_data[byte_idx + 2] = lit_b;
                            tile_data[byte_idx + 3] =
                                clamp((stroke_alpha * 255.0).round() as i32, 0, 255) as u8;
                        } else {
                            tile_data[byte_idx] = clamp(
                                (base_r as f64 + (lit_r as f64 - base_r as f64) * stroke_alpha)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[byte_idx + 1] = clamp(
                                (base_g as f64 + (lit_g as f64 - base_g as f64) * stroke_alpha)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[byte_idx + 2] = clamp(
                                (base_b as f64 + (lit_b as f64 - base_b as f64) * stroke_alpha)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[byte_idx + 3] = clamp(
                                ((b_a + stroke_alpha * (1.0 - b_a)) * 255.0).round() as i32,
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
