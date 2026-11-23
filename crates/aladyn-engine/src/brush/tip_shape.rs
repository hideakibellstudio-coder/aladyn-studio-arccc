//! ARCcC Pillar 1 - Core Level 8: Tip Shape Engine
//! Sovereign brush tip geometry & procedural alpha mask matrices.
//! Zero-GC static 128x128 8-bit alpha buffers with C1 continuous bilinear interpolation.

use crate::utils::clamp;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::LazyLock;

pub const TIP_MASK_DIM: usize = 128;
const MASK_COUNT: usize = TIP_MASK_DIM * TIP_MASK_DIM;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TipShapeId {
    Round,
    Chisel,
    Flat,
    InkSplatter,
    OrganicStain,
    RoughBristle,
    SpongePore,
    CharcoalGrain,
    RakeComb,
    GrungeBlot,
}

impl TipShapeId {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "round" => Some(Self::Round),
            "chisel" => Some(Self::Chisel),
            "flat" => Some(Self::Flat),
            "ink-splatter" => Some(Self::InkSplatter),
            "organic-stain" => Some(Self::OrganicStain),
            "rough-bristle" => Some(Self::RoughBristle),
            "sponge-pore" => Some(Self::SpongePore),
            "charcoal-grain" => Some(Self::CharcoalGrain),
            "rake-comb" => Some(Self::RakeComb),
            "grunge-blot" => Some(Self::GrungeBlot),
            _ => None,
        }
    }
}

static TIP_MASKS: LazyLock<HashMap<TipShapeId, Vec<u8>>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    map.insert(TipShapeId::InkSplatter, build_ink_splatter());
    map.insert(TipShapeId::OrganicStain, build_organic_stain());
    map.insert(TipShapeId::RoughBristle, build_rough_bristle());
    map.insert(TipShapeId::SpongePore, build_sponge_pore());
    map.insert(TipShapeId::CharcoalGrain, build_charcoal_grain());
    map.insert(TipShapeId::RakeComb, build_rake_comb());
    map.insert(TipShapeId::GrungeBlot, build_grunge_blot());
    map
});

pub struct TipShapeEngine;

impl TipShapeEngine {
    #[inline(always)]
    pub fn sample_tip(shape_id: Option<&TipShapeId>, rx: f64, ry: f64, hardness: f64) -> f64 {
        let shape = match shape_id {
            None | Some(TipShapeId::Round) => {
                let d2 = rx * rx + ry * ry;
                return if d2 >= 1.0 { 0.0 } else { 1.0 };
            }
            Some(s) => s,
        };

        if let TipShapeId::Chisel = shape {
            let rx2 = rx * rx;
            let ry2 = ry * ry;
            let norm_dist = (rx2 * rx2 + ry2 * ry2).sqrt().sqrt();
            if norm_dist >= 1.0 {
                return 0.0;
            }
            if norm_dist <= hardness {
                return 1.0;
            }
            let t = (norm_dist - hardness) / (1.0 - hardness).max(0.01);
            return 1.0 - t * t * (3.0 - 2.0 * t);
        }

        if let TipShapeId::Flat = shape {
            let rx4 = rx * rx * rx * rx;
            let ry4 = ry * ry * ry * ry;
            let norm_dist = (rx4 * rx4 + ry4 * ry4).powf(0.125);
            if norm_dist >= 1.0 {
                return 0.0;
            }
            if norm_dist <= hardness {
                return 1.0;
            }
            let t = (norm_dist - hardness) / (1.0 - hardness).max(0.01);
            return 1.0 - t * t * (3.0 - 2.0 * t);
        }

        // Bilinear mask interpolation
        let mask = match TIP_MASKS.get(shape) {
            Some(m) => m,
            None => {
                let d2 = rx * rx + ry * ry;
                return if d2 < 1.0 { 1.0 } else { 0.0 };
            }
        };

        let u = 0.5 + 0.5 * rx;
        let v = 0.5 + 0.5 * ry;
        if u < 0.0 || u > 1.0 || v < 0.0 || v > 1.0 {
            return 0.0;
        }

        let fx = u * ((TIP_MASK_DIM - 1) as f64);
        let fy = v * ((TIP_MASK_DIM - 1) as f64);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(TIP_MASK_DIM - 1);
        let y1 = (y0 + 1).min(TIP_MASK_DIM - 1);
        let tx = fx - (x0 as f64);
        let ty = fy - (y0 as f64);

        let v00 = mask[y0 * TIP_MASK_DIM + x0] as f64;
        let v10 = mask[y0 * TIP_MASK_DIM + x1] as f64;
        let v01 = mask[y1 * TIP_MASK_DIM + x0] as f64;
        let v11 = mask[y1 * TIP_MASK_DIM + x1] as f64;

        let top = v00 + (v10 - v00) * tx;
        let bottom = v01 + (v11 - v01) * tx;
        let interpolated = top + (bottom - top) * ty;

        interpolated / 255.0
    }
}

// Procedural organic mask generators
fn build_ink_splatter() -> Vec<u8> {
    let mut buf = vec![0u8; MASK_COUNT];
    struct Drop {
        cx: f64,
        cy: f64,
        r: f64,
        weight: f64,
    }
    let drops = [
        Drop {
            cx: 64.0,
            cy: 64.0,
            r: 24.0,
            weight: 255.0,
        },
        Drop {
            cx: 44.0,
            cy: 50.0,
            r: 9.0,
            weight: 240.0,
        },
        Drop {
            cx: 86.0,
            cy: 72.0,
            r: 7.0,
            weight: 230.0,
        },
        Drop {
            cx: 80.0,
            cy: 42.0,
            r: 11.0,
            weight: 245.0,
        },
        Drop {
            cx: 48.0,
            cy: 82.0,
            r: 8.0,
            weight: 220.0,
        },
        Drop {
            cx: 96.0,
            cy: 30.0,
            r: 5.0,
            weight: 200.0,
        },
        Drop {
            cx: 28.0,
            cy: 36.0,
            r: 4.0,
            weight: 190.0,
        },
        Drop {
            cx: 32.0,
            cy: 92.0,
            r: 6.0,
            weight: 210.0,
        },
        Drop {
            cx: 102.0,
            cy: 88.0,
            r: 4.0,
            weight: 180.0,
        },
        Drop {
            cx: 64.0,
            cy: 104.0,
            r: 6.0,
            weight: 195.0,
        },
        Drop {
            cx: 64.0,
            cy: 20.0,
            r: 5.0,
            weight: 200.0,
        },
        Drop {
            cx: 20.0,
            cy: 64.0,
            r: 4.0,
            weight: 185.0,
        },
        Drop {
            cx: 108.0,
            cy: 60.0,
            r: 4.0,
            weight: 180.0,
        },
    ];

    for y in 0..TIP_MASK_DIM {
        for x in 0..TIP_MASK_DIM {
            let mut max_val = 0.0f64;
            for d in &drops {
                let dist = (x as f64 - d.cx).hypot(y as f64 - d.cy);
                if dist < d.r {
                    let t = dist / d.r;
                    let falloff = 1.0 - t * t * (3.0 - 2.0 * t);
                    let val = d.weight * falloff;
                    if val > max_val {
                        max_val = val;
                    }
                }
            }
            buf[y * TIP_MASK_DIM + x] = clamp(max_val.round() as i32, 0, 255) as u8;
        }
    }
    buf
}

fn build_organic_stain() -> Vec<u8> {
    let mut buf = vec![0u8; MASK_COUNT];
    for y in 0..TIP_MASK_DIM {
        let ny = (y as f64 - 64.0) / 56.0;
        for x in 0..TIP_MASK_DIM {
            let nx = (x as f64 - 64.0) / 56.0;
            let dist = nx.hypot(ny);
            if dist >= 1.0 {
                continue;
            }
            let angle = ny.atan2(nx);
            let petal = 0.18 * (angle * 5.0).sin()
                + 0.12 * (angle * 8.0 + 1.2).cos()
                + 0.08 * (angle * 13.0 - 0.7).sin();
            let radius_limit = 0.82 + petal;
            if dist <= radius_limit {
                let t = dist / radius_limit;
                let core = 1.0 - t.powi(4);
                let rim = (t * PI).sin() * 0.2;
                buf[y * TIP_MASK_DIM + x] =
                    clamp(((core + rim) * 255.0).round() as i32, 0, 255) as u8;
            }
        }
    }
    buf
}

fn build_rough_bristle() -> Vec<u8> {
    let mut buf = vec![0u8; MASK_COUNT];
    for y in 0..TIP_MASK_DIM {
        let ny = (y as f64 - 64.0) / 56.0;
        for x in 0..TIP_MASK_DIM {
            let nx = (x as f64 - 64.0) / 56.0;
            let dist = nx.hypot(ny);
            if dist >= 1.0 {
                continue;
            }
            let bristle = (ny * 24.0).sin() * 0.5 + 0.5;
            let micro = (ny * 64.0 + nx * 4.0).cos() * 0.25;
            let envelope = (dist * (PI * 0.5)).cos();
            let val = clamp(
                ((bristle * 0.75 + micro + 0.25) * envelope * 255.0).round() as i32,
                0,
                255,
            );
            buf[y * TIP_MASK_DIM + x] = val as u8;
        }
    }
    buf
}

fn build_sponge_pore() -> Vec<u8> {
    let mut buf = vec![0u8; MASK_COUNT];
    for y in 0..TIP_MASK_DIM {
        let ny = (y as f64 - 64.0) / 56.0;
        for x in 0..TIP_MASK_DIM {
            let nx = (x as f64 - 64.0) / 56.0;
            let dist = nx.hypot(ny);
            if dist >= 1.0 {
                continue;
            }
            let cx1 = ((x % 14) as f64) - 7.0;
            let cy1 = ((y % 14) as f64) - 7.0;
            let d1 = cx1.hypot(cy1) / 7.0;

            let cx2 = (((x + 7) % 18) as f64) - 9.0;
            let cy2 = (((y + 7) % 18) as f64) - 9.0;
            let d2 = cx2.hypot(cy2) / 9.0;

            let pore = d1.min(d2);
            let envelope = 1.0 - dist * dist;
            buf[y * TIP_MASK_DIM + x] =
                clamp((pore * envelope * 255.0).round() as i32, 0, 255) as u8;
        }
    }
    buf
}

fn build_charcoal_grain() -> Vec<u8> {
    let mut buf = vec![0u8; MASK_COUNT];
    for y in 0..TIP_MASK_DIM {
        let ny = (y as f64 - 64.0) / 56.0;
        for x in 0..TIP_MASK_DIM {
            let nx = (x as f64 - 64.0) / 56.0;
            let dist = nx.hypot(ny);
            if dist >= 1.0 {
                continue;
            }
            let seed = ((x as f64) * 12.9898 + (y as f64) * 78.233) % 1000.0;
            let noise = ((seed.sin() * 43758.5453) % 1.0).abs();
            let envelope = 1.0 - dist.powf(1.5);
            buf[y * TIP_MASK_DIM + x] = clamp(
                ((0.4 + noise * 0.6) * envelope * 255.0).round() as i32,
                0,
                255,
            ) as u8;
        }
    }
    buf
}

fn build_rake_comb() -> Vec<u8> {
    let mut buf = vec![0u8; MASK_COUNT];
    let tines = [-0.64, -0.32, 0.0, 0.32, 0.64];
    for y in 0..TIP_MASK_DIM {
        let ny = (y as f64 - 64.0) / 56.0;
        for x in 0..TIP_MASK_DIM {
            let nx = (x as f64 - 64.0) / 56.0;
            let dist = nx.hypot(ny);
            if dist >= 1.0 {
                continue;
            }
            let mut max_tine = 0.0f64;
            for &t in &tines {
                let dy = ny - t;
                let tine_dist = dy.abs() / 0.12;
                if tine_dist < 1.0 {
                    let h = 1.0 - tine_dist * tine_dist;
                    if h > max_tine {
                        max_tine = h;
                    }
                }
            }
            let envelope_x = (nx * (PI * 0.5)).cos();
            buf[y * TIP_MASK_DIM + x] =
                clamp((max_tine * envelope_x * 255.0).round() as i32, 0, 255) as u8;
        }
    }
    buf
}

fn build_grunge_blot() -> Vec<u8> {
    let mut buf = vec![0u8; MASK_COUNT];
    for y in 0..TIP_MASK_DIM {
        let ny = (y as f64 - 64.0) / 56.0;
        for x in 0..TIP_MASK_DIM {
            let nx = (x as f64 - 64.0) / 56.0;
            let dist = nx.hypot(ny);
            if dist >= 1.0 {
                continue;
            }
            let streaks = (ny * 16.0 + nx * 5.0).sin() * 0.5 + 0.5;
            let cross = (nx * 18.0).cos() * 0.5 + 0.5;
            let grunge = (streaks * cross).max(0.1);
            let envelope = 1.0 - dist.powf(2.5);
            buf[y * TIP_MASK_DIM + x] =
                clamp((grunge * envelope * 255.0).round() as i32, 0, 255) as u8;
        }
    }
    buf
}
