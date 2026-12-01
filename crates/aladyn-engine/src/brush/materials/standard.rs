//! ARCcC Pillar 1 - Core Level 8: Standard & Airbrush Material Engine
//! Reference standard rasterizer with Asymptotic Opacity Ceiling, continuous atomized
//! quintic spray profile, and StrokeInkLedger glazing.

use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext};
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::TILE_SIZE;
use crate::texture::TextureEngine;
use crate::utils::{clamp, DabInstance, Rect};

pub struct StandardMaterial {
    falloff_lut: [f32; 512],
    falloff_key: Option<(u64, u64)>,
}

impl Default for StandardMaterial {
    fn default() -> Self {
        Self::new()
    }
}

impl StandardMaterial {
    pub fn new() -> Self {
        Self {
            falloff_lut: [0.0; 512],
            falloff_key: None,
        }
    }
}

impl IBrushMaterialEngine for StandardMaterial {
    fn engine_type(&self) -> EngineType {
        EngineType::Standard
    }

    fn on_end_stroke(&mut self, _preset: &BrushPreset, ctx: &mut MaterialRenderContext) {
        if let Some(ref mut ledger) = ctx.ledger {
            ledger.clear();
        }
    }

    fn render_dab(
        &mut self,
        dab: &DabInstance,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        if dab.opacity <= 0.0 || preset.flow <= 0.0 {
            return None;
        }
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
        let hardness = clamp(dab.hardness, 0.0, 0.99);

        let is_soft_airbrush = hardness < 0.5;
        let quintic_power = if is_soft_airbrush {
            (3.0 * (1.0 - 2.0 * hardness)).max(0.5)
        } else {
            1.0
        };
        let subpixel_band = if !is_soft_airbrush {
            if r > 1.0 {
                (1.0 - hardness) * 2.0 * r.max(1.0)
            } else {
                r
            }
        } else {
            0.0
        };
        let hard_span = (r - subpixel_band).max(0.0);
        let inv_soft_span = 1.0 / subpixel_band.max(0.01);

        // Radius and hardness completely determine this LUT. A persistent stroke session
        // commonly reuses both across dozens of dabs, so rebuild only when either changes.
        let falloff_key = (r.to_bits(), hardness.to_bits());
        if self.falloff_key != Some(falloff_key) {
            let inv_lut_steps = 1.0 / 511.0;
            for i in 0..512 {
                let norm_d2 = (i as f64) * inv_lut_steps;
                if is_soft_airbrush {
                    let one_minus_d2 = (1.0 - norm_d2).max(0.0);
                    self.falloff_lut[i] = one_minus_d2.powf(quintic_power) as f32;
                } else {
                    let dist = norm_d2.sqrt() * r;
                    if dist <= hard_span {
                        self.falloff_lut[i] = 1.0;
                    } else {
                        let t = ((dist - hard_span) * inv_soft_span).min(1.0);
                        self.falloff_lut[i] = (1.0 - t * t * (3.0 - 2.0 * t)).max(0.0) as f32;
                    }
                }
            }
            self.falloff_key = Some(falloff_key);
        }
        let start_tx = min_x / (TILE_SIZE as i32);
        let end_tx = max_x / (TILE_SIZE as i32);
        let start_ty = min_y / (TILE_SIZE as i32);
        let end_ty = max_y / (TILE_SIZE as i32);

        let ceiling = clamp(dab.opacity, 0.0, 1.0);
        let flow = clamp(preset.flow, 0.0, 1.0);
        let has_texture = dab.texture_id != "none" && dab.texture_strength > 0.001;
        let tip_shape = dab.tip_shape_id.as_deref().and_then(TipShapeId::from_str);
        let use_ledger = ctx.ledger.is_some();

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

                // Reuse one ledger plane and one mutable tile for the complete tile segment.
                // Both remain lazy so geometry misses and zero-coverage dabs allocate nothing.
                let mut ledger_plane = None;
                let mut tile_data = None;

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

                        let lut_idx = ((norm_d2 * 511.0) as usize).min(511);
                        let mut falloff = self.falloff_lut[lut_idx] as f64;
                        if falloff <= 0.0005 {
                            continue;
                        }

                        if let Some(ref shape) = tip_shape {
                            if *shape != TipShapeId::Round {
                                let tip_factor =
                                    TipShapeEngine::sample_tip(Some(shape), rx, ry, dab.hardness);
                                if tip_factor <= 0.001 {
                                    continue;
                                }
                                falloff *= tip_factor;
                            }
                        }

                        let grain = if has_texture {
                            TextureEngine::sample_paper_grain(
                                px as f64,
                                py as f64,
                                &dab.texture_id,
                                dab.texture_strength,
                            )
                        } else {
                            1.0
                        };

                        let lx = (px - tile_origin_x) as usize;
                        let ly = (py - tile_origin_y) as usize;
                        let p_idx = ly * TILE_SIZE + lx;
                        let byte_idx = p_idx * 4;

                        if use_ledger && ledger_plane.is_none() {
                            ledger_plane = ctx
                                .ledger
                                .as_deref_mut()
                                .map(|ledger| ledger.get_or_create_plane(tx, ty));
                        }
                        let prev_cov = ledger_plane
                            .as_deref()
                            .map(|plane| plane.coverage[p_idx] as f64)
                            .unwrap_or(0.0);

                        // Keep the original coverage law in both ledger and direct fallback modes.
                        let headroom = (ceiling - prev_cov).max(0.0);
                        let delta_cov = headroom * flow * falloff * grain;
                        let new_cov = (prev_cov + delta_cov).clamp(0.0, ceiling);

                        if let Some(plane) = ledger_plane.as_deref_mut() {
                            plane.coverage[p_idx] = new_cov as f32;
                        }

                        if tile_data.is_none() {
                            tile_data = Some(ctx.grid.get_or_create_mutable_tile(tx, ty));
                        }
                        let tile = tile_data
                            .as_deref_mut()
                            .expect("a covered pixel must have mutable tile storage");

                        let (base_r, base_g, base_b, base_a) = if prev_cov > 0.0 {
                            let plane = ledger_plane
                                .as_deref()
                                .expect("positive stroke coverage requires a ledger plane");
                            (
                                plane.base_r[p_idx],
                                plane.base_g[p_idx],
                                plane.base_b[p_idx],
                                plane.base_a[p_idx],
                            )
                        } else {
                            let base = (
                                tile[byte_idx],
                                tile[byte_idx + 1],
                                tile[byte_idx + 2],
                                tile[byte_idx + 3],
                            );
                            if let Some(plane) = ledger_plane.as_deref_mut() {
                                plane.base_r[p_idx] = base.0;
                                plane.base_g[p_idx] = base.1;
                                plane.base_b[p_idx] = base.2;
                                plane.base_a[p_idx] = base.3;
                            }
                            base
                        };
                        let b_a = (base_a as f64) / 255.0;

                        if ctx.alpha_lock {
                            if b_a <= 0.001 {
                                continue;
                            }
                            tile[byte_idx] = clamp(
                                (base_r as f64 + (dab.color.r as f64 - base_r as f64) * new_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile[byte_idx + 1] = clamp(
                                (base_g as f64 + (dab.color.g as f64 - base_g as f64) * new_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                            tile[byte_idx + 2] = clamp(
                                (base_b as f64 + (dab.color.b as f64 - base_b as f64) * new_cov)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                        } else if b_a <= 0.001 {
                            tile[byte_idx] = dab.color.r;
                            tile[byte_idx + 1] = dab.color.g;
                            tile[byte_idx + 2] = dab.color.b;
                            tile[byte_idx + 3] =
                                clamp((new_cov * 255.0).round() as i32, 0, 255) as u8;
                        } else {
                            let out_a = new_cov + b_a * (1.0 - new_cov);
                            if out_a > 0.0001 {
                                let w_src = new_cov / out_a;
                                let w_dst = (b_a * (1.0 - new_cov)) / out_a;
                                tile[byte_idx] = clamp(
                                    (dab.color.r as f64 * w_src + base_r as f64 * w_dst).round()
                                        as i32,
                                    0,
                                    255,
                                ) as u8;
                                tile[byte_idx + 1] = clamp(
                                    (dab.color.g as f64 * w_src + base_g as f64 * w_dst).round()
                                        as i32,
                                    0,
                                    255,
                                ) as u8;
                                tile[byte_idx + 2] = clamp(
                                    (dab.color.b as f64 * w_src + base_b as f64 * w_dst).round()
                                        as i32,
                                    0,
                                    255,
                                ) as u8;
                                tile[byte_idx + 3] =
                                    clamp((out_a * 255.0).round() as i32, 0, 255) as u8;
                            }
                        }

                        // Fully transparent byte output must not retain straight RGB.
                        if tile[byte_idx + 3] == 0 {
                            tile[byte_idx] = 0;
                            tile[byte_idx + 1] = 0;
                            tile[byte_idx + 2] = 0;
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
    use super::StandardMaterial;
    use crate::brush::materials::{IBrushMaterialEngine, MaterialRenderContext, StrokeInkLedger};
    use crate::brush::preset::{BrushPreset, EngineType};
    use crate::canvas::{SparseTileGrid, TILE_SIZE};
    use crate::utils::{ColorRGBA, DabInstance, PixelFormat};

    fn preset(flow: f64, hardness: f64) -> BrushPreset {
        let mut preset = BrushPreset::default();
        preset.engine_type = EngineType::Standard;
        preset.flow = flow;
        preset.hardness = hardness;
        preset
    }

    fn dab(x: f64, y: f64, color: ColorRGBA) -> DabInstance {
        DabInstance {
            x,
            y,
            radius: 8.0,
            opacity: 1.0,
            hardness: 0.8,
            angle_rad: 0.0,
            roundness: 1.0,
            color,
            erase: false,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
            tip_shape_id: None,
        }
    }

    fn render(
        material: &mut StandardMaterial,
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

    #[test]
    fn stroke_coverage_approaches_but_never_exceeds_opacity_ceiling() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger = StrokeInkLedger::new();
        let preset = preset(0.25, 0.98);
        let mut dab = dab(32.0, 32.0, ColorRGBA::new(220, 40, 30, 255));
        dab.opacity = 0.65;
        let mut material = StandardMaterial::new();
        let mut previous = 0.0f32;

        for _ in 0..20 {
            assert!(render(
                &mut material,
                &mut grid,
                &preset,
                &dab,
                Some(&mut ledger),
                false,
            )
            .is_some());

            let plane = ledger
                .get_plane(0, 0)
                .expect("the dab must allocate one ledger plane");
            let index = (32 * TILE_SIZE) + 32;
            let coverage = plane.coverage[index];
            assert!(coverage >= previous, "stroke coverage must be monotonic");
            assert!(coverage <= 0.65 + f32::EPSILON);
            previous = coverage;
        }

        assert!(
            previous > 0.64,
            "the accumulated stroke should approach the configured one-pixel ceiling"
        );
        assert_eq!(ledger.active_planes_count(), 1);
    }

    #[test]
    fn sub_byte_deposit_does_not_leave_rgb_in_a_transparent_pixel() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger = StrokeInkLedger::new();
        let preset = preset(0.0001, 0.98);
        let dab = dab(32.0, 32.0, ColorRGBA::new(230, 40, 20, 255));
        let mut material = StandardMaterial::new();

        assert!(render(
            &mut material,
            &mut grid,
            &preset,
            &dab,
            Some(&mut ledger),
            false,
        )
        .is_some());

        let pixel = grid.read_pixel(32.0, 32.0);
        assert_eq!(
            pixel.a, 0,
            "the deliberately sub-byte coverage rounds to zero"
        );
        assert_eq!(
            (pixel.r, pixel.g, pixel.b),
            (0, 0, 0),
            "fully transparent output must have canonical zero RGB"
        );
    }

    #[test]
    fn end_of_stroke_releases_all_ledger_planes() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger = StrokeInkLedger::new();
        let preset = preset(0.5, 0.8);
        let dab = dab(32.0, 32.0, ColorRGBA::new(24, 28, 36, 255));
        let mut material = StandardMaterial::new();

        render(
            &mut material,
            &mut grid,
            &preset,
            &dab,
            Some(&mut ledger),
            false,
        );
        assert_eq!(ledger.active_planes_count(), 1);

        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: 64.0,
            canvas_height: 64.0,
            alpha_lock: false,
            selection: None,
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: None,
            paper_color: None,
            stroke_distance_px: 8.0,
        };
        material.on_end_stroke(&preset, &mut context);

        assert_eq!(ledger.active_planes_count(), 0);
    }

    #[test]
    fn direct_fallback_applies_preset_flow_to_a_fresh_pixel() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let preset = preset(0.25, 0.8);
        let dab = dab(32.0, 32.0, ColorRGBA::new(24, 28, 36, 255));
        let mut material = StandardMaterial::new();

        assert!(render(&mut material, &mut grid, &preset, &dab, None, false,).is_some());

        assert_eq!(
            grid.read_pixel(32.0, 32.0),
            ColorRGBA::new(24, 28, 36, 64),
            "direct fallback must use the same opacity × flow × falloff coverage law"
        );
    }
    #[test]
    fn direct_fallback_canonicalizes_rgb_when_alpha_rounds_to_zero() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let preset = preset(0.0001, 0.98);
        let dab = dab(32.0, 32.0, ColorRGBA::new(230, 40, 20, 255));
        let mut material = StandardMaterial::new();

        assert!(render(&mut material, &mut grid, &preset, &dab, None, false,).is_some());

        let pixel = grid.read_pixel(32.0, 32.0);
        assert_eq!(pixel.a, 0);
        assert_eq!((pixel.r, pixel.g, pixel.b), (0, 0, 0));
    }
    #[test]
    fn zero_flow_is_a_no_op_without_allocating_canvas_tiles() {
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger = StrokeInkLedger::new();
        let preset = preset(0.0, 0.8);
        let dab = dab(32.0, 32.0, ColorRGBA::new(24, 28, 36, 255));
        let mut material = StandardMaterial::new();

        assert!(render(
            &mut material,
            &mut grid,
            &preset,
            &dab,
            Some(&mut ledger),
            false,
        )
        .is_none());
        assert_eq!(grid.active_tile_count(), 0);
        assert_eq!(ledger.active_planes_count(), 0);
    }
}
