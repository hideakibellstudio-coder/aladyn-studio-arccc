//! ARCcC Pillar 1 - Core Level 8: Watercolor Material (Aquarela Wash)
//! Liquid pool equilibrium with coffee-ring capillary meniscus and paper granulation.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::texture::TextureEngine;
use crate::utils::{clamp, DabInstance, Rect};
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq)]
struct WatercolorResponse {
    reach_scale: f64,
    pigment_density: f64,
    edge_falloff_start: f64,
}

impl WatercolorResponse {
    #[inline]
    fn watercolor_granulation_factor(grain: f64, granulation: f64) -> f64 {
        let crevice = 1.0 - clamp(grain, 0.0, 1.0);
        1.0 + (crevice - 0.5) * clamp(granulation, 0.0, 1.0) * 0.45
    }
    fn from_sensors(water_level: f64, pigment_bleed: f64) -> Self {
        let water = clamp(water_level, 0.0, 1.0);
        let bleed = clamp(pigment_bleed, 0.0, 1.0);
        Self {
            // Water expands a wash slightly; capillary bleed contributes the stronger spread.
            reach_scale: 1.0 + water * 0.08 + bleed * 0.16,
            // More water makes the deposited wash lighter rather than merely enlarging the dab.
            pigment_density: 1.0 - water * 0.35,
            // Bleed broadens the soft transition at the outside of the wash.
            edge_falloff_start: 0.85 - bleed * 0.20,
        }
    }
}

#[derive(Default)]
pub struct WatercolorMaterial;

impl WatercolorMaterial {
    pub fn new() -> Self {
        Self
    }
}

impl IBrushMaterialEngine for WatercolorMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Watercolor
    }

    fn reach_scale(&self, preset: &BrushPreset) -> f64 {
        let parameters = preset.watercolor_params.as_ref();
        WatercolorResponse::from_sensors(
            parameters.map(|p| p.water_level).unwrap_or(0.65),
            parameters.map(|p| p.pigment_bleed).unwrap_or(0.35),
        )
        .reach_scale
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

        let parameters = preset.watercolor_params.as_ref();
        let response = WatercolorResponse::from_sensors(
            parameters.map(|p| p.water_level).unwrap_or(0.65),
            parameters.map(|p| p.pigment_bleed).unwrap_or(0.35),
        );
        let fringe = clamp(
            parameters.map(|p| p.fringe_intensity).unwrap_or(0.6),
            0.0,
            1.0,
        );
        let granulation = clamp(
            preset
                .watercolor_params
                .as_ref()
                .map(|p| p.granulation)
                .unwrap_or(0.5),
            0.0,
            1.0,
        );

        let src_r = dab.color.r as f64 / 255.0;
        let src_g = dab.color.g as f64 / 255.0;
        let src_b = dab.color.b as f64 / 255.0;
        let min_r = src_r * 0.60;
        let min_g = src_g * 0.60;
        let min_b = src_b * 0.60;

        let texture_id = if dab.texture_id != "none" {
            &dab.texture_id
        } else {
            "cold-press"
        };
        let texture_strength = clamp(dab.texture_strength, 0.0, 1.0);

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

                let mut tile_buffer: Option<&mut [u8]> = None;
                let mut ledger_plane = None;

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

                        let norm_dist = dist_sq.sqrt();
                        let falloff = if norm_dist > response.edge_falloff_start {
                            let span = 1.0 - response.edge_falloff_start;
                            let t = (norm_dist - response.edge_falloff_start) / span;
                            1.0 - t * t * (3.0 - 2.0 * t)
                        } else {
                            1.0
                        };

                        // Coffee-ring perimeter effect
                        let rim = if norm_dist >= 0.80 && norm_dist <= 0.98 {
                            let phase = (norm_dist - 0.80) / 0.18;
                            (phase * PI).sin() * fringe * 0.45
                        } else {
                            0.0
                        };

                        let gran_mod = if granulation > 0.01
                            && texture_strength > 0.01
                            && texture_id != "none"
                        {
                            let grain = TextureEngine::sample_paper_grain(
                                px as f64,
                                py as f64,
                                texture_id,
                                texture_strength,
                            );
                            WatercolorResponse::watercolor_granulation_factor(grain, granulation)
                        } else {
                            1.0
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

                        let strength = ((dab.opacity * response.pigment_density + rim)
                            * falloff
                            * gran_mod
                            * tip_factor)
                            .clamp(0.0, 1.0);
                        if strength <= 0.002 {
                            continue;
                        }

                        if tile_buffer.is_none() {
                            tile_buffer = Some(ctx.grid.get_or_create_mutable_tile(tx, ty));
                        }
                        let tile_data = tile_buffer
                            .as_deref_mut()
                            .expect("the tile buffer is initialized before pixel access");

                        if ledger_plane.is_none() {
                            ledger_plane = ctx
                                .ledger
                                .as_mut()
                                .map(|ledger| ledger.get_or_create_plane(tx, ty));
                        }

                        let mut prev_cov = 0.0f64;
                        let lx = (px - tile_origin_x) as usize;
                        let ly = (py - tile_origin_y) as usize;
                        let p_idx = ly * TILE_SIZE + lx;
                        let byte_idx = p_idx * 4;

                        let (mut base_r, mut base_g, mut base_b, mut base_a) = (
                            tile_data[byte_idx],
                            tile_data[byte_idx + 1],
                            tile_data[byte_idx + 2],
                            tile_data[byte_idx + 3],
                        );

                        if let Some(plane) = ledger_plane.as_deref_mut() {
                            prev_cov = plane.coverage[p_idx] as f64;
                            if prev_cov <= 0.0 {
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

                        // Alpha lock must never create coverage on a transparent destination.
                        if ctx.alpha_lock && base_a == 0 {
                            continue;
                        }

                        // Liquid puddle equilibrium: MAX coverage
                        let fused_cov = prev_cov.max(strength);
                        if let Some(plane) = ledger_plane.as_deref_mut() {
                            plane.coverage[p_idx] = fused_cov as f32;
                        }

                        let b_a = (base_a as f64) / 255.0;
                        if b_a <= 0.001 {
                            tile_data[byte_idx] = dab.color.r;
                            tile_data[byte_idx + 1] = dab.color.g;
                            tile_data[byte_idx + 2] = dab.color.b;
                            if !ctx.alpha_lock {
                                tile_data[byte_idx + 3] =
                                    clamp((fused_cov * 255.0).round() as i32, 0, 255) as u8;
                            }
                        } else {
                            // Subtractive glazing with luminance floor
                            let base_rf = base_r as f64 / 255.0;
                            let base_gf = base_g as f64 / 255.0;
                            let base_bf = base_b as f64 / 255.0;

                            let glaze_r = (base_rf * src_r).max(min_r);
                            let glaze_g = (base_gf * src_g).max(min_g);
                            let glaze_b = (base_bf * src_b).max(min_b);

                            let final_r = base_rf + (glaze_r - base_rf) * fused_cov;
                            let final_g = base_gf + (glaze_g - base_gf) * fused_cov;
                            let final_b = base_bf + (glaze_b - base_bf) * fused_cov;

                            tile_data[byte_idx] =
                                clamp((final_r * 255.0).round() as i32, 0, 255) as u8;
                            tile_data[byte_idx + 1] =
                                clamp((final_g * 255.0).round() as i32, 0, 255) as u8;
                            tile_data[byte_idx + 2] =
                                clamp((final_b * 255.0).round() as i32, 0, 255) as u8;
                            if !ctx.alpha_lock {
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
mod tests {
    use super::{WatercolorMaterial, WatercolorResponse};
    use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext, StrokeInkLedger};
    use crate::brush::preset::{BrushPreset, BrushPresetEngine, WatercolorParams};
    use crate::canvas::SparseTileGrid;
    use crate::utils::{ColorRGBA, DabInstance, PixelFormat};

    fn preset(
        water_level: f64,
        pigment_bleed: f64,
        fringe_intensity: f64,
        granulation: f64,
    ) -> BrushPreset {
        let mut preset = BrushPresetEngine::new().get_preset("watercolor-wash");
        preset.watercolor_params = Some(WatercolorParams {
            water_level,
            pigment_bleed,
            fringe_intensity,
            granulation,
        });
        preset
    }

    fn dab() -> DabInstance {
        DabInstance {
            x: 32.0,
            y: 32.0,
            radius: 14.0,
            opacity: 0.7,
            hardness: 0.4,
            angle_rad: 0.0,
            roundness: 1.0,
            color: ColorRGBA::new(30, 92, 174, 255),
            erase: false,
            texture_id: "cold-press".to_string(),
            texture_strength: 0.8,
            wet_mix: 0.0,
            tip_shape_id: None,
        }
    }

    fn render(
        material: &mut WatercolorMaterial,
        grid: &mut SparseTileGrid,
        preset: &BrushPreset,
        dab: &DabInstance,
        ledger: Option<&mut StrokeInkLedger>,
        alpha_lock: bool,
    ) -> Option<crate::utils::Rect> {
        let mut context = MaterialRenderContext {
            grid,
            canvas_width: 64.0,
            canvas_height: 64.0,
            alpha_lock,
            selection: None,
            ledger,
            scratch_grid: None,
            base_grid: None,
            paper_color: None,
            stroke_distance_px: 0.0,
        };
        material.render_dab(dab, preset, &mut context)
    }

    fn white_canvas() -> SparseTileGrid {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        for y in 0..64 {
            for x in 0..64 {
                grid.write_pixel(x as f64, y as f64, ColorRGBA::new(255, 255, 255, 255));
            }
        }
        grid.take_damage_rect();
        grid
    }

    #[test]
    fn watercolor_water_and_bleed_have_separate_monotonic_effects() {
        let dry_low_bleed = WatercolorResponse::from_sensors(0.0, 0.0);
        let wet_low_bleed = WatercolorResponse::from_sensors(1.0, 0.0);
        let dry_high_bleed = WatercolorResponse::from_sensors(0.0, 1.0);
        let wet_high_bleed = WatercolorResponse::from_sensors(1.0, 1.0);

        assert_eq!(dry_low_bleed.reach_scale, 1.0);
        assert!(wet_low_bleed.reach_scale > dry_low_bleed.reach_scale);
        assert!(dry_high_bleed.reach_scale > dry_low_bleed.reach_scale);
        assert!(wet_high_bleed.reach_scale > wet_low_bleed.reach_scale);
        assert!(wet_low_bleed.pigment_density < dry_low_bleed.pigment_density);
        assert_eq!(dry_low_bleed.pigment_density, 1.0);
        assert!(dry_high_bleed.edge_falloff_start < dry_low_bleed.edge_falloff_start);
        assert_eq!(dry_low_bleed.edge_falloff_start, 0.85);
    }

    #[test]
    fn alpha_lock_preserves_existing_alpha_and_skips_transparent_pixels_with_ledger() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        grid.write_pixel(32.0, 32.0, ColorRGBA::new(128, 144, 160, 128));
        grid.take_damage_rect();
        let before = grid.get_tile(0, 0).unwrap().view().to_vec();
        let preset = preset(0.65, 0.35, 0.6, 0.5);
        let dab = dab();
        let mut material = WatercolorMaterial::new();
        let mut ledger = StrokeInkLedger::new();

        render(
            &mut material,
            &mut grid,
            &preset,
            &dab,
            Some(&mut ledger),
            true,
        );

        let after = grid.get_tile(0, 0).unwrap().view();
        for (index, (before_pixel, after_pixel)) in before
            .chunks_exact(4)
            .zip(after.chunks_exact(4))
            .enumerate()
        {
            assert_eq!(
                after_pixel[3], before_pixel[3],
                "alpha lock changed alpha at tile pixel index {index}"
            );
        }
    }

    #[test]
    fn alpha_lock_direct_fallback_preserves_existing_alpha_and_transparency() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        grid.write_pixel(32.0, 32.0, ColorRGBA::new(128, 144, 160, 128));
        grid.take_damage_rect();
        let before = grid.get_tile(0, 0).unwrap().view().to_vec();
        let preset = preset(0.65, 0.35, 0.6, 0.5);
        let dab = dab();
        let mut material = WatercolorMaterial::new();

        render(&mut material, &mut grid, &preset, &dab, None, true);

        let after = grid.get_tile(0, 0).unwrap().view();
        for (index, (before_pixel, after_pixel)) in before
            .chunks_exact(4)
            .zip(after.chunks_exact(4))
            .enumerate()
        {
            assert_eq!(
                after_pixel[3], before_pixel[3],
                "direct alpha-locked rendering changed alpha at tile pixel index {index}"
            );
        }
    }

    #[test]
    fn overlapping_dabs_in_one_stroke_reuse_original_coverage() {
        let mut once = white_canvas();
        let mut repeated = white_canvas();
        let preset = preset(0.65, 0.35, 0.6, 0.5);
        let dab = dab();
        let mut once_ledger = StrokeInkLedger::new();
        let mut repeated_ledger = StrokeInkLedger::new();
        let mut once_material = WatercolorMaterial::new();
        let mut repeated_material = WatercolorMaterial::new();

        render(
            &mut once_material,
            &mut once,
            &preset,
            &dab,
            Some(&mut once_ledger),
            false,
        );
        for _ in 0..8 {
            render(
                &mut repeated_material,
                &mut repeated,
                &preset,
                &dab,
                Some(&mut repeated_ledger),
                false,
            );
        }

        assert_eq!(
            once.get_tile(0, 0).unwrap().view(),
            repeated.get_tile(0, 0).unwrap().view(),
            "same-stroke overlaps must not compound watercolor coverage"
        );
    }

    #[test]
    fn a_new_stroke_glazes_the_previous_watercolor_pass() {
        let mut grid = white_canvas();
        let preset = preset(0.65, 0.35, 0.6, 0.5);
        let dab = dab();
        let mut material = WatercolorMaterial::new();
        let mut first_stroke = StrokeInkLedger::new();
        render(
            &mut material,
            &mut grid,
            &preset,
            &dab,
            Some(&mut first_stroke),
            false,
        );
        let first = grid.read_pixel(32.0, 32.0);

        let mut second_stroke = StrokeInkLedger::new();
        render(
            &mut material,
            &mut grid,
            &preset,
            &dab,
            Some(&mut second_stroke),
            false,
        );
        let second = grid.read_pixel(32.0, 32.0);

        assert!(second.r < first.r);
        assert!(second.g < first.g);
        assert!(second.b < first.b);
    }

    #[test]
    fn fringe_control_changes_the_perimeter_without_changing_the_wash_core() {
        let mut no_fringe = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut fringe = SparseTileGrid::new(PixelFormat::RGBA8);
        let no_fringe_preset = preset(0.65, 0.35, 0.0, 0.5);
        let fringe_preset = preset(0.65, 0.35, 1.0, 0.5);
        let dab = dab();

        render(
            &mut WatercolorMaterial::new(),
            &mut no_fringe,
            &no_fringe_preset,
            &dab,
            None,
            false,
        );
        render(
            &mut WatercolorMaterial::new(),
            &mut fringe,
            &fringe_preset,
            &dab,
            None,
            false,
        );

        assert_eq!(
            no_fringe.read_pixel(32.0, 32.0),
            fringe.read_pixel(32.0, 32.0)
        );
        assert_ne!(
            no_fringe.read_pixel(45.0, 32.0),
            fringe.read_pixel(45.0, 32.0)
        );
    }

    #[test]
    fn granulation_control_changes_paper_deposition() {
        let mut smooth = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut granular = SparseTileGrid::new(PixelFormat::RGBA8);
        let smooth_preset = preset(0.65, 0.35, 0.6, 0.0);
        let granular_preset = preset(0.65, 0.35, 0.6, 1.0);
        let dab = dab();

        render(
            &mut WatercolorMaterial::new(),
            &mut smooth,
            &smooth_preset,
            &dab,
            None,
            false,
        );
        render(
            &mut WatercolorMaterial::new(),
            &mut granular,
            &granular_preset,
            &dab,
            None,
            false,
        );

        assert_ne!(
            smooth.get_tile(0, 0).unwrap().view(),
            granular.get_tile(0, 0).unwrap().view()
        );
    }

    #[test]
    fn paper_granulation_enriches_crevices_and_reduces_raised_peaks() {
        let valley = WatercolorResponse::watercolor_granulation_factor(0.0, 1.0);
        let neutral = WatercolorResponse::watercolor_granulation_factor(0.5, 1.0);
        let peak = WatercolorResponse::watercolor_granulation_factor(1.0, 1.0);
        let disabled = WatercolorResponse::watercolor_granulation_factor(0.0, 0.0);

        assert!(valley > 1.0);
        assert_eq!(neutral, 1.0);
        assert!(peak < 1.0);
        assert_eq!(disabled, 1.0);
        assert!(valley > neutral && neutral > peak);
    }
}
