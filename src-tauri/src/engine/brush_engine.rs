//! ARCcC Pillar 1 - Core Level 8: Native Brush Engine & Rasterizer
//! Converts PointerSamples + BrushPreset into DabInstances and rasterizes them
//! directly into the 128x128 SparseTileGrid.
//! Law 1: The stroke is sacred. Law 2: Every document pixel lives in the SparseTileGrid.
//! Law 12: Memory proportional to what was painted.

use std::collections::VecDeque;
use std::f32::consts::PI;
use serde::{Deserialize, Serialize};

use crate::engine::color_engine::ColorEngine;
use crate::engine::math_engine::compute_symmetry_points;
use crate::engine::selection_engine::SelectionMask;
use crate::engine::sparse_grid::{SparseTileGrid, TILE_SIZE};
use crate::engine::texture_engine::TextureEngine;
use crate::engine::types::{
    clamp_f32, clamp_i32, clamp_u8, ColorRGBA, Point2D, PointerSample, Rect, SymmetryMode,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrushPreset {
    pub id: String,
    pub name: String,
    pub size_px: f32,
    pub min_size_ratio: f32,
    pub opacity: f32,
    pub flow: f32,
    pub hardness: f32,
    pub spacing: f32,
    pub roundness: f32,
    pub angle_deg: f32,
    pub follow_trajectory: bool,
    pub pressure_size: bool,
    pub pressure_opacity: bool,
    pub is_eraser: bool,
    pub texture_id: String,
    pub texture_strength: f32,
    pub wet_mix: f32,
}

impl Default for BrushPreset {
    fn default() -> Self {
        Self {
            id: "gpen-lineart".to_string(),
            name: "G-Pen Lineart".to_string(),
            size_px: 12.0,
            min_size_ratio: 0.15,
            opacity: 1.0,
            flow: 1.0,
            hardness: 0.92,
            spacing: 0.08,
            roundness: 1.0,
            angle_deg: 0.0,
            follow_trajectory: true,
            pressure_size: true,
            pressure_opacity: false,
            is_eraser: false,
            texture_id: "none".to_string(),
            texture_strength: 0.0,
            wet_mix: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DabInstance {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub opacity: f32,
    pub hardness: f32,
    pub angle_rad: f32,
    pub roundness: f32,
    pub color: ColorRGBA,
    pub erase: bool,
    pub texture_id: String,
    pub texture_strength: f32,
    pub wet_mix: f32,
}

pub struct BrushEngine;

impl BrushEngine {
    pub fn build_dabs_for_sample(
        sample: &PointerSample,
        trajectory_angle_rad: f32,
        preset: &BrushPreset,
        active_color: ColorRGBA,
        canvas_width: i32,
        canvas_height: i32,
        symmetry: SymmetryMode,
    ) -> Vec<DabInstance> {
        let pressure = clamp_f32(sample.pressure, 0.05, 1.0);
        let size_factor = if preset.pressure_size {
            preset.min_size_ratio + (1.0 - preset.min_size_ratio) * pressure
        } else {
            1.0
        };
        let radius = (preset.size_px * size_factor * 0.5).max(0.5);

        let opacity_factor = if preset.pressure_opacity { pressure } else { 1.0 };
        let dab_opacity = clamp_f32(preset.opacity * preset.flow * opacity_factor, 0.01, 1.0);

        let base_angle_rad = (preset.angle_deg * PI) / 180.0;
        let final_angle_rad = if preset.follow_trajectory {
            trajectory_angle_rad + base_angle_rad
        } else {
            base_angle_rad
        };

        let sym_points = compute_symmetry_points(
            Point2D { x: sample.x, y: sample.y },
            canvas_width as f32,
            canvas_height as f32,
            symmetry,
        );

        sym_points
            .into_iter()
            .map(|pt| DabInstance {
                x: pt.x,
                y: pt.y,
                radius,
                opacity: dab_opacity,
                hardness: preset.hardness,
                angle_rad: final_angle_rad,
                roundness: preset.roundness,
                color: active_color,
                erase: preset.is_eraser,
                texture_id: preset.texture_id.clone(),
                texture_strength: preset.texture_strength,
                wet_mix: preset.wet_mix,
            })
            .collect()
    }

    pub fn rasterize_dab(
        grid: &mut SparseTileGrid,
        color_engine: &ColorEngine,
        dab: &DabInstance,
        canvas_width: i32,
        canvas_height: i32,
        alpha_lock: bool,
        selection: Option<&SelectionMask>,
    ) -> Option<Rect> {
        let r = dab.radius;
        let pad = (r + 1.0).ceil() as i32;
        let min_x = clamp_i32((dab.x - pad as f32).floor() as i32, 0, canvas_width - 1);
        let max_x = clamp_i32((dab.x + pad as f32).ceil() as i32, 0, canvas_width - 1);
        let min_y = clamp_i32((dab.y - pad as f32).floor() as i32, 0, canvas_height - 1);
        let max_y = clamp_i32((dab.y + pad as f32).ceil() as i32, 0, canvas_height - 1);

        if max_x < min_x || max_y < min_y {
            return None;
        }

        let cos_a = (-dab.angle_rad).cos();
        let sin_a = (-dab.angle_rad).sin();
        let inv_radius = 1.0 / r.max(0.5);
        let inv_roundness = 1.0 / clamp_f32(dab.roundness, 0.1, 1.0);
        let hard_threshold = clamp_f32(dab.hardness, 0.0, 0.99);
        let inv_soft_span = 1.0 / (1.0 - hard_threshold);

        let mut paint_color = dab.color;
        if !dab.erase && dab.wet_mix > 0.01 {
            let under = grid.read_pixel(dab.x.round() as i32, dab.y.round() as i32);
            if under.a > 16 {
                let mix_factor = dab.wet_mix * 0.45;
                let r_lin = color_engine.srgb_to_linear(paint_color.r) * (1.0 - mix_factor)
                    + color_engine.srgb_to_linear(under.r) * mix_factor;
                let g_lin = color_engine.srgb_to_linear(paint_color.g) * (1.0 - mix_factor)
                    + color_engine.srgb_to_linear(under.g) * mix_factor;
                let b_lin = color_engine.srgb_to_linear(paint_color.b) * (1.0 - mix_factor)
                    + color_engine.srgb_to_linear(under.b) * mix_factor;
                paint_color = ColorRGBA {
                    r: color_engine.linear_to_srgb(r_lin),
                    g: color_engine.linear_to_srgb(g_lin),
                    b: color_engine.linear_to_srgb(b_lin),
                    a: paint_color.a,
                };
            }
        }

        let ts = TILE_SIZE as i32;
        let start_tx = min_x.div_euclid(ts);
        let end_tx = max_x.div_euclid(ts);
        let start_ty = min_y.div_euclid(ts);
        let end_ty = max_y.div_euclid(ts);

        let has_texture = dab.texture_id != "none" && dab.texture_strength > 0.001;
        let hard_threshold_sq = hard_threshold * hard_threshold;

        for ty in start_ty..=end_ty {
            for tx in start_tx..=end_tx {
                let tile_origin_x = tx * ts;
                let tile_origin_y = ty * ts;
                let x0 = min_x.max(tile_origin_x);
                let x1 = max_x.min(tile_origin_x + ts - 1);
                let y0 = min_y.max(tile_origin_y);
                let y1 = max_y.min(tile_origin_y + ts - 1);

                if (dab.erase || alpha_lock) && grid.get_tile(tx, ty).is_none() {
                    continue;
                }

                let tile_data = grid.get_or_create_mutable_tile(tx, ty);

                for py in y0..=y1 {
                    let dy = py as f32 + 0.5 - dab.y;
                    let dy_sin_a = dy * sin_a;
                    let dy_cos_a = dy * cos_a;

                    for px in x0..=x1 {
                        if let Some(sel) = selection {
                            if !sel.is_selected(px, py) {
                                continue;
                            }
                        }

                        let dx = px as f32 + 0.5 - dab.x;
                        let rx = (dx * cos_a - dy_sin_a) * inv_radius;
                        let ry = (dx * sin_a + dy_cos_a) * inv_radius * inv_roundness;
                        let norm_dist_sq = rx * rx + ry * ry;

                        if norm_dist_sq >= 1.0 {
                            continue;
                        }

                        let mut falloff = 1.0f32;
                        if norm_dist_sq > hard_threshold_sq {
                            let norm_dist = norm_dist_sq.sqrt();
                            let t = (norm_dist - hard_threshold) * inv_soft_span;
                            falloff = 1.0 - t * t * (3.0 - 2.0 * t);
                        }

                        let grain = if has_texture {
                            TextureEngine::sample_paper_grain(
                                px as f32,
                                py as f32,
                                &dab.texture_id,
                                dab.texture_strength,
                            )
                        } else {
                            1.0
                        };

                        let src_alpha = clamp_f32(dab.opacity * falloff * grain, 0.0, 1.0);
                        if src_alpha <= 0.002 {
                            continue;
                        }

                        let lx = (px - tile_origin_x) as usize;
                        let ly = (py - tile_origin_y) as usize;
                        let idx = (ly * TILE_SIZE + lx) * 4;

                        let dst_r = tile_data[idx] as f32;
                        let dst_g = tile_data[idx + 1] as f32;
                        let dst_b = tile_data[idx + 2] as f32;
                        let dst_a = (tile_data[idx + 3] as f32) / 255.0;

                        if dab.erase {
                            let out_a = dst_a * (1.0 - src_alpha);
                            let final_a = clamp_u8(out_a * 255.0);
                            tile_data[idx + 3] = final_a;
                            if final_a == 0 {
                                tile_data[idx] = 0;
                                tile_data[idx + 1] = 0;
                                tile_data[idx + 2] = 0;
                            }
                        } else if alpha_lock {
                            if dst_a <= 0.001 {
                                continue;
                            }
                            tile_data[idx] = clamp_u8(dst_r + (paint_color.r as f32 - dst_r) * src_alpha);
                            tile_data[idx + 1] = clamp_u8(dst_g + (paint_color.g as f32 - dst_g) * src_alpha);
                            tile_data[idx + 2] = clamp_u8(dst_b + (paint_color.b as f32 - dst_b) * src_alpha);
                        } else {
                            let out_a = src_alpha + dst_a * (1.0 - src_alpha);
                            if out_a > 0.0001 {
                                let inv_out_a = 1.0 / out_a;
                                let p_r = paint_color.r as f32;
                                let p_g = paint_color.g as f32;
                                let p_b = paint_color.b as f32;
                                let out_r = (p_r * src_alpha + dst_r * dst_a * (1.0 - src_alpha)) * inv_out_a;
                                let out_g = (p_g * src_alpha + dst_g * dst_a * (1.0 - src_alpha)) * inv_out_a;
                                let out_b = (p_b * src_alpha + dst_b * dst_a * (1.0 - src_alpha)) * inv_out_a;

                                tile_data[idx] = clamp_u8(out_r);
                                tile_data[idx + 1] = clamp_u8(out_g);
                                tile_data[idx + 2] = clamp_u8(out_b);
                                tile_data[idx + 3] = clamp_u8(out_a * 255.0);
                            }
                        }
                    }
                }
            }
        }

        let damage = Rect::new(min_x, min_y, max_x - min_x + 1, max_y - min_y + 1);
        grid.record_damage(damage);
        Some(damage)
    }

    pub fn flood_fill(
        grid: &mut SparseTileGrid,
        start_x: i32,
        start_y: i32,
        fill_color: ColorRGBA,
        tolerance: u8,
        canvas_width: i32,
        canvas_height: i32,
        alpha_lock: bool,
        selection: Option<&SelectionMask>,
    ) -> Option<Rect> {
        let sx = clamp_i32(start_x, 0, canvas_width - 1);
        let sy = clamp_i32(start_y, 0, canvas_height - 1);

        if let Some(sel) = selection {
            if !sel.is_selected(sx, sy) {
                return None;
            }
        }

        let target = grid.read_pixel(sx, sy);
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

        let sel_rect = selection
            .and_then(|s| if !s.is_inverted() { s.active_rect() } else { None })
            .unwrap_or(Rect::new(0, 0, canvas_width, canvas_height));

        let bound_min_x = clamp_i32(sel_rect.x, 0, canvas_width - 1);
        let bound_min_y = clamp_i32(sel_rect.y, 0, canvas_height - 1);
        let bound_max_x = clamp_i32(sel_rect.x + sel_rect.width - 1, 0, canvas_width - 1);
        let bound_max_y = clamp_i32(sel_rect.y + sel_rect.height - 1, 0, canvas_height - 1);

        let box_w = bound_max_x - bound_min_x + 1;
        let box_h = bound_max_y - bound_min_y + 1;
        if box_w <= 0 || box_h <= 0 {
            return None;
        }

        let total_pixels = (box_w * box_h) as usize;
        let mut visited = vec![false; total_pixels];
        let mut queue = VecDeque::with_capacity(4096);

        let local_start_idx = ((sy - bound_min_y) * box_w + (sx - bound_min_x)) as usize;
        visited[local_start_idx] = true;
        queue.push_back((sx, sy));

        let mut min_x = sx;
        let mut max_x = sx;
        let mut min_y = sy;
        let mut max_y = sy;

        let tol = tolerance as i32;

        while let Some((cx, cy)) = queue.pop_front() {
            let (tx, ty, lx, ly) = SparseTileGrid::pixel_to_tile_coord(cx, cy);
            let tile_data = grid.get_or_create_mutable_tile(tx, ty);
            let t_off = (ly * TILE_SIZE + lx) * 4;

            tile_data[t_off] = fill_color.r;
            tile_data[t_off + 1] = fill_color.g;
            tile_data[t_off + 2] = fill_color.b;
            if !alpha_lock {
                tile_data[t_off + 3] = fill_color.a;
            }

            min_x = min_x.min(cx);
            max_x = max_x.max(cx);
            min_y = min_y.min(cy);
            max_y = max_y.max(cy);

            let neighbors = [
                (cx - 1, cy),
                (cx + 1, cy),
                (cx, cy - 1),
                (cx, cy + 1),
            ];

            for (nx, ny) in neighbors {
                if nx < bound_min_x || nx > bound_max_x || ny < bound_min_y || ny > bound_max_y {
                    continue;
                }

                let n_idx = ((ny - bound_min_y) * box_w + (nx - bound_min_x)) as usize;
                if visited[n_idx] {
                    continue;
                }

                if let Some(sel) = selection {
                    if !sel.is_selected(nx, ny) {
                        visited[n_idx] = true;
                        continue;
                    }
                }

                let px = grid.read_pixel(nx, ny);
                if alpha_lock && px.a == 0 {
                    visited[n_idx] = true;
                    continue;
                }

                let diff = (px.r as i32 - target.r as i32).abs()
                    .max((px.g as i32 - target.g as i32).abs())
                    .max((px.b as i32 - target.b as i32).abs())
                    .max(if alpha_lock { 0 } else { (px.a as i32 - target.a as i32).abs() });

                if diff <= tol {
                    visited[n_idx] = true;
                    queue.push_back((nx, ny));
                }
            }
        }

        let damage = Rect::new(min_x, min_y, max_x - min_x + 1, max_y - min_y + 1);
        grid.record_damage(damage);
        Some(damage)
    }
}
