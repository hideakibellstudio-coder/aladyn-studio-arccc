//! ARCcC Pillar 1 - Core Level 8: Pencil Material (Graphite 9H to 9B)
//! Crystalline graphite physics on microscopic paper fibers.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::texture::TextureEngine;
use crate::utils::{clamp, deterministic_noise_2d, DabInstance, Rect};

#[derive(Default)]
pub struct PencilMaterial;

impl PencilMaterial {
    pub fn new() -> Self {
        Self
    }
}

#[inline]
fn graphite_tooth_shear(paper_height: f64, threshold: f64, tooth_span: f64) -> f64 {
    let penetration = clamp((paper_height - threshold) / tooth_span, 0.0, 1.0);
    penetration * penetration * (3.0 - 2.0 * penetration)
}

#[inline]
fn graphite_flake_modulation(dist_sq: f64, x: i32, y: i32) -> f64 {
    if dist_sq > 0.60 {
        0.82 + deterministic_noise_2d(x, y, 719) * 0.36
    } else {
        1.0
    }
}

impl IBrushMaterialEngine for PencilMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Pencil
    }

    fn render_dab(
        &mut self,
        dab: &DabInstance,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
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

        let cos_a = (-dab.angle_rad).cos();
        let sin_a = (-dab.angle_rad).sin();
        let inv_radius = 1.0 / r.max(0.5);
        let inv_roundness = 1.0 / clamp(dab.roundness, 0.1, 1.0);

        let hardness = clamp(
            preset
                .pencil_params
                .as_ref()
                .map(|p| p.graphite_hardness)
                .unwrap_or(0.5),
            0.0,
            1.0,
        );
        let darkness_cap = 1.0 - clamp(hardness - 0.4, 0.0, 0.6) * 0.70;

        let pressure = clamp(dab.opacity, 0.0, 1.0);
        let threshold = 1.0 - pressure * (0.72 + (1.0 - hardness) * 0.22);
        let tooth_span = 0.32;

        let hard_threshold = clamp(dab.hardness, 0.0, 0.95);
        let inv_soft_span = 1.0 / (1.0 - hard_threshold).max(0.01);
        let hard_threshold_sq = hard_threshold * hard_threshold;

        let texture_id = if dab.texture_id != "none" {
            &dab.texture_id
        } else {
            "charcoal-tooth"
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

                // Resolve the sparse canvas tile and stroke plane once per tile,
                // not once (or twice) for every covered pixel.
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

                        let dist = dist_sq.sqrt();
                        let falloff = if dist_sq <= hard_threshold_sq {
                            1.0
                        } else {
                            let t = (dist - hard_threshold) * inv_soft_span;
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
                        if tip_factor <= 0.001 {
                            continue;
                        }

                        let paper_height = TextureEngine::sample_paper_grain(
                            px as f64,
                            py as f64,
                            texture_id,
                            texture_strength,
                        );
                        let tooth_shear = graphite_tooth_shear(paper_height, threshold, tooth_span);
                        if tooth_shear <= 0.0 {
                            continue;
                        }

                        // Crystalline flakes roughen only the outer perimeter; the
                        // interior remains governed by paper tooth and graphite pressure.
                        let flake_mod = graphite_flake_modulation(dist_sq, px, py);
                        let target_cov = (pressure
                            * falloff
                            * tip_factor
                            * flake_mod
                            * tooth_shear
                            * darkness_cap)
                            .clamp(0.0, 1.0);
                        if target_cov <= 0.002 {
                            continue;
                        }

                        if tile_buffer.is_none() {
                            tile_buffer = Some(ctx.grid.get_or_create_mutable_tile(tx, ty));
                        }
                        let tile_data = tile_buffer
                            .as_deref_mut()
                            .expect("a covered pencil pixel must have a tile buffer");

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

                        let fused_cov = prev_cov.max(target_cov);
                        if let Some(plane) = ledger_plane.as_deref_mut() {
                            plane.coverage[p_idx] = fused_cov as f32;
                        }

                        let b_a = (base_a as f64) / 255.0;

                        if ctx.alpha_lock {
                            if b_a <= 0.001 {
                                continue;
                            }
                            tile_data[byte_idx] = clamp(
                                (base_r as f64 + (dab.color.r as f64 - base_r as f64) * fused_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[byte_idx + 1] = clamp(
                                (base_g as f64 + (dab.color.g as f64 - base_g as f64) * fused_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile_data[byte_idx + 2] = clamp(
                                (base_b as f64 + (dab.color.b as f64 - base_b as f64) * fused_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                        } else if b_a <= 0.001 {
                            tile_data[byte_idx] = dab.color.r;
                            tile_data[byte_idx + 1] = dab.color.g;
                            tile_data[byte_idx + 2] = dab.color.b;
                            tile_data[byte_idx + 3] =
                                clamp((fused_cov * 255.0).round() as i32, 0, 255) as u8;
                        } else {
                            let out_a = fused_cov + b_a * (1.0 - fused_cov);
                            if out_a > 0.0001 {
                                let w_src = fused_cov / out_a;
                                let w_dst = (b_a * (1.0 - fused_cov)) / out_a;
                                tile_data[byte_idx] = clamp(
                                    (dab.color.r as f64 * w_src + base_r as f64 * w_dst).round()
                                        as i32,
                                    0,
                                    255,
                                ) as u8;
                                tile_data[byte_idx + 1] = clamp(
                                    (dab.color.g as f64 * w_src + base_g as f64 * w_dst).round()
                                        as i32,
                                    0,
                                    255,
                                ) as u8;
                                tile_data[byte_idx + 2] = clamp(
                                    (dab.color.b as f64 * w_src + base_b as f64 * w_dst).round()
                                        as i32,
                                    0,
                                    255,
                                ) as u8;
                                tile_data[byte_idx + 3] =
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
    use super::PencilMaterial;
    use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext, StrokeInkLedger};
    use crate::brush::preset::{BrushPreset, BrushPresetEngine, EngineType};
    use crate::canvas::{SparseTileGrid, TILE_SIZE};
    use crate::utils::{ColorRGBA, DabInstance, PixelFormat};

    fn preset(graphite_hardness: f64) -> BrushPreset {
        let mut preset = BrushPresetEngine::new().get_preset("hb-pencil-sketch");
        preset.engine_type = EngineType::Pencil;
        preset.pencil_params.as_mut().unwrap().graphite_hardness = graphite_hardness;
        preset
    }

    fn dab(x: f64, y: f64, color: ColorRGBA, opacity: f64) -> DabInstance {
        DabInstance {
            x,
            y,
            radius: 8.0,
            opacity,
            hardness: 0.45,
            angle_rad: 0.0,
            roundness: 0.95,
            color,
            erase: false,
            texture_id: "charcoal-tooth".to_string(),
            texture_strength: 0.85,
            wet_mix: 0.0,
            tip_shape_id: None,
        }
    }

    fn render(
        material: &mut PencilMaterial,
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

    fn darkness_mass(grid: &SparseTileGrid) -> u64 {
        let mut mass = 0u64;
        for y in 0..64 {
            for x in 0..64 {
                let pixel = grid.read_pixel(x as f64, y as f64);
                let luminance =
                    (pixel.r as u64 * 212 + pixel.g as u64 * 715 + pixel.b as u64 * 72) / 1000;
                mass += (255 - luminance) * pixel.a as u64 / 255;
            }
        }
        mass
    }

    #[test]
    fn tooth_contact_uses_a_monotonic_smoothstep_curve() {
        assert_eq!(super::graphite_tooth_shear(0.0, 0.0, 1.0), 0.0);
        assert!((super::graphite_tooth_shear(0.25, 0.0, 1.0) - 0.15625).abs() < 1e-12);
        assert!((super::graphite_tooth_shear(0.50, 0.0, 1.0) - 0.5).abs() < 1e-12);
        assert!((super::graphite_tooth_shear(0.75, 0.0, 1.0) - 0.84375).abs() < 1e-12);
        assert_eq!(super::graphite_tooth_shear(1.0, 0.0, 1.0), 1.0);
    }

    #[test]
    fn crystalline_flakes_only_modulate_the_outer_perimeter() {
        assert_eq!(super::graphite_flake_modulation(0.60, 20, 30), 1.0);
        assert_eq!(super::graphite_flake_modulation(0.20, 20, 30), 1.0);
        let first = super::graphite_flake_modulation(0.80, 20, 30);
        let repeat = super::graphite_flake_modulation(0.80, 20, 30);
        assert_eq!(first, repeat, "perimeter breakup must remain deterministic");
        assert!((0.82..=1.18).contains(&first));
    }

    #[test]
    fn harder_graphite_reduces_the_total_darkness_deposit() {
        let mut soft_grid = white_canvas();
        let mut hard_grid = white_canvas();
        let soft_preset = preset(0.05);
        let hard_preset = preset(0.95);
        let dab = dab(32.0, 32.0, ColorRGBA::new(12, 12, 12, 255), 0.85);
        let mut soft_material = PencilMaterial::new();
        let mut hard_material = PencilMaterial::new();

        render(
            &mut soft_material,
            &mut soft_grid,
            &soft_preset,
            &dab,
            None,
            false,
        );
        render(
            &mut hard_material,
            &mut hard_grid,
            &hard_preset,
            &dab,
            None,
            false,
        );

        assert!(
            darkness_mass(&soft_grid) > darkness_mass(&hard_grid),
            "soft graphite should deposit a darker, denser mark than hard graphite"
        );
    }

    #[test]
    fn higher_pressure_increases_graphite_deposition() {
        let mut light_grid = white_canvas();
        let mut firm_grid = white_canvas();
        let preset = preset(0.45);
        let light_dab = dab(32.0, 32.0, ColorRGBA::new(12, 12, 12, 255), 0.25);
        let firm_dab = dab(32.0, 32.0, ColorRGBA::new(12, 12, 12, 255), 0.95);
        let mut light_material = PencilMaterial::new();
        let mut firm_material = PencilMaterial::new();

        render(
            &mut light_material,
            &mut light_grid,
            &preset,
            &light_dab,
            None,
            false,
        );
        render(
            &mut firm_material,
            &mut firm_grid,
            &preset,
            &firm_dab,
            None,
            false,
        );

        assert!(
            darkness_mass(&firm_grid) > darkness_mass(&light_grid),
            "firm pressure should reach more paper valleys and deposit more graphite"
        );
    }

    #[test]
    fn explicit_zero_texture_strength_disables_even_the_fallback_paper_tooth() {
        let mut fallback_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut explicit_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let preset = preset(0.45);
        let mut fallback_dab = dab(32.0, 32.0, ColorRGBA::new(18, 18, 18, 255), 0.85);
        fallback_dab.texture_id = "none".to_string();
        fallback_dab.texture_strength = 0.0;
        let mut explicit_dab = fallback_dab.clone();
        explicit_dab.texture_id = "charcoal-tooth".to_string();
        let mut fallback_material = PencilMaterial::new();
        let mut explicit_material = PencilMaterial::new();

        render(
            &mut fallback_material,
            &mut fallback_grid,
            &preset,
            &fallback_dab,
            None,
            false,
        );
        render(
            &mut explicit_material,
            &mut explicit_grid,
            &preset,
            &explicit_dab,
            None,
            false,
        );

        for y in 0..64 {
            for x in 0..64 {
                assert_eq!(
                    fallback_grid.read_pixel(x as f64, y as f64),
                    explicit_grid.read_pixel(x as f64, y as f64),
                    "zero strength must remain neutral regardless of fallback texture ID"
                );
            }
        }
    }

    #[test]
    fn overlapping_dabs_in_one_stroke_use_max_coverage_not_additive_deposition() {
        let mut once_grid = white_canvas();
        let mut repeated_grid = white_canvas();
        let preset = preset(0.45);
        let dab = dab(32.0, 32.0, ColorRGBA::new(12, 12, 12, 255), 0.85);
        let mut once_ledger = StrokeInkLedger::new();
        let mut repeated_ledger = StrokeInkLedger::new();
        let mut once_material = PencilMaterial::new();
        let mut repeated_material = PencilMaterial::new();

        render(
            &mut once_material,
            &mut once_grid,
            &preset,
            &dab,
            Some(&mut once_ledger),
            false,
        );
        for _ in 0..8 {
            render(
                &mut repeated_material,
                &mut repeated_grid,
                &preset,
                &dab,
                Some(&mut repeated_ledger),
                false,
            );
        }

        for y in 0..64 {
            for x in 0..64 {
                assert_eq!(
                    once_grid.read_pixel(x as f64, y as f64),
                    repeated_grid.read_pixel(x as f64, y as f64),
                    "overlapping dabs in one stroke must not progressively fill the paper tooth"
                );
            }
        }
        let center = (32 * TILE_SIZE) + 32;
        assert_eq!(
            once_ledger.get_plane(0, 0).unwrap().coverage[center],
            repeated_ledger.get_plane(0, 0).unwrap().coverage[center]
        );
    }

    #[test]
    fn overlapping_transparent_dabs_do_not_accumulate_alpha_within_one_stroke() {
        let mut once_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut repeated_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let preset = preset(0.45);
        let dab = dab(32.0, 32.0, ColorRGBA::new(24, 28, 36, 255), 0.85);
        let mut once_ledger = StrokeInkLedger::new();
        let mut repeated_ledger = StrokeInkLedger::new();
        let mut once_material = PencilMaterial::new();
        let mut repeated_material = PencilMaterial::new();

        render(
            &mut once_material,
            &mut once_grid,
            &preset,
            &dab,
            Some(&mut once_ledger),
            false,
        );
        for _ in 0..8 {
            render(
                &mut repeated_material,
                &mut repeated_grid,
                &preset,
                &dab,
                Some(&mut repeated_ledger),
                false,
            );
        }

        assert_eq!(
            once_grid.get_tile(0, 0).unwrap().view(),
            repeated_grid.get_tile(0, 0).unwrap().view(),
            "repeated dabs must reuse the stroke's original transparent base alpha"
        );
    }

    #[test]
    fn a_new_stroke_can_build_graphite_on_top_of_a_previous_stroke() {
        let mut grid = white_canvas();
        let preset = preset(0.45);
        let dab = dab(32.0, 32.0, ColorRGBA::new(12, 12, 12, 255), 0.85);
        let mut material = PencilMaterial::new();
        let mut first_stroke = StrokeInkLedger::new();

        render(
            &mut material,
            &mut grid,
            &preset,
            &dab,
            Some(&mut first_stroke),
            false,
        );
        let after_first = darkness_mass(&grid);

        let mut second_stroke = StrokeInkLedger::new();
        render(
            &mut material,
            &mut grid,
            &preset,
            &dab,
            Some(&mut second_stroke),
            false,
        );
        let after_second = darkness_mass(&grid);

        assert!(
            after_second > after_first,
            "a fresh ledger represents a new pencil pass and should deepen the graphite"
        );
    }

    #[test]
    fn ledger_and_direct_fallback_produce_the_same_color_on_transparent_canvas() {
        let mut direct_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let preset = preset(0.45);
        let dab = dab(32.0, 32.0, ColorRGBA::new(24, 28, 36, 255), 0.85);
        let mut direct_material = PencilMaterial::new();
        let mut ledger_material = PencilMaterial::new();
        let mut ledger = StrokeInkLedger::new();

        render(
            &mut direct_material,
            &mut direct_grid,
            &preset,
            &dab,
            None,
            false,
        );
        render(
            &mut ledger_material,
            &mut ledger_grid,
            &preset,
            &dab,
            Some(&mut ledger),
            false,
        );

        assert_eq!(
            direct_grid.read_pixel(32.0, 32.0),
            ledger_grid.read_pixel(32.0, 32.0),
            "using the optional stroke ledger must not premultiply or otherwise change the brush color"
        );
        assert_eq!(
            direct_grid.get_tile(0, 0).unwrap().view(),
            ledger_grid.get_tile(0, 0).unwrap().view(),
            "the complete stored RGBA tile must match with and without the ledger"
        );
    }

    #[test]
    fn alpha_lock_preserves_existing_alpha_and_does_not_paint_transparent_pixels() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        grid.write_pixel(32.0, 32.0, ColorRGBA::new(180, 180, 180, 128));
        grid.take_damage_rect();
        let preset = preset(0.45);
        let dab = dab(32.0, 32.0, ColorRGBA::new(8, 8, 8, 255), 0.85);
        let mut material = PencilMaterial::new();
        let mut ledger = StrokeInkLedger::new();

        render(
            &mut material,
            &mut grid,
            &preset,
            &dab,
            Some(&mut ledger),
            true,
        );

        assert_eq!(grid.read_pixel(32.0, 32.0).a, 128);
        assert_eq!(grid.read_pixel(31.0, 32.0).a, 0);
    }
}
