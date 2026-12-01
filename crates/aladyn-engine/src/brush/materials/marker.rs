//! ARCcC Pillar 1 - Core Level 8: Marker Material (Copic Alcohol Marker)
//! Alcohol dye saturation with StrokeInkLedger glazing and capillary rim edge darkening.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::utils::{clamp, DabInstance, Rect};
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq)]
struct MarkerResponse {
    reach_scale: f64,
    edge_hardness: f64,
}

impl MarkerResponse {
    fn from_sensors(solvent_wetness: f64, brush_hardness: f64) -> Self {
        let wetness = clamp(solvent_wetness, 0.0, 1.0);
        let hardness = clamp(brush_hardness, 0.0, 0.95);
        Self {
            reach_scale: 1.0 + wetness * 0.18,
            edge_hardness: hardness * (1.0 - wetness * 0.55),
        }
    }
}

#[inline]
fn marker_normalized_distance(rx: f64, ry: f64, is_chisel: bool) -> f64 {
    if is_chisel {
        let rx2 = rx * rx;
        let ry2 = ry * ry;
        (rx2 * rx2 + ry2 * ry2).sqrt().sqrt()
    } else {
        (rx * rx + ry * ry).sqrt()
    }
}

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
        let wetness = preset
            .marker_params
            .as_ref()
            .map(|parameters| parameters.solvent_wetness)
            .unwrap_or(0.35);
        MarkerResponse::from_sensors(wetness, 0.0).reach_scale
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

        let parameters = preset.marker_params.as_ref();
        let solvent_wetness = parameters.map(|p| p.solvent_wetness).unwrap_or(0.35);
        let edge_darkening = clamp(
            parameters.map(|p| p.edge_darkening).unwrap_or(0.45),
            0.0,
            1.0,
        );
        let response = MarkerResponse::from_sensors(solvent_wetness, dab.hardness);
        let hardness = response.edge_hardness;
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

        let is_chisel =
            matches!(tip_shape.as_ref(), Some(TipShapeId::Chisel)) || dab.roundness < 0.88;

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

                // Resolve the canvas tile and ink plane once per tile, on first
                // actual deposition. Both remain lazy for empty/untouched regions.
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
                        let dist = marker_normalized_distance(rx, ry, is_chisel);
                        if dist >= 1.0 {
                            continue;
                        }
                        let dist_sq = dist * dist;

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
                            if *shape != TipShapeId::Round && !is_chisel {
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

                        if tile_buffer.is_none() {
                            tile_buffer = Some(ctx.grid.get_or_create_mutable_tile(tx, ty));
                        }
                        let tile_data = tile_buffer
                            .as_deref_mut()
                            .expect("a covered marker pixel must have a tile buffer");

                        if ledger_plane.is_none() {
                            ledger_plane = ctx
                                .ledger
                                .as_deref_mut()
                                .map(|ledger| ledger.get_or_create_plane(tx, ty));
                        }

                        let lx = (px - tile_origin_x) as usize;
                        let ly = (py - tile_origin_y) as usize;
                        let p_idx = ly * TILE_SIZE + lx;
                        let byte_idx = p_idx * 4;

                        let mut base_r = tile_data[byte_idx];
                        let mut base_g = tile_data[byte_idx + 1];
                        let mut base_b = tile_data[byte_idx + 2];
                        let mut base_a = tile_data[byte_idx + 3];
                        let mut prev_cov = 0.0f64;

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

                        // Alpha lock paints only pixels that were already present,
                        // and never changes their original alpha value.
                        if ctx.alpha_lock && base_a == 0 {
                            continue;
                        }

                        let fused_cov = prev_cov.max(strength);
                        if let Some(plane) = ledger_plane.as_deref_mut() {
                            plane.coverage[p_idx] = fused_cov as f32;
                        }

                        let base_alpha = base_a as f64 / 255.0;
                        if base_alpha <= 0.001 {
                            tile_data[byte_idx] = dab.color.r;
                            tile_data[byte_idx + 1] = dab.color.g;
                            tile_data[byte_idx + 2] = dab.color.b;
                            if !ctx.alpha_lock {
                                tile_data[byte_idx + 3] =
                                    clamp((fused_cov * 255.0).round() as i32, 0, 255) as u8;
                            }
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
                            if !ctx.alpha_lock {
                                tile_data[byte_idx + 3] = clamp(
                                    ((base_alpha + fused_cov * (1.0 - base_alpha)) * 255.0).round()
                                        as i32,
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
    use super::{MarkerMaterial, MarkerResponse};
    use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext, StrokeInkLedger};
    use crate::brush::preset::BrushPresetEngine;
    use crate::canvas::SparseTileGrid;
    use crate::utils::{ColorRGBA, DabInstance, PixelFormat};

    fn preset(solvent_wetness: f64, edge_darkening: f64) -> crate::brush::preset::BrushPreset {
        let mut preset = BrushPresetEngine::new().get_preset("copic-marker");
        let parameters = preset.marker_params.as_mut().unwrap();
        parameters.solvent_wetness = solvent_wetness;
        parameters.edge_darkening = edge_darkening;
        preset
    }

    fn dab() -> DabInstance {
        DabInstance {
            x: 32.0,
            y: 32.0,
            radius: 12.0,
            opacity: 0.85,
            hardness: 0.8,
            angle_rad: 0.0,
            roundness: 1.0,
            color: ColorRGBA::new(220, 60, 40, 255),
            erase: false,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            tip_shape_id: Some("round".to_string()),
        }
    }

    fn render(
        material: &mut MarkerMaterial,
        grid: &mut SparseTileGrid,
        preset: &crate::brush::preset::BrushPreset,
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
    fn chisel_cross_section_retains_more_diagonal_area_than_euclidean_nib() {
        let round = super::marker_normalized_distance(0.7, 0.7, false);
        let chisel = super::marker_normalized_distance(0.7, 0.7, true);
        assert!(round > 0.98);
        assert!(chisel < 0.84);
        assert!(chisel < round);
    }

    #[test]
    fn marker_solvent_changes_spread_and_softens_edge_without_changing_rim_control() {
        let dry = MarkerResponse::from_sensors(0.0, 0.8);
        let wet = MarkerResponse::from_sensors(1.0, 0.8);
        assert_eq!(dry.reach_scale, 1.0);
        assert!(wet.reach_scale > dry.reach_scale);
        assert!(wet.edge_hardness < dry.edge_hardness);
        assert_eq!(dry.edge_hardness, 0.8);
    }

    #[test]
    fn alpha_lock_preserves_existing_alpha_and_does_not_paint_transparent_pixels() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        grid.write_pixel(32.0, 32.0, ColorRGBA::new(128, 144, 160, 128));
        grid.take_damage_rect();
        let before = grid.get_tile(0, 0).unwrap().view().to_vec();
        let preset = preset(0.35, 0.45);
        let dab = dab();
        let mut material = MarkerMaterial::new();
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
    fn alpha_lock_direct_fallback_preserves_the_existing_alpha() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        grid.write_pixel(32.0, 32.0, ColorRGBA::new(128, 144, 160, 128));
        grid.take_damage_rect();
        let before = grid.get_tile(0, 0).unwrap().view().to_vec();
        let preset = preset(0.35, 0.45);
        let dab = dab();
        let mut material = MarkerMaterial::new();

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
    fn transparent_overlaps_reuse_the_original_empty_base_alpha() {
        let mut once = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut repeated = SparseTileGrid::new(PixelFormat::RGBA8);
        let preset = preset(0.35, 0.45);
        let dab = dab();
        let mut once_ledger = StrokeInkLedger::new();
        let mut repeated_ledger = StrokeInkLedger::new();
        let mut once_material = MarkerMaterial::new();
        let mut repeated_material = MarkerMaterial::new();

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
            "same-stroke transparent overlaps must not compound marker alpha"
        );
    }

    #[test]
    fn overlapping_dabs_in_one_stroke_reuse_the_original_coverage() {
        let mut once = white_canvas();
        let mut repeated = white_canvas();
        let preset = preset(0.35, 0.45);
        let dab = dab();
        let mut once_ledger = StrokeInkLedger::new();
        let mut repeated_ledger = StrokeInkLedger::new();
        let mut once_material = MarkerMaterial::new();
        let mut repeated_material = MarkerMaterial::new();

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
            "same-stroke overlaps must not compound marker glazing"
        );
    }

    #[test]
    fn a_new_stroke_glazes_the_previous_marker_pass() {
        let mut grid = white_canvas();
        let preset = preset(0.35, 0.45);
        let dab = dab();
        let mut material = MarkerMaterial::new();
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

        assert!(
            second.r < first.r,
            "a separate pass should glaze and deepen the red channel"
        );
        assert!(
            second.g < first.g,
            "a separate pass should glaze and deepen the green channel"
        );
    }

    #[test]
    fn capillary_rim_darkening_changes_the_perimeter_but_not_the_core() {
        let mut no_rim_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut rim_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let no_rim_preset = preset(0.35, 0.0);
        let rim_preset = preset(0.35, 1.0);
        let dab = dab();
        let mut no_rim_material = MarkerMaterial::new();
        let mut rim_material = MarkerMaterial::new();

        render(
            &mut no_rim_material,
            &mut no_rim_grid,
            &no_rim_preset,
            &dab,
            None,
            false,
        );
        render(
            &mut rim_material,
            &mut rim_grid,
            &rim_preset,
            &dab,
            None,
            false,
        );

        assert_eq!(
            no_rim_grid.read_pixel(32.0, 32.0),
            rim_grid.read_pixel(32.0, 32.0),
            "rim control must not change the solid core"
        );
        assert_ne!(
            no_rim_grid.read_pixel(43.0, 32.0),
            rim_grid.read_pixel(43.0, 32.0),
            "rim control must affect the capillary perimeter"
        );
    }

    #[test]
    fn higher_solvent_wetness_expands_the_deposition_reach() {
        let mut dry_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut wet_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let dry_preset = preset(0.0, 0.45);
        let wet_preset = preset(1.0, 0.45);
        let dab = dab();
        let mut dry_material = MarkerMaterial::new();
        let mut wet_material = MarkerMaterial::new();

        render(
            &mut dry_material,
            &mut dry_grid,
            &dry_preset,
            &dab,
            None,
            false,
        );
        render(
            &mut wet_material,
            &mut wet_grid,
            &wet_preset,
            &dab,
            None,
            false,
        );

        assert_eq!(dry_grid.read_pixel(45.0, 32.0).a, 0);
        assert!(
            wet_grid.read_pixel(45.0, 32.0).a > 0,
            "higher solvent wetness should carry the nib farther beyond its dry reach"
        );
    }

    #[test]
    fn marker_dye_floor_prevents_repeated_strokes_from_turning_into_mud() {
        let mut grid = white_canvas();
        let preset = preset(0.35, 0.45);
        let dab = dab();
        let mut material = MarkerMaterial::new();

        for _ in 0..20 {
            let mut ledger = StrokeInkLedger::new();
            render(
                &mut material,
                &mut grid,
                &preset,
                &dab,
                Some(&mut ledger),
                false,
            );
        }

        let center = grid.read_pixel(32.0, 32.0);
        assert!(
            center.r >= 154,
            "red dye must retain its 70% channel floor; got {}",
            center.r
        );
        assert!(
            center.g >= 42,
            "green dye must retain its 70% channel floor; got {}",
            center.g
        );
        assert!(
            center.b >= 28,
            "blue dye must retain its 70% channel floor; got {}",
            center.b
        );
    }
}
