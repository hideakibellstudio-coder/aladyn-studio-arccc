//! ARCcC Pillar 1 - Core Level 4: Native Stroke Engine
//! Pointer sample smoothing (stabilizer), velocity calculation, and distance-based dab emission.
//! Law 1: The stroke is sacred. Law 10: Determinism (no wall-clock drift in physics).

use crate::engine::math_engine::{angle_between_2d, distance_2d, interpolate_pointer_sample};
use crate::engine::types::{Point2D, PointerSample, clamp_f32, lerp_f32};

#[derive(Debug, Clone, Default)]
pub struct StabilizerState {
    pub smoothed_sample: Option<PointerSample>,
    pub residual_distance: f32,
    pub raw_history: Vec<PointerSample>,
}

pub struct StrokeEngine;

impl StrokeEngine {
    pub fn create_state() -> StabilizerState {
        StabilizerState::default()
    }

    /// Applies deterministic lazy-rope / EMA stabilization based on stabilizer_strength (0.0 .. 1.0).
    pub fn stabilize_sample(
        state: &mut StabilizerState,
        raw: PointerSample,
        stabilizer_strength: f32,
    ) -> PointerSample {
        state.raw_history.push(raw);
        if state.smoothed_sample.is_none() || stabilizer_strength <= 0.01 {
            state.smoothed_sample = Some(raw);
            return raw;
        }

        // Smoothing factor: higher stabilizer_strength -> stronger pull inertia
        let alpha = clamp_f32(1.0 - stabilizer_strength * 0.88, 0.08, 1.0);
        let prev = state.smoothed_sample.unwrap();
        let next = PointerSample {
            x: lerp_f32(prev.x, raw.x, alpha),
            y: lerp_f32(prev.y, raw.y, alpha),
            pressure: lerp_f32(prev.pressure, raw.pressure, alpha),
            tilt_x: lerp_f32(prev.tilt_x, raw.tilt_x, alpha),
            tilt_y: lerp_f32(prev.tilt_y, raw.tilt_y, alpha),
            timestamp_ms: raw.timestamp_ms,
        };
        state.smoothed_sample = Some(next);
        next
    }

    /// Walks along the segment from `prev` to `curr` and emits evenly spaced samples.
    pub fn emit_spaced_samples(
        state: &mut StabilizerState,
        prev: Option<PointerSample>,
        curr: PointerSample,
        step_distance_px: f32,
    ) -> (Vec<PointerSample>, Vec<f32>) {
        let safe_step = step_distance_px.max(0.75);
        let Some(prev_sample) = prev else {
            state.residual_distance = 0.0;
            return (vec![curr], vec![0.0]);
        };

        let pt_prev = Point2D { x: prev_sample.x, y: prev_sample.y };
        let pt_curr = Point2D { x: curr.x, y: curr.y };
        let seg_len = distance_2d(pt_prev, pt_curr);
        if seg_len < 0.001 {
            return (Vec::new(), Vec::new());
        }

        let angle = angle_between_2d(pt_prev, pt_curr);
        let mut samples = Vec::new();
        let mut angles = Vec::new();

        let mut dist = safe_step - state.residual_distance;
        while dist <= seg_len {
            let t = dist / seg_len;
            samples.push(interpolate_pointer_sample(prev_sample, curr, t));
            angles.push(angle);
            dist += safe_step;
        }

        state.residual_distance = seg_len - (dist - safe_step);
        (samples, angles)
    }
}
