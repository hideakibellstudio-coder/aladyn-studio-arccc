//! ARCcC Pillar 1 - Core Level 6: Native Selection & Morphology Engine
//! Rectangular selection, inversion, expansion/contraction, and pixel inclusion check.

use crate::engine::types::{Rect, clamp_i32};

#[derive(Debug, Clone, Default)]
pub struct SelectionMask {
    active_rect: Option<Rect>,
    inverted: bool,
}

impl SelectionMask {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_rect_selection(&mut self, rect: Option<Rect>, canvas_width: i32, canvas_height: i32) {
        match rect {
            Some(r) if r.width > 1 && r.height > 1 => {
                let x0 = clamp_i32(r.x, 0, canvas_width);
                let y0 = clamp_i32(r.y, 0, canvas_height);
                let x1 = clamp_i32(r.x + r.width, 0, canvas_width);
                let y1 = clamp_i32(r.y + r.height, 0, canvas_height);
                let w = (x1 - x0).max(0);
                let h = (y1 - y0).max(0);
                if w > 0 && h > 0 {
                    self.active_rect = Some(Rect::new(x0, y0, w, h));
                    self.inverted = false;
                } else {
                    self.active_rect = None;
                    self.inverted = false;
                }
            }
            _ => {
                self.active_rect = None;
                self.inverted = false;
            }
        }
    }

    pub fn clear(&mut self) {
        self.active_rect = None;
        self.inverted = false;
    }

    pub fn invert(&mut self) {
        if self.active_rect.is_some() {
            self.inverted = !self.inverted;
        }
    }

    pub fn expand(&mut self, pixels: i32, canvas_width: i32, canvas_height: i32) {
        if let Some(r) = self.active_rect {
            let nx = clamp_i32(r.x - pixels, 0, canvas_width);
            let ny = clamp_i32(r.y - pixels, 0, canvas_height);
            let nw = clamp_i32(r.width + pixels * 2, 1, canvas_width - nx);
            let nh = clamp_i32(r.height + pixels * 2, 1, canvas_height - ny);
            self.active_rect = Some(Rect::new(nx, ny, nw, nh));
        }
    }

    #[inline(always)]
    pub fn is_selected(&self, px: i32, py: i32) -> bool {
        let Some(r) = self.active_rect else {
            return true;
        };
        let inside = px >= r.x && px < r.x + r.width && py >= r.y && py < r.y + r.height;
        if self.inverted { !inside } else { inside }
    }

    pub fn has_selection(&self) -> bool {
        self.active_rect.is_some()
    }

    pub fn active_rect(&self) -> Option<Rect> {
        self.active_rect
    }

    pub fn is_inverted(&self) -> bool {
        self.inverted
    }
}
