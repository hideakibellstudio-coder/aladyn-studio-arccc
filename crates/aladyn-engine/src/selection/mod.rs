//! ARCcC Pillar 1 - Core Level 6: Selection & Morphology Engine
//! Rectangular selection, inversion, expansion/contraction, and pixel inclusion check.

use crate::utils::{clamp, intersect_rect, Rect};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectionMask {
    active_rect: Option<Rect>,
    inverted: bool,
}

impl Default for SelectionMask {
    fn default() -> Self {
        Self::new()
    }
}

impl SelectionMask {
    pub fn new() -> Self {
        Self {
            active_rect: None,
            inverted: false,
        }
    }

    pub fn set_rect_selection(
        &mut self,
        rect: Option<Rect>,
        canvas_width: f64,
        canvas_height: f64,
    ) {
        match rect {
            Some(r) if r.width > 1.0 && r.height > 1.0 => {
                let canvas_rect = Rect::new(0.0, 0.0, canvas_width, canvas_height);
                self.active_rect = intersect_rect(r, canvas_rect);
                self.inverted = false;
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

    pub fn expand(&mut self, pixels: f64, canvas_width: f64, canvas_height: f64) {
        if let Some(r) = self.active_rect {
            let nx = clamp(r.x - pixels, 0.0, canvas_width);
            let ny = clamp(r.y - pixels, 0.0, canvas_height);
            let nw = clamp(r.width + pixels * 2.0, 1.0, canvas_width - nx);
            let nh = clamp(r.height + pixels * 2.0, 1.0, canvas_height - ny);
            self.active_rect = Some(Rect::new(nx, ny, nw, nh));
        }
    }

    #[inline(always)]
    pub fn is_selected(&self, px: f64, py: f64) -> bool {
        match self.active_rect {
            None => true,
            Some(r) => {
                let inside = px >= r.x && px < r.x + r.width && py >= r.y && py < r.y + r.height;
                if self.inverted {
                    !inside
                } else {
                    inside
                }
            }
        }
    }

    #[inline(always)]
    pub fn has_selection(&self) -> bool {
        self.active_rect.is_some()
    }

    #[inline(always)]
    pub fn active_rect(&self) -> Option<Rect> {
        self.active_rect
    }

    #[inline(always)]
    pub fn is_inverted(&self) -> bool {
        self.inverted
    }
}
