//! ARCcC Pillar 1 - Core Level 4: Stroke Engine
//! Pointer sample smoothing (stabilizer), velocity calculation, and distance-based dab emission.
//! Law 1: The stroke is sacred. Law 10: Determinism (no wall-clock drift in physics).

use crate::math::{angle_between_2d, distance_2d, evaluate_centripetal_spline};
use crate::utils::{clamp, lerp, PointerSample};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PressureCalibrationSpec {
    pub floor: f64,   // 0.0 .. 0.5 (deadzone)
    pub ceiling: f64, // 0.1 .. 1.0 (max pressure)
    pub gamma: f64,   // 0.1 .. 5.0 (curve)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PressureSummary {
    pub count: usize,
    pub peak: f64,
    pub habitual: f64, // p95 of non-deadzone samples
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PressureCalibration {
    pub floor: f64,
    pub ceiling: f64,
    pub gamma: f64,
}

impl Default for PressureCalibration {
    fn default() -> Self {
        Self::new(0.0, 1.0, 1.0)
    }
}

impl PressureCalibration {
    pub fn new(floor: f64, ceiling: f64, gamma: f64) -> Self {
        Self {
            floor: clamp(floor, 0.0, 0.5),
            ceiling: ceiling.clamp(0.1, 1.0),
            gamma: clamp(gamma, 0.1, 5.0),
        }
    }

    #[inline(always)]
    pub fn is_identity(&self) -> bool {
        self.floor == 0.0 && self.ceiling == 1.0 && self.gamma == 1.0
    }

    #[inline(always)]
    pub fn apply(&self, raw: f64) -> f64 {
        if self.is_identity() {
            return raw.clamp(0.0, 1.0);
        }
        let lo = clamp(self.floor, 0.0, 0.98);
        let hi = clamp(self.ceiling, lo + 0.01, 1.0);
        let unit = clamp((raw - lo) / (hi - lo), 0.0, 1.0);
        let g = clamp(self.gamma, 0.1, 5.0);
        if g == 1.0 {
            unit
        } else {
            unit.powf(g)
        }
    }

    pub fn to_spec(&self) -> PressureCalibrationSpec {
        PressureCalibrationSpec {
            floor: self.floor,
            ceiling: self.ceiling,
            gamma: self.gamma,
        }
    }
}

pub fn summarize_pressures(samples: &[f64]) -> Option<PressureSummary> {
    let mut measured: Vec<f64> = samples.iter().copied().filter(|&p| p > 0.01).collect();
    if measured.is_empty() {
        return None;
    }
    measured.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let peak = *measured.last().unwrap();
    let idx95 = (measured.len() - 1).min(((measured.len() as f64) * 0.95).floor() as usize);
    let habitual = measured[idx95];
    Some(PressureSummary {
        count: measured.len(),
        peak,
        habitual,
    })
}

pub fn suggest_calibration_from_samples(samples: &[f64]) -> Option<PressureCalibration> {
    let summary = summarize_pressures(samples)?;
    if summary.count < 30 {
        return None;
    }
    if summary.habitual >= 0.9 {
        return Some(PressureCalibration::new(0.0, 1.0, 1.0));
    }
    let ceiling = clamp((summary.habitual * 100.0).round() / 100.0, 0.15, 0.95);
    Some(PressureCalibration::new(0.0, ceiling, 1.0))
}

#[derive(Debug, Clone)]
pub struct StabilizerState {
    pub smoothed_sample: Option<PointerSample>,
    pub residual_distance: f64,
    pub raw_history: Vec<PointerSample>,
    pub knot_history: Vec<PointerSample>,
    pub last_pushed_raw: Option<PointerSample>,
    pub last_timestamp_ms: Option<f64>,
}

impl Default for StabilizerState {
    fn default() -> Self {
        Self::new()
    }
}

impl StabilizerState {
    pub fn new() -> Self {
        Self {
            smoothed_sample: None,
            residual_distance: 0.0,
            raw_history: Vec::new(),
            knot_history: Vec::new(),
            last_pushed_raw: None,
            last_timestamp_ms: None,
        }
    }
}

pub struct StrokeEngine;

impl StrokeEngine {
    pub fn create_state() -> StabilizerState {
        StabilizerState::new()
    }

    /// Returns cumulative distance along the emitted, stabilized path.
    /// Distances are measured in document pixels and are independent of event timestamps.
    pub fn cumulative_path_distances(
        previous: Option<PointerSample>,
        initial_distance_px: f64,
        samples: &[PointerSample],
    ) -> Vec<f64> {
        let mut previous = previous;
        let mut travelled = if initial_distance_px.is_finite() {
            initial_distance_px.max(0.0)
        } else {
            0.0
        };
        let mut distances = Vec::with_capacity(samples.len());

        for sample in samples {
            if let Some(last) = previous {
                let segment = (sample.x - last.x).hypot(sample.y - last.y);
                if segment.is_finite() {
                    travelled += segment;
                }
            }
            distances.push(travelled);
            previous = Some(*sample);
        }

        distances
    }

    /// Returns cumulative distances for samples emitted at fixed arc-length spacing.
    /// The initial dab at stroke distance zero has already been rendered by begin_stroke.
    pub fn cumulative_spaced_path_distances(
        initial_distance_px: f64,
        step_distance_px: f64,
        sample_count: usize,
    ) -> Vec<f64> {
        let mut travelled = if initial_distance_px.is_finite() {
            initial_distance_px.max(0.0)
        } else {
            0.0
        };
        let step = if step_distance_px.is_finite() {
            step_distance_px.max(0.35)
        } else {
            0.35
        };
        let mut distances = Vec::with_capacity(sample_count);

        for _ in 0..sample_count {
            let next = travelled + step;
            travelled = if next.is_finite() { next } else { f64::MAX };
            distances.push(travelled);
        }

        distances
    }

    pub fn stabilize_sample(
        state: &mut StabilizerState,
        raw: PointerSample,
        stabilizer_strength: f64,
    ) -> PointerSample {
        state.raw_history.push(raw);

        if state.smoothed_sample.is_none() || stabilizer_strength <= 0.01 {
            state.smoothed_sample = Some(raw);
            state.last_pushed_raw = Some(raw);
            state.last_timestamp_ms = Some(raw.timestamp_ms);
            return raw;
        }

        // Subpixel micro-jitter suppression (< 0.20px)
        if let Some(last) = state.last_pushed_raw {
            let dist = (raw.x - last.x).hypot(raw.y - last.y);
            let dp = (raw.pressure - last.pressure).abs();
            if dist < 0.20 && dp < 0.01 {
                return state.smoothed_sample.unwrap();
            }
        }
        state.last_pushed_raw = Some(raw);

        let prev = state.smoothed_sample.unwrap();
        let prev_time = state.last_timestamp_ms.unwrap_or(raw.timestamp_ms - 16.0);
        let dt_ms = clamp(raw.timestamp_ms - prev_time, 1.0, 100.0);
        state.last_timestamp_ms = Some(raw.timestamp_ms);
        let dt_sec = dt_ms / 1000.0;

        let s_norm = clamp(stabilizer_strength, 0.0, 1.0);
        let tau = 0.015 + 0.835 * s_norm.powf(2.2);

        let alpha = clamp(1.0 - (-dt_sec / tau).exp(), 0.01, 1.0);
        // Stylus pressure decoupling: rapid responsiveness (tau_p = 8ms).
        // When pressure drops (easing off / liftoff), respond immediately (alpha_p >= 0.85)
        // to avoid artificial delay at stroke termination.
        let alpha_p = if raw.pressure < prev.pressure {
            clamp(1.0 - (-dt_sec / 0.005).exp(), 0.85, 1.0)
        } else {
            clamp(1.0 - (-dt_sec / 0.010).exp(), 0.45, 1.0)
        };

        let next = PointerSample {
            x: lerp(prev.x, raw.x, alpha),
            y: lerp(prev.y, raw.y, alpha),
            pressure: lerp(prev.pressure, raw.pressure, alpha_p),
            tilt_x: lerp(prev.tilt_x, raw.tilt_x, alpha),
            tilt_y: lerp(prev.tilt_y, raw.tilt_y, alpha),
            timestamp_ms: raw.timestamp_ms,
        };
        state.smoothed_sample = Some(next);
        next
    }

    pub fn catchup_sample(
        state: &mut StabilizerState,
        target_raw: &PointerSample,
        current_time_ms: f64,
        stabilizer_strength: f64,
    ) -> PointerSample {
        if state.smoothed_sample.is_none() || stabilizer_strength <= 0.01 {
            let next = PointerSample {
                x: target_raw.x,
                y: target_raw.y,
                pressure: target_raw.pressure,
                tilt_x: target_raw.tilt_x,
                tilt_y: target_raw.tilt_y,
                timestamp_ms: current_time_ms,
            };
            state.smoothed_sample = Some(next);
            state.last_timestamp_ms = Some(current_time_ms);
            return next;
        }

        let prev = state.smoothed_sample.unwrap();
        let prev_time = state.last_timestamp_ms.unwrap_or(current_time_ms - 16.0);
        let dt_ms = clamp(current_time_ms - prev_time, 1.0, 50.0);
        state.last_timestamp_ms = Some(current_time_ms);
        let dt_sec = dt_ms / 1000.0;

        let s_norm = clamp(stabilizer_strength, 0.0, 1.0);
        let tau = (0.04f64).max((0.025 + 1.175 * s_norm.powf(1.8)) * 0.4);
        let alpha = clamp(1.0 - (-dt_sec / tau).exp(), 0.05, 1.0);
        let alpha_p = if target_raw.pressure < prev.pressure {
            clamp(1.0 - (-dt_sec / 0.005).exp(), 0.85, 1.0)
        } else {
            clamp(1.0 - (-dt_sec / 0.010).exp(), 0.45, 1.0)
        };

        let next = PointerSample {
            x: lerp(prev.x, target_raw.x, alpha),
            y: lerp(prev.y, target_raw.y, alpha),
            pressure: lerp(prev.pressure, target_raw.pressure, alpha_p),
            tilt_x: lerp(prev.tilt_x, target_raw.tilt_x, alpha),
            tilt_y: lerp(prev.tilt_y, target_raw.tilt_y, alpha),
            timestamp_ms: current_time_ms,
        };
        state.smoothed_sample = Some(next);
        next
    }

    pub fn flush_lookahead_remaining(
        state: &mut StabilizerState,
        step_distance_px: f64,
    ) -> (Vec<PointerSample>, Vec<f64>) {
        let n = state.knot_history.len();
        if n < 2 {
            return (Vec::new(), Vec::new());
        }

        let safe_step = step_distance_px.max(0.35);
        let p1 = state.knot_history[n - 2];
        let p2 = state.knot_history[n - 1];
        let p0 = if n >= 3 {
            state.knot_history[n - 3]
        } else {
            PointerSample {
                x: 2.0 * p1.x - p2.x,
                y: 2.0 * p1.y - p2.y,
                pressure: p1.pressure,
                tilt_x: p1.tilt_x,
                tilt_y: p1.tilt_y,
                timestamp_ms: p1.timestamp_ms,
            }
        };
        let p3 = PointerSample {
            x: 2.0 * p2.x - p1.x,
            y: 2.0 * p2.y - p1.y,
            pressure: p2.pressure,
            tilt_x: p2.tilt_x,
            tilt_y: p2.tilt_y,
            timestamp_ms: p2.timestamp_ms,
        };

        Self::emit_segment_samples(p0, p1, p2, p3, safe_step, state)
    }

    pub fn emit_segment_samples(
        p0: PointerSample,
        p1: PointerSample,
        p2: PointerSample,
        p3: PointerSample,
        safe_step: f64,
        state: &mut StabilizerState,
    ) -> (Vec<PointerSample>, Vec<f64>) {
        const SUBDIVS: usize = 8;
        let mut arc_points = Vec::with_capacity(SUBDIVS + 1);
        arc_points.push(p1);
        let mut cum_dist = Vec::with_capacity(SUBDIVS + 1);
        cum_dist.push(0.0);
        let mut arc_length = 0.0;

        for k in 1..=SUBDIVS {
            let u = (k as f64) / (SUBDIVS as f64);
            let q = if k == SUBDIVS {
                crate::utils::Point2D::new(p2.x, p2.y)
            } else {
                evaluate_centripetal_spline(
                    crate::utils::Point2D::new(p0.x, p0.y),
                    crate::utils::Point2D::new(p1.x, p1.y),
                    crate::utils::Point2D::new(p2.x, p2.y),
                    crate::utils::Point2D::new(p3.x, p3.y),
                    u,
                )
            };
            let pt = PointerSample {
                x: q.x,
                y: q.y,
                pressure: lerp(p1.pressure, p2.pressure, u),
                tilt_x: lerp(p1.tilt_x, p2.tilt_x, u),
                tilt_y: lerp(p1.tilt_y, p2.tilt_y, u),
                timestamp_ms: lerp(p1.timestamp_ms, p2.timestamp_ms, u),
            };
            let chord = distance_2d(
                crate::utils::Point2D::new(arc_points[k - 1].x, arc_points[k - 1].y),
                crate::utils::Point2D::new(pt.x, pt.y),
            );
            arc_length += chord;
            arc_points.push(pt);
            cum_dist.push(arc_length);
        }

        if arc_length < 0.001 {
            return (Vec::new(), Vec::new());
        }

        let distance_to_u = |dist: f64| -> f64 {
            if dist <= 0.0 {
                return 0.0;
            }
            if dist >= arc_length {
                return 1.0;
            }
            for k in 1..=SUBDIVS {
                if dist <= cum_dist[k] {
                    let seg_span = cum_dist[k] - cum_dist[k - 1];
                    let local_frac = if seg_span > 1e-5 {
                        (dist - cum_dist[k - 1]) / seg_span
                    } else {
                        0.0
                    };
                    return ((k - 1) as f64 + local_frac) / (SUBDIVS as f64);
                }
            }
            1.0
        };

        let mut samples = Vec::new();
        let mut angles = Vec::new();
        let mut dist = safe_step - state.residual_distance;

        let pt0 = crate::utils::Point2D::new(p0.x, p0.y);
        let pt1 = crate::utils::Point2D::new(p1.x, p1.y);
        let pt2 = crate::utils::Point2D::new(p2.x, p2.y);
        let pt3 = crate::utils::Point2D::new(p3.x, p3.y);

        while dist <= arc_length {
            let u = distance_to_u(dist);
            let pos = evaluate_centripetal_spline(pt0, pt1, pt2, pt3, u);

            let u_next = (u + 0.02).min(1.0);
            let u_prev = (u - 0.02).max(0.0);
            let pos_next = evaluate_centripetal_spline(pt0, pt1, pt2, pt3, u_next);
            let pos_prev = evaluate_centripetal_spline(pt0, pt1, pt2, pt3, u_prev);
            let angle = angle_between_2d(pos_prev, pos_next);

            samples.push(PointerSample {
                x: pos.x,
                y: pos.y,
                pressure: lerp(p1.pressure, p2.pressure, u),
                tilt_x: lerp(p1.tilt_x, p2.tilt_x, u),
                tilt_y: lerp(p1.tilt_y, p2.tilt_y, u),
                timestamp_ms: lerp(p1.timestamp_ms, p2.timestamp_ms, u),
            });
            angles.push(angle);
            dist += safe_step;
        }

        state.residual_distance = arc_length - (dist - safe_step);
        (samples, angles)
    }

    pub fn emit_spaced_samples(
        state: &mut StabilizerState,
        prev: Option<PointerSample>,
        curr: PointerSample,
        step_distance_px: f64,
        use_lookahead: bool,
    ) -> (Vec<PointerSample>, Vec<f64>) {
        let safe_step = step_distance_px.max(0.35);

        if !use_lookahead {
            let p1 = match prev {
                None => {
                    state.residual_distance = 0.0;
                    state.knot_history = vec![curr];
                    return (vec![curr], vec![0.0]);
                }
                Some(p) => p,
            };

            let seg_len = (curr.x - p1.x).hypot(curr.y - p1.y);
            if seg_len < 0.001 {
                return (Vec::new(), Vec::new());
            }

            if state.knot_history.is_empty() {
                state.knot_history.push(p1);
            }
            state.knot_history.push(curr);
            if state.knot_history.len() > 8 {
                state.knot_history.remove(0);
            }

            let n = state.knot_history.len();
            let p2 = curr;

            let p0 = if n >= 3 {
                state.knot_history[n - 3]
            } else {
                PointerSample {
                    x: p1.x - (p2.x - p1.x),
                    y: p1.y - (p2.y - p1.y),
                    pressure: p1.pressure,
                    tilt_x: p1.tilt_x,
                    tilt_y: p1.tilt_y,
                    timestamp_ms: p1.timestamp_ms,
                }
            };

            let dx1 = p1.x - p0.x;
            let dy1 = p1.y - p0.y;
            let dx2 = p2.x - p1.x;
            let dy2 = p2.y - p1.y;
            let a1 = dy1.atan2(dx1);
            let a2 = dy2.atan2(dx2);
            let mut d_theta = a2 - a1;
            while d_theta > PI {
                d_theta -= 2.0 * PI;
            }
            while d_theta < -PI {
                d_theta += 2.0 * PI;
            }
            d_theta = d_theta.clamp(-PI * 0.45, PI * 0.45);
            let a3 = a2 + d_theta;
            let len2 = dx2.hypot(dy2);

            let p3 = PointerSample {
                x: p2.x + len2 * a3.cos(),
                y: p2.y + len2 * a3.sin(),
                pressure: p2.pressure,
                tilt_x: p2.tilt_x,
                tilt_y: p2.tilt_y,
                timestamp_ms: p2.timestamp_ms,
            };

            return Self::emit_segment_samples(p0, p1, p2, p3, safe_step, state);
        }

        // 1-Knot Lookahead Mode
        if state.knot_history.is_empty() {
            state.residual_distance = 0.0;
            state.knot_history.push(curr);
            return (vec![curr], vec![0.0]);
        }

        let last_knot = *state.knot_history.last().unwrap();
        let d = (curr.x - last_knot.x).hypot(curr.y - last_knot.y);
        if d < 0.25 {
            return (Vec::new(), Vec::new());
        }

        state.knot_history.push(curr);
        if state.knot_history.len() > 32 {
            state.knot_history.remove(0);
        }

        let n = state.knot_history.len();
        if n < 3 {
            return (Vec::new(), Vec::new());
        }

        let p1 = state.knot_history[n - 3];
        let p2 = state.knot_history[n - 2];
        let p3 = state.knot_history[n - 1];
        let p0 = if n >= 4 {
            state.knot_history[n - 4]
        } else {
            PointerSample {
                x: 2.0 * p1.x - p2.x,
                y: 2.0 * p1.y - p2.y,
                pressure: p1.pressure,
                tilt_x: p1.tilt_x,
                tilt_y: p1.tilt_y,
                timestamp_ms: p1.timestamp_ms,
            }
        };

        Self::emit_segment_samples(p0, p1, p2, p3, safe_step, state)
    }

    pub fn drain_stabilizer(
        state: &mut StabilizerState,
        step_distance_px: f64,
        mode: &str,
    ) -> Vec<PointerSample> {
        if state.smoothed_sample.is_none() || state.raw_history.is_empty() {
            return Vec::new();
        }

        if mode == "natural" || mode == "none" {
            return Vec::new();
        }

        let smoothed = state.smoothed_sample.unwrap();
        let safe_step = step_distance_px.max(0.30);

        if mode == "curved" {
            let knots = &state.knot_history;
            if knots.len() < 2 {
                return Vec::new();
            }

            let p_curr = smoothed;
            let p_prev = knots[knots.len() - 2];
            let dx1 = p_curr.x - p_prev.x;
            let dy1 = p_curr.y - p_prev.y;
            let len1 = dx1.hypot(dy1);
            if len1 < 0.001 {
                return Vec::new();
            }

            let theta1 = dy1.atan2(dx1);
            let mut d_theta = 0.0;
            if knots.len() >= 3 {
                let p_older = knots[knots.len() - 3];
                let theta0 = (p_prev.y - p_older.y).atan2(p_prev.x - p_older.x);
                let mut dt = theta1 - theta0;
                while dt > PI {
                    dt -= 2.0 * PI;
                }
                while dt < -PI {
                    dt += 2.0 * PI;
                }
                d_theta = dt.clamp(-PI * 0.35, PI * 0.35);
            }

            let total_dist = (len1 * 3.5).clamp(12.0, 100.0);
            let steps_count = ((total_dist / safe_step).ceil() as usize).clamp(2, 300);
            let mut samples = Vec::with_capacity(steps_count);

            let mut cur_x = p_curr.x;
            let mut cur_y = p_curr.y;
            let start_p = p_curr.pressure;

            for i in 1..=steps_count {
                let t = (i as f64) / (steps_count as f64);
                let angle = theta1 + d_theta * t * (1.0 - t * 0.5);
                cur_x += safe_step * angle.cos();
                cur_y += safe_step * angle.sin();
                let p = (start_p * (1.0 - t).powi(2)).max(0.0);

                samples.push(PointerSample {
                    x: cur_x,
                    y: cur_y,
                    pressure: p,
                    tilt_x: p_curr.tilt_x,
                    tilt_y: p_curr.tilt_y,
                    timestamp_ms: p_curr.timestamp_ms + (i as f64) * 2.0,
                });
            }
            return samples;
        }

        // Direct chord fallback
        let target = *state.raw_history.last().unwrap();
        let total_dist = (target.x - smoothed.x).hypot(target.y - smoothed.y);
        if total_dist <= safe_step {
            return Vec::new();
        }

        let steps_count = ((total_dist / safe_step).floor() as usize).min(60);
        let mut samples = Vec::with_capacity(steps_count);
        for i in 1..=steps_count {
            let t = (i as f64) / ((steps_count + 1) as f64);
            samples.push(PointerSample {
                x: lerp(smoothed.x, target.x, t),
                y: lerp(smoothed.y, target.y, t),
                pressure: lerp(smoothed.pressure, target.pressure, t),
                tilt_x: lerp(smoothed.tilt_x, target.tilt_x, t),
                tilt_y: lerp(smoothed.tilt_y, target.tilt_y, t),
                timestamp_ms: smoothed.timestamp_ms + (i as f64) * 4.0,
            });
        }
        samples
    }
}


#[cfg(test)]
mod path_distance_tests {
    use super::*;

    fn sample(x: f64, y: f64, timestamp_ms: f64) -> PointerSample {
        PointerSample {
            x,
            y,
            pressure: 1.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms,
        }
    }

    #[test]
    fn cumulative_distance_is_independent_of_sample_density_on_a_straight_path() {
        let previous = Some(sample(0.0, 0.0, 0.0));
        let sparse = StrokeEngine::cumulative_path_distances(
            previous,
            0.0,
            &[sample(10.0, 0.0, 50.0)],
        );
        let dense = StrokeEngine::cumulative_path_distances(
            previous,
            0.0,
            &[
                sample(2.5, 0.0, 1.0),
                sample(5.0, 0.0, 2.0),
                sample(7.5, 0.0, 3.0),
                sample(10.0, 0.0, 4.0),
            ],
        );

        assert_eq!(sparse, vec![10.0]);
        assert_eq!(dense, vec![2.5, 5.0, 7.5, 10.0]);
        assert_eq!(dense.last(), sparse.last());
    }

    #[test]
    fn cumulative_distance_tracks_the_stabilized_curve_not_the_endpoint_chord() {
        let distances = StrokeEngine::cumulative_path_distances(
            Some(sample(0.0, 0.0, 0.0)),
            0.0,
            &[sample(3.0, 4.0, 1.0), sample(3.0, 8.0, 2.0)],
        );

        assert_eq!(distances, vec![5.0, 9.0]);
    }

    #[test]
    fn cumulative_distance_continues_from_the_existing_session_total() {
        let distances = StrokeEngine::cumulative_path_distances(
            Some(sample(10.0, 10.0, 100.0)),
            37.5,
            &[sample(13.0, 14.0, 1.0), sample(16.0, 18.0, 2.0)],
        );

        assert_eq!(distances, vec![42.5, 47.5]);
    }
}
