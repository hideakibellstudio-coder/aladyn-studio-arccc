//! ARCcC Pillar 1 - Engine Utils (Lowest Foundation Layer)
//! Pure value types and deterministic integer hash functions.
//! Law 3: Zero UI/DOM dependencies. Law 10: Determinism.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PixelFormat {
    RGBA8,
    RGBA16,
}

impl PixelFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            PixelFormat::RGBA8 => "RGBA8",
            PixelFormat::RGBA16 => "RGBA16",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_ascii_uppercase().as_str() {
            "RGBA16" => PixelFormat::RGBA16,
            _ => PixelFormat::RGBA8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorSpaceMode {
    SrgbEncoded,
    LinearLight,
}

impl ColorSpaceMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ColorSpaceMode::SrgbEncoded => "SRGB_ENCODED",
            ColorSpaceMode::LinearLight => "LINEAR_LIGHT",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_ascii_uppercase().as_str() {
            "SRGB_ENCODED" | "SRGB" => ColorSpaceMode::SrgbEncoded,
            _ => ColorSpaceMode::LinearLight,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ICCProfileId {
    SrgbIec61966,
    DisplayP3,
    AdobeRgb1998,
}

impl ICCProfileId {
    pub fn as_str(&self) -> &'static str {
        match self {
            ICCProfileId::SrgbIec61966 => "sRGB IEC61966-2.1",
            ICCProfileId::DisplayP3 => "Display P3",
            ICCProfileId::AdobeRgb1998 => "Adobe RGB (1998)",
        }
    }

    pub fn from_str(s: &str) -> Self {
        if s.contains("P3") || s.contains("p3") {
            ICCProfileId::DisplayP3
        } else if s.contains("Adobe") || s.contains("adobe") {
            ICCProfileId::AdobeRgb1998
        } else {
            ICCProfileId::SrgbIec61966
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    SoftLight,
    HardLight,
    Difference,
    Exclusion,
    Luminosity,
    Erase,
    PassThrough,
}

impl BlendMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            BlendMode::Normal => "NORMAL",
            BlendMode::Multiply => "MULTIPLY",
            BlendMode::Screen => "SCREEN",
            BlendMode::Overlay => "OVERLAY",
            BlendMode::Darken => "DARKEN",
            BlendMode::Lighten => "LIGHTEN",
            BlendMode::ColorDodge => "COLOR_DODGE",
            BlendMode::ColorBurn => "COLOR_BURN",
            BlendMode::SoftLight => "SOFT_LIGHT",
            BlendMode::HardLight => "HARD_LIGHT",
            BlendMode::Difference => "DIFFERENCE",
            BlendMode::Exclusion => "EXCLUSION",
            BlendMode::Luminosity => "LUMINOSITY",
            BlendMode::Erase => "ERASE",
            BlendMode::PassThrough => "PASS_THROUGH",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_ascii_uppercase().as_str() {
            "MULTIPLY" => BlendMode::Multiply,
            "SCREEN" => BlendMode::Screen,
            "OVERLAY" => BlendMode::Overlay,
            "DARKEN" => BlendMode::Darken,
            "LIGHTEN" => BlendMode::Lighten,
            "COLOR_DODGE" => BlendMode::ColorDodge,
            "COLOR_BURN" => BlendMode::ColorBurn,
            "SOFT_LIGHT" => BlendMode::SoftLight,
            "HARD_LIGHT" => BlendMode::HardLight,
            "DIFFERENCE" => BlendMode::Difference,
            "EXCLUSION" => BlendMode::Exclusion,
            "LUMINOSITY" => BlendMode::Luminosity,
            "ERASE" => BlendMode::Erase,
            "PASS_THROUGH" | "PASSTHROUGH" | "PASS-THROUGH" => BlendMode::PassThrough,
            _ => BlendMode::Normal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SymmetryMode {
    None,
    Vertical,
    Horizontal,
    Quad,
    Radial6,
}

impl SymmetryMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            SymmetryMode::None => "NONE",
            SymmetryMode::Vertical => "VERTICAL",
            SymmetryMode::Horizontal => "HORIZONTAL",
            SymmetryMode::Quad => "QUAD",
            SymmetryMode::Radial6 => "RADIAL_6",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_ascii_uppercase().as_str() {
            "VERTICAL" => SymmetryMode::Vertical,
            "HORIZONTAL" => SymmetryMode::Horizontal,
            "QUAD" => SymmetryMode::Quad,
            "RADIAL_6" | "RADIAL6" => SymmetryMode::Radial6,
            _ => SymmetryMode::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

impl Point2D {
    #[inline(always)]
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PointerSample {
    pub x: f64,
    pub y: f64,
    pub pressure: f64, // 0.0 to 1.0
    pub tilt_x: f64,   // -90.0 to 90.0
    pub tilt_y: f64,   // -90.0 to 90.0
    pub timestamp_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    #[inline(always)]
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorRGBA {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ColorRGBA {
    #[inline(always)]
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorHSV {
    pub h: f64, // 0.0..360.0
    pub s: f64, // 0.0..100.0
    pub v: f64, // 0.0..100.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DabInstance {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub opacity: f64,  // 0..1
    pub hardness: f64, // 0..1
    pub angle_rad: f64,
    pub roundness: f64, // 0.1..1
    pub color: ColorRGBA,
    pub erase: bool,
    pub texture_id: String,
    pub texture_strength: f64, // 0..1
    pub wet_mix: f64,          // 0..1
    pub tip_shape_id: Option<String>,
}

#[inline(always)]
pub fn clamp<T: PartialOrd>(value: T, min: T, max: T) -> T {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

#[inline(always)]
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn union_rect(a: Option<Rect>, b: Option<Rect>) -> Option<Rect> {
    match (a, b) {
        (None, None) => None,
        (Some(r), None) | (None, Some(r)) => {
            if r.width <= 0.0 || r.height <= 0.0 {
                None
            } else {
                Some(r)
            }
        }
        (Some(ra), Some(rb)) => {
            if ra.width <= 0.0 || ra.height <= 0.0 {
                return if rb.width > 0.0 && rb.height > 0.0 {
                    Some(rb)
                } else {
                    None
                };
            }
            if rb.width <= 0.0 || rb.height <= 0.0 {
                return Some(ra);
            }
            let min_x = ra.x.min(rb.x);
            let min_y = ra.y.min(rb.y);
            let max_x = (ra.x + ra.width).max(rb.x + rb.width);
            let max_y = (ra.y + ra.height).max(rb.y + rb.height);
            Some(Rect {
                x: min_x,
                y: min_y,
                width: max_x - min_x,
                height: max_y - min_y,
            })
        }
    }
}

pub fn intersect_rect(a: Rect, b: Rect) -> Option<Rect> {
    let min_x = a.x.max(b.x);
    let min_y = a.y.max(b.y);
    let max_x = (a.x + a.width).min(b.x + b.width);
    let max_y = (a.y + a.height).min(b.y + b.height);
    if max_x <= min_x || max_y <= min_y {
        None
    } else {
        Some(Rect {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        })
    }
}

/// Law 10 (Determinism): Integer-based deterministic 2D coordinate hash (0.0 to 1.0)
/// Produces identical noise values across all machines and architectures.
#[inline(always)]
pub fn deterministic_noise_2d(ix: i32, iy: i32, seed: i32) -> f64 {
    let n = ix
        .wrapping_mul(374761393)
        .wrapping_add(iy.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(1442695041));
    let unsigned_n = n as u32;
    let xored = (n ^ ((unsigned_n >> 13) as i32)).wrapping_mul(1274126177);
    let unsigned_xored = xored as u32;
    let final_n = unsigned_xored ^ (unsigned_xored >> 16);
    ((final_n & 0x00ffffff) as f64) / 16777216.0
}

/// FNV-1a 32-bit deterministic hash for pixel verification.
/// Strides across buffers > 1MB to cap at <= 262,144 bytes (<0.2ms).
pub fn fnv1a_hash_bytes(buffer: &[u8]) -> String {
    let mut hash: u32 = 0x811c9dc5;
    let len = buffer.len();
    let stride = if len > 1048576 { len / 262144 } else { 1 };
    let mut i = 0;
    while i < len {
        hash ^= buffer[i] as u32;
        hash = hash.wrapping_mul(0x01000193);
        i += stride;
    }
    format!("{:08x}", hash)
}
