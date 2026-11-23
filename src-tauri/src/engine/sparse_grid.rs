//! ARCcC Pillar 1 - Native Rust Sparse Tile Grid Engine (128x128 px, 64 KiB tiles)
//! Law 2: Every document pixel lives in the SparseTileGrid.
//! Law 6: Zero allocations during steady-state stroke execution.
//! Law 12: Memory proportional to what was painted.

use std::collections::HashMap;
use std::sync::Arc;
use crate::engine::types::{ColorRGBA, Rect, clamp_i32};

pub const TILE_SIZE: usize = 128;
pub const TILE_BYTES: usize = TILE_SIZE * TILE_SIZE * 4; // 65,536 bytes (64 KiB)

#[derive(Clone)]
pub struct TileBuffer {
    pub data: Arc<[u8; TILE_BYTES]>,
}

impl TileBuffer {
    pub fn new_empty() -> Self {
        Self {
            data: Arc::new([0u8; TILE_BYTES]),
        }
    }

    pub fn make_mut(&mut self) -> &mut [u8; TILE_BYTES] {
        Arc::make_mut(&mut self.data)
    }

    pub fn view(&self) -> &[u8; TILE_BYTES] {
        &self.data
    }
}

pub struct SparseTileGrid {
    tiles: HashMap<(i32, i32), TileBuffer>,
    pending_damage: Option<Rect>,
}

impl SparseTileGrid {
    pub fn new() -> Self {
        Self {
            tiles: HashMap::new(),
            pending_damage: None,
        }
    }

    #[inline(always)]
    pub fn pixel_to_tile_coord(x: i32, y: i32) -> (i32, i32, usize, usize) {
        let ts = TILE_SIZE as i32;
        let tx = x.div_euclid(ts);
        let ty = y.div_euclid(ts);
        let lx = x.rem_euclid(ts) as usize;
        let ly = y.rem_euclid(ts) as usize;
        (tx, ty, lx, ly)
    }

    pub fn active_tile_count(&self) -> usize {
        self.tiles.len()
    }

    pub fn allocated_bytes(&self) -> usize {
        self.tiles.len() * TILE_BYTES
    }

    pub fn get_tile(&self, tx: i32, ty: i32) -> Option<&TileBuffer> {
        self.tiles.get(&(tx, ty))
    }

    pub fn get_or_create_mutable_tile(&mut self, tx: i32, ty: i32) -> &mut [u8; TILE_BYTES] {
        let entry = self
            .tiles
            .entry((tx, ty))
            .or_insert_with(TileBuffer::new_empty);
        entry.make_mut()
    }

    pub fn set_tile_shared(&mut self, tx: i32, ty: i32, tile: TileBuffer) {
        self.tiles.insert((tx, ty), tile);
    }

    pub fn read_pixel(&self, x: i32, y: i32) -> ColorRGBA {
        let (tx, ty, lx, ly) = Self::pixel_to_tile_coord(x, y);
        if let Some(tile) = self.get_tile(tx, ty) {
            let offset = (ly * TILE_SIZE + lx) * 4;
            let bytes = tile.view();
            ColorRGBA {
                r: bytes[offset],
                g: bytes[offset + 1],
                b: bytes[offset + 2],
                a: bytes[offset + 3],
            }
        } else {
            ColorRGBA::TRANSPARENT
        }
    }

    pub fn record_damage(&mut self, damage: Rect) {
        self.pending_damage = match self.pending_damage {
            Some(prev) => Some(prev.union(&damage)),
            None => Some(damage),
        };
    }

    pub fn consume_pending_damage_rect(&mut self) -> Option<Rect> {
        self.pending_damage.take()
    }

    pub fn prune_empty_tiles(&mut self) {
        self.tiles.retain(|_, tile| {
            let bytes = tile.view();
            // Check if completely transparent
            bytes.iter().skip(3).step_by(4).any(|&a| a > 0)
        });
    }

    pub fn entries(&self) -> impl Iterator<Item = (&(i32, i32), &TileBuffer)> {
        self.tiles.iter()
    }

    pub fn clone_cow(&self) -> Self {
        Self {
            tiles: self.tiles.clone(),
            pending_damage: self.pending_damage,
        }
    }

    pub fn clear(&mut self) {
        self.tiles.clear();
        self.pending_damage = None;
    }
}
