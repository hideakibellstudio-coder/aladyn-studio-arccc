//! ARCcC Pillar 1 - Core Level 8: Brush Engine & Rasterizer
//! Builds symmetrical dabs, delegates to physical materials, and implements BFS flood fill.

pub mod materials;
pub mod preset;
pub mod tip_shape;

pub use materials::*;
pub use preset::*;
pub use tip_shape::*;

use crate::canvas::{SparseTileGrid, TILE_SIZE};
use crate::math::compute_symmetry_points;
use crate::selection::SelectionMask;
use crate::utils::{clamp, ColorRGBA, DabInstance, Point2D, PointerSample, Rect, SymmetryMode};
use std::f64::consts::PI;

pub struct BrushEngine;

impl BrushEngine {
    /// Resolves independent pressure and velocity size sensors into one size multiplier.
    /// Missing velocity means no velocity modulation; pressure remains usable on first contact.
    #[inline]
    pub fn calculate_size_factor(
        pressure: f64,
        velocity_px_ms: Option<f64>,
        preset: &BrushPreset,
    ) -> f64 {
        let raw_pressure = clamp(pressure, 0.0, 1.0);
        let mapped_pressure = preset
            .pressure_size_curve
            .as_ref()
            .map(|curve| curve.sample(raw_pressure))
            .unwrap_or(raw_pressure);
        let pressure_factor = if preset.pressure_size {
            let minimum = clamp(preset.min_size_ratio, 0.0, 1.0);
            minimum + (1.0 - minimum) * mapped_pressure
        } else {
            1.0
        };

        let velocity_factor = match (preset.velocity_size_curve.as_ref(), velocity_px_ms) {
            (Some(curve), Some(velocity)) if curve.enabled && velocity.is_finite() => {
                let normalized_velocity = clamp((velocity - 0.4) / 2.2, 0.0, 1.0);
                let mapped_velocity = curve.sample(normalized_velocity);
                let minimum = clamp(preset.min_velocity_size_ratio, 0.0, 1.0);
                minimum + (1.0 - minimum) * mapped_velocity
            }
            _ => 1.0,
        };

        clamp(pressure_factor * velocity_factor, 0.0, 1.0)
    }

    pub fn build_dabs_for_sample(
        sample: &PointerSample,
        trajectory_angle_rad: f64,
        preset: &BrushPreset,
        active_color: ColorRGBA,
        canvas_width: f64,
        canvas_height: f64,
        symmetry: SymmetryMode,
        velocity_px_ms: Option<f64>,
    ) -> Vec<DabInstance> {
        let preset_opacity = clamp(preset.opacity, 0.0, 1.0);
        let preset_flow = clamp(preset.flow, 0.0, 1.0);
        if preset_opacity <= 0.0 || preset_flow <= 0.0 {
            return Vec::new();
        }

        let raw_pressure = clamp(sample.pressure, 0.0, 1.0);
        let size_factor =
            Self::calculate_size_factor(raw_pressure, velocity_px_ms, preset);
        let radius = ((preset.size_px * size_factor) * 0.5).max(0.5);

        let mapped_flow_pressure = preset
            .pressure_flow_curve
            .as_ref()
            .map(|c| c.sample(raw_pressure))
            .unwrap_or(raw_pressure);

        let min_opacity = clamp(preset.min_opacity_ratio, 0.0, 1.0);
        let opacity_factor = if preset.pressure_opacity {
            min_opacity + (1.0 - min_opacity) * mapped_flow_pressure
        } else {
            1.0
        };

        let mut velocity_flow_factor = 1.0;
        if preset.velocity_to_flow > 0.001 {
            if let Some(vel) = velocity_px_ms {
                let normalized_vel = clamp((vel - 0.4) / 2.2, 0.0, 1.0);
                velocity_flow_factor = 1.0 - normalized_vel * preset.velocity_to_flow * 0.75;
            }
        }

        // Standard material owns flow deposition; opacity is its stroke ceiling.
        // Other materials consume one combined dab strength and must not apply flow twice.
        let material_strength = if preset.engine_type == EngineType::Standard {
            preset_opacity
        } else {
            preset_opacity * preset_flow
        };
        let dab_opacity = (material_strength * opacity_factor * velocity_flow_factor)
            .clamp(0.0, 1.0);
        let base_angle_rad = (preset.angle_deg * PI) / 180.0;
        let final_angle_rad = if preset.follow_trajectory {
            trajectory_angle_rad + base_angle_rad
        } else {
            base_angle_rad
        };

        let mut dab_radius = radius;
        let mut dab_roundness = preset.roundness;
        let mut dab_angle = final_angle_rad;

        // Stylus tilt dynamics
        let tilt_x = sample.tilt_x.clamp(-90.0, 90.0);
        let tilt_y = sample.tilt_y.clamp(-90.0, 90.0);
        let tilt_mag = (tilt_x * tilt_x + tilt_y * tilt_y).sqrt().min(90.0);

        if preset
            .pencil_params
            .as_ref()
            .map(|p| p.tilt_shading_enabled)
            .unwrap_or(false)
            && tilt_mag > 25.0
        {
            let tilt_ratio = (tilt_mag - 25.0) / 65.0;
            dab_radius = radius * (1.0 + tilt_ratio * 2.2);
            dab_roundness = clamp(preset.roundness * (1.0 - tilt_ratio * 0.55), 0.25, 1.0);
            dab_angle = tilt_y.atan2(tilt_x) + (PI * 0.5);
        }

        let base_points = compute_symmetry_points(
            Point2D::new(sample.x, sample.y),
            canvas_width,
            canvas_height,
            symmetry,
        );

        let scatter_count = if preset.scatter_count > 1 {
            preset.scatter_count.min(16)
        } else {
            1
        };
        let scatter_radius_scale = preset.scatter_radius;
        let mut dabs = Vec::new();

        for pt in base_points {
            if scatter_count == 1 {
                dabs.push(DabInstance {
                    x: pt.x,
                    y: pt.y,
                    radius: dab_radius,
                    opacity: dab_opacity,
                    hardness: preset.hardness,
                    angle_rad: dab_angle,
                    roundness: dab_roundness,
                    color: active_color,
                    erase: preset.is_eraser || preset.engine_type == EngineType::Eraser,
                    texture_id: preset.texture_id.clone(),
                    texture_strength: preset.texture_strength,
                    wet_mix: preset.wet_mix,
                    tip_shape_id: if preset.tip_shape_id != "round" {
                        Some(preset.tip_shape_id.clone())
                    } else {
                        None
                    },
                });
                continue;
            }

            // Deterministic directional particle scatter; mirrors the TypeScript
            // reference hash so the native runtime and parity oracle place each dab
            // at the same coordinates for a given pointer sample.
            let perpendicular_angle = dab_angle + PI * 0.5;
            let cos_perpendicular = perpendicular_angle.cos();
            let sin_perpendicular = perpendicular_angle.sin();
            let cos_tangent = dab_angle.cos();
            let sin_tangent = dab_angle.sin();

            for particle_index in 0..scatter_count {
                let k = particle_index as f64;
                let seed = (sample.x * 12.9898 + sample.y * 78.233 + k * 37.719).sin()
                    * 43758.5453;
                let random_perpendicular = (seed - seed.floor()) * 2.0 - 1.0;
                let seed_2 = (sample.x * 39.346 + sample.y * 11.135 + k * 83.153).sin()
                    * 23421.631;
                let random_tangent = (seed_2 - seed_2.floor()) * 2.0 - 1.0;
                let seed_3 = (sample.x * 71.192 + sample.y * 43.831 + k * 59.217).sin()
                    * 31234.123;
                let random_size = seed_3 - seed_3.floor();

                let perpendicular_distance = random_perpendicular * dab_radius * scatter_radius_scale;
                let tangential_distance = random_tangent * dab_radius * 0.35;
                let particle_x = pt.x
                    + cos_perpendicular * perpendicular_distance
                    + cos_tangent * tangential_distance;
                let particle_y = pt.y
                    + sin_perpendicular * perpendicular_distance
                    + sin_tangent * tangential_distance;
                let particle_radius = (dab_radius * (0.35 + 0.65 * random_size)
                    / ((scatter_count as f64 * 0.4 + 0.6).sqrt()))
                    .max(0.6);
                let particle_opacity =
                    (dab_opacity * (0.7 + 0.3 * random_size)).clamp(0.0, 1.0);

                dabs.push(DabInstance {
                    x: particle_x,
                    y: particle_y,
                    radius: particle_radius,
                    opacity: particle_opacity,
                    hardness: preset.hardness,
                    angle_rad: dab_angle,
                    roundness: dab_roundness,
                    color: active_color,
                    erase: preset.is_eraser || preset.engine_type == EngineType::Eraser,
                    texture_id: preset.texture_id.clone(),
                    texture_strength: preset.texture_strength,
                    wet_mix: preset.wet_mix,
                    tip_shape_id: if preset.tip_shape_id != "round" {
                        Some(preset.tip_shape_id.clone())
                    } else {
                        None
                    },
                });
            }
        }
        dabs
    }

    pub fn rasterize_dab(
        grid: &mut SparseTileGrid,
        dab: &DabInstance,
        preset: &BrushPreset,
        canvas_width: f64,
        canvas_height: f64,
        alpha_lock: bool,
        selection: Option<&SelectionMask>,
        ledger: Option<&mut StrokeInkLedger>,
        scratch_grid: Option<&mut SparseTileGrid>,
        base_grid: Option<&SparseTileGrid>,
        paper_color: Option<ColorRGBA>,
    ) -> Option<Rect> {
        Self::rasterize_dab_at_stroke_distance(
            grid,
            dab,
            preset,
            canvas_width,
            canvas_height,
            alpha_lock,
            selection,
            ledger,
            scratch_grid,
            base_grid,
            paper_color,
            0.0,
        )
    }

    /// Rasterizes a dab with the path distance supplied by its owning stroke session.
    pub fn rasterize_dab_at_stroke_distance(
        grid: &mut SparseTileGrid,
        dab: &DabInstance,
        preset: &BrushPreset,
        canvas_width: f64,
        canvas_height: f64,
        alpha_lock: bool,
        selection: Option<&SelectionMask>,
        ledger: Option<&mut StrokeInkLedger>,
        scratch_grid: Option<&mut SparseTileGrid>,
        base_grid: Option<&SparseTileGrid>,
        paper_color: Option<ColorRGBA>,
        stroke_distance_px: f64,
    ) -> Option<Rect> {
        if dab.opacity <= 0.0 {
            return None;
        }
        let mut material = MaterialFactory::create(preset.engine_type);
        let mut ctx = MaterialRenderContext {
            grid,
            canvas_width,
            canvas_height,
            alpha_lock,
            selection,
            ledger,
            scratch_grid,
            base_grid,
            paper_color,
            stroke_distance_px,
        };
        material.render_dab(dab, preset, &mut ctx)
    }

    /// Rasterizes through a material session owned by the active stroke.
    /// The session preserves per-lane reservoirs and reusable scratch buffers across dabs.
    pub fn rasterize_dab_with_material_session_at_stroke_distance(
        grid: &mut SparseTileGrid,
        dab: &DabInstance,
        preset: &BrushPreset,
        canvas_width: f64,
        canvas_height: f64,
        alpha_lock: bool,
        selection: Option<&SelectionMask>,
        ledger: Option<&mut StrokeInkLedger>,
        scratch_grid: Option<&mut SparseTileGrid>,
        base_grid: Option<&SparseTileGrid>,
        paper_color: Option<ColorRGBA>,
        stroke_distance_px: f64,
        material: &mut BrushMaterialSession,
    ) -> Option<Rect> {
        if dab.opacity <= 0.0 {
            return None;
        }
        let mut ctx = MaterialRenderContext {
            grid,
            canvas_width,
            canvas_height,
            alpha_lock,
            selection,
            ledger,
            scratch_grid,
            base_grid,
            paper_color,
            stroke_distance_px,
        };
        material.render_dab(dab, preset, &mut ctx)
    }

    pub fn flood_fill(
        grid: &mut SparseTileGrid,
        start_x: f64,
        start_y: f64,
        fill_color: ColorRGBA,
        tolerance: u8,
        canvas_width: f64,
        canvas_height: f64,
        alpha_lock: bool,
        selection: Option<&SelectionMask>,
    ) -> Option<Rect> {
        let sx = clamp(start_x.floor() as i32, 0, canvas_width as i32 - 1);
        let sy = clamp(start_y.floor() as i32, 0, canvas_height as i32 - 1);

        if let Some(sel) = selection {
            if !sel.is_selected(sx as f64, sy as f64) {
                return None;
            }
        }

        let target = grid.read_pixel(sx as f64, sy as f64);
        if alpha_lock && target.a == 0 {
            return None;
        }

        if (target.r as i32 - fill_color.r as i32).abs() <= 1
            && (target.g as i32 - fill_color.g as i32).abs() <= 1
            && (target.b as i32 - fill_color.b as i32).abs() <= 1
            && (alpha_lock || (target.a as i32 - fill_color.a as i32).abs() <= 1)
        {
            return None;
        }

        let sel_rect = if let Some(sel) = selection {
            if let Some(ar) = sel.active_rect() {
                if !sel.is_inverted() {
                    ar
                } else {
                    Rect::new(0.0, 0.0, canvas_width, canvas_height)
                }
            } else {
                Rect::new(0.0, 0.0, canvas_width, canvas_height)
            }
        } else {
            Rect::new(0.0, 0.0, canvas_width, canvas_height)
        };

        let bound_min_x = clamp(sel_rect.x as i32, 0, canvas_width as i32 - 1);
        let bound_min_y = clamp(sel_rect.y as i32, 0, canvas_height as i32 - 1);
        let bound_max_x = clamp(
            (sel_rect.x + sel_rect.width - 1.0) as i32,
            0,
            canvas_width as i32 - 1,
        );
        let bound_max_y = clamp(
            (sel_rect.y + sel_rect.height - 1.0) as i32,
            0,
            canvas_height as i32 - 1,
        );

        let box_w = (bound_max_x - bound_min_x + 1) as usize;
        let box_h = (bound_max_y - bound_min_y + 1) as usize;
        if box_w == 0 || box_h == 0 {
            return None;
        }

        let total_box = box_w * box_h;
        let mut visited = vec![false; total_box];
        let mut queue = vec![0usize; total_box];
        let mut head = 0usize;
        let mut tail = 0usize;

        let local_start_idx = ((sy - bound_min_y) as usize) * box_w + ((sx - bound_min_x) as usize);
        visited[local_start_idx] = true;
        queue[tail] = local_start_idx;
        tail += 1;

        let mut min_x = sx;
        let mut max_x = sx;
        let mut min_y = sy;
        let mut max_y = sy;
        let tol = tolerance as i32;

        while head < tail {
            let curr = queue[head];
            head += 1;

            let lx_box = (curr % box_w) as i32;
            let ly_box = (curr / box_w) as i32;
            let cx = bound_min_x + lx_box;
            let cy = bound_min_y + ly_box;

            let (tx, ty, lx, ly) = SparseTileGrid::pixel_to_tile_coord(cx, cy);
            let tile_data = grid.get_or_create_mutable_tile(tx, ty);
            let t_off = (ly * TILE_SIZE + lx) * 4;

            tile_data[t_off] = fill_color.r;
            tile_data[t_off + 1] = fill_color.g;
            tile_data[t_off + 2] = fill_color.b;
            if !alpha_lock {
                tile_data[t_off + 3] = fill_color.a;
            }

            if cx < min_x {
                min_x = cx;
            }
            if cx > max_x {
                max_x = cx;
            }
            if cy < min_y {
                min_y = cy;
            }
            if cy > max_y {
                max_y = cy;
            }

            let neighbors: [(bool, i32, i32, usize); 4] = [
                (cx > bound_min_x, cx - 1, cy, curr.wrapping_sub(1)),
                (cx < bound_max_x, cx + 1, cy, curr + 1),
                (cy > bound_min_y, cx, cy - 1, curr.wrapping_sub(box_w)),
                (cy < bound_max_y, cx, cy + 1, curr + box_w),
            ];

            for &(valid, nx, ny, n_idx) in &neighbors {
                if !valid || n_idx >= total_box || visited[n_idx] {
                    continue;
                }
                if let Some(sel) = selection {
                    if !sel.is_selected(nx as f64, ny as f64) {
                        visited[n_idx] = true;
                        continue;
                    }
                }

                let px = grid.read_pixel(nx as f64, ny as f64);
                if alpha_lock && px.a == 0 {
                    visited[n_idx] = true;
                    continue;
                }

                let diff_r = (px.r as i32 - target.r as i32).abs();
                let diff_g = (px.g as i32 - target.g as i32).abs();
                let diff_b = (px.b as i32 - target.b as i32).abs();
                let diff_a = if alpha_lock {
                    0
                } else {
                    (px.a as i32 - target.a as i32).abs()
                };
                let diff = diff_r.max(diff_g).max(diff_b).max(diff_a);

                if diff <= tol {
                    visited[n_idx] = true;
                    queue[tail] = n_idx;
                    tail += 1;
                }
            }
        }

        let damage = Rect::new(
            min_x as f64,
            min_y as f64,
            (max_x - min_x + 1) as f64,
            (max_y - min_y + 1) as f64,
        );
        grid.mark_damage(damage);
        Some(damage)
    }
}
