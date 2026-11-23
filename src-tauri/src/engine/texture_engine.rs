//! ARCcC Pillar 1 - Core Level 2: Native Texture Engine
//! Procedural paper grain, canvas weave, and brush tip masks.
//! Law 10: Deterministic integer noise textures.

use std::f32::consts::PI;
use crate::engine::types::clamp_f32;

pub fn deterministic_noise_2d(x: i32, y: i32, seed: i32) -> f32 {
    let mut n = x.wrapping_mul(374761393)
        .wrapping_add(y.wrapping_mul(668265263))
        .wrapping_add(seed.wrapping_mul(374761393));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    let hash = n ^ (n >> 16);
    (hash & 0x7fff_ffff) as f32 / 2147483647.0
}

pub struct TextureEngine;

impl TextureEngine {
    pub fn sample_paper_grain(x: f32, y: f32, texture_id: &str, strength: f32) -> f32 {
        if texture_id == "none" || strength <= 0.001 {
            return 1.0;
        }

        let ix = x.floor() as i32;
        let iy = y.floor() as i32;
        let raw: f32;

        match texture_id {
            "cold-press" => {
                let n1 = deterministic_noise_2d(ix >> 1, iy >> 1, 101);
                let n2 = deterministic_noise_2d(ix >> 2, iy >> 2, 202);
                raw = 0.55 * n1 + 0.45 * n2;
            }
            "canvas-weave" => {
                let warp = ((ix as f32 * PI) / 4.0).sin() * 0.5 + 0.5;
                let weft = ((iy as f32 * PI) / 4.0).cos() * 0.5 + 0.5;
                let micro = deterministic_noise_2d(ix, iy, 303) * 0.2;
                raw = clamp_f32(warp * 0.4 + weft * 0.4 + micro, 0.0, 1.0);
            }
            "charcoal-tooth" => {
                let coarse = deterministic_noise_2d(ix >> 1, iy >> 1, 404);
                let fine = deterministic_noise_2d(ix, iy, 505);
                raw = coarse * 0.7 + fine * 0.3;
            }
            "halftone-grid" => {
                let cell_x = (ix % 6) as f32 - 2.5;
                let cell_y = (iy % 6) as f32 - 2.5;
                let dist = (cell_x * cell_x + cell_y * cell_y).sqrt() / 3.5;
                raw = clamp_f32(1.0 - dist, 0.15, 1.0);
            }
            _ => return 1.0,
        }

        let grain = clamp_f32(0.35 + raw * 0.65, 0.1, 1.0);
        1.0 - strength * (1.0 - grain)
    }
}
