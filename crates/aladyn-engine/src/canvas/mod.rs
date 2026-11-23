//! ARCcC Pillar 1 - Core Level 5: Tile Engine & Sparse Canvas
//! Manifesto Section 6:
//! - [LAW] Never store a layer as a contiguous bitmap of the document size. Store a sparse grid of tiles.
//! - Reference Tile Size: 128x128 pixels (64 KiB in RGBA8).
//! - Absent tile = transparent. Allocated only on first non-transparent pixel.
//! - Copy-on-Write (ensureUnique) for zero-copy snapshots and history.

use crate::infra::{CowBuffer, EngineTelemetryCollector};
use crate::utils::{union_rect, ColorRGBA, PixelFormat, Rect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const TILE_SIZE: usize = 128;
pub const TILE_PIXEL_COUNT: usize = TILE_SIZE * TILE_SIZE;
pub const TILE_BYTE_SIZE_RGBA8: usize = TILE_PIXEL_COUNT * 4; // 65,536 bytes (64 KiB)

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TileCoord {
    pub tx: i32,
    pub ty: i32,
    pub key: u32,
    pub bounds: Rect,
    pub ref_count: usize,
}

#[derive(Debug, Clone)]
pub struct SparseTile {
    pub tx: i32,
    pub ty: i32,
    buffer: CowBuffer,
}

impl SparseTile {
    pub fn new(tx: i32, ty: i32) -> Self {
        Self {
            tx,
            ty,
            buffer: CowBuffer::new(TILE_BYTE_SIZE_RGBA8),
        }
    }

    pub fn with_buffer(tx: i32, ty: i32, buffer: CowBuffer) -> Self {
        Self { tx, ty, buffer }
    }

    #[inline(always)]
    pub fn tx(&self) -> i32 {
        self.tx
    }

    #[inline(always)]
    pub fn ty(&self) -> i32 {
        self.ty
    }

    pub fn clone_cow(&self) -> Self {
        Self {
            tx: self.tx,
            ty: self.ty,
            buffer: self.buffer.clone_cow(),
        }
    }

    #[inline(always)]
    pub fn view(&self) -> &[u8] {
        self.buffer.view()
    }

    #[inline(always)]
    pub fn ensure_unique(&mut self) -> &mut [u8] {
        self.buffer.ensure_unique()
    }

    #[inline(always)]
    pub fn ref_count(&self) -> usize {
        self.buffer.ref_count()
    }

    pub fn is_completely_transparent(&self) -> bool {
        let data = self.buffer.view();
        let mut i = 3;
        while i < data.len() {
            if data[i] != 0 {
                return false;
            }
            i += 4;
        }
        true
    }
}

#[derive(Debug, Clone)]
pub struct SparseTileGrid {
    pub format: PixelFormat,
    tiles: HashMap<u32, SparseTile>,
    damage_rect: Option<Rect>,
}

impl Default for SparseTileGrid {
    fn default() -> Self {
        Self::new(PixelFormat::RGBA8)
    }
}

impl SparseTileGrid {
    pub fn new(format: PixelFormat) -> Self {
        Self {
            format,
            tiles: HashMap::new(),
            damage_rect: None,
        }
    }

    #[inline(always)]
    pub fn tile_key(tx: i32, ty: i32) -> u32 {
        (((tx + 32768) as u32 & 0xffff) << 16) | ((ty + 32768) as u32 & 0xffff)
    }

    #[inline(always)]
    pub fn pixel_to_tile_coord(px: i32, py: i32) -> (i32, i32, usize, usize) {
        let tx = if px >= 0 {
            px / (TILE_SIZE as i32)
        } else {
            (px - (TILE_SIZE as i32 - 1)) / (TILE_SIZE as i32)
        };
        let ty = if py >= 0 {
            py / (TILE_SIZE as i32)
        } else {
            (py - (TILE_SIZE as i32 - 1)) / (TILE_SIZE as i32)
        };
        let lx = (((px % (TILE_SIZE as i32)) + (TILE_SIZE as i32)) % (TILE_SIZE as i32)) as usize;
        let ly = (((py % (TILE_SIZE as i32)) + (TILE_SIZE as i32)) % (TILE_SIZE as i32)) as usize;
        (tx, ty, lx, ly)
    }

    pub fn clone_cow(&self) -> Self {
        let mut cloned = HashMap::with_capacity(self.tiles.len());
        for (&k, v) in &self.tiles {
            cloned.insert(k, v.clone_cow());
        }
        Self {
            format: self.format,
            tiles: cloned,
            damage_rect: None,
        }
    }

    pub fn get_tile(&self, tx: i32, ty: i32) -> Option<&SparseTile> {
        let key = Self::tile_key(tx, ty);
        self.tiles.get(&key)
    }

    pub fn get_tile_mut(&mut self, tx: i32, ty: i32) -> Option<&mut SparseTile> {
        let key = Self::tile_key(tx, ty);
        self.tiles.get_mut(&key)
    }

    pub fn get_or_create_mutable_tile(&mut self, tx: i32, ty: i32) -> &mut [u8] {
        let key = Self::tile_key(tx, ty);
        self.tiles
            .entry(key)
            .or_insert_with(|| SparseTile::new(tx, ty))
            .ensure_unique()
    }

    pub fn read_pixel(&self, px: f64, py: f64) -> ColorRGBA {
        let ix = px.floor() as i32;
        let iy = py.floor() as i32;
        let (tx, ty, lx, ly) = Self::pixel_to_tile_coord(ix, iy);
        let key = Self::tile_key(tx, ty);
        match self.tiles.get(&key) {
            None => ColorRGBA::new(0, 0, 0, 0),
            Some(tile) => {
                let data = tile.view();
                let offset = (ly * TILE_SIZE + lx) * 4;
                ColorRGBA::new(
                    data[offset],
                    data[offset + 1],
                    data[offset + 2],
                    data[offset + 3],
                )
            }
        }
    }

    pub fn write_pixel(&mut self, px: f64, py: f64, color: ColorRGBA) {
        let ix = px.floor() as i32;
        let iy = py.floor() as i32;
        let (tx, ty, lx, ly) = Self::pixel_to_tile_coord(ix, iy);
        let key = Self::tile_key(tx, ty);

        // Law 12: If alpha == 0 and tile not allocated, do not allocate!
        if color.a == 0 && !self.tiles.contains_key(&key) {
            return;
        }

        let tile = self
            .tiles
            .entry(key)
            .or_insert_with(|| SparseTile::new(tx, ty));
        let data = tile.ensure_unique();
        let offset = (ly * TILE_SIZE + lx) * 4;
        data[offset] = color.r;
        data[offset + 1] = color.g;
        data[offset + 2] = color.b;
        data[offset + 3] = color.a;

        let pixel_rect = Rect::new(ix as f64, iy as f64, 1.0, 1.0);
        self.damage_rect = union_rect(self.damage_rect, Some(pixel_rect));
    }

    #[inline(always)]
    pub fn active_tile_count(&self) -> usize {
        self.tiles.len()
    }

    #[inline(always)]
    pub fn allocated_bytes(&self) -> usize {
        self.tiles.len() * TILE_BYTE_SIZE_RGBA8
    }

    pub fn prune_empty_tiles(&mut self) -> usize {
        let before = self.tiles.len();
        self.tiles
            .retain(|_, tile| !tile.is_completely_transparent());
        let pruned = before - self.tiles.len();
        if pruned > 0 {
            EngineTelemetryCollector::update_tile_memory(
                self.active_tile_count(),
                self.allocated_bytes(),
            );
        }
        pruned
    }

    pub fn mark_damage(&mut self, rect: Rect) {
        self.damage_rect = union_rect(self.damage_rect, Some(rect));
    }

    pub fn take_damage_rect(&mut self) -> Option<Rect> {
        self.damage_rect.take()
    }

    pub fn damage_rect(&self) -> Option<Rect> {
        self.damage_rect
    }

    pub fn tiles(&self) -> &HashMap<u32, SparseTile> {
        &self.tiles
    }

    pub fn tiles_mut(&mut self) -> &mut HashMap<u32, SparseTile> {
        &mut self.tiles
    }

    pub fn entries(&self) -> impl Iterator<Item = (&u32, &SparseTile)> {
        self.tiles.iter()
    }

    pub fn format(&self) -> PixelFormat {
        self.format
    }

    pub fn clear(&mut self) {
        self.tiles.clear();
        self.damage_rect = None;
    }

    pub fn list_tile_coords(&self) -> Vec<TileCoord> {
        self.tiles
            .iter()
            .map(|(&key, tile)| {
                let origin_x = (tile.tx * TILE_SIZE as i32) as f64;
                let origin_y = (tile.ty * TILE_SIZE as i32) as f64;
                TileCoord {
                    tx: tile.tx,
                    ty: tile.ty,
                    key,
                    bounds: Rect::new(origin_x, origin_y, TILE_SIZE as f64, TILE_SIZE as f64),
                    ref_count: 1,
                }
            })
            .collect()
    }

    pub fn set_tile_direct(&mut self, tx: i32, ty: i32, bytes: &[u8]) {
        let key = Self::tile_key(tx, ty);
        let mut tile = SparseTile::new(tx, ty);
        tile.ensure_unique().copy_from_slice(bytes);
        self.tiles.insert(key, tile);
    }
}
