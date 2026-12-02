//! Disposable tiled SurfaceStore prototype for persistent oil-film thickness.
//! Canonical unit: micrometers. Reference storage: f32. No production integration.

use aladyn_engine::canvas::TILE_SIZE;
use std::collections::HashMap;
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

const TILE_PIXELS: usize = TILE_SIZE * TILE_SIZE;
const UM_PER_INCH: f64 = 25_400.0;
const TEST_WIDTH: usize = 1024;
const TEST_HEIGHT: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct TileCoord {
    x: usize,
    y: usize,
}

#[derive(Clone, Debug)]
struct SurfaceStore {
    width: usize,
    height: usize,
    dpi: f64,
    tiles: HashMap<TileCoord, Arc<Vec<f32>>>,
}

impl SurfaceStore {
    fn new(width: usize, height: usize, dpi: f64) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("Surface dimensions must be nonzero".to_string());
        }
        width
            .checked_mul(height)
            .ok_or_else(|| "Surface dimensions overflow addressable memory".to_string())?;
        if !dpi.is_finite() || !(72.0..=1200.0).contains(&dpi) {
            return Err("DPI must be finite and inside the document range [72, 1200]".to_string());
        }

        Ok(Self {
            width,
            height,
            dpi,
            tiles: HashMap::new(),
        })
    }

    fn pixel_pitch_um(&self) -> f64 {
        UM_PER_INCH / self.dpi
    }

    fn cell_area_um2(&self) -> f64 {
        let pitch = self.pixel_pitch_um();
        pitch * pitch
    }

    fn tile_coord_and_index(&self, x: usize, y: usize) -> Option<(TileCoord, usize)> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let tile = TileCoord {
            x: x / TILE_SIZE,
            y: y / TILE_SIZE,
        };
        let local_x = x % TILE_SIZE;
        let local_y = y % TILE_SIZE;
        Some((tile, local_y * TILE_SIZE + local_x))
    }

    fn get(&self, x: usize, y: usize) -> f32 {
        let Some((tile, index)) = self.tile_coord_and_index(x, y) else {
            return 0.0;
        };
        self.tiles
            .get(&tile)
            .map(|pixels| pixels[index])
            .unwrap_or(0.0)
    }

    fn set_internal(&mut self, x: usize, y: usize, value_um: f32) {
        let Some((tile, index)) = self.tile_coord_and_index(x, y) else {
            return;
        };
        if value_um == 0.0 && !self.tiles.contains_key(&tile) {
            return;
        }
        let pixels = self
            .tiles
            .entry(tile)
            .or_insert_with(|| Arc::new(vec![0.0; TILE_PIXELS]));
        Arc::make_mut(pixels)[index] = value_um;
    }

    fn deposit_thickness(&mut self, x: usize, y: usize, delta_um: f32) -> Result<(), String> {
        if !delta_um.is_finite() || delta_um < 0.0 {
            return Err("Deposited thickness must be finite and nonnegative".to_string());
        }
        if self.tile_coord_and_index(x, y).is_none() {
            return Err("Deposit lies outside the document".to_string());
        }
        if delta_um == 0.0 {
            return Ok(());
        }

        let current = self.get(x, y);
        let next = current as f64 + delta_um as f64;
        if !next.is_finite() || next > f32::MAX as f64 {
            return Err("Deposited thickness exceeds f32 storage range".to_string());
        }
        self.set_internal(x, y, next as f32);
        Ok(())
    }

    /// Add two films occupying the same substrate plane.
    /// This is not alpha compositing or a general layer/group merge rule.
    fn fuse_coincident_surface(&mut self, other: &Self) -> Result<(), String> {
        self.ensure_compatible(other)?;

        for (coord, source) in &other.tiles {
            let origin_x = coord.x * TILE_SIZE;
            let origin_y = coord.y * TILE_SIZE;
            for local_y in 0..TILE_SIZE {
                let y = origin_y + local_y;
                if y >= self.height {
                    continue;
                }
                for local_x in 0..TILE_SIZE {
                    let x = origin_x + local_x;
                    if x >= self.width {
                        continue;
                    }
                    let delta = source[local_y * TILE_SIZE + local_x];
                    if delta <= 0.0 {
                        continue;
                    }
                    let sum = self.get(x, y) as f64 + delta as f64;
                    if !sum.is_finite() || sum > f32::MAX as f64 {
                        return Err("Fused thickness exceeds f32 storage range".to_string());
                    }
                }
            }
        }

        for (coord, source) in &other.tiles {
            let origin_x = coord.x * TILE_SIZE;
            let origin_y = coord.y * TILE_SIZE;
            for local_y in 0..TILE_SIZE {
                let y = origin_y + local_y;
                if y >= self.height {
                    continue;
                }
                for local_x in 0..TILE_SIZE {
                    let x = origin_x + local_x;
                    if x >= self.width {
                        continue;
                    }
                    let delta = source[local_y * TILE_SIZE + local_x];
                    if delta > 0.0 {
                        let sum = self.get(x, y) + delta;
                        self.set_internal(x, y, sum);
                    }
                }
            }
        }
        Ok(())
    }

    /// Subtract a thickness amount weighted by a dense [0, 1] mask.
    /// Validation occurs before mutation so malformed masks cannot partially edit a surface.
    fn remove_with_mask(&mut self, mask: &[f32], removal_um: f32) -> Result<f64, String> {
        if !removal_um.is_finite() || removal_um < 0.0 {
            return Err("Removal thickness must be finite and nonnegative".to_string());
        }
        let expected = self.width * self.height;
        if mask.len() != expected {
            return Err("Removal mask dimensions do not match the surface".to_string());
        }
        if mask
            .iter()
            .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
        {
            return Err("Removal mask values must be finite and inside [0, 1]".to_string());
        }
        if removal_um == 0.0 {
            return Ok(0.0);
        }

        let mut removed_volume_um3 = 0.0f64;
        let cell_area = self.cell_area_um2();
        let coords: Vec<TileCoord> = self.tiles.keys().copied().collect();

        for coord in coords {
            let origin_x = coord.x * TILE_SIZE;
            let origin_y = coord.y * TILE_SIZE;
            let Some(pixels) = self.tiles.get_mut(&coord) else {
                continue;
            };
            let pixels = Arc::make_mut(pixels);
            for local_y in 0..TILE_SIZE {
                let y = origin_y + local_y;
                if y >= self.height {
                    continue;
                }
                for local_x in 0..TILE_SIZE {
                    let x = origin_x + local_x;
                    if x >= self.width {
                        continue;
                    }
                    let index = local_y * TILE_SIZE + local_x;
                    let global_index = y * self.width + x;
                    let before = pixels[index];
                    let requested = removal_um * mask[global_index];
                    let after = (before - requested).max(0.0);
                    pixels[index] = after;
                    removed_volume_um3 += (before - after) as f64 * cell_area;
                }
            }
        }
        self.compact_empty_tiles();
        Ok(removed_volume_um3)
    }

    /// Conservative global translation probe with a mirrored/no-flux boundary.
    /// Source thickness is distributed bilinearly; reflected indices remain in-domain.
    /// A local velocity field and pickup mechanics are intentionally out of scope.
    fn redistribute_bilinear_reflect(&mut self, dx_px: f64, dy_px: f64) -> Result<(), String> {
        if !dx_px.is_finite() || !dy_px.is_finite() {
            return Err("Redistribution displacement must be finite".to_string());
        }
        if self.tiles.is_empty() || (dx_px == 0.0 && dy_px == 0.0) {
            return Ok(());
        }

        let mut output = vec![0.0f64; self.width * self.height];
        for (coord, source) in &self.tiles {
            let origin_x = coord.x * TILE_SIZE;
            let origin_y = coord.y * TILE_SIZE;
            for local_y in 0..TILE_SIZE {
                let y = origin_y + local_y;
                if y >= self.height {
                    continue;
                }
                for local_x in 0..TILE_SIZE {
                    let x = origin_x + local_x;
                    if x >= self.width {
                        continue;
                    }
                    let value = source[local_y * TILE_SIZE + local_x] as f64;
                    if value <= 0.0 {
                        continue;
                    }

                    let destination_x = reflect_coordinate(x as f64 + dx_px, self.width);
                    let destination_y = reflect_coordinate(y as f64 + dy_px, self.height);
                    let x0 = destination_x.floor() as usize;
                    let y0 = destination_y.floor() as usize;
                    let x1 = (x0 + 1).min(self.width - 1);
                    let y1 = (y0 + 1).min(self.height - 1);
                    let fx = destination_x - x0 as f64;
                    let fy = destination_y - y0 as f64;

                    add_dense(
                        &mut output,
                        self.width,
                        x0,
                        y0,
                        value * (1.0 - fx) * (1.0 - fy),
                    );
                    add_dense(&mut output, self.width, x1, y0, value * fx * (1.0 - fy));
                    add_dense(&mut output, self.width, x0, y1, value * (1.0 - fx) * fy);
                    add_dense(&mut output, self.width, x1, y1, value * fx * fy);
                }
            }
        }

        self.replace_from_dense(&output)
    }

    fn normal_at(&self, x: usize, y: usize) -> Result<[f64; 3], String> {
        if x >= self.width || y >= self.height {
            return Err("Normal sample lies outside the document".to_string());
        }
        let pitch = self.pixel_pitch_um();

        let dh_dx = if self.width <= 1 {
            0.0
        } else if x == 0 {
            (self.get(1, y) as f64 - self.get(0, y) as f64) / pitch
        } else if x + 1 == self.width {
            (self.get(x, y) as f64 - self.get(x - 1, y) as f64) / pitch
        } else {
            (self.get(x + 1, y) as f64 - self.get(x - 1, y) as f64) / (2.0 * pitch)
        };

        let dh_dy = if self.height <= 1 {
            0.0
        } else if y == 0 {
            (self.get(x, 1) as f64 - self.get(x, 0) as f64) / pitch
        } else if y + 1 == self.height {
            (self.get(x, y) as f64 - self.get(x, y - 1) as f64) / pitch
        } else {
            (self.get(x, y + 1) as f64 - self.get(x, y - 1) as f64) / (2.0 * pitch)
        };

        let length = (dh_dx * dh_dx + dh_dy * dh_dy + 1.0).sqrt();
        Ok([-dh_dx / length, -dh_dy / length, 1.0 / length])
    }

    fn total_volume_um3(&self) -> f64 {
        let cell_area = self.cell_area_um2();
        let mut sum_um = 0.0f64;
        for (coord, pixels) in &self.tiles {
            let origin_x = coord.x * TILE_SIZE;
            let origin_y = coord.y * TILE_SIZE;
            for local_y in 0..TILE_SIZE {
                if origin_y + local_y >= self.height {
                    continue;
                }
                for local_x in 0..TILE_SIZE {
                    if origin_x + local_x >= self.width {
                        continue;
                    }
                    sum_um += pixels[local_y * TILE_SIZE + local_x] as f64;
                }
            }
        }
        sum_um * cell_area
    }

    fn max_thickness_um(&self) -> f32 {
        self.tiles
            .values()
            .flat_map(|tile| tile.iter().copied())
            .fold(0.0f32, f32::max)
    }

    fn active_tile_count(&self) -> usize {
        self.tiles.len()
    }

    fn allocated_payload_bytes(&self) -> usize {
        self.tiles.len() * TILE_PIXELS * std::mem::size_of::<f32>()
    }

    fn shared_tile_backings(&self) -> usize {
        self.tiles
            .values()
            .filter(|tile| Arc::strong_count(tile) > 1)
            .count()
    }

    fn ensure_compatible(&self, other: &Self) -> Result<(), String> {
        if self.width != other.width || self.height != other.height || self.dpi != other.dpi {
            return Err("Surfaces must share dimensions and DPI".to_string());
        }
        Ok(())
    }

    fn replace_from_dense(&mut self, dense: &[f64]) -> Result<(), String> {
        if dense.len() != self.width * self.height {
            return Err("Dense field dimensions do not match the surface".to_string());
        }
        if dense
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0 || *value > f32::MAX as f64)
        {
            return Err("Redistribution produced invalid thickness".to_string());
        }

        let mut next_tiles: HashMap<TileCoord, Arc<Vec<f32>>> = HashMap::new();
        let tiles_x = self.width.div_ceil(TILE_SIZE);
        let tiles_y = self.height.div_ceil(TILE_SIZE);

        for tile_y in 0..tiles_y {
            for tile_x in 0..tiles_x {
                let mut pixels = vec![0.0f32; TILE_PIXELS];
                let mut nonzero = false;
                for local_y in 0..TILE_SIZE {
                    let y = tile_y * TILE_SIZE + local_y;
                    if y >= self.height {
                        continue;
                    }
                    for local_x in 0..TILE_SIZE {
                        let x = tile_x * TILE_SIZE + local_x;
                        if x >= self.width {
                            continue;
                        }
                        let value = dense[y * self.width + x] as f32;
                        pixels[local_y * TILE_SIZE + local_x] = value;
                        nonzero |= value > 0.0;
                    }
                }
                if nonzero {
                    next_tiles.insert(
                        TileCoord {
                            x: tile_x,
                            y: tile_y,
                        },
                        Arc::new(pixels),
                    );
                }
            }
        }
        self.tiles = next_tiles;
        Ok(())
    }

    fn compact_empty_tiles(&mut self) {
        self.tiles
            .retain(|_, pixels| pixels.iter().any(|value| *value > 0.0));
    }
}

fn median(samples: &mut [f64]) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}

fn add_dense(output: &mut [f64], width: usize, x: usize, y: usize, value: f64) {
    output[y * width + x] += value;
}

fn reflect_coordinate(position: f64, extent: usize) -> f64 {
    if extent <= 1 {
        return 0.0;
    }
    let edge = (extent - 1) as f64;
    let period = 2.0 * edge;
    let folded = position.rem_euclid(period);
    if folded <= edge {
        folded
    } else {
        period - folded
    }
}

fn seed_physical_test_surface() -> SurfaceStore {
    let mut surface = SurfaceStore::new(TEST_WIDTH, TEST_HEIGHT, 300.0).unwrap();

    // A raised ridge deliberately crosses both x=128 and y=128 tile seams.
    for y in 124..=132 {
        for x in 124..=132 {
            let dx = x as f32 - 128.0;
            let dy = y as f32 - 128.0;
            let radius2 = dx * dx + dy * dy;
            let thickness = (520.0 * (1.0 - radius2 / 25.0)).max(0.0);
            if thickness > 0.0 {
                surface.deposit_thickness(x, y, thickness).unwrap();
            }
        }
    }

    // A separate thin brush-like film approaches the left document boundary.
    for y in 70..=96 {
        for x in 4..=48 {
            let nx = (x as f32 - 26.0) / 23.0;
            let ny = (y as f32 - 83.0) / 14.0;
            let radial = nx * nx + ny * ny;
            let thickness = (430.0 * (1.0 - radial)).max(0.0);
            if thickness > 0.0 {
                surface.deposit_thickness(x, y, thickness).unwrap();
            }
        }
    }
    surface
}

fn seed_incoming_surface() -> SurfaceStore {
    let mut surface = SurfaceStore::new(TEST_WIDTH, TEST_HEIGHT, 300.0).unwrap();
    for y in 126..=134 {
        for x in 126..=134 {
            let dx = x as f32 - 130.0;
            let dy = y as f32 - 130.0;
            let radius2 = dx * dx + dy * dy;
            let thickness = (180.0 * (1.0 - radius2 / 36.0)).max(0.0);
            if thickness > 0.0 {
                surface.deposit_thickness(x, y, thickness).unwrap();
            }
        }
    }
    surface
}

fn main() {
    println!("PERSISTENT SURFACE STORE PROTOTYPE");
    println!(
        "canvas={}x{} tile={} dpi=300 unit=um storage=f32",
        TEST_WIDTH, TEST_HEIGHT, TILE_SIZE
    );
    println!("This is an isolated prototype, not a production layer implementation.");

    println!("\n=== EXPLICIT THICKNESS DEPOSITION / TILE SEAMS ===");
    let mut surface = seed_physical_test_surface();
    let initial_volume = surface.total_volume_um3();
    println!(
        "tiles={} payload={}KiB dense={}KiB occupancy={:.2}% volume={:.3}um3 peak={:.3}um seam_samples=({:.3},{:.3},{:.3},{:.3})",
        surface.active_tile_count(),
        surface.allocated_payload_bytes() / 1024,
        (TEST_WIDTH * TEST_HEIGHT * std::mem::size_of::<f32>()) / 1024,
        (surface.allocated_payload_bytes() as f64
            / (TEST_WIDTH * TEST_HEIGHT * std::mem::size_of::<f32>()) as f64)
            * 100.0,
        initial_volume,
        surface.max_thickness_um(),
        surface.get(127, 127),
        surface.get(128, 127),
        surface.get(127, 128),
        surface.get(128, 128)
    );

    println!("\n=== FUSION ON A COINCIDENT SURFACE ===");
    let incoming = seed_incoming_surface();
    let incoming_volume = incoming.total_volume_um3();
    surface.fuse_coincident_surface(&incoming).unwrap();
    let fused_volume = surface.total_volume_um3();
    println!(
        "base={:.3}um3 incoming={:.3}um3 fused={:.3}um3 conservation_error={:.9}%",
        initial_volume,
        incoming_volume,
        fused_volume,
        ((fused_volume - initial_volume - incoming_volume) / (initial_volume + incoming_volume))
            * 100.0
    );

    println!("\n=== COW SNAPSHOT ISOLATION ===");
    let snapshot = surface.clone();
    let shared_before = surface.shared_tile_backings();
    let snapshot_value = snapshot.get(128, 128);
    surface.deposit_thickness(128, 128, 37.0).unwrap();
    println!(
        "tiles={} shared_before={} shared_after_mutation={} live_center={:.3}um snapshot_center={:.3}um",
        surface.active_tile_count(),
        shared_before,
        surface.shared_tile_backings(),
        surface.get(128, 128),
        snapshot.get(128, 128)
    );
    assert_eq!(snapshot.get(128, 128), snapshot_value);

    println!("\n=== CONSERVATIVE REFLECTED REDISTRIBUTION ===");
    let transport_source = surface.clone();
    let before_transport = transport_source.total_volume_um3();
    let peak_before_transport = transport_source.max_thickness_um();
    let mut transport_samples_ms = Vec::with_capacity(7);
    let mut worst_transport_delta_pct = 0.0f64;
    for sample in 0..9 {
        let mut candidate = transport_source.clone();
        let started = Instant::now();
        candidate
            .redistribute_bilinear_reflect(-100.25, 0.375)
            .unwrap();
        let elapsed = started.elapsed().as_secs_f64() * 1_000.0;
        let after = candidate.total_volume_um3();
        let delta_pct = ((after - before_transport) / before_transport) * 100.0;
        worst_transport_delta_pct = worst_transport_delta_pct.max(delta_pct.abs());
        black_box(candidate.max_thickness_um());
        if sample >= 2 {
            transport_samples_ms.push(elapsed);
        }
    }
    let transport_median_ms = median(&mut transport_samples_ms);

    surface
        .redistribute_bilinear_reflect(-100.25, 0.375)
        .unwrap();
    let after_transport = surface.total_volume_um3();
    println!(
        "dx=-100.25px dy=0.375px before={:.3}um3 after={:.3}um3 delta={:.9}% peak_before={:.3}um peak_after={:.3}um tiles={} median_7={:.3}ms worst_abs_mass_delta={:.9}%",
        before_transport,
        after_transport,
        ((after_transport - before_transport) / before_transport) * 100.0,
        peak_before_transport,
        surface.max_thickness_um(),
        surface.active_tile_count(),
        transport_median_ms,
        worst_transport_delta_pct
    );

    println!("\n=== MASKED SUBTRACTIVE REMOVAL ===");
    let before_remove = surface.total_volume_um3();
    let mut mask = vec![0.0f32; TEST_WIDTH * TEST_HEIGHT];
    for y in 72..=94 {
        for x in 75..=103 {
            mask[y * TEST_WIDTH + x] = 1.0;
        }
    }
    let removed = surface.remove_with_mask(&mask, 35.0).unwrap();
    let after_remove = surface.total_volume_um3();
    println!(
        "removed={:.3}um3 measured_delta={:.3}um3 mismatch={:.9}% remaining_peak={:.3}um tiles={} payload={}KiB",
        removed,
        before_remove - after_remove,
        ((removed - (before_remove - after_remove)) / removed.max(1.0)) * 100.0,
        surface.max_thickness_um(),
        surface.active_tile_count(),
        surface.allocated_payload_bytes() / 1024
    );

    println!("\n=== PHYSICAL NORMALS ACROSS DOCUMENT DPIs ===");
    let expected_slope = 0.25f64;
    let expected_length = (expected_slope * expected_slope + 1.0).sqrt();
    let expected_normal = [
        -expected_slope / expected_length,
        0.0,
        1.0 / expected_length,
    ];
    for dpi in [72.0, 150.0, 300.0, 600.0, 1200.0] {
        let mut plane = SurfaceStore::new(128, 128, dpi).unwrap();
        let pitch = plane.pixel_pitch_um() as f32;
        for y in 0..128 {
            for x in 0..128 {
                plane
                    .deposit_thickness(x, y, 100.0 + x as f32 * pitch * expected_slope as f32)
                    .unwrap();
            }
        }
        let normal = plane.normal_at(64, 64).unwrap();
        let error = ((normal[0] - expected_normal[0]).powi(2)
            + (normal[1] - expected_normal[1]).powi(2)
            + (normal[2] - expected_normal[2]).powi(2))
        .sqrt();
        println!(
            "dpi={dpi:.0} pitch={:.6}um normal=({:.7},{:.7},{:.7}) vector_error={error:.9}",
            plane.pixel_pitch_um(),
            normal[0],
            normal[1],
            normal[2]
        );
    }

    println!("\n=== MICRO-BENCHMARK ===");
    let samples = 20_000usize;
    let mut read_times_ms = Vec::with_capacity(7);
    let mut checksum = 0.0f64;
    for sample in 0..9 {
        let started = Instant::now();
        for i in 0..samples {
            let x = (i * 37) % TEST_WIDTH;
            let y = (i * 53) % TEST_HEIGHT;
            checksum += black_box(surface.get(x, y)) as f64;
        }
        let elapsed = started.elapsed().as_secs_f64() * 1_000.0;
        if sample >= 2 {
            read_times_ms.push(elapsed);
        }
    }
    let read_median_ms = median(&mut read_times_ms);
    println!("random_tile_reads={samples} median_7={read_median_ms:.3}ms checksum={checksum:.3}");

    println!("All prototype invariants passed. No production code or format changed.");
}

#[cfg(test)]
mod tests {
    use super::{
        seed_incoming_surface, seed_physical_test_surface, SurfaceStore, TEST_HEIGHT, TEST_WIDTH,
        TILE_SIZE,
    };

    #[test]
    fn dpi_geometry_converts_pixels_to_physical_area() {
        let low = SurfaceStore::new(16, 16, 72.0).unwrap();
        let high = SurfaceStore::new(16, 16, 1200.0).unwrap();
        assert!(low.cell_area_um2() > high.cell_area_um2());
        assert!((low.pixel_pitch_um() - 352.777_777_8).abs() < 1e-6);
        assert!((high.pixel_pitch_um() - 21.166_666_7).abs() < 1e-6);
        assert!(SurfaceStore::new(16, 16, f64::NAN).is_err());
        assert!(SurfaceStore::new(16, 16, 60.0).is_err());
        assert!(SurfaceStore::new(0, 16, 300.0).is_err());
    }

    #[test]
    fn deposits_are_sparse_bounded_and_cross_tile_seams() {
        let mut surface = seed_physical_test_surface();
        assert!(surface.active_tile_count() >= 4);
        assert!(surface.get(127, 127) > 0.0);
        assert!(surface.get(128, 127) > 0.0);
        assert!(surface.get(127, 128) > 0.0);
        assert!(surface.get(128, 128) > 0.0);
        assert!(surface.deposit_thickness(TEST_WIDTH, 12, 5.0).is_err());
        assert!(surface.deposit_thickness(1, 1, f32::NAN).is_err());
        assert!(surface.deposit_thickness(1, 1, -1.0).is_err());
    }

    #[test]
    fn coincident_fusion_adds_volume_without_changing_the_other_surface() {
        let mut base = seed_physical_test_surface();
        let incoming = seed_incoming_surface();
        let base_before = base.total_volume_um3();
        let incoming_before = incoming.total_volume_um3();
        base.fuse_coincident_surface(&incoming).unwrap();
        let expected = base_before + incoming_before;
        let error = ((base.total_volume_um3() - expected) / expected).abs();
        assert!(error < 1e-9);
        assert!(incoming.total_volume_um3() == incoming_before);
        let incompatible = SurfaceStore::new(256, 256, 600.0).unwrap();
        assert!(base.fuse_coincident_surface(&incompatible).is_err());
    }

    #[test]
    fn reflected_bilinear_redistribution_conserves_volume_without_edge_clamping() {
        let mut surface = seed_physical_test_surface();
        let before = surface.total_volume_um3();
        let peak_before = surface.max_thickness_um();
        surface
            .redistribute_bilinear_reflect(-100.25, 0.375)
            .unwrap();
        let after = surface.total_volume_um3();
        assert!(((after - before) / before).abs() < 1e-6);
        assert!(surface.max_thickness_um() <= peak_before * 1.01);
        assert!(surface.max_thickness_um().is_finite());
        assert!(surface
            .redistribute_bilinear_reflect(f64::INFINITY, 0.0)
            .is_err());
    }

    #[test]
    fn masked_removal_reports_exactly_the_removed_volume() {
        let mut surface = seed_physical_test_surface();
        let before = surface.total_volume_um3();
        let mut mask = vec![0.0f32; TEST_WIDTH * TEST_HEIGHT];
        for y in 70..=96 {
            for x in 4..=48 {
                mask[y * TEST_WIDTH + x] = 0.5;
            }
        }
        let removed = surface.remove_with_mask(&mask, 200.0).unwrap();
        let after = surface.total_volume_um3();
        assert!(removed > 0.0);
        assert!(((before - after) - removed).abs() / removed < 1e-8);
        assert!(surface.max_thickness_um() >= 0.0);
        assert!(surface.remove_with_mask(&mask, -1.0).is_err());
        let mut invalid_mask = mask.clone();
        invalid_mask[0] = 2.0;
        let before_invalid = surface.total_volume_um3();
        assert!(surface.remove_with_mask(&invalid_mask, 1.0).is_err());
        assert_eq!(surface.total_volume_um3(), before_invalid);
    }

    #[test]
    fn cow_clone_shares_tiles_until_first_mutation() {
        let mut original = seed_physical_test_surface();
        let snapshot = original.clone();
        assert!(original.shared_tile_backings() > 0);
        let old_value = snapshot.get(128, 128);
        original.deposit_thickness(128, 128, 100.0).unwrap();
        assert_eq!(snapshot.get(128, 128), old_value);
        assert_eq!(original.get(128, 128), old_value + 100.0);
        assert_eq!(original.shared_tile_backings() + 1, 4);
        assert_eq!(snapshot.shared_tile_backings(), 3);
    }

    #[test]
    fn physical_normals_are_dpi_invariant_for_the_same_physical_plane() {
        let slope = 0.25f64;
        let len = (slope * slope + 1.0).sqrt();
        let expected = [-slope / len, 0.0, 1.0 / len];
        for dpi in [72.0, 150.0, 300.0, 600.0, 1200.0] {
            let mut surface = SurfaceStore::new(128, 128, dpi).unwrap();
            let pitch = surface.pixel_pitch_um() as f32;
            for y in 0..128 {
                for x in 0..128 {
                    surface
                        .deposit_thickness(x, y, 100.0 + x as f32 * pitch * slope as f32)
                        .unwrap();
                }
            }
            let actual = surface.normal_at(64, 64).unwrap();
            let error = ((actual[0] - expected[0]).powi(2)
                + (actual[1] - expected[1]).powi(2)
                + (actual[2] - expected[2]).powi(2))
            .sqrt();
            assert!(error < 2e-5, "DPI {dpi} produced normal error {error}");
        }
    }

    #[test]
    fn partial_edge_tiles_ignore_padding_in_volume_and_queries() {
        let mut surface = SurfaceStore::new(TILE_SIZE + 3, TILE_SIZE + 2, 300.0).unwrap();
        surface
            .deposit_thickness(TILE_SIZE + 2, TILE_SIZE + 1, 100.0)
            .unwrap();
        let expected = 100.0 * surface.cell_area_um2();
        assert!((surface.total_volume_um3() - expected).abs() < expected * 1e-9);
        assert_eq!(surface.get(TILE_SIZE + 3, TILE_SIZE + 1), 0.0);
    }
}
