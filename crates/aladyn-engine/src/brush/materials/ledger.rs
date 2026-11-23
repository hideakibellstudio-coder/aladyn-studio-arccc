//! ARCcC Pillar 1 - Core Level 8: Stroke Ink Ledger
//! Per-stroke, per-tile bookkeeping for physical pigment glazing.
//! Overlapping dabs in the SAME stroke glaze up to the flow cap without turning black.

use crate::canvas::{SparseTileGrid, TILE_SIZE};
use std::collections::HashMap;

pub const LEDGER_PLANE_SIZE: usize = TILE_SIZE * TILE_SIZE; // 16,384

#[derive(Clone, Debug)]
pub struct LedgerTilePlane {
    pub tx: i32,
    pub ty: i32,
    pub base_r: [u8; LEDGER_PLANE_SIZE],
    pub base_g: [u8; LEDGER_PLANE_SIZE],
    pub base_b: [u8; LEDGER_PLANE_SIZE],
    pub base_a: [u8; LEDGER_PLANE_SIZE],
    pub coverage: [f32; LEDGER_PLANE_SIZE],
    pub shade: [f32; LEDGER_PLANE_SIZE],
}

impl LedgerTilePlane {
    pub fn new(tx: i32, ty: i32) -> Self {
        Self {
            tx,
            ty,
            base_r: [0; LEDGER_PLANE_SIZE],
            base_g: [0; LEDGER_PLANE_SIZE],
            base_b: [0; LEDGER_PLANE_SIZE],
            base_a: [0; LEDGER_PLANE_SIZE],
            coverage: [0.0; LEDGER_PLANE_SIZE],
            shade: [0.0; LEDGER_PLANE_SIZE],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct StrokeInkLedger {
    planes: HashMap<u32, LedgerTilePlane>,
}

impl StrokeInkLedger {
    pub fn new() -> Self {
        Self {
            planes: HashMap::new(),
        }
    }

    pub fn clear(&mut self) {
        self.planes.clear();
    }

    pub fn get_or_create_plane(&mut self, tx: i32, ty: i32) -> &mut LedgerTilePlane {
        let key = SparseTileGrid::tile_key(tx, ty);
        self.planes
            .entry(key)
            .or_insert_with(|| LedgerTilePlane::new(tx, ty))
    }

    pub fn get_plane(&self, tx: i32, ty: i32) -> Option<&LedgerTilePlane> {
        let key = SparseTileGrid::tile_key(tx, ty);
        self.planes.get(&key)
    }

    pub fn active_planes_count(&self) -> usize {
        self.planes.len()
    }
}
