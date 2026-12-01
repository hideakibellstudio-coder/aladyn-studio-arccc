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
const FULL_DEPLETION_DISTANCE_BRUSH_DIAMETERS: f64 = 8.0;

/// Remaining pigment load based on stabilized stroke travel.
/// A depletion value of zero is an infinite reservoir; one depletes over eight brush diameters.
pub(crate) fn paint_load_factor(
    stroke_distance_px: f64,
    brush_size_px: f64,
    depletion: f64,
) -> f64 {
    if !stroke_distance_px.is_finite() || !brush_size_px.is_finite() {
        return 1.0;
    }

    let strength = if depletion.is_finite() {
        clamp(depletion, 0.0, 1.0)
    } else {
        0.0
    };
    if strength <= 0.0 {
        return 1.0;
    }

    let diameter = brush_size_px.max(1.0);
    let progress = clamp(
        (stroke_distance_px.max(0.0) / diameter) * strength
            / FULL_DEPLETION_DISTANCE_BRUSH_DIAMETERS,
        0.0,
        1.0,
    );
    let smooth_fade = progress * progress * (3.0 - 2.0 * progress);
    1.0 - smooth_fade
}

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
        let paint_depletion = preset
            .oil_params
            .as_ref()
            .map(|p| p.paint_depletion)
            .unwrap_or(0.0);
        let paint_load = paint_load_factor(ctx.stroke_distance_px, preset.size_px, paint_depletion);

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
                        // Depletion consumes both the visible paint film and its impasto volume.
                        let dab_height =
                            (base_dome + bristle_relief).max(0.0) * impasto * falloff * paint_load;
                        // Match the TypeScript material: do not allocate transparent tiles
                        // or ledger planes when the remaining reservoir cannot paint a pixel.
                        if dab_height <= 0.002 {
                            continue;
                        }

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

                        let stroke_alpha =
                            (dab.opacity * falloff * tip_factor * paint_load).clamp(0.0, 1.0);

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

#[cfg(test)]
mod paint_depletion_tests {
    use super::paint_load_factor;

    #[test]
    fn zero_depletion_keeps_an_infinite_paint_load() {
        assert_eq!(paint_load_factor(0.0, 40.0, 0.0), 1.0);
        assert_eq!(paint_load_factor(10_000.0, 40.0, 0.0), 1.0);
    }

    #[test]
    fn depletion_starts_full_and_reaches_zero_after_eight_brush_diameters() {
        assert_eq!(paint_load_factor(0.0, 40.0, 1.0), 1.0);
        assert_eq!(paint_load_factor(320.0, 40.0, 1.0), 0.0);
    }

    #[test]
    fn depletion_uses_a_smooth_monotonic_falloff() {
        let start = paint_load_factor(0.0, 40.0, 1.0);
        let quarter = paint_load_factor(80.0, 40.0, 1.0);
        let midpoint = paint_load_factor(160.0, 40.0, 1.0);
        let three_quarters = paint_load_factor(240.0, 40.0, 1.0);
        let exhausted = paint_load_factor(320.0, 40.0, 1.0);

        assert!(start > quarter);
        assert!(quarter > midpoint);
        assert!(midpoint > three_quarters);
        assert!(three_quarters > exhausted);
        assert!((midpoint - 0.5).abs() < 1e-12);
    }

    #[test]
    fn depletion_strength_scales_the_distance_to_exhaustion() {
        // At 50% strength, sixteen brush diameters exhaust the reservoir.
        let halfway = paint_load_factor(320.0, 40.0, 0.5);
        let exhausted = paint_load_factor(640.0, 40.0, 0.5);
        assert!((halfway - 0.5).abs() < 1e-12);
        assert_eq!(exhausted, 0.0);
    }

    #[test]
    fn invalid_inputs_do_not_exhaust_the_reservoir() {
        assert_eq!(paint_load_factor(f64::NAN, 40.0, 1.0), 1.0);
        assert_eq!(paint_load_factor(100.0, f64::INFINITY, 1.0), 1.0);
        assert_eq!(paint_load_factor(100.0, 40.0, f64::NAN), 1.0);
    }
}

#[cfg(test)]
mod oil_rasterizer_depletion_tests {
    use crate::brush::preset::BrushPresetEngine;
    use crate::brush::BrushEngine;
    use crate::canvas::SparseTileGrid;
    use crate::utils::{ColorRGBA, DabInstance, PixelFormat};

    #[test]
    fn native_oil_rasterizer_applies_depletion_to_actual_pigment_opacity() {
        let mut preset = BrushPresetEngine::new().get_preset("flat-oil-impasto");
        preset.size_px = 40.0;
        preset.oil_params.as_mut().unwrap().paint_depletion = 1.0;

        let dab = DabInstance {
            x: 64.0,
            y: 64.0,
            radius: 20.0,
            opacity: 1.0,
            hardness: 1.0,
            angle_rad: 0.0,
            roundness: 1.0,
            color: ColorRGBA::new(220, 90, 50, 255),
            erase: false,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            tip_shape_id: None,
        };

        let mut fresh_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut half_load_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut empty_grid = SparseTileGrid::new(PixelFormat::RGBA8);

        for (grid, distance) in [
            (&mut fresh_grid, 0.0),
            (&mut half_load_grid, 160.0),
            (&mut empty_grid, 320.0),
        ] {
            BrushEngine::rasterize_dab_at_stroke_distance(
                grid, &dab, &preset, 128.0, 128.0, false, None, None, None, None, None, distance,
            );
        }

        let fresh_alpha = fresh_grid.read_pixel(64.0, 64.0).a;
        let half_alpha = half_load_grid.read_pixel(64.0, 64.0).a;
        let exhausted_alpha = empty_grid.read_pixel(64.0, 64.0).a;

        assert!(fresh_alpha > half_alpha);
        assert!(half_alpha > exhausted_alpha);
        assert_eq!(exhausted_alpha, 0);
        assert_eq!(empty_grid.active_tile_count(), 0);
        assert!((half_alpha as i16 - 128).abs() <= 2);
    }
}
