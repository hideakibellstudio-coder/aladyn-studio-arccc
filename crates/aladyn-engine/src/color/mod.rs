//! ARCcC Pillar 1 - Core Level 3: Color Engine (ICC & Linear Light LUTs)
//! Precomputed sRGB <-> Linear Light LUTs (zero pow() per pixel during rendering),
//! HSV <-> RGB conversions, ICC Profile simulation, and physically accurate wet mixing.

use crate::utils::{clamp, ColorHSV, ColorRGBA, ICCProfileId};
use std::sync::LazyLock;

// Precomputed 8-bit sRGB (0..255) -> Linear Light float (0.0..1.0) LUT
static SRGB_TO_LINEAR_LUT: LazyLock<[f32; 256]> = LazyLock::new(|| {
    let mut lut = [0.0f32; 256];
    for i in 0..256 {
        let s = (i as f64) / 255.0;
        let lin = if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        };
        lut[i] = lin as f32;
    }
    lut
});

// Precomputed Linear Light (0..4095) -> 8-bit sRGB (0..255) LUT (12-bit fast path)
static LINEAR_12BIT_TO_SRGB_LUT: LazyLock<[u8; 4096]> = LazyLock::new(|| {
    let mut lut = [0u8; 4096];
    for j in 0..4096 {
        let lin = (j as f64) / 4095.0;
        let srgb = if lin <= 0.0031308 {
            lin * 12.92
        } else {
            1.055 * lin.powf(1.0 / 2.4) - 0.055
        };
        lut[j] = clamp((srgb * 255.0).round() as i32, 0, 255) as u8;
    }
    lut
});

pub struct ColorEngine;

impl ColorEngine {
    /// Fast LUT conversion from 8-bit sRGB channel (0..255) to Linear Light (0.0..1.0).
    #[inline(always)]
    pub fn srgb8_to_linear(byte_val: u8) -> f32 {
        SRGB_TO_LINEAR_LUT[byte_val as usize]
    }

    /// Fast 12-bit LUT conversion from Linear Light (0.0..1.0) to 8-bit sRGB channel (0..255).
    #[inline(always)]
    pub fn linear_to_srgb8(linear_val: f32) -> u8 {
        let idx = clamp((linear_val * 4095.0 + 0.5) as i32, 0, 4095) as usize;
        LINEAR_12BIT_TO_SRGB_LUT[idx]
    }

    pub fn hsv_to_rgb(hsv: ColorHSV, alpha: u8) -> ColorRGBA {
        let h = ((hsv.h % 360.0) + 360.0) % 360.0;
        let s = hsv.s.clamp(0.0, 100.0) / 100.0;
        let v = hsv.v.clamp(0.0, 100.0) / 100.0;

        let c = v * s;
        let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
        let m = v - c;

        let (r1, g1, b1) = if h < 60.0 {
            (c, x, 0.0)
        } else if h < 120.0 {
            (x, c, 0.0)
        } else if h < 180.0 {
            (0.0, c, x)
        } else if h < 240.0 {
            (0.0, x, c)
        } else if h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };

        ColorRGBA {
            r: clamp(((r1 + m) * 255.0).round() as i32, 0, 255) as u8,
            g: clamp(((g1 + m) * 255.0).round() as i32, 0, 255) as u8,
            b: clamp(((b1 + m) * 255.0).round() as i32, 0, 255) as u8,
            a: alpha,
        }
    }

    pub fn rgb_to_hsv(rgb: ColorRGBA) -> ColorHSV {
        let r = (rgb.r as f64) / 255.0;
        let g = (rgb.g as f64) / 255.0;
        let b = (rgb.b as f64) / 255.0;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;

        let mut h = 0.0;
        if d != 0.0 {
            if max == r {
                h = 60.0 * (((g - b) / d) % 6.0);
            } else if max == g {
                h = 60.0 * ((b - r) / d + 2.0);
            } else {
                h = 60.0 * ((r - g) / d + 4.0);
            }
        }
        if h < 0.0 {
            h += 360.0;
        }

        let s = if max == 0.0 { 0.0 } else { (d / max) * 100.0 };
        let v = max * 100.0;

        ColorHSV {
            h: h.round(),
            s: s.round(),
            v: v.round(),
        }
    }

    pub fn rgba_to_hex(color: ColorRGBA) -> String {
        format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
    }

    pub fn hex_to_rgba(hex: &str, alpha: u8) -> ColorRGBA {
        let cleaned: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
        if cleaned.len() == 3 {
            let r = u8::from_str_radix(&cleaned[0..1].repeat(2), 16).unwrap_or(0);
            let g = u8::from_str_radix(&cleaned[1..2].repeat(2), 16).unwrap_or(0);
            let b = u8::from_str_radix(&cleaned[2..3].repeat(2), 16).unwrap_or(0);
            return ColorRGBA::new(r, g, b, alpha);
        }
        if cleaned.len() >= 6 {
            let r = u8::from_str_radix(&cleaned[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&cleaned[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&cleaned[4..6], 16).unwrap_or(0);
            return ColorRGBA::new(r, g, b, alpha);
        }
        ColorRGBA::new(0, 0, 0, alpha)
    }

    /// Profile-labelled HSV threshold heuristic; not an ICC transform or gamut proof.
    pub fn check_gamut_warning(color: ColorRGBA, profile: ICCProfileId) -> bool {
        let hsv = Self::rgb_to_hsv(color);
        match profile {
            ICCProfileId::SrgbIec61966 => hsv.s > 92.0 && hsv.v > 85.0,
            ICCProfileId::AdobeRgb1998 => hsv.s > 96.0 && hsv.v > 90.0,
            _ => hsv.s > 98.0,
        }
    }

    /// Mixes two colors in Linear Light space (physically accurate wet brush mixing).
    #[inline(always)]
    pub fn mix_linear(a: ColorRGBA, b: ColorRGBA, t: f64) -> ColorRGBA {
        let t_f32 = t as f32;
        let ar = Self::srgb8_to_linear(a.r);
        let ag = Self::srgb8_to_linear(a.g);
        let ab = Self::srgb8_to_linear(a.b);

        let br = Self::srgb8_to_linear(b.r);
        let bg = Self::srgb8_to_linear(b.g);
        let bb = Self::srgb8_to_linear(b.b);

        ColorRGBA {
            r: Self::linear_to_srgb8(ar + (br - ar) * t_f32),
            g: Self::linear_to_srgb8(ag + (bg - ag) * t_f32),
            b: Self::linear_to_srgb8(ab + (bb - ab) * t_f32),
            a: clamp(
                ((a.a as f64) + ((b.a as f64) - (a.a as f64)) * t).round() as i32,
                0,
                255,
            ) as u8,
        }
    }
}
