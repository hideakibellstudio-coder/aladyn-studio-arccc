//! ARCcC Pillar 1 - Core Level 1: Native Math Engine
//! Bezier curves, Catmull-Rom splines, symmetry axes, and affine 2D viewport transformations.
//! Law 4: One algorithm, one place (viewport coordinate math lives in the engine, never improvised in UI).
//! Law 10: Determinism (no wall-clock drift in physics).

use std::f32::consts::PI;
use crate::engine::types::{Point2D, PointerSample, SymmetryMode, lerp_f32};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportTransform {
    pub zoom: f32,         // 0.1 to 16.0
    pub pan_x: f32,        // screen px offset
    pub pan_y: f32,        // screen px offset
    pub rotation_deg: f32, // -180 to 180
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
pub fn distance_2d(a: Point2D, b: Point2D) -> f32 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    (dx * dx + dy * dy).sqrt()
}

#[inline(always)]
pub fn angle_between_2d(a: Point2D, b: Point2D) -> f32 {
    (b.y - a.y).atan2(b.x - a.x)
}

pub fn catmull_rom_point(p0: Point2D, p1: Point2D, p2: Point2D, p3: Point2D, t: f32) -> Point2D {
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
    Point2D { x, y }
}

pub fn interpolate_pointer_sample(a: PointerSample, b: PointerSample, t: f32) -> PointerSample {
    PointerSample {
        x: lerp_f32(a.x, b.x, t),
        y: lerp_f32(a.y, b.y, t),
        pressure: lerp_f32(a.pressure, b.pressure, t),
        tilt_x: lerp_f32(a.tilt_x, b.tilt_x, t),
        tilt_y: lerp_f32(a.tilt_y, b.tilt_y, t),
        timestamp_ms: a.timestamp_ms + (b.timestamp_ms - a.timestamp_ms) * (t as f64),
    }
}

pub fn document_to_screen_point(
    doc_pt: Point2D,
    canvas_width: f32,
    canvas_height: f32,
    viewport_center_screen: Point2D,
    viewport: &ViewportTransform,
) -> Point2D {
    let cx = canvas_width * 0.5;
    let cy = canvas_height * 0.5;
    let dx = doc_pt.x - cx;
    let dy = doc_pt.y - cy;

    let rad = (viewport.rotation_deg * PI) / 180.0;
    let cos = rad.cos();
    let sin = rad.sin();

    // 1. Rotate
    let rx = dx * cos - dy * sin;
    let ry = dx * sin + dy * cos;

    // 2. Scale
    let sx = rx * (if viewport.flip_x { -viewport.zoom } else { viewport.zoom });
    let sy = ry * viewport.zoom;

    // 3. Translate
    Point2D {
        x: viewport_center_screen.x + viewport.pan_x + sx,
        y: viewport_center_screen.y + viewport.pan_y + sy,
    }
}

pub fn screen_to_document_point(
    screen_pt: Point2D,
    canvas_width: f32,
    canvas_height: f32,
    viewport_center_screen: Point2D,
    viewport: &ViewportTransform,
) -> Point2D {
    let safe_zoom = viewport.zoom.max(0.05);
    let tx = screen_pt.x - (viewport_center_screen.x + viewport.pan_x);
    let ty = screen_pt.y - (viewport_center_screen.y + viewport.pan_y);

    let ux = tx / (if viewport.flip_x { -safe_zoom } else { safe_zoom });
    let uy = ty / safe_zoom;

    let rad = (-viewport.rotation_deg * PI) / 180.0;
    let cos = rad.cos();
    let sin = rad.sin();
    let dx = ux * cos - uy * sin;
    let dy = ux * sin + uy * cos;

    Point2D {
        x: canvas_width * 0.5 + dx,
        y: canvas_height * 0.5 + dy,
    }
}

pub fn compute_symmetry_points(
    pt: Point2D,
    canvas_width: f32,
    canvas_height: f32,
    mode: SymmetryMode,
) -> Vec<Point2D> {
    let cx = canvas_width * 0.5;
    let cy = canvas_height * 0.5;

    match mode {
        SymmetryMode::None => vec![pt],
        SymmetryMode::Vertical => vec![pt, Point2D { x: 2.0 * cx - pt.x, y: pt.y }],
        SymmetryMode::Horizontal => vec![pt, Point2D { x: pt.x, y: 2.0 * cy - pt.y }],
        SymmetryMode::Quad => vec![
            pt,
            Point2D { x: 2.0 * cx - pt.x, y: pt.y },
            Point2D { x: pt.x, y: 2.0 * cy - pt.y },
            Point2D { x: 2.0 * cx - pt.x, y: 2.0 * cy - pt.y },
        ],
        SymmetryMode::Radial6 => {
            let mut result = Vec::with_capacity(6);
            let dx = pt.x - cx;
            let dy = pt.y - cy;
            for i in 0..6 {
                let theta = (i as f32 * PI) / 3.0;
                let cos = theta.cos();
                let sin = theta.sin();
                result.push(Point2D {
                    x: cx + dx * cos - dy * sin,
                    y: cy + dx * sin + dy * cos,
                });
            }
            result
        }
    }
}
