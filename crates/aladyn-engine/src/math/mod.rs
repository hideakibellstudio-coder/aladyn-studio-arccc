//! ARCcC Pillar 1 - Core Level 1: Math Engine
//! Bezier curves, Catmull-Rom splines, symmetry axes, and affine 2D viewport transformations.
//! Law 4: One algorithm, one place (viewport coordinate math lives in the engine, never improvised in UI).

use crate::utils::{lerp, Point2D, PointerSample, SymmetryMode};
use serde::{Deserialize, Deserializer, Serialize};
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewportTransform {
    pub zoom: f64,         // 0.1 to 16.0
    pub pan_x: f64,        // screen px offset
    pub pan_y: f64,        // screen px offset
    pub rotation_deg: f64, // -180.0 to 180.0
    pub flip_x: bool,
}

impl Default for ViewportTransform {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            rotation_deg: 0.0,
            flip_x: false,
        }
    }
}

#[inline(always)]
pub fn distance_2d(a: Point2D, b: Point2D) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

#[inline(always)]
pub fn angle_between_2d(a: Point2D, b: Point2D) -> f64 {
    (b.y - a.y).atan2(b.x - a.x)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CurvePresetId {
    Linear,
    Soft,
    Hard,
    S,
    Threshold,
}

pub fn get_bezier_preset(preset: CurvePresetId) -> (Point2D, Point2D) {
    match preset {
        CurvePresetId::Linear => (Point2D::new(0.33, 0.33), Point2D::new(0.66, 0.66)),
        CurvePresetId::Soft => (Point2D::new(0.12, 0.52), Point2D::new(0.5, 0.88)),
        CurvePresetId::Hard => (Point2D::new(0.45, 0.1), Point2D::new(0.85, 0.45)),
        CurvePresetId::S => (Point2D::new(0.18, 0.04), Point2D::new(0.82, 0.96)),
        CurvePresetId::Threshold => (Point2D::new(0.48, 0.0), Point2D::new(0.52, 1.0)),
    }
}

/// 2D Cubic Bezier Curve with Canonical 256-Entry Lookup Table (LUT).
/// Resolves X(t) = input using Newton-Raphson + binary search to correctly preserve
/// 2D control point positions.
/// Evaluates in constant time O(1) during stroke rendering.
#[derive(Debug, Clone, Serialize)]
pub struct BezierLutCurve {
    pub p0: Point2D,
    pub p1: Point2D,
    pub p2: Point2D,
    pub p3: Point2D,
    pub enabled: bool,
    #[serde(default)]
    pub inverted: bool,
    #[serde(skip_serializing)]
    lut: [f32; Self::LUT_SIZE],
}

#[derive(Deserialize)]
struct BezierLutCurveWire {
    p1: Point2D,
    p2: Point2D,
    enabled: bool,
    #[serde(default)]
    inverted: bool,
}

impl<'de> Deserialize<'de> for BezierLutCurve {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = BezierLutCurveWire::deserialize(deserializer)?;
        if !wire.p1.x.is_finite()
            || !wire.p1.y.is_finite()
            || !wire.p2.x.is_finite()
            || !wire.p2.y.is_finite()
        {
            return Err(serde::de::Error::custom(
                "Bezier control points must contain finite coordinates",
            ));
        }

        Ok(Self::new_with_inverted(
            Point2D::new(
                wire.p1.x.clamp(0.0, 1.0),
                wire.p1.y.clamp(0.0, 1.0),
            ),
            Point2D::new(
                wire.p2.x.clamp(0.0, 1.0),
                wire.p2.y.clamp(0.0, 1.0),
            ),
            wire.enabled,
            wire.inverted,
        ))
    }
}

impl PartialEq for BezierLutCurve {
    fn eq(&self, other: &Self) -> bool {
        self.p0 == other.p0
            && self.p1 == other.p1
            && self.p2 == other.p2
            && self.p3 == other.p3
            && self.enabled == other.enabled
            && self.inverted == other.inverted
    }
}

impl BezierLutCurve {
    pub const LUT_SIZE: usize = 256;

    pub fn new(p1: Point2D, p2: Point2D, enabled: bool) -> Self {
        Self::new_with_inverted(p1, p2, enabled, false)
    }

    pub fn new_with_inverted(
        p1: Point2D,
        p2: Point2D,
        enabled: bool,
        inverted: bool,
    ) -> Self {
        let mut curve = Self {
            p0: Point2D::new(0.0, 0.0),
            p1,
            p2,
            p3: Point2D::new(1.0, 1.0),
            enabled,
            inverted,
            lut: [0.0; Self::LUT_SIZE],
        };
        curve.rebuild_lut();
        curve
    }

    pub fn default_linear() -> Self {
        Self::new(Point2D::new(0.33, 0.33), Point2D::new(0.66, 0.66), true)
    }

    pub fn set_control_points(&mut self, p1: Point2D, p2: Point2D) {
        self.p1 = Point2D::new(p1.x.clamp(0.0, 1.0), p1.y.clamp(0.0, 1.0));
        self.p2 = Point2D::new(p2.x.clamp(0.0, 1.0), p2.y.clamp(0.0, 1.0));
        self.rebuild_lut();
    }

    pub fn set_preset(&mut self, preset: CurvePresetId) {
        let (p1, p2) = get_bezier_preset(preset);
        self.set_control_points(p1, p2);
    }

    pub fn invert(&mut self) {
        self.inverted = !self.inverted;
    }

    #[inline(always)]
    pub fn lut(&self) -> &[f32; Self::LUT_SIZE] {
        &self.lut
    }

    fn eval_x(&self, t: f64) -> f64 {
        let one_minus_t = 1.0 - t;
        3.0 * one_minus_t * one_minus_t * t * self.p1.x
            + 3.0 * one_minus_t * t * t * self.p2.x
            + t * t * t
    }

    fn eval_y(&self, t: f64) -> f64 {
        let one_minus_t = 1.0 - t;
        3.0 * one_minus_t * one_minus_t * t * self.p1.y
            + 3.0 * one_minus_t * t * t * self.p2.y
            + t * t * t
    }

    fn eval_derivative_x(&self, t: f64) -> f64 {
        let one_minus_t = 1.0 - t;
        3.0 * one_minus_t * one_minus_t * self.p1.x
            + 6.0 * one_minus_t * t * (self.p2.x - self.p1.x)
            + 3.0 * t * t * (1.0 - self.p2.x)
    }

    fn solve_t_for_x(&self, target_x: f64) -> f64 {
        if target_x <= 0.0 {
            return 0.0;
        }
        if target_x >= 1.0 {
            return 1.0;
        }

        let mut t = target_x;
        for _ in 0..8 {
            let current_x = self.eval_x(t) - target_x;
            if current_x.abs() < 1e-5 {
                return t;
            }
            let dx = self.eval_derivative_x(t);
            if dx.abs() < 1e-6 {
                break;
            }
            t = (t - current_x / dx).clamp(0.0, 1.0);
        }

        // Binary search fallback
        let mut low = 0.0;
        let mut high = 1.0;
        t = target_x;
        while high - low > 1e-5 {
            let x = self.eval_x(t);
            if (x - target_x).abs() < 1e-5 {
                return t;
            }
            if x < target_x {
                low = t;
            } else {
                high = t;
            }
            t = (high + low) * 0.5;
        }
        t
    }

    pub fn rebuild_lut(&mut self) {
        let size = Self::LUT_SIZE;
        for i in 0..size {
            let target_x = (i as f64) / ((size - 1) as f64);
            let t = self.solve_t_for_x(target_x);
            let y = self.eval_y(t);
            self.lut[i] = y.clamp(0.0, 1.0) as f32;
        }
    }

    #[inline(always)]
    pub fn sample(&self, input_val: f64) -> f64 {
        if !self.enabled {
            return input_val.clamp(0.0, 1.0);
        }
        let clamped = input_val.clamp(0.0, 1.0);
        let position = clamped * ((Self::LUT_SIZE - 1) as f64);
        let lower_index = position.floor() as usize;
        let upper_index = (lower_index + 1).min(Self::LUT_SIZE - 1);
        let fraction = position - lower_index as f64;
        let lower = self.lut[lower_index] as f64;
        let upper = self.lut[upper_index] as f64;
        let value = lower + (upper - lower) * fraction;
        if self.inverted { 1.0 - value } else { value }
    }
}

pub fn catmull_rom_point(p0: Point2D, p1: Point2D, p2: Point2D, p3: Point2D, t: f64) -> Point2D {
    let t2 = t * t;
    let t3 = t2 * t;
    let x = 0.5
        * (2.0 * p1.x
            + (-p0.x + p2.x) * t
            + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
            + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
    let y = 0.5
        * (2.0 * p1.y
            + (-p0.y + p2.y) * t
            + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
            + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
    Point2D::new(x, y)
}

/// Centripetal Catmull-Rom Spline (alpha = 0.5) parameterized by Barry-Goldman algorithm.
/// Guarantees C^1 continuity without cusps, loops, or self-intersections during sharp turns.
pub fn evaluate_centripetal_spline(
    p0: Point2D,
    p1: Point2D,
    p2: Point2D,
    p3: Point2D,
    t: f64,
) -> Point2D {
    let d01 = (p1.x - p0.x).hypot(p1.y - p0.y).max(0.001);
    let d12 = (p2.x - p1.x).hypot(p2.y - p1.y).max(0.001);
    let d23 = (p3.x - p2.x).hypot(p3.y - p2.y).max(0.001);

    let t0 = 0.0;
    let t1 = t0 + d01.sqrt();
    let t2 = t1 + d12.sqrt();
    let t3 = t2 + d23.sqrt();

    let real_t = t1 + t * (t2 - t1);

    let inv01 = 1.0 / (t1 - t0);
    let inv12 = 1.0 / (t2 - t1);
    let inv23 = 1.0 / (t3 - t2);
    let inv02 = 1.0 / (t2 - t0);
    let inv13 = 1.0 / (t3 - t1);

    let a1x = p0.x * ((t1 - real_t) * inv01) + p1.x * ((real_t - t0) * inv01);
    let a1y = p0.y * ((t1 - real_t) * inv01) + p1.y * ((real_t - t0) * inv01);

    let a2x = p1.x * ((t2 - real_t) * inv12) + p2.x * ((real_t - t1) * inv12);
    let a2y = p1.y * ((t2 - real_t) * inv12) + p2.y * ((real_t - t1) * inv12);

    let a3x = p2.x * ((t3 - real_t) * inv23) + p3.x * ((real_t - t2) * inv23);
    let a3y = p2.y * ((t3 - real_t) * inv23) + p3.y * ((real_t - t2) * inv23);

    let b1x = a1x * ((t2 - real_t) * inv02) + a2x * ((real_t - t0) * inv02);
    let b1y = a1y * ((t2 - real_t) * inv02) + a2y * ((real_t - t0) * inv02);

    let b2x = a2x * ((t3 - real_t) * inv13) + a3x * ((real_t - t1) * inv13);
    let b2y = a2y * ((t3 - real_t) * inv13) + a3y * ((real_t - t1) * inv13);

    let cx = b1x * ((t2 - real_t) * inv12) + b2x * ((real_t - t1) * inv12);
    let cy = b1y * ((t2 - real_t) * inv12) + b2y * ((real_t - t1) * inv12);

    Point2D::new(cx, cy)
}

pub fn interpolate_pointer_sample(a: PointerSample, b: PointerSample, t: f64) -> PointerSample {
    PointerSample {
        x: lerp(a.x, b.x, t),
        y: lerp(a.y, b.y, t),
        pressure: lerp(a.pressure, b.pressure, t),
        tilt_x: lerp(a.tilt_x, b.tilt_x, t),
        tilt_y: lerp(a.tilt_y, b.tilt_y, t),
        timestamp_ms: lerp(a.timestamp_ms, b.timestamp_ms, t),
    }
}

/// Forward 2D affine transformation from Document Space (0..canvas_width, 0..canvas_height)
/// to Viewport Container Screen Space.
pub fn document_to_screen_point(
    doc_pt: Point2D,
    canvas_width: f64,
    canvas_height: f64,
    viewport_center_screen: Point2D,
    viewport: ViewportTransform,
) -> Point2D {
    let cx = canvas_width * 0.5;
    let cy = canvas_height * 0.5;
    let dx = doc_pt.x - cx;
    let dy = doc_pt.y - cy;

    let rad = (viewport.rotation_deg * PI) / 180.0;
    let cos = rad.cos();
    let sin = rad.sin();

    // 1. Rotate by +rotationDeg
    let rx = dx * cos - dy * sin;
    let ry = dx * sin + dy * cos;

    // 2. Scale by (flip_x ? -zoom : zoom, zoom)
    let sx = rx
        * (if viewport.flip_x {
            -viewport.zoom
        } else {
            viewport.zoom
        });
    let sy = ry * viewport.zoom;

    // 3. Translate by pan_x, pan_y relative to viewport center
    Point2D::new(
        viewport_center_screen.x + viewport.pan_x + sx,
        viewport_center_screen.y + viewport.pan_y + sy,
    )
}

/// Inverse 2D affine transformation from Viewport Container Screen Space
/// back to exact Document Coordinates (0..canvas_width, 0..canvas_height).
pub fn screen_to_document_point(
    screen_pt: Point2D,
    canvas_width: f64,
    canvas_height: f64,
    viewport_center_screen: Point2D,
    viewport: ViewportTransform,
) -> Point2D {
    let safe_zoom = viewport.zoom.max(0.05);

    // 1. Undo translation relative to viewport center + pan
    let tx = screen_pt.x - (viewport_center_screen.x + viewport.pan_x);
    let ty = screen_pt.y - (viewport_center_screen.y + viewport.pan_y);

    // 2. Undo scale and horizontal mirror
    let ux = tx
        / (if viewport.flip_x {
            -safe_zoom
        } else {
            safe_zoom
        });
    let uy = ty / safe_zoom;

    // 3. Undo rotation (-rotation_deg)
    let rad = (-viewport.rotation_deg * PI) / 180.0;
    let cos = rad.cos();
    let sin = rad.sin();
    let dx = ux * cos - uy * sin;
    let dy = ux * sin + uy * cos;

    Point2D::new(canvas_width * 0.5 + dx, canvas_height * 0.5 + dy)
}

/// Generates symmetry points around the document center.
pub fn compute_symmetry_points(
    pt: Point2D,
    canvas_width: f64,
    canvas_height: f64,
    mode: SymmetryMode,
) -> Vec<Point2D> {
    let cx = canvas_width * 0.5;
    let cy = canvas_height * 0.5;

    match mode {
        SymmetryMode::None => vec![pt],
        SymmetryMode::Vertical => vec![pt, Point2D::new(2.0 * cx - pt.x, pt.y)],
        SymmetryMode::Horizontal => vec![pt, Point2D::new(pt.x, 2.0 * cy - pt.y)],
        SymmetryMode::Quad => vec![
            pt,
            Point2D::new(2.0 * cx - pt.x, pt.y),
            Point2D::new(pt.x, 2.0 * cy - pt.y),
            Point2D::new(2.0 * cx - pt.x, 2.0 * cy - pt.y),
        ],
        SymmetryMode::Radial6 => {
            let mut result = Vec::with_capacity(6);
            let dx = pt.x - cx;
            let dy = pt.y - cy;
            for i in 0..6 {
                let theta = (i as f64 * PI) / 3.0;
                let cos = theta.cos();
                let sin = theta.sin();
                result.push(Point2D::new(
                    cx + dx * cos - dy * sin,
                    cy + dx * sin + dy * cos,
                ));
            }
            result
        }
    }
}
