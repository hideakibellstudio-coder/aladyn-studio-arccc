//! Experimental continuous oil/impasto renderer.
//!
//! This renderer is opt-in and isolated from the production dab path. It
//! sweeps a cross-section between consecutive stabilized brush poses.

use super::MaterialRenderContext;
use crate::brush::materials::oil::paint_load_factor;
use crate::brush::preset::{BrushPreset, EngineType};
use crate::brush::tip_shape::{TipShapeEngine, TipShapeId};
use crate::canvas::{SparseTileGrid, TILE_SIZE};
use crate::color::ColorEngine;
use crate::texture::TextureEngine;
use crate::utils::{clamp, ColorRGBA, DabInstance, Rect};
use std::collections::HashMap;
use std::f64::consts::PI;

const LIGHT_X: f64 = -0.577;
const LIGHT_Y: f64 = -0.577;
const LIGHT_Z: f64 = 0.577;
const HX: f64 = LIGHT_X;
const HY: f64 = LIGHT_Y;
const HZ: f64 = LIGHT_Z + 1.0;

#[derive(Clone)]
struct SweepPose {
    dab: DabInstance,
    distance_px: f64,
    brush_axis_x: f64,
    brush_axis_y: f64,
}

impl SweepPose {
    fn new(dab: &DabInstance, distance_px: f64) -> Option<Self> {
        let valid = [
            dab.x,
            dab.y,
            dab.radius,
            dab.opacity,
            dab.hardness,
            dab.angle_rad,
            dab.roundness,
            dab.wet_mix,
            distance_px,
        ]
        .iter()
        .all(|value| value.is_finite());

        if !valid || dab.radius <= 0.0 || distance_px < 0.0 {
            return None;
        }

        Some(Self {
            dab: dab.clone(),
            distance_px,
            brush_axis_x: dab.angle_rad.cos(),
            brush_axis_y: dab.angle_rad.sin(),
        })
    }
}

/// Work counters accumulated across one swept stroke.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OilSweptRenderMetrics {
    pub tiles_visited: u64,
    pub candidate_pixels: u64,
    pub covered_pixels: u64,
    pub deposited_pixels: u64,
}
/// Per-stroke state for the continuous oil renderer.
///
/// Call begin at pen-down, extend for each new stabilized pose, and end at
/// pen-up or cancellation. The renderer retains the previous pose so adjacent
/// segments share one continuous coordinate frame.
#[derive(Default)]
pub struct OilSweptStrokeRenderer {
    previous: Option<SweepPose>,
    segments_rendered: usize,
    opacity_planes: HashMap<u32, Box<[u8; TILE_SIZE * TILE_SIZE]>>,
    metrics: OilSweptRenderMetrics,
}

impl OilSweptStrokeRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        self.previous.is_some()
    }

    pub fn segments_rendered(&self) -> usize {
        self.segments_rendered
    }

    pub fn metrics(&self) -> OilSweptRenderMetrics {
        self.metrics
    }
    /// Convert the legacy dab-gap ratio into a stable pose cadence for a swept surface.
    /// 8% at 36px maps to the benchmarked 8px; other presets scale proportionally.
    pub fn recommended_pose_spacing_px(diameter_px: f64, spacing_ratio: f64) -> f64 {
        let diameter = diameter_px.max(1.0);
        let ratio = clamp(spacing_ratio, 0.04, 0.35);
        (diameter * ratio * (1.0 / 0.08) * (8.0 / 36.0)).clamp(2.5, 18.0)
    }

    pub fn begin(
        &mut self,
        dab: &DabInstance,
        stroke_distance_px: f64,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        if preset.engine_type != EngineType::OilImpasto {
            self.end();
            return None;
        }

        self.end();
        let pose = match SweepPose::new(dab, stroke_distance_px) {
            Some(pose) => pose,
            None => return None,
        };
        self.previous = Some(pose.clone());
        self.segments_rendered = 0;
        self.opacity_planes.clear();
        self.metrics = OilSweptRenderMetrics::default();
        let damage = render_swept_segment(
            &pose,
            &pose,
            preset,
            ctx,
            &mut self.opacity_planes,
            &mut self.metrics,
        );
        if damage.is_some() {
            self.segments_rendered = 1;
        }
        damage
    }

    pub fn extend(
        &mut self,
        dab: &DabInstance,
        stroke_distance_px: f64,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        if preset.engine_type != EngineType::OilImpasto {
            self.end();
            return None;
        }

        let current = SweepPose::new(dab, stroke_distance_px)?;
        let previous = match self.previous.as_ref() {
            Some(previous) => previous.clone(),
            None => return self.begin(dab, stroke_distance_px, preset, ctx),
        };

        let damage = render_swept_segment(
            &previous,
            &current,
            preset,
            ctx,
            &mut self.opacity_planes,
            &mut self.metrics,
        );
        self.previous = Some(current);
        if damage.is_some() {
            self.segments_rendered += 1;
        }
        damage
    }

    /// Finish an active session at its last accepted pose.
    pub fn finish_last(
        &mut self,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        let terminal = match self.previous.as_ref() {
            Some(pose) => pose.clone(),
            None => return None,
        };
        self.finish(&terminal.dab, terminal.distance_px, preset, ctx)
    }
    /// Close a stroke with one oriented terminal cap, then release transient state.
    /// Internal pose segments deliberately use flat cross-sections; only pen-down
    /// and pen-up receive rounded brush caps.
    pub fn finish(
        &mut self,
        dab: &DabInstance,
        stroke_distance_px: f64,
        preset: &BrushPreset,
        ctx: &mut MaterialRenderContext,
    ) -> Option<Rect> {
        if preset.engine_type != EngineType::OilImpasto {
            self.end();
            return None;
        }

        let terminal = match SweepPose::new(dab, stroke_distance_px) {
            Some(pose) => pose,
            None => {
                self.end();
                return None;
            }
        };
        if self.previous.is_none() {
            return self.begin(dab, stroke_distance_px, preset, ctx);
        }

        let damage = render_swept_segment(
            &terminal,
            &terminal,
            preset,
            ctx,
            &mut self.opacity_planes,
            &mut self.metrics,
        );
        if damage.is_some() {
            self.segments_rendered += 1;
        }
        self.end();
        damage
    }
    pub fn end(&mut self) {
        self.previous = None;
        self.segments_rendered = 0;
        self.opacity_planes.clear();
    }
}

#[inline]
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

#[inline]
fn stable_subpixel(value: f64) -> f64 {
    (value * 4096.0).round() / 4096.0
}

#[inline]
fn ellipse_aabb_extent(radius: f64, roundness: f64, axis_x: f64, axis_y: f64) -> (f64, f64) {
    let r = radius.max(0.5);
    let q = clamp(roundness, 0.15, 1.0);
    let extent_x = r * (axis_x * axis_x + q * q * axis_y * axis_y).sqrt();
    let extent_y = r * (axis_y * axis_y + q * q * axis_x * axis_x).sqrt();
    (extent_x, extent_y)
}
#[inline]
fn smooth_edge(distance: f64) -> f64 {
    if distance <= 0.85 {
        1.0
    } else if distance >= 1.0 {
        0.0
    } else {
        let t = (distance - 0.85) / 0.15;
        1.0 - t * t * (3.0 - 2.0 * t)
    }
}

#[inline]
fn hermite_position(
    p0: (f64, f64),
    p1: (f64, f64),
    m0: (f64, f64),
    m1: (f64, f64),
    t: f64,
) -> (f64, f64) {
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    (
        h00 * p0.0 + h10 * m0.0 + h01 * p1.0 + h11 * m1.0,
        h00 * p0.1 + h10 * m0.1 + h01 * p1.1 + h11 * m1.1,
    )
}

#[inline]
fn hermite_first_derivative(
    p0: (f64, f64),
    p1: (f64, f64),
    m0: (f64, f64),
    m1: (f64, f64),
    t: f64,
) -> (f64, f64) {
    let t2 = t * t;
    let h00 = 6.0 * t2 - 6.0 * t;
    let h10 = 3.0 * t2 - 4.0 * t + 1.0;
    let h01 = -6.0 * t2 + 6.0 * t;
    let h11 = 3.0 * t2 - 2.0 * t;
    (
        h00 * p0.0 + h10 * m0.0 + h01 * p1.0 + h11 * m1.0,
        h00 * p0.1 + h10 * m0.1 + h01 * p1.1 + h11 * m1.1,
    )
}

#[inline]
fn hermite_second_derivative(
    p0: (f64, f64),
    p1: (f64, f64),
    m0: (f64, f64),
    m1: (f64, f64),
    t: f64,
) -> (f64, f64) {
    let h00 = 12.0 * t - 6.0;
    let h10 = 6.0 * t - 4.0;
    let h01 = -12.0 * t + 6.0;
    let h11 = 6.0 * t - 2.0;
    (
        h00 * p0.0 + h10 * m0.0 + h01 * p1.0 + h11 * m1.0,
        h00 * p0.1 + h10 * m0.1 + h01 * p1.1 + h11 * m1.1,
    )
}

fn closest_hermite_parameter(
    point: (f64, f64),
    p0: (f64, f64),
    p1: (f64, f64),
    m0: (f64, f64),
    m1: (f64, f64),
    initial_t: f64,
) -> f64 {
    let mut t = initial_t.clamp(0.0, 1.0);
    for _ in 0..4 {
        let position = hermite_position(p0, p1, m0, m1, t);
        let first = hermite_first_derivative(p0, p1, m0, m1, t);
        let second = hermite_second_derivative(p0, p1, m0, m1, t);
        let dx = position.0 - point.0;
        let dy = position.1 - point.1;
        let numerator = dx * first.0 + dy * first.1;
        let denominator = first.0 * first.0 + first.1 * first.1 + dx * second.0 + dy * second.1;
        if denominator.abs() <= 1e-9 {
            break;
        }
        let next = (t - numerator / denominator).clamp(0.0, 1.0);
        if (next - t).abs() < 1e-6 {
            t = next;
            break;
        }
        t = next;
    }
    t
}
#[inline]
fn bristle_filament_profile(
    across_norm: f64,
    stroke_distance_px: f64,
    bundle_count: i32,
    viscosity: f64,
) -> (f64, f64) {
    let filament_coordinate = across_norm.clamp(-1.0, 1.0) * bundle_count as f64;
    // Quantize only far below visible pixel precision. This removes floating-point
    // drift from different collinear segment partitions without visible phase stepping.
    let distance = stable_subpixel(stroke_distance_px.max(0.0));
    let long_wave = (distance * 0.115 + filament_coordinate * 2.365).sin();
    let fine_wave = (distance * 0.043 + filament_coordinate * 1.0585 + 0.7).sin();
    let cross_wave = (distance * 0.019 + filament_coordinate * 3.9565).sin();
    let phase_offset =
        long_wave * (0.12 + (1.0 - viscosity) * 0.12) + fine_wave * 0.045 + cross_wave * 0.025;
    let amplitude = (0.88 + long_wave * 0.045 + fine_wave * 0.025).clamp(0.78, 0.98);
    (
        across_norm * bundle_count as f64 * PI + phase_offset,
        amplitude,
    )
}
fn render_swept_segment(
    from: &SweepPose,
    to: &SweepPose,
    preset: &BrushPreset,
    ctx: &mut MaterialRenderContext,
    opacity_planes: &mut HashMap<u32, Box<[u8; TILE_SIZE * TILE_SIZE]>>,

    metrics: &mut OilSweptRenderMetrics,
) -> Option<Rect> {
    // The stroke ledger is mandatory: it prevents repeated glazing of pixels
    // and preserves the pre-stroke base color while segments overlap.
    if ctx.ledger.is_none() {
        return None;
    }

    // Wet pickup must read the immutable pre-stroke layer, never evolving scratch.
    if (from.dab.wet_mix > 0.01 || to.dab.wet_mix > 0.01) && ctx.base_grid.is_none() {
        return None;
    }
    let x0 = from.dab.x;
    let y0 = from.dab.y;
    let x1 = to.dab.x;
    let y1 = to.dab.y;
    let segment_x = x1 - x0;
    let segment_y = y1 - y0;
    let segment_length_sq = segment_x * segment_x + segment_y * segment_y;
    let segment_length = segment_length_sq.sqrt();
    let use_hermite = preset.follow_trajectory;
    let p0 = (x0, y0);
    let p1 = (x1, y1);
    let (m0, m1) = if use_hermite && segment_length > 1e-9 {
        let base_angle = preset.angle_deg.to_radians();
        let angle0 = from.dab.angle_rad - base_angle;
        let angle1 = to.dab.angle_rad - base_angle;
        (
            (angle0.cos() * segment_length, angle0.sin() * segment_length),
            (angle1.cos() * segment_length, angle1.sin() * segment_length),
        )
    } else {
        ((segment_x, segment_y), (segment_x, segment_y))
    };
    let use_curve_projection = use_hermite
        && segment_length_sq > 1e-9
        && ((m0.0 * segment_y - m0.1 * segment_x)
            .abs()
            .max((m1.0 * segment_y - m1.1 * segment_x).abs())
            > segment_length_sq * 1e-5);
    let roundness_from = clamp(from.dab.roundness, 0.15, 1.0);
    let roundness_to = clamp(to.dab.roundness, 0.15, 1.0);
    let (extent_x_from, extent_y_from) = ellipse_aabb_extent(
        from.dab.radius,
        roundness_from,
        from.brush_axis_x,
        from.brush_axis_y,
    );
    let (extent_x_to, extent_y_to) = ellipse_aabb_extent(
        to.dab.radius,
        roundness_to,
        to.brush_axis_x,
        to.brush_axis_y,
    );
    let expand_x = extent_x_from.max(extent_x_to) + 1.5;
    let expand_y = extent_y_from.max(extent_y_to) + 1.5;

    // A cubic Hermite segment is contained by the convex hull of its four
    // Bezier control points. Use that hull to bound the true swept curve.
    let control_1 = (p0.0 + m0.0 / 3.0, p0.1 + m0.1 / 3.0);
    let control_2 = (p1.0 - m1.0 / 3.0, p1.1 - m1.1 / 3.0);
    let curve_min_x = p0.0.min(p1.0).min(control_1.0).min(control_2.0);
    let curve_max_x = p0.0.max(p1.0).max(control_1.0).max(control_2.0);
    let curve_min_y = p0.1.min(p1.1).min(control_1.1).min(control_2.1);
    let curve_max_y = p0.1.max(p1.1).max(control_1.1).max(control_2.1);

    let min_x = clamp(
        (curve_min_x - expand_x).floor() as i32,
        0,
        ctx.canvas_width as i32 - 1,
    );
    let max_x = clamp(
        (curve_max_x + expand_x).ceil() as i32,
        0,
        ctx.canvas_width as i32 - 1,
    );
    let min_y = clamp(
        (curve_min_y - expand_y).floor() as i32,
        0,
        ctx.canvas_height as i32 - 1,
    );
    let max_y = clamp(
        (curve_max_y + expand_y).ceil() as i32,
        0,
        ctx.canvas_height as i32 - 1,
    );

    if max_x < min_x || max_y < min_y {
        return None;
    }

    let impasto = clamp(
        preset
            .oil_params
            .as_ref()
            .map(|parameters| parameters.impasto_depth)
            .unwrap_or(0.65),
        0.0,
        1.0,
    );
    let grooves = clamp(
        preset
            .oil_params
            .as_ref()
            .map(|parameters| parameters.bristle_grooves)
            .unwrap_or(0.55),
        0.0,
        1.0,
    );
    let specular = clamp(
        preset
            .oil_params
            .as_ref()
            .map(|parameters| parameters.specular_brilliance)
            .unwrap_or(0.45),
        0.0,
        1.0,
    );
    let depletion = preset
        .oil_params
        .as_ref()
        .map(|parameters| parameters.paint_depletion)
        .unwrap_or(0.0);
    let viscosity = clamp(
        preset
            .oil_params
            .as_ref()
            .map(|parameters| parameters.viscosity)
            .unwrap_or(0.75),
        0.0,
        1.0,
    );
    let groove_retention = 0.55 + 0.45 * viscosity;
    let relief_retention = 0.80 + 0.20 * viscosity;
    let wet_pickup_retention = 1.0 - 0.65 * viscosity;

    // Wet pickup is evaluated against the pre-stroke layer per destination pixel.
    // Sampling the evolving scratch grid once per segment made color depend on
    // input-event frequency and allowed a stroke to pick up its own prior dabs.

    let start_tx = min_x / TILE_SIZE as i32;
    let end_tx = max_x / TILE_SIZE as i32;
    let start_ty = min_y / TILE_SIZE as i32;
    let end_ty = max_y / TILE_SIZE as i32;

    let inv_h = 1.0 / (HX * HX + HY * HY + HZ * HZ).sqrt();
    let half_x = HX * inv_h;
    let half_y = HY * inv_h;
    let half_z = HZ * inv_h;
    let tip_shape = from
        .dab
        .tip_shape_id
        .as_deref()
        .and_then(TipShapeId::from_str)
        .or_else(|| {
            to.dab
                .tip_shape_id
                .as_deref()
                .and_then(TipShapeId::from_str)
        });

    let mut damage_bounds: Option<(i32, i32, i32, i32)> = None;

    for ty in start_ty..=end_ty {
        for tx in start_tx..=end_tx {
            if ctx.alpha_lock && ctx.grid.get_tile(tx, ty).is_none() {
                continue;
            }

            metrics.tiles_visited += 1;
            let base_tile_bytes = ctx
                .base_grid
                .and_then(|base| base.get_tile(tx, ty))
                .map(|tile| tile.view());
            let tile_data = ctx.grid.get_or_create_mutable_tile(tx, ty);
            let ledger_plane = ctx.ledger.as_deref_mut()?.get_or_create_plane(tx, ty);
            let opacity_plane = opacity_planes
                .entry(SparseTileGrid::tile_key(tx, ty))
                .or_insert_with(|| Box::new([0; TILE_SIZE * TILE_SIZE]));
            let tile_origin_x = tx * TILE_SIZE as i32;
            let tile_origin_y = ty * TILE_SIZE as i32;
            let x_start = min_x.max(tile_origin_x);
            let x_end = max_x.min(tile_origin_x + TILE_SIZE as i32 - 1);
            let y_start = min_y.max(tile_origin_y);
            let y_end = max_y.min(tile_origin_y + TILE_SIZE as i32 - 1);

            for py in y_start..=y_end {
                for px in x_start..=x_end {
                    metrics.candidate_pixels += 1;
                    if let Some(selection) = ctx.selection {
                        if !selection.is_selected(px as f64, py as f64) {
                            continue;
                        }
                    }

                    let sample_x = px as f64 + 0.5;
                    let sample_y = py as f64 + 0.5;
                    let relative_x = sample_x - x0;
                    let relative_y = sample_y - y0;
                    let raw_t = if segment_length_sq > 1e-9 {
                        (relative_x * segment_x + relative_y * segment_y) / segment_length_sq
                    } else {
                        0.0
                    };
                    let endpoint_cap = segment_length_sq <= 1e-9;
                    if !endpoint_cap && !use_curve_projection && (raw_t < 0.0 || raw_t > 1.0) {
                        continue;
                    }
                    let initial_t = raw_t.clamp(0.0, 1.0);
                    let t = if use_curve_projection {
                        closest_hermite_parameter((sample_x, sample_y), p0, p1, m0, m1, initial_t)
                    } else {
                        initial_t
                    };
                    if segment_length_sq > 1e-9 {
                        if use_curve_projection {
                            let before_start =
                                ((sample_x - p0.0) * m0.0 + (sample_y - p0.1) * m0.1) < -1e-7;
                            let after_end =
                                ((sample_x - p1.0) * m1.0 + (sample_y - p1.1) * m1.1) > 1e-7;
                            if (t <= 1e-6 && before_start) || (t >= 1.0 - 1e-6 && after_end) {
                                continue;
                            }
                        } else if raw_t < 0.0 || raw_t > 1.0 {
                            continue;
                        }
                    }
                    let (center_x, center_y) = if use_hermite {
                        hermite_position(p0, p1, m0, m1, t)
                    } else {
                        (lerp(x0, x1, t), lerp(y0, y1, t))
                    };
                    let center_x = stable_subpixel(center_x);
                    let center_y = stable_subpixel(center_y);
                    let radius = lerp(from.dab.radius, to.dab.radius, t).max(0.5);
                    let roundness = clamp(lerp(from.dab.roundness, to.dab.roundness, t), 0.15, 1.0);
                    let mut brush_axis_x =
                        stable_subpixel(lerp(from.brush_axis_x, to.brush_axis_x, t));
                    let mut brush_axis_y =
                        stable_subpixel(lerp(from.brush_axis_y, to.brush_axis_y, t));
                    let brush_axis_length =
                        (brush_axis_x * brush_axis_x + brush_axis_y * brush_axis_y).sqrt();
                    if brush_axis_length > 1e-9 {
                        brush_axis_x /= brush_axis_length;
                        brush_axis_y /= brush_axis_length;
                    } else {
                        brush_axis_x = from.brush_axis_x;
                        brush_axis_y = from.brush_axis_y;
                    }

                    let path_vector = if segment_length_sq <= 1e-9 {
                        let fallback_angle = if preset.follow_trajectory {
                            from.dab.angle_rad - preset.angle_deg.to_radians()
                        } else {
                            from.dab.angle_rad
                        };
                        (fallback_angle.cos(), fallback_angle.sin())
                    } else if use_hermite {
                        hermite_first_derivative(p0, p1, m0, m1, t)
                    } else {
                        (segment_x, segment_y)
                    };
                    let path_length =
                        (path_vector.0 * path_vector.0 + path_vector.1 * path_vector.1).sqrt();
                    let inverse_path_length = if path_length > 1e-9 {
                        1.0 / path_length
                    } else {
                        1.0
                    };
                    let path_cosine = stable_subpixel(path_vector.0 * inverse_path_length);
                    let path_sine = stable_subpixel(path_vector.1 * inverse_path_length);
                    // Dot/cross products yield the brush-to-path offset without per-pixel trig.
                    let offset_cosine = path_cosine * brush_axis_x + path_sine * brush_axis_y;
                    let offset_sine = path_cosine * brush_axis_y - path_sine * brush_axis_x;
                    let cross_radius = (radius
                        * (offset_sine * offset_sine
                            + roundness * roundness * offset_cosine * offset_cosine)
                            .sqrt())
                    .max(0.5);
                    let along_radius = (radius
                        * (offset_cosine * offset_cosine
                            + roundness * roundness * offset_sine * offset_sine)
                            .sqrt())
                    .max(0.5);

                    let dx = sample_x - center_x;
                    let dy = sample_y - center_y;
                    let along_px = dx * path_cosine + dy * path_sine;
                    let across_px = -dx * path_sine + dy * path_cosine;
                    let along_norm = stable_subpixel(along_px / along_radius);
                    let across_norm = stable_subpixel(across_px / cross_radius);
                    let brush_along_norm = (dx * brush_axis_x + dy * brush_axis_y) / radius;
                    let brush_across_norm =
                        (-dx * brush_axis_y + dy * brush_axis_x) / (radius * roundness).max(0.5);

                    let endpoint_cap = segment_length_sq <= 1e-9;
                    let norm_d2 = if endpoint_cap {
                        along_norm * along_norm + across_norm * across_norm
                    } else {
                        across_norm * across_norm
                    };
                    if norm_d2 >= 1.0 {
                        continue;
                    }

                    metrics.covered_pixels += 1;
                    let norm_dist = norm_d2.sqrt();
                    let falloff = smooth_edge(norm_dist);
                    if falloff <= 0.0 {
                        continue;
                    }

                    let tip_factor = if let Some(ref shape) = tip_shape {
                        if *shape != TipShapeId::Round {
                            TipShapeEngine::sample_tip(
                                Some(shape),
                                brush_along_norm,
                                brush_across_norm,
                                lerp(from.dab.hardness, to.dab.hardness, t),
                            )
                        } else {
                            1.0
                        }
                    } else {
                        1.0
                    };
                    if tip_factor <= 0.0 {
                        continue;
                    }
                    let surface_mask = falloff * tip_factor;

                    let num_bundles = clamp((radius / 3.0).round() as i32, 3, 14);
                    let distance_px = lerp(from.distance_px, to.distance_px, t).max(0.0);
                    // Filament phase is a continuous function of stroke distance and bundle lane.
                    // It survives input-event subdivision and gently bends individual bristle tracks.
                    let (bristle_phase, filament_gain) =
                        bristle_filament_profile(across_norm, distance_px, num_bundles, viscosity);
                    let bristle_frequency = num_bundles as f64 * PI;
                    let effective_grooves = grooves * groove_retention * filament_gain;
                    let bristle_relief = bristle_phase.sin() * effective_grooves * 0.40;
                    let base_dome = 1.0 - norm_d2;
                    let paint_load = paint_load_factor(distance_px, preset.size_px, depletion);
                    let texture_id = if t < 0.5 {
                        from.dab.texture_id.as_str()
                    } else {
                        to.dab.texture_id.as_str()
                    };
                    let texture_strength = clamp(
                        lerp(from.dab.texture_strength, to.dab.texture_strength, t),
                        0.0,
                        1.0,
                    );
                    let grain = TextureEngine::sample_paper_grain(
                        sample_x,
                        sample_y,
                        texture_id,
                        texture_strength,
                    );
                    let height = ((base_dome + bristle_relief).max(0.0)
                        * impasto
                        * surface_mask
                        * paint_load
                        * relief_retention
                        * (0.85 + 0.15 * grain)) as f32 as f64;
                    if height <= 0.002 {
                        continue;
                    }

                    let dome_slope_across =
                        -2.0 * across_norm * impasto * tip_factor / cross_radius;
                    let groove_slope = bristle_phase.cos()
                        * bristle_frequency
                        * effective_grooves
                        * 0.25
                        * surface_mask
                        / cross_radius;
                    let slope_across = dome_slope_across + groove_slope;
                    let slope_along = if endpoint_cap {
                        -2.0 * along_norm * impasto * tip_factor / along_radius
                    } else {
                        0.0
                    };
                    let norm_world_x = slope_along * path_cosine - slope_across * path_sine;
                    let norm_world_y = slope_along * path_sine + slope_across * path_cosine;
                    let inverse_length = 1.0
                        / (norm_world_x * norm_world_x + norm_world_y * norm_world_y + 1.0).sqrt();
                    let nx = norm_world_x * inverse_length;
                    let ny = norm_world_y * inverse_length;
                    let nz = inverse_length;

                    let n_dot_l = (nx * LIGHT_X + ny * LIGHT_Y + nz * LIGHT_Z).max(0.0);
                    let diffuse = 0.55 + 0.45 * n_dot_l;
                    let n_dot_h = (nx * half_x + ny * half_y + nz * half_z).max(0.0);
                    let specular_term = n_dot_h.powi(16) * specular * 0.65;

                    let tile_x = (px - tile_origin_x) as usize;
                    let tile_y = (py - tile_origin_y) as usize;
                    let pixel_index = tile_y * TILE_SIZE + tile_x;
                    let byte_index = pixel_index * 4;

                    let previous_height = ledger_plane.coverage[pixel_index] as f64;
                    let previous_shade = ledger_plane.shade[pixel_index] as f64;
                    let (base_r, base_g, base_b, base_a) = if previous_height <= 0.0 {
                        let base_bytes = base_tile_bytes.unwrap_or(&tile_data[..]);
                        let base = (
                            base_bytes[byte_index],
                            base_bytes[byte_index + 1],
                            base_bytes[byte_index + 2],
                            base_bytes[byte_index + 3],
                        );
                        ledger_plane.base_r[pixel_index] = base.0;
                        ledger_plane.base_g[pixel_index] = base.1;
                        ledger_plane.base_b[pixel_index] = base.2;
                        ledger_plane.base_a[pixel_index] = base.3;
                        base
                    } else {
                        (
                            ledger_plane.base_r[pixel_index],
                            ledger_plane.base_g[pixel_index],
                            ledger_plane.base_b[pixel_index],
                            ledger_plane.base_a[pixel_index],
                        )
                    };

                    let shade = (diffuse + specular_term) as f32 as f64;
                    let fused_height = previous_height.max(height) as f32 as f64;
                    let fused_shade = (if height > previous_height {
                        shade
                    } else {
                        previous_shade
                    }) as f32 as f64;
                    ledger_plane.coverage[pixel_index] = fused_height as f32;
                    ledger_plane.shade[pixel_index] = fused_shade as f32;

                    let opacity = lerp(from.dab.opacity, to.dab.opacity, t).clamp(0.0, 1.0);
                    let stroke_alpha =
                        (opacity * falloff * tip_factor * paint_load * grain).clamp(0.0, 1.0);
                    let previous_stroke_alpha = opacity_plane[pixel_index] as f64 / 255.0;
                    let fused_alpha_byte = (previous_stroke_alpha.max(stroke_alpha) * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    // Use the quantized value for this write too, not only the stored value.
                    let fused_stroke_alpha = fused_alpha_byte as f64 / 255.0;
                    opacity_plane[pixel_index] = fused_alpha_byte;
                    if ctx.alpha_lock && base_a == 0 {
                        continue;
                    }
                    let base_alpha = base_a as f64 / 255.0;
                    let mut pixel_color = ColorEngine::mix_linear(from.dab.color, to.dab.color, t);
                    let pixel_wet_mix = clamp(lerp(from.dab.wet_mix, to.dab.wet_mix, t), 0.0, 1.0)
                        * wet_pickup_retention;
                    if pixel_wet_mix > 0.01 {
                        let under = if let Some(base_bytes) = base_tile_bytes {
                            ColorRGBA::new(
                                base_bytes[byte_index],
                                base_bytes[byte_index + 1],
                                base_bytes[byte_index + 2],
                                base_bytes[byte_index + 3],
                            )
                        } else {
                            ColorRGBA::new(0, 0, 0, 0)
                        };
                        if under.a > 16 {
                            pixel_color =
                                ColorEngine::mix_linear(pixel_color, under, pixel_wet_mix * 0.5);
                        }
                    }
                    let src_r = pixel_color.r as f64 / 255.0;
                    let src_g = pixel_color.g as f64 / 255.0;
                    let src_b = pixel_color.b as f64 / 255.0;
                    let lit_r = clamp((src_r * fused_shade * 255.0).round() as i32, 0, 255) as u8;
                    let lit_g = clamp((src_g * fused_shade * 255.0).round() as i32, 0, 255) as u8;
                    let lit_b = clamp((src_b * fused_shade * 255.0).round() as i32, 0, 255) as u8;
                    if base_alpha <= 0.001 {
                        tile_data[byte_index] = lit_r;
                        tile_data[byte_index + 1] = lit_g;
                        tile_data[byte_index + 2] = lit_b;
                        if !ctx.alpha_lock {
                            tile_data[byte_index + 3] =
                                clamp((fused_stroke_alpha * 255.0).round() as i32, 0, 255) as u8;
                        }
                    } else {
                        tile_data[byte_index] = clamp(
                            (base_r as f64 + (lit_r as f64 - base_r as f64) * fused_stroke_alpha)
                                .round() as i32,
                            0,
                            255,
                        ) as u8;
                        tile_data[byte_index + 1] = clamp(
                            (base_g as f64 + (lit_g as f64 - base_g as f64) * fused_stroke_alpha)
                                .round() as i32,
                            0,
                            255,
                        ) as u8;
                        tile_data[byte_index + 2] = clamp(
                            (base_b as f64 + (lit_b as f64 - base_b as f64) * fused_stroke_alpha)
                                .round() as i32,
                            0,
                            255,
                        ) as u8;
                        if !ctx.alpha_lock {
                            tile_data[byte_index + 3] = clamp(
                                ((base_alpha + fused_stroke_alpha * (1.0 - base_alpha)) * 255.0)
                                    .round() as i32,
                                0,
                                255,
                            ) as u8;
                        }
                    }
                    metrics.deposited_pixels += 1;
                    damage_bounds = Some(match damage_bounds {
                        Some((left, top, right, bottom)) => {
                            (left.min(px), top.min(py), right.max(px), bottom.max(py))
                        }
                        None => (px, py, px, py),
                    });
                }
            }
        }
    }

    let damage = damage_bounds.map(|(left, top, right, bottom)| {
        Rect::new(
            left as f64,
            top as f64,
            (right - left + 1) as f64,
            (bottom - top + 1) as f64,
        )
    });
    if let Some(rect) = damage {
        ctx.grid.mark_damage(rect);
    }
    damage
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::materials::StrokeInkLedger;
    use crate::brush::preset::BrushPresetEngine;
    use crate::canvas::SparseTileGrid;
    use crate::selection::SelectionMask;
    use crate::utils::{ColorRGBA, PixelFormat};

    fn make_dab(x: f64, y: f64, angle: f64) -> DabInstance {
        DabInstance {
            x,
            y,
            radius: 18.0,
            opacity: 0.8075,
            hardness: 0.75,
            angle_rad: angle,
            roundness: 0.45,
            color: ColorRGBA::new(212, 112, 42, 255),
            erase: false,
            texture_id: "canvas-weave".to_string(),
            texture_strength: 0.65,
            wet_mix: 0.35,
            tip_shape_id: None,
        }
    }

    fn render_straight(step: f64) -> (SparseTileGrid, StrokeInkLedger) {
        let mut preset = BrushPresetEngine::new().get_preset("flat-oil-impasto");
        let oil = preset.oil_params.as_mut().unwrap();
        oil.paint_depletion = 0.0;
        oil.viscosity = 0.75;
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger = StrokeInkLedger::new();
        let selection = SelectionMask::new();
        let mut renderer = OilSweptStrokeRenderer::new();
        let base_angle = preset.angle_deg.to_radians();
        let start = make_dab(20.0, 64.0, base_angle);
        {
            let mut context = MaterialRenderContext {
                grid: &mut grid,
                canvas_width: 256.0,
                canvas_height: 128.0,
                alpha_lock: false,
                selection: Some(&selection),
                ledger: Some(&mut ledger),
                scratch_grid: None,
                base_grid: Some(&base_grid),
                paper_color: None,
                stroke_distance_px: 0.0,
            };
            renderer.begin(&start, 0.0, &preset, &mut context);
        }

        let mut distance = step;
        while distance < 210.0 {
            let dab = make_dab(20.0 + distance, 64.0, base_angle);
            let mut context = MaterialRenderContext {
                grid: &mut grid,
                canvas_width: 256.0,
                canvas_height: 128.0,
                alpha_lock: false,
                selection: Some(&selection),
                ledger: Some(&mut ledger),
                scratch_grid: None,
                base_grid: Some(&base_grid),
                paper_color: None,
                stroke_distance_px: distance,
            };
            renderer.extend(&dab, distance, &preset, &mut context);
            distance += step;
        }

        let end = make_dab(230.0, 64.0, base_angle);
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: 256.0,
            canvas_height: 128.0,
            alpha_lock: false,
            selection: Some(&selection),
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: 210.0,
        };
        renderer.extend(&end, 210.0, &preset, &mut context);
        renderer.finish(&end, 210.0, &preset, &mut context);
        (grid, ledger)
    }
    fn render_sine_curve(
        amplitude: f64,
        cycles: f64,
        pose_spacing_px: f64,
    ) -> (SparseTileGrid, StrokeInkLedger) {
        let mut preset = BrushPresetEngine::new().get_preset("flat-oil-impasto");
        let oil = preset.oil_params.as_mut().unwrap();
        oil.paint_depletion = 0.0;
        oil.viscosity = 0.75;
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger = StrokeInkLedger::new();
        let selection = SelectionMask::new();
        let mut renderer = OilSweptStrokeRenderer::new();
        let span_x = 210.0;

        // Build the same arc-length sampling reference used by the release benchmark.
        let mut arc_table = Vec::with_capacity(4097);
        let mut previous_x = 20.0;
        let mut previous_y = 64.0;
        let mut total_length = 0.0;
        arc_table.push((0.0, 0.0));
        for index in 1..=4096 {
            let t = index as f64 / 4096.0;
            let phase = std::f64::consts::TAU * cycles * t;
            let x = 20.0 + span_x * t;
            let y = 64.0 + amplitude * phase.sin();
            total_length += (x - previous_x).hypot(y - previous_y);
            arc_table.push((t, total_length));
            previous_x = x;
            previous_y = y;
        }

        let sample_count = (total_length / pose_spacing_px).ceil() as usize;
        let mut last_dab: Option<DabInstance> = None;
        let mut last_distance = 0.0;

        for index in 0..=sample_count {
            let target_distance = if index == sample_count {
                total_length
            } else {
                (index as f64 * pose_spacing_px).min(total_length)
            };
            let mut low = 0usize;
            let mut high = arc_table.len() - 1;
            while low + 1 < high {
                let middle = (low + high) / 2;
                if arc_table[middle].1 < target_distance {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            let (t0, d0) = arc_table[low];
            let (t1, d1) = arc_table[high];
            let fraction = if d1 > d0 {
                (target_distance - d0) / (d1 - d0)
            } else {
                0.0
            };
            let t = t0 + (t1 - t0) * fraction.clamp(0.0, 1.0);
            let phase = std::f64::consts::TAU * cycles * t;
            let x = 20.0 + span_x * t;
            let y = 64.0 + amplitude * phase.sin();
            let derivative_y = amplitude * std::f64::consts::TAU * cycles * phase.cos();
            let angle = derivative_y.atan2(span_x);
            let dab = make_dab(x, y, angle + preset.angle_deg.to_radians());
            let mut context = MaterialRenderContext {
                grid: &mut grid,
                canvas_width: 256.0,
                canvas_height: 128.0,
                alpha_lock: false,
                selection: Some(&selection),
                ledger: Some(&mut ledger),
                scratch_grid: None,
                base_grid: Some(&base_grid),
                paper_color: None,
                stroke_distance_px: target_distance,
            };

            if index == 0 {
                renderer.begin(&dab, target_distance, &preset, &mut context);
            } else {
                renderer.extend(&dab, target_distance, &preset, &mut context);
            }
            last_dab = Some(dab);
            last_distance = target_distance;
        }

        let final_dab = last_dab.expect("curve path produces at least one pose");
        let mut final_context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: 256.0,
            canvas_height: 128.0,
            alpha_lock: false,
            selection: Some(&selection),
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: last_distance,
        };
        renderer.finish(&final_dab, last_distance, &preset, &mut final_context);
        (grid, ledger)
    }
    #[test]
    fn continuous_sweep_covers_a_straight_stroke_without_periodic_gaps() {
        let (_grid, ledger) = render_straight(8.0);
        for x in 20..=230 {
            let tile_x = x / TILE_SIZE as i32;
            let local_x = (x % TILE_SIZE as i32) as usize;
            let height = ledger
                .get_plane(tile_x, 0)
                .map(|plane| plane.coverage[64 * TILE_SIZE + local_x])
                .unwrap_or(0.0);
            assert!(
                height > 0.60,
                "continuous stroke has a centerline coverage gap at x={x}: {height}"
            );
        }
    }
    #[test]
    fn continuous_sweep_covers_gentle_and_tight_curves_without_centerline_gaps() {
        for (amplitude, cycles) in [(28.0, 1.0), (38.0, 2.0)] {
            let (_grid, ledger) = render_sine_curve(amplitude, cycles, 2.0);
            for x in 20..=230 {
                let t = (x as f64 - 20.0) / 210.0;
                let y = 64.0 + amplitude * (std::f64::consts::TAU * cycles * t).sin();
                let tile_x = x / TILE_SIZE as i32;
                let tile_y = (y.floor() as i32) / TILE_SIZE as i32;
                let local_x = (x % TILE_SIZE as i32) as usize;
                let local_y = ((y.floor() as i32) % TILE_SIZE as i32) as usize;
                let height = ledger
                    .get_plane(tile_x, tile_y)
                    .map(|plane| plane.coverage[local_y * TILE_SIZE + local_x])
                    .unwrap_or(0.0);
                assert!(
                    height > 0.45,
                    "swept curve gap at amplitude={amplitude}, cycles={cycles}, x={x}, y={y:.2}: {height}"
                );
            }
        }
    }
    #[test]
    fn curved_sweep_stays_close_across_pose_sampling_rates() {
        for (amplitude, cycles) in [(28.0, 1.0), (38.0, 2.0)] {
            let (coarse, _) = render_sine_curve(amplitude, cycles, 8.0);
            let (fine, _) = render_sine_curve(amplitude, cycles, 4.0);
            let mut deltas = Vec::new();
            let min_y = (64.0 - amplitude - 16.0).floor().max(0.0) as usize;
            let max_y = (64.0 + amplitude + 16.0).ceil().min(127.0) as usize;

            for tile_x in 0..2 {
                let coarse_tile = coarse.get_tile(tile_x, 0).unwrap();
                let fine_tile = fine.get_tile(tile_x, 0).unwrap();
                for y in min_y..=max_y {
                    for x in 0..TILE_SIZE {
                        let document_x = tile_x as usize * TILE_SIZE + x;
                        if !(10..=240).contains(&document_x) {
                            continue;
                        }
                        let byte_index = (y * TILE_SIZE + x) * 4;
                        for channel in 0..4 {
                            deltas.push(
                                coarse_tile.view()[byte_index + channel]
                                    .abs_diff(fine_tile.view()[byte_index + channel]),
                            );
                        }
                    }
                }
            }

            deltas.sort_unstable();
            let count = deltas.len();
            let mean_delta =
                deltas.iter().map(|value| *value as u64).sum::<u64>() as f64 / count as f64;
            let percentile = |p: usize| -> u8 { deltas[((count - 1) * p / 100).min(count - 1)] };
            let max_delta = *deltas.last().unwrap();
            let over_24 = deltas.iter().filter(|value| **value > 24).count();

            eprintln!(
                "curve sample parity amplitude={amplitude} cycles={cycles}: mean={mean_delta:.4}, p95={}, p99={}, max={}, >24={}/{}",
                percentile(95),
                percentile(99),
                max_delta,
                over_24,
                count
            );
            assert!(
                mean_delta <= 1.5 && percentile(99) <= 24,
                "curved swept path changed excessively with pose sampling: amplitude={amplitude}, cycles={cycles}, mean={mean_delta:.4}, p99={}, max={max_delta}",
                percentile(99)
            );
        }
    }
    #[test]
    fn straight_sweep_is_independent_of_collinear_input_subdivisions() {
        let (coarse_grid, coarse_ledger) = render_straight(10.0);
        let (fine_grid, fine_ledger) = render_straight(2.0);
        for tile_x in 0..2 {
            let coarse = coarse_grid.get_tile(tile_x, 0).unwrap();
            let fine = fine_grid.get_tile(tile_x, 0).unwrap();
            let coarse_bytes = coarse.view();
            let fine_bytes = fine.view();
            let first_difference = coarse_bytes
                .iter()
                .zip(fine_bytes.iter())
                .position(|(left, right)| left != right);
            if let Some(index) = first_difference {
                let start = index.saturating_sub(8);
                let end = (index + 16).min(coarse_bytes.len());
                let pixel_index = index / 4;
                let local_x = pixel_index % TILE_SIZE;
                let local_y = pixel_index / TILE_SIZE;
                let coarse_plane = coarse_ledger.get_plane(tile_x, 0).unwrap();
                let fine_plane = fine_ledger.get_plane(tile_x, 0).unwrap();
                panic!(
                    "straight sweep differs at tile_x={tile_x}, byte={index}, pixel=({},{}); coarse={:?}; fine={:?}; coverage={:.8}/{:.8}; shade={:.8}/{:.8}",
                    local_x,
                    local_y,
                    &coarse_bytes[start..end],
                    &fine_bytes[start..end],
                    coarse_plane.coverage[pixel_index],
                    fine_plane.coverage[pixel_index],
                    coarse_plane.shade[pixel_index],
                    fine_plane.shade[pixel_index]
                );
            }
        }
    }
    fn render_straight_material(
        texture_strength: f64,
        viscosity: f64,
    ) -> (SparseTileGrid, StrokeInkLedger) {
        let mut preset = BrushPresetEngine::new().get_preset("flat-oil-impasto");
        let oil = preset.oil_params.as_mut().unwrap();
        oil.paint_depletion = 0.0;
        oil.viscosity = viscosity;
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger = StrokeInkLedger::new();
        let selection = SelectionMask::new();
        let mut renderer = OilSweptStrokeRenderer::new();
        let base_angle = preset.angle_deg.to_radians();
        let mut distance = 0.0;

        while distance <= 210.0 {
            let mut dab = make_dab(20.0 + distance, 64.0, base_angle);
            dab.texture_strength = texture_strength;
            let mut context = MaterialRenderContext {
                grid: &mut grid,
                canvas_width: 256.0,
                canvas_height: 128.0,
                alpha_lock: false,
                selection: Some(&selection),
                ledger: Some(&mut ledger),
                scratch_grid: None,
                base_grid: Some(&base_grid),
                paper_color: None,
                stroke_distance_px: distance,
            };
            if distance == 0.0 {
                renderer.begin(&dab, distance, &preset, &mut context);
            } else {
                renderer.extend(&dab, distance, &preset, &mut context);
            }
            distance += 4.0;
        }

        let mut end = make_dab(230.0, 64.0, base_angle);
        end.texture_strength = texture_strength;
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: 256.0,
            canvas_height: 128.0,
            alpha_lock: false,
            selection: Some(&selection),
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: 210.0,
        };
        renderer.extend(&end, 210.0, &preset, &mut context);
        renderer.finish(&end, 210.0, &preset, &mut context);

        (grid, ledger)
    }
    fn render_straight_over_base(step: f64, viscosity: f64) -> SparseTileGrid {
        let mut preset = BrushPresetEngine::new().get_preset("flat-oil-impasto");
        let base_angle = preset.angle_deg.to_radians();
        let oil = preset.oil_params.as_mut().unwrap();
        oil.paint_depletion = 0.0;
        oil.viscosity = viscosity;
        let mut base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        for y in 0..128 {
            for x in 0..256 {
                base_grid.write_pixel(
                    x as f64,
                    y as f64,
                    ColorRGBA::new(
                        35 + (x % 80) as u8,
                        70 + (y % 90) as u8,
                        145 + ((x + y) % 60) as u8,
                        255,
                    ),
                );
            }
        }
        let mut grid = base_grid.clone_cow();
        let mut ledger = StrokeInkLedger::new();
        let selection = SelectionMask::new();
        let mut renderer = OilSweptStrokeRenderer::new();
        let mut distance = 0.0;
        while distance <= 210.0 {
            let mut dab = make_dab(20.0 + distance, 64.0, base_angle);
            dab.texture_strength = 0.0;
            let mut context = MaterialRenderContext {
                grid: &mut grid,
                canvas_width: 256.0,
                canvas_height: 128.0,
                alpha_lock: false,
                selection: Some(&selection),
                ledger: Some(&mut ledger),
                scratch_grid: None,
                base_grid: Some(&base_grid),
                paper_color: None,
                stroke_distance_px: distance,
            };
            if distance == 0.0 {
                renderer.begin(&dab, distance, &preset, &mut context);
            } else {
                renderer.extend(&dab, distance, &preset, &mut context);
            }
            distance += step;
        }
        let mut end = make_dab(230.0, 64.0, base_angle);
        end.texture_strength = 0.0;
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: 256.0,
            canvas_height: 128.0,
            alpha_lock: false,
            selection: Some(&selection),
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: 210.0,
        };
        renderer.extend(&end, 210.0, &preset, &mut context);
        renderer.finish(&end, 210.0, &preset, &mut context);
        renderer.end();
        grid
    }
    #[test]
    fn wet_pickup_reads_the_pre_stroke_layer_independent_of_pose_sampling() {
        let coarse = render_straight_over_base(10.0, 0.75);
        let fine = render_straight_over_base(2.0, 0.75);
        for tile_y in 0..1 {
            for tile_x in 0..2 {
                let coarse_bytes = coarse.get_tile(tile_x, tile_y).unwrap().view();
                let fine_bytes = fine.get_tile(tile_x, tile_y).unwrap().view();
                let first_difference = coarse_bytes
                    .iter()
                    .zip(fine_bytes.iter())
                    .position(|(left, right)| left != right);
                if let Some(index) = first_difference {
                    let pixel_index = index / 4;
                    let local_x = pixel_index % TILE_SIZE;
                    let local_y = pixel_index / TILE_SIZE;
                    panic!(
                        "wet pickup differs at tile=({},{}), pixel=({},{}), channel={}, coarse={:?}, fine={:?}",
                        tile_x,
                        tile_y,
                        local_x,
                        local_y,
                        index % 4,
                        &coarse_bytes[index.saturating_sub(4)..(index + 8).min(coarse_bytes.len())],
                        &fine_bytes[index.saturating_sub(4)..(index + 8).min(fine_bytes.len())]
                    );
                }
            }
        }
    }
    #[test]
    fn recommended_pose_spacing_scales_with_brush_size_and_spacing_ratio() {
        assert!(
            (OilSweptStrokeRenderer::recommended_pose_spacing_px(36.0, 0.08) - 8.0).abs() < 1e-9
        );
        assert!(
            (OilSweptStrokeRenderer::recommended_pose_spacing_px(36.0, 0.04) - 4.0).abs() < 1e-9
        );
        assert!(
            (OilSweptStrokeRenderer::recommended_pose_spacing_px(12.0, 0.08) - (8.0 / 3.0)).abs()
                < 1e-9
        );
        assert!(
            (OilSweptStrokeRenderer::recommended_pose_spacing_px(72.0, 0.08) - 16.0).abs() < 1e-9
        );
        assert_eq!(
            OilSweptStrokeRenderer::recommended_pose_spacing_px(1.0, 0.0),
            2.5
        );
        assert_eq!(
            OilSweptStrokeRenderer::recommended_pose_spacing_px(400.0, 1.0),
            18.0
        );
    }
    #[test]
    fn bristle_filament_phase_is_deterministic_and_continuous_over_stroke_distance() {
        let first = bristle_filament_profile(0.15, 32.0, 12, 0.75);
        let repeated = bristle_filament_profile(0.15, 32.0, 12, 0.75);
        let advanced = bristle_filament_profile(0.15, 33.0, 12, 0.75);
        let neighboring_bundle = bristle_filament_profile(0.35, 32.0, 12, 0.75);
        assert_eq!(
            first, repeated,
            "filament coordinates must be deterministic"
        );
        assert!(
            (first.0 - advanced.0).abs() < 0.5,
            "one pixel of stroke travel must not restart the bristle phase"
        );
        assert!(
            (first.0 - neighboring_bundle.0).abs() > 0.1,
            "adjacent filament bundles must not share a perfectly identical phase"
        );
        assert!(
            (0.75..=1.0).contains(&first.1),
            "filament gain must remain bounded"
        );
    }
    #[test]
    fn swept_texture_strength_changes_the_deposited_surface() {
        let (smooth, _) = render_straight_material(0.0, 0.75);
        let (textured, _) = render_straight_material(0.85, 0.75);
        let smooth_bytes = smooth.get_tile(0, 0).unwrap().view();
        let textured_bytes = textured.get_tile(0, 0).unwrap().view();
        assert_ne!(
            smooth_bytes, textured_bytes,
            "paper grain strength must change the actual swept oil pixels"
        );
    }

    #[test]
    fn swept_viscosity_changes_relief_and_bristle_retention() {
        let (_, low_ledger) = render_straight_material(0.0, 0.0);
        let (_, high_ledger) = render_straight_material(0.0, 1.0);
        let low = low_ledger.get_plane(0, 0).unwrap();
        let high = high_ledger.get_plane(0, 0).unwrap();
        let start = 20usize;
        let end = 110usize;
        let y = 64usize;
        let mut low_sum = 0.0f64;
        let mut high_sum = 0.0f64;
        let mut samples = 0usize;
        for x in start..=end {
            let index = y * TILE_SIZE + x;
            low_sum += low.coverage[index] as f64;
            high_sum += high.coverage[index] as f64;
            samples += 1;
        }
        let low_mean = low_sum / samples as f64;
        let high_mean = high_sum / samples as f64;
        assert!(
            high_mean > low_mean + 0.005,
            "higher viscosity should retain a thicker impasto profile: low={low_mean}, high={high_mean}"
        );
    }

    #[test]
    fn viscosity_reduces_wet_pickup_from_the_pre_stroke_layer() {
        let low_viscosity = render_straight_over_base(4.0, 0.0);
        let high_viscosity = render_straight_over_base(4.0, 1.0);
        let low = low_viscosity.get_tile(0, 0).unwrap().view();
        let high = high_viscosity.get_tile(0, 0).unwrap().view();
        assert_ne!(
            low, high,
            "viscosity must modulate how much color the swept oil picks up"
        );
    }
    #[test]
    fn swept_tip_mask_also_masks_the_impasto_ledger() {
        let mut preset = BrushPresetEngine::new().get_preset("flat-oil-impasto");
        preset.follow_trajectory = false;
        let mut dab = make_dab(64.0, 64.0, 0.0);
        dab.roundness = 1.0;
        dab.tip_shape_id = Some("ink-splatter".to_string());
        dab.texture_strength = 0.0;

        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger = StrokeInkLedger::new();
        let selection = SelectionMask::new();
        let mut renderer = OilSweptStrokeRenderer::new();
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: 128.0,
            canvas_height: 128.0,
            alpha_lock: false,
            selection: Some(&selection),
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: 0.0,
        };
        renderer.begin(&dab, 0.0, &preset, &mut context);

        let masked_pixel = (48..80)
            .flat_map(|y| (48..80).map(move |x| (x, y)))
            .find(|(x, y)| {
                let dx = *x as f64 + 0.5 - dab.x;
                let dy = *y as f64 + 0.5 - dab.y;
                let normalized_distance = (dx * dx + dy * dy).sqrt() / dab.radius;
                normalized_distance < 0.85
                    && TipShapeEngine::sample_tip(
                        Some(&TipShapeId::InkSplatter),
                        dx / dab.radius,
                        dy / dab.radius,
                        dab.hardness,
                    ) <= 0.0
            })
            .expect("ink-splatter mask must contain a transparent region inside the swept cap");

        let (x, y) = masked_pixel;
        let tile_x = x as i32 / TILE_SIZE as i32;
        let tile_y = y as i32 / TILE_SIZE as i32;
        let local_x = x % TILE_SIZE;
        let local_y = y % TILE_SIZE;
        let pixel_index = local_y * TILE_SIZE + local_x;
        let height = ledger
            .get_plane(tile_x, tile_y)
            .map(|plane| plane.coverage[pixel_index])
            .unwrap_or(0.0);
        assert_eq!(
            height, 0.0,
            "pixels excluded by the tip mask must not retain invisible impasto volume"
        );
        assert_eq!(
            grid.read_pixel(x as f64, y as f64).a,
            0,
            "pixels excluded by the tip mask must remain transparent"
        );
        assert!(
            grid.read_pixel(64.0, 64.0).a > 0,
            "the center of the ink-splatter mask must still deposit paint"
        );
    }
    #[test]
    fn swept_tip_mask_scales_impasto_height_with_partial_coverage() {
        let mut preset = BrushPresetEngine::new().get_preset("flat-oil-impasto");
        preset.follow_trajectory = false;
        let mut control_dab = make_dab(64.0, 64.0, 0.0);
        control_dab.roundness = 1.0;
        control_dab.texture_strength = 0.0;
        let mut masked_dab = control_dab.clone();
        masked_dab.tip_shape_id = Some("ink-splatter".to_string());

        let render_cap = |dab: &DabInstance| {
            let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
            let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
            let mut ledger = StrokeInkLedger::new();
            let selection = SelectionMask::new();
            let mut renderer = OilSweptStrokeRenderer::new();
            let mut context = MaterialRenderContext {
                grid: &mut grid,
                canvas_width: 128.0,
                canvas_height: 128.0,
                alpha_lock: false,
                selection: Some(&selection),
                ledger: Some(&mut ledger),
                scratch_grid: None,
                base_grid: Some(&base_grid),
                paper_color: None,
                stroke_distance_px: 0.0,
            };
            renderer.begin(dab, 0.0, &preset, &mut context);
            (grid, ledger)
        };

        let (control_grid, control_ledger) = render_cap(&control_dab);
        let (masked_grid, masked_ledger) = render_cap(&masked_dab);

        let sample = (48..80)
            .flat_map(|y| (48..80).map(move |x| (x, y)))
            .find_map(|(x, y)| {
                let dx = x as f64 + 0.5 - masked_dab.x;
                let dy = y as f64 + 0.5 - masked_dab.y;
                let normalized_distance = (dx * dx + dy * dy).sqrt() / masked_dab.radius;
                let tip_factor = TipShapeEngine::sample_tip(
                    Some(&TipShapeId::InkSplatter),
                    dx / masked_dab.radius,
                    dy / masked_dab.radius,
                    masked_dab.hardness,
                );
                if normalized_distance < 0.75 && (0.15..0.85).contains(&tip_factor) {
                    Some((x, y, tip_factor))
                } else {
                    None
                }
            })
            .expect("ink-splatter mask must contain a partially covered pixel inside the cap");

        let (x, y, tip_factor) = sample;
        let tile_x = x as i32 / TILE_SIZE as i32;
        let tile_y = y as i32 / TILE_SIZE as i32;
        let local_x = x % TILE_SIZE;
        let local_y = y % TILE_SIZE;
        let pixel_index = local_y * TILE_SIZE + local_x;
        let control_height = control_ledger
            .get_plane(tile_x, tile_y)
            .map(|plane| plane.coverage[pixel_index] as f64)
            .unwrap_or(0.0);
        let masked_height = masked_ledger
            .get_plane(tile_x, tile_y)
            .map(|plane| plane.coverage[pixel_index] as f64)
            .unwrap_or(0.0);

        assert!(control_height > 0.002);
        assert!(masked_grid.read_pixel(x as f64, y as f64).a > 0);
        let observed_ratio = masked_height / control_height;
        assert!(
            (observed_ratio - tip_factor).abs() < 0.02,
            "impasto height must follow partial tip coverage: expected={tip_factor:.4}, observed={observed_ratio:.4}, control={control_height:.4}, masked={masked_height:.4}"
        );
        assert!(control_grid.read_pixel(64.0, 64.0).a > 0);
    }
    #[test]
    fn swept_alpha_lock_and_selection_preserve_unselected_and_transparent_pixels() {
        let mut preset = BrushPresetEngine::new().get_preset("flat-oil-impasto");
        preset.oil_params.as_mut().unwrap().paint_depletion = 0.0;
        let mut base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        for y in 0..128 {
            for x in 0..256 {
                base_grid.write_pixel(x as f64, y as f64, ColorRGBA::new(70, 110, 160, 255));
            }
        }
        // A transparent hole and a partially transparent pixel verify per-pixel alpha lock.
        base_grid.write_pixel(40.0, 64.0, ColorRGBA::new(0, 0, 0, 0));
        base_grid.write_pixel(60.0, 64.0, ColorRGBA::new(70, 110, 160, 128));
        let mut grid = base_grid.clone_cow();
        let mut ledger = StrokeInkLedger::new();
        let mut selection = SelectionMask::new();
        selection.set_rect_selection(Some(Rect::new(20.0, 40.0, 80.0, 50.0)), 256.0, 128.0);
        let mut renderer = OilSweptStrokeRenderer::new();
        let base_angle = preset.angle_deg.to_radians();

        let mut start = make_dab(20.0, 64.0, base_angle);
        start.texture_strength = 0.0;
        let mut begin_context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: 256.0,
            canvas_height: 128.0,
            alpha_lock: true,
            selection: Some(&selection),
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: 0.0,
        };
        renderer.begin(&start, 0.0, &preset, &mut begin_context);

        let mut end = make_dab(140.0, 64.0, base_angle);
        end.texture_strength = 0.0;
        let mut extend_context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: 256.0,
            canvas_height: 128.0,
            alpha_lock: true,
            selection: Some(&selection),
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: 120.0,
        };
        renderer.extend(&end, 120.0, &preset, &mut extend_context);
        renderer.finish_last(&preset, &mut extend_context);

        let painted_selected = grid.read_pixel(80.0, 64.0);
        let preserved_transparent = grid.read_pixel(40.0, 64.0);
        let preserved_partial_alpha = grid.read_pixel(60.0, 64.0);
        let preserved_outside_selection = grid.read_pixel(110.0, 64.0);
        let preserved_outside_vertical_selection = grid.read_pixel(80.0, 100.0);
        let base_selected = base_grid.read_pixel(80.0, 64.0);
        let base_outside = base_grid.read_pixel(110.0, 64.0);

        assert_eq!(
            painted_selected.a, 255,
            "alpha lock must retain existing alpha"
        );
        assert_ne!(
            (painted_selected.r, painted_selected.g, painted_selected.b),
            (base_selected.r, base_selected.g, base_selected.b),
            "selected opaque pixels inside the selection should receive paint"
        );
        assert_eq!(
            preserved_transparent.a, 0,
            "alpha lock must not paint transparent pixels in an existing tile"
        );
        let base_partial_alpha = base_grid.read_pixel(60.0, 64.0);
        assert_eq!(
            preserved_partial_alpha.a, base_partial_alpha.a,
            "alpha lock must preserve partially transparent alpha exactly"
        );
        assert_ne!(
            (
                preserved_partial_alpha.r,
                preserved_partial_alpha.g,
                preserved_partial_alpha.b
            ),
            (
                base_partial_alpha.r,
                base_partial_alpha.g,
                base_partial_alpha.b
            ),
            "partially transparent selected pixels must still receive color"
        );
        assert_eq!(
            (
                preserved_outside_selection.r,
                preserved_outside_selection.g,
                preserved_outside_selection.b,
                preserved_outside_selection.a
            ),
            (
                base_outside.r,
                base_outside.g,
                base_outside.b,
                base_outside.a
            ),
            "pixels outside the rectangular selection must remain unchanged"
        );
        let base_vertical = base_grid.read_pixel(80.0, 100.0);
        assert_eq!(
            (
                preserved_outside_vertical_selection.r,
                preserved_outside_vertical_selection.g,
                preserved_outside_vertical_selection.b,
                preserved_outside_vertical_selection.a
            ),
            (
                base_vertical.r,
                base_vertical.g,
                base_vertical.b,
                base_vertical.a
            ),
            "pixels outside the selection's vertical bounds must remain unchanged"
        );
        assert!(
            !renderer.is_active(),
            "finish_last must close the stroke session"
        );
    }

    #[test]
    fn finish_last_draws_one_terminal_cap_and_releases_state() {
        let preset = BrushPresetEngine::new().get_preset("flat-oil-impasto");
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger = StrokeInkLedger::new();
        let selection = SelectionMask::new();
        let mut renderer = OilSweptStrokeRenderer::new();
        let angle = preset.angle_deg.to_radians();
        let start = make_dab(24.0, 64.0, angle);
        {
            let mut context = MaterialRenderContext {
                grid: &mut grid,
                canvas_width: 160.0,
                canvas_height: 128.0,
                alpha_lock: false,
                selection: Some(&selection),
                ledger: Some(&mut ledger),
                scratch_grid: None,
                base_grid: Some(&base_grid),
                paper_color: None,
                stroke_distance_px: 0.0,
            };
            renderer.begin(&start, 0.0, &preset, &mut context);
        }
        let middle = make_dab(80.0, 64.0, angle);
        {
            let mut context = MaterialRenderContext {
                grid: &mut grid,
                canvas_width: 160.0,
                canvas_height: 128.0,
                alpha_lock: false,
                selection: Some(&selection),
                ledger: Some(&mut ledger),
                scratch_grid: None,
                base_grid: Some(&base_grid),
                paper_color: None,
                stroke_distance_px: 56.0,
            };
            renderer.extend(&middle, 56.0, &preset, &mut context);
            let damage = renderer.finish_last(&preset, &mut context);
            assert!(damage.is_some(), "pen-up should render the terminal cap");
        }
        assert!(!renderer.is_active());
        assert_eq!(renderer.segments_rendered(), 0);
        assert!(
            grid.read_pixel(80.0, 64.0).a > 0,
            "terminal pose must remain painted after session cleanup"
        );
        assert!(
            renderer.metrics().deposited_pixels > 0,
            "finished render metrics should remain available for diagnostics"
        );
    }
    #[test]
    fn pen_down_renders_an_oriented_brush_cap_not_a_bounding_box() {
        let preset = BrushPresetEngine::new().get_preset("flat-oil-impasto");
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger = StrokeInkLedger::new();
        let selection = SelectionMask::new();
        let mut renderer = OilSweptStrokeRenderer::new();
        let mut dab = make_dab(64.0, 64.0, preset.angle_deg.to_radians());
        dab.texture_strength = 0.0;
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: 128.0,
            canvas_height: 128.0,
            alpha_lock: false,
            selection: Some(&selection),
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: 0.0,
        };

        renderer.begin(&dab, 0.0, &preset, &mut context);

        let center = grid.read_pixel(64.0, 64.0);
        let side = grid.read_pixel(74.0, 64.0);
        let diagonal_corner = grid.read_pixel(74.0, 74.0);
        assert!(center.a > 200, "pen-down cap must paint its center");
        assert!(
            side.a > 0,
            "pen-down cap must preserve its oriented support"
        );
        assert_eq!(
            diagonal_corner.a, 0,
            "a zero-length segment must not fill the entire rectangular raster bounds"
        );
    }
    #[test]
    fn end_resets_the_material_session() {
        let mut renderer = OilSweptStrokeRenderer::new();
        assert!(!renderer.is_active());
        let preset = BrushPresetEngine::new().get_preset("flat-oil-impasto");
        let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
        let mut ledger = StrokeInkLedger::new();
        let selection = SelectionMask::new();
        let dab = make_dab(64.0, 64.0, 0.0);
        {
            let mut context = MaterialRenderContext {
                grid: &mut grid,
                canvas_width: 128.0,
                canvas_height: 128.0,
                alpha_lock: false,
                selection: Some(&selection),
                ledger: Some(&mut ledger),
                scratch_grid: None,
                base_grid: Some(&base_grid),
                paper_color: None,
                stroke_distance_px: 0.0,
            };
            renderer.begin(&dab, 0.0, &preset, &mut context);
        }
        assert!(renderer.is_active());
        renderer.end();
        assert!(!renderer.is_active());
        assert_eq!(renderer.segments_rendered(), 0);
    }
}
