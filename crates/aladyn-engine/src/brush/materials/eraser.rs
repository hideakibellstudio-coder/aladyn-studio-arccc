//! ARCcC Pillar 1 - Core Level 8: Premium Artistic Eraser Engine
//! Subtractive alpha eraser respecting Layer Alpha Lock and Law 12.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::texture::TextureEngine;
use crate::utils::{clamp, DabInstance, Rect};

#[derive(Default)]
pub struct EraserMaterial;

impl EraserMaterial {
    pub fn new() -> Self {
        Self
    }
}

impl IBrushMaterialEngine for EraserMaterial {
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
                // Mirror the reference's lazy, once-per-tile mutable buffer acquisition.
                let mut tile_buffer: Option<&mut [u8]> = None;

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

                        if tile_buffer.is_none() {
                            tile_buffer = Some(ctx.grid.get_or_create_mutable_tile(tx, ty));
                        }
                        let tile_data = tile_buffer
                            .as_deref_mut()
                            .expect("the Eraser tile buffer is initialized before pixel access");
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

#[cfg(test)]
mod tests {
    use super::EraserMaterial;
    use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
    use crate::brush::preset::BrushPresetEngine;
    use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
    use crate::canvas::{SparseTileGrid, TILE_SIZE};
    use crate::selection::SelectionMask;
    use crate::utils::{ColorRGBA, DabInstance, PixelFormat, Rect};
    use std::f64::consts::PI;

    fn preset() -> crate::brush::preset::BrushPreset {
        BrushPresetEngine::new().get_preset("precision-eraser")
    }

    fn dab() -> DabInstance {
        DabInstance {
            x: 32.5,
            y: 32.5,
            radius: 5.25,
            opacity: 1.0,
            hardness: 0.98,
            angle_rad: 0.0,
            roundness: 1.0,
            color: ColorRGBA::new(0, 0, 0, 255),
            erase: true,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            tip_shape_id: None,
        }
    }

    fn render(
        material: &mut EraserMaterial,
        grid: &mut SparseTileGrid,
        dab: &DabInstance,
        alpha_lock: bool,
        selection: Option<&SelectionMask>,
    ) -> Option<Rect> {
        let preset = preset();
        let mut context = MaterialRenderContext {
            grid,
            canvas_width: 64.0,
            canvas_height: 64.0,
            alpha_lock,
            selection,
            ledger: None,
            scratch_grid: None,
            base_grid: None,
            paper_color: None,
            stroke_distance_px: 0.0,
        };
        material.render_dab(dab, &preset, &mut context)
    }

    fn blank_canvas() -> SparseTileGrid {
        SparseTileGrid::new(PixelFormat::RGBA8)
    }

    fn solid_canvas(color: ColorRGBA) -> SparseTileGrid {
        let mut grid = blank_canvas();
        for y in 0..64 {
            for x in 0..64 {
                grid.write_pixel(x as f64, y as f64, color);
            }
        }
        grid.take_damage_rect();
        grid
    }

    #[test]
    fn erase_only_reduces_alpha_and_preserves_rgb_even_at_zero_alpha() {
        let mut grid = blank_canvas();
        grid.write_pixel(32.0, 32.0, ColorRGBA::new(91, 123, 157, 200));
        let mut material = EraserMaterial::new();
        let mut dab = dab();
        dab.opacity = 0.25;

        render(&mut material, &mut grid, &dab, false, None);

        let partial = grid.read_pixel(32.0, 32.0);
        assert_eq!(
            [partial.r, partial.g, partial.b, partial.a],
            [91, 123, 157, 150]
        );

        dab.opacity = 1.0;
        render(&mut material, &mut grid, &dab, false, None);

        let cleared = grid.read_pixel(32.0, 32.0);
        assert_eq!(
            [cleared.r, cleared.g, cleared.b, cleared.a],
            [91, 123, 157, 0]
        );
    }

    #[test]
    fn unallocated_tiles_and_transparent_pixels_are_no_ops() {
        let mut grid = blank_canvas();
        let mut material = EraserMaterial::new();
        let dab = dab();

        render(&mut material, &mut grid, &dab, false, None);
        assert_eq!(
            grid.active_tile_count(),
            0,
            "an eraser must not allocate empty tiles"
        );

        let bytes = grid.get_or_create_mutable_tile(0, 0);
        let offset = (32 * TILE_SIZE + 32) * 4;
        bytes[offset..offset + 4].copy_from_slice(&[19, 37, 73, 0]);
        let before = bytes[offset..offset + 4].to_vec();

        render(&mut material, &mut grid, &dab, false, None);

        assert_eq!(
            &grid.get_tile(0, 0).unwrap().view()[offset..offset + 4],
            before.as_slice(),
            "transparent RGB must remain byte-identical"
        );
    }

    #[test]
    fn alpha_lock_returns_without_mutating_pixels_or_damage() {
        let mut grid = blank_canvas();
        grid.write_pixel(32.0, 32.0, ColorRGBA::new(91, 123, 157, 200));
        grid.take_damage_rect();
        let mut material = EraserMaterial::new();

        assert!(render(&mut material, &mut grid, &dab(), true, None).is_none());
        assert_eq!(grid.read_pixel(32.0, 32.0).a, 200);
        assert!(grid.take_damage_rect().is_none());
    }

    #[test]
    fn rectangular_selection_limits_alpha_removal_to_selected_pixels() {
        let mut grid = blank_canvas();
        grid.write_pixel(31.0, 32.0, ColorRGBA::new(91, 123, 157, 200));
        grid.write_pixel(34.0, 32.0, ColorRGBA::new(91, 123, 157, 200));
        let mut selection = SelectionMask::new();
        selection.set_rect_selection(Some(Rect::new(30.0, 30.0, 2.0, 5.0)), 64.0, 64.0);
        let mut material = EraserMaterial::new();

        render(&mut material, &mut grid, &dab(), false, Some(&selection));

        assert_eq!(grid.read_pixel(31.0, 32.0).a, 0);
        assert_eq!(grid.read_pixel(34.0, 32.0).a, 200);
    }

    #[test]
    fn sub_threshold_erase_strength_does_not_modify_alpha() {
        let mut grid = blank_canvas();
        grid.write_pixel(32.0, 32.0, ColorRGBA::new(91, 123, 157, 200));
        let mut material = EraserMaterial::new();
        let mut dab = dab();
        dab.opacity = 0.0015;

        render(&mut material, &mut grid, &dab, false, None);

        assert_eq!(grid.read_pixel(32.0, 32.0).a, 200);
    }

    #[test]
    fn circular_geometry_does_not_rotate_an_asymmetric_tip_mask() {
        let color = ColorRGBA::new(180, 90, 45, 255);
        let mut unrotated_grid = solid_canvas(color);
        let mut rotated_grid = solid_canvas(color);
        let mut unrotated_material = EraserMaterial::new();
        let mut rotated_material = EraserMaterial::new();
        let mut unrotated = dab();
        unrotated.radius = 12.0;
        unrotated.hardness = 0.9;
        unrotated.tip_shape_id = Some("ink-splatter".to_string());
        let mut rotated = unrotated.clone();
        rotated.angle_rad = PI * 0.37;

        render(
            &mut unrotated_material,
            &mut unrotated_grid,
            &unrotated,
            false,
            None,
        );
        render(
            &mut rotated_material,
            &mut rotated_grid,
            &rotated,
            false,
            None,
        );

        assert_eq!(
            unrotated_grid.get_tile(0, 0).unwrap().view(),
            rotated_grid.get_tile(0, 0).unwrap().view(),
            "the TypeScript reference leaves circular-tip mask coordinates unrotated"
        );
    }

    #[test]
    fn elliptical_tip_coordinates_follow_reference_rotation_direction() {
        let color = ColorRGBA::new(180, 90, 45, 255);
        let mut grid = solid_canvas(color);
        let mut material = EraserMaterial::new();
        let mut dab = dab();
        dab.radius = 10.0;
        dab.hardness = 0.9;
        dab.roundness = 0.62;
        dab.angle_rad = 0.71;
        dab.opacity = 0.73;
        dab.tip_shape_id = Some("ink-splatter".to_string());
        let tip = TipShapeId::InkSplatter;
        let cos_a = dab.angle_rad.cos();
        let sin_a = dab.angle_rad.sin();
        let mut expected = None;

        for py in 22..43 {
            for px in 22..43 {
                let dx = px as f64 + 0.5 - dab.x;
                let dy = py as f64 + 0.5 - dab.y;

                // Exact TypeScript reference transform.
                let reference_x = dx * cos_a + dy * sin_a;
                let reference_y = (-dx * sin_a + dy * cos_a) / dab.roundness;
                let reference_dist_sq = reference_x * reference_x + reference_y * reference_y;
                if reference_dist_sq >= dab.radius * dab.radius {
                    continue;
                }

                // The pre-polish native transform rotated the mask in the opposite direction.
                let old_x = dx * cos_a - dy * sin_a;
                let old_y = (dx * sin_a + dy * cos_a) / dab.roundness;
                let old_dist_sq = old_x * old_x + old_y * old_y;
                if old_dist_sq >= dab.radius * dab.radius {
                    continue;
                }

                let subpixel_band = (1.0 - dab.hardness) * dab.radius + 1.0;
                let hard_span = (dab.radius - subpixel_band).max(0.0);
                let reference_dist = reference_dist_sq.sqrt();
                let old_dist = old_dist_sq.sqrt();
                let reference_falloff = if reference_dist <= hard_span {
                    1.0
                } else {
                    let t = (reference_dist - hard_span) / subpixel_band;
                    1.0 - t * t * (3.0 - 2.0 * t)
                };
                let old_falloff = if old_dist <= hard_span {
                    1.0
                } else {
                    let t = (old_dist - hard_span) / subpixel_band;
                    1.0 - t * t * (3.0 - 2.0 * t)
                };
                let reference_tip = TipShapeEngine::sample_tip(
                    Some(&tip),
                    reference_x / dab.radius,
                    reference_y / dab.radius,
                    dab.hardness,
                );
                let old_tip = TipShapeEngine::sample_tip(
                    Some(&tip),
                    old_x / dab.radius,
                    old_y / dab.radius,
                    dab.hardness,
                );
                let reference_alpha =
                    (255.0 * (1.0 - dab.opacity * reference_falloff * reference_tip)).round() as u8;
                let old_alpha = (255.0 * (1.0 - dab.opacity * old_falloff * old_tip)).round() as u8;
                if reference_tip > 0.05 && reference_alpha.abs_diff(old_alpha) >= 12 {
                    expected = Some((px, py, reference_alpha));
                    break;
                }
            }
            if expected.is_some() {
                break;
            }
        }

        let (px, py, expected_alpha) =
            expected.expect("the asymmetric mask must expose the rotation-sign difference");
        render(&mut material, &mut grid, &dab, false, None);

        assert_eq!(
            grid.read_pixel(px as f64, py as f64).a,
            expected_alpha,
            "ellipse and asymmetric tip mask must use the same local coordinates as the reference"
        );
    }

    #[test]
    fn subpixel_tip_coordinates_are_normalized_by_the_actual_radius() {
        let mut grid = blank_canvas();
        grid.write_pixel(32.0, 32.0, ColorRGBA::new(91, 123, 157, 255));
        let mut material = EraserMaterial::new();
        let mut dab = dab();
        dab.x = 32.3;
        dab.radius = 0.3;
        dab.hardness = 0.5;
        dab.angle_rad = 0.0;
        dab.tip_shape_id = Some("chisel".to_string());

        render(&mut material, &mut grid, &dab, false, None);

        assert_eq!(
            grid.read_pixel(32.0, 32.0).a,
            206,
            "small tips must not be normalized against an artificial 0.5px floor"
        );
    }

    #[test]
    fn repeated_partial_erases_accumulate_subtractive_alpha() {
        let mut grid = blank_canvas();
        grid.write_pixel(32.0, 32.0, ColorRGBA::new(91, 123, 157, 200));
        let mut material = EraserMaterial::new();
        let mut dab = dab();
        dab.opacity = 0.5;

        render(&mut material, &mut grid, &dab, false, None);
        assert_eq!(grid.read_pixel(32.0, 32.0).a, 100);

        render(&mut material, &mut grid, &dab, false, None);
        assert_eq!(grid.read_pixel(32.0, 32.0).a, 50);
    }
}
