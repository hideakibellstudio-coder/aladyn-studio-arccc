//! ARCcC Pillar 1 - Core Level 2: Texture Engine
//! Procedural paper grain, canvas weave, and brush tip masks.
//! Law 10: Deterministic integer noise textures.

use crate::utils::{clamp, deterministic_noise_2d};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextureDescriptor {
    pub id: String,
    pub name: String,
    pub scale: f64,
    pub contrast: f64,
}

#[allow(non_snake_case)]
pub fn BUILTIN_TEXTURES() -> Vec<TextureDescriptor> {
    get_builtin_textures()
}

pub fn get_builtin_textures() -> Vec<TextureDescriptor> {
    vec![
        TextureDescriptor {
            id: "none".to_string(),
            name: "Smooth (None)".to_string(),
            scale: 1.0,
            contrast: 0.0,
        },
        TextureDescriptor {
            id: "cold-press".to_string(),
            name: "Cold Press Watercolor Paper".to_string(),
            scale: 6.0,
            contrast: 0.65,
        },
        TextureDescriptor {
            id: "canvas-weave".to_string(),
            name: "Fine Linen Canvas Weave".to_string(),
            scale: 4.0,
            contrast: 0.75,
        },
        TextureDescriptor {
            id: "charcoal-tooth".to_string(),
            name: "Rough Charcoal Tooth".to_string(),
            scale: 3.0,
            contrast: 0.85,
        },
        TextureDescriptor {
            id: "halftone-grid".to_string(),
            name: "Manga Halftone Screen".to_string(),
            scale: 5.0,
            contrast: 0.9,
        },
    ]
}

pub struct TextureEngine;

impl TextureEngine {
    /// Returns a deterministic modulation factor [0.0 .. 1.0] at document coordinates (x, y).
    #[inline(always)]
    pub fn sample_paper_grain(x: f64, y: f64, texture_id: &str, strength: f64) -> f64 {
        if texture_id == "none" || strength <= 0.001 {
            return 1.0;
        }

        let ix = x.floor() as i32;
        let iy = y.floor() as i32;

        let raw = match texture_id {
            "cold-press" => {
                let n1 = deterministic_noise_2d(ix >> 1, iy >> 1, 101);
                let n2 = deterministic_noise_2d(ix >> 2, iy >> 2, 202);
                0.55 * n1 + 0.45 * n2
            }
            "canvas-weave" => {
                let warp = ((ix as f64 * PI) / 4.0).sin() * 0.5 + 0.5;
                let weft = ((iy as f64 * PI) / 4.0).cos() * 0.5 + 0.5;
                let micro = deterministic_noise_2d(ix, iy, 303) * 0.2;
                clamp(warp * 0.4 + weft * 0.4 + micro, 0.0, 1.0)
            }
            "charcoal-tooth" => {
                let coarse = deterministic_noise_2d(ix >> 1, iy >> 1, 404);
                let fine = deterministic_noise_2d(ix, iy, 505);
                coarse * 0.7 + fine * 0.3
            }
            "halftone-grid" => {
                let cell_x = ((ix % 6 + 6) % 6) as f64 - 2.5;
                let cell_y = ((iy % 6 + 6) % 6) as f64 - 2.5;
                let dist = cell_x.hypot(cell_y) / 3.5;
                clamp(1.0 - dist, 0.15, 1.0)
            }
            _ => return 1.0,
        };

        let grain = clamp(0.35 + raw * 0.65, 0.1, 1.0);
        1.0 - strength * (1.0 - grain)
    }
}
