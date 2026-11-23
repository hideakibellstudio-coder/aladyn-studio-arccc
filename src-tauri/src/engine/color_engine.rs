//! ARCcC Pillar 1 - Native Color Engine: 12-bit LUT & Linear Light Blending
//! Law 8: Optical physics. Blending in linear light (gamma 1.0) prevents dark fringing.

pub struct ColorEngine {
    srgb_to_linear_lut: [f32; 256],
    linear_to_srgb_lut: [u8; 4096],
}

impl ColorEngine {
    pub fn new() -> Self {
        let mut s2l = [0.0f32; 256];
        for i in 0..256 {
            let c = (i as f32) / 255.0;
            s2l[i] = if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            };
        }

        let mut l2s = [0u8; 4096];
        for i in 0..4096 {
            let lin = (i as f32) / 4095.0;
            let srgb = if lin <= 0.0031308 {
                lin * 12.92
            } else {
                1.055 * lin.powf(1.0 / 2.4) - 0.055
            };
            l2s[i] = (srgb * 255.0).clamp(0.0, 255.0).round() as u8;
        }

        Self {
            srgb_to_linear_lut: s2l,
            linear_to_srgb_lut: l2s,
        }
    }

    #[inline(always)]
    pub fn srgb_to_linear(&self, srgb_val: u8) -> f32 {
        self.srgb_to_linear_lut[srgb_val as usize]
    }

    #[inline(always)]
    pub fn linear_to_srgb(&self, lin: f32) -> u8 {
        let idx = (lin.clamp(0.0, 1.0) * 4095.0).round() as usize;
        self.linear_to_srgb_lut[idx]
    }
}
