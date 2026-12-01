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

                let mut tile_buffer: Option<&mut [u8]> = None;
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

                        if tile_buffer.is_none() {
                            tile_buffer = Some(ctx.grid.get_or_create_mutable_tile(tx, ty));
                        }
                        let tile_data = tile_buffer
                            .as_deref_mut()
                            .expect("the tile buffer is initialized before pixel access");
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

#[cfg(test)]
mod tests {
    use super::InkerMaterial;
    use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
    use crate::brush::preset::BrushPresetEngine;
    use crate::canvas::SparseTileGrid;
    use crate::selection::SelectionMask;
    use crate::utils::{ColorRGBA, DabInstance, PixelFormat, Rect};

    fn preset() -> crate::brush::preset::BrushPreset {
        BrushPresetEngine::new().get_preset("g-pen-ink")
    }

    fn dab() -> DabInstance {
        DabInstance {
            x: 32.25,
            y: 31.75,
            radius: 5.25,
            opacity: 1.0,
            hardness: 0.98,
            angle_rad: 0.0,
            roundness: 1.0,
            color: ColorRGBA::new(18, 22, 30, 255),
            erase: false,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            tip_shape_id: None,
        }
    }

    fn render(
        material: &mut InkerMaterial,
        grid: &mut SparseTileGrid,
        dab: &DabInstance,
        alpha_lock: bool,
        selection: Option<&SelectionMask>,
        base_grid: Option<&SparseTileGrid>,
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
            base_grid,
            paper_color: None,
            stroke_distance_px: 0.0,
        };
        material.render_dab(dab, &preset, &mut context)
    }

    fn blank_canvas() -> SparseTileGrid {
        SparseTileGrid::new(PixelFormat::RGBA8)
    }

    #[test]
    fn subpixel_boundary_uses_fractional_alpha_around_a_solid_ink_core() {
        let mut grid = blank_canvas();
        let mut material = InkerMaterial::new();
        let dab = dab();

        render(&mut material, &mut grid, &dab, false, None, None);

        let pixels = grid.get_tile(0, 0).unwrap().view();
        let fractional_alpha = pixels
            .chunks_exact(4)
            .filter(|pixel| pixel[3] > 0 && pixel[3] < 255)
            .count();

        assert!(grid.read_pixel(32.0, 32.0).a == 255);
        assert!(
            fractional_alpha > 0,
            "the one-pixel SDF transition must preserve fractional edge coverage"
        );
    }

    #[test]
    fn alpha_lock_preserves_every_existing_alpha_and_skips_transparent_pixels() {
        let mut grid = blank_canvas();
        grid.write_pixel(32.0, 32.0, ColorRGBA::new(120, 140, 160, 128));
        grid.take_damage_rect();
        let before = grid.get_tile(0, 0).unwrap().view().to_vec();
        let mut material = InkerMaterial::new();
        let dab = dab();

        render(&mut material, &mut grid, &dab, true, None, None);

        let after = grid.get_tile(0, 0).unwrap().view();
        for (pixel_index, (before_pixel, after_pixel)) in before
            .chunks_exact(4)
            .zip(after.chunks_exact(4))
            .enumerate()
        {
            assert_eq!(
                after_pixel[3], before_pixel[3],
                "alpha-lock changed alpha at tile pixel index {pixel_index}"
            );
            if before_pixel[3] == 0 {
                assert_eq!(
                    after_pixel, before_pixel,
                    "alpha-lock changed an originally transparent pixel at index {pixel_index}"
                );
            }
        }
        assert_eq!(grid.read_pixel(32.0, 32.0).a, 128);
        assert_eq!(grid.read_pixel(28.0, 28.0).a, 0);
    }

    #[test]
    fn identical_overlapping_dabs_keep_the_first_coverage_profile() {
        let mut once = blank_canvas();
        let mut repeated = blank_canvas();
        let mut once_material = InkerMaterial::new();
        let mut repeated_material = InkerMaterial::new();
        let dab = dab();

        render(&mut once_material, &mut once, &dab, false, None, None);
        for _ in 0..8 {
            render(
                &mut repeated_material,
                &mut repeated,
                &dab,
                false,
                None,
                None,
            );
        }

        assert_eq!(
            once.get_tile(0, 0).unwrap().view(),
            repeated.get_tile(0, 0).unwrap().view(),
            "same-color overlap within one stroke must use max edge coverage"
        );
    }

    #[test]
    fn a_new_ink_color_uses_porter_duff_over_compositing() {
        let mut grid = blank_canvas();
        let mut material = InkerMaterial::new();
        let mut first = dab();
        first.color = ColorRGBA::new(210, 24, 24, 255);
        render(&mut material, &mut grid, &first, false, None, None);

        let mut second = first.clone();
        second.color = ColorRGBA::new(20, 36, 220, 255);
        render(&mut material, &mut grid, &second, false, None, None);

        let center = grid.read_pixel(32.0, 32.0);
        assert_eq!(center.a, 255);
        assert_eq!((center.r, center.g, center.b), (20, 36, 220));
    }

    #[test]
    fn rectangular_selection_excludes_ink_outside_the_selected_region() {
        let mut grid = blank_canvas();
        let mut selection = SelectionMask::new();
        selection.set_rect_selection(Some(Rect::new(0.0, 0.0, 32.0, 64.0)), 64.0, 64.0);
        let mut material = InkerMaterial::new();
        let mut dab = dab();
        dab.x = 32.0;
        dab.y = 32.0;
        dab.radius = 8.0;

        render(
            &mut material,
            &mut grid,
            &dab,
            false,
            Some(&selection),
            None,
        );

        assert!(grid.read_pixel(28.0, 32.0).a > 0);
        assert_eq!(grid.read_pixel(36.0, 32.0).a, 0);
    }

    #[test]
    fn wet_mix_samples_the_pre_stroke_base_grid() {
        let mut base = blank_canvas();
        base.write_pixel(32.0, 32.0, ColorRGBA::new(220, 20, 20, 255));
        let mut grid = blank_canvas();
        let mut material = InkerMaterial::new();
        let mut dab = dab();
        dab.color = ColorRGBA::new(0, 0, 0, 255);
        dab.wet_mix = 1.0;

        render(&mut material, &mut grid, &dab, false, None, Some(&base));

        let center = grid.read_pixel(32.0, 32.0);
        assert!(center.r > 80 && center.r < 140);
        assert!(center.g > 0 && center.g < 20);
        assert!(center.b > 0 && center.b < 20);
        assert_eq!(center.a, 255);
    }
}
