//! Real-renderer workload benchmark for persistent Heightfield candidates.
//! The production oil renderer creates the reference coverage field; candidate
//! stores are built afterward and remain isolated from the production layer path.

use aladyn_engine::brush::materials::{
    MaterialRenderContext, OilSweptStrokeRenderer, StrokeInkLedger,
};
use aladyn_engine::brush::{BrushEngine, BrushPresetEngine};
use aladyn_engine::canvas::{SparseTileGrid, TILE_PIXEL_COUNT, TILE_SIZE};
use aladyn_engine::utils::{ColorRGBA, DabInstance, PixelFormat, PointerSample, SymmetryMode};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::hint::black_box;
use std::mem::size_of;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

const CANVAS_WIDTH: usize = 1024;
const CANVAS_HEIGHT: usize = 768;
const PATH_TABLE_SIZE: usize = 8192;
const HISTORY_VERSIONS: usize = 50;
const RENDER_SAMPLES: usize = 5;
const BENCH_SAMPLES: usize = 9;
const BENCH_WARMUPS: usize = 2;
const INPUT_RATES_HZ: [f64; 2] = [60.0, 120.0];
const BRUSH_SIZES: [f64; 3] = [18.0, 42.0, 84.0];

struct Meter;
static LIVE_BYTES: AtomicIsize = AtomicIsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            LIVE_BYTES.fetch_add(layout.size() as isize, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE_BYTES.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, new_size: usize) -> *mut u8 {
        let next = System.realloc(ptr, old, new_size);
        if !next.is_null() {
            LIVE_BYTES.fetch_add(new_size as isize - old.size() as isize, Ordering::Relaxed);
        }
        next
    }
}

#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn live_bytes() -> isize {
    LIVE_BYTES.load(Ordering::Relaxed)
}

#[derive(Clone, Copy)]
struct PathShape {
    id: &'static str,
    amplitude: f64,
    cycles: f64,
}

const PATHS: [PathShape; 3] = [
    PathShape {
        id: "straight",
        amplitude: 0.0,
        cycles: 1.0,
    },
    PathShape {
        id: "broad_curve",
        amplitude: 230.0,
        cycles: 1.5,
    },
    PathShape {
        id: "tight_turns",
        amplitude: 250.0,
        cycles: 4.0,
    },
];

struct ObservedTile {
    key: u32,
    tx: i32,
    ty: i32,
    rgba: Vec<u8>,
    height_f32: Vec<f32>,
}

struct RealStroke {
    shape_id: &'static str,
    brush_size: f64,
    input_rate_hz: f64,
    path_length: f64,
    pose_count: usize,
    render_ms: f64,
    metrics: (u64, u64, u64, u64),
    tiles: Vec<ObservedTile>,
}

trait HeightSample: Copy + Default + Send + Sync + 'static {
    const LABEL: &'static str;
    fn encode(value: f32) -> Self;
    fn decode(self) -> f32;
}

impl HeightSample for f32 {
    const LABEL: &'static str = "f32";

    #[inline]
    fn encode(value: f32) -> Self {
        value
    }

    #[inline]
    fn decode(self) -> f32 {
        self
    }
}

impl HeightSample for u16 {
    const LABEL: &'static str = "f16";

    #[inline]
    fn encode(value: f32) -> Self {
        f32_to_f16(value)
    }

    #[inline]
    fn decode(self) -> f32 {
        f16_to_f32(self)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Pixel<T> {
    rgba: [u8; 4],
    height: T,
}

#[derive(Clone)]
struct SidecarStore<T> {
    colors: HashMap<u32, Arc<Vec<u8>>>,
    heights: HashMap<u32, Arc<Vec<T>>>,
}

#[derive(Clone)]
struct InterleavedStore<T> {
    tiles: HashMap<u32, Arc<Vec<Pixel<T>>>>,
}

fn path_point(t: f64, shape: PathShape) -> (f64, f64) {
    (
        80.0 + 864.0 * t,
        CANVAS_HEIGHT as f64 * 0.5
            + shape.amplitude * (std::f64::consts::TAU * shape.cycles * t).sin(),
    )
}

fn tangent(t: f64, shape: PathShape) -> f64 {
    (shape.amplitude
        * std::f64::consts::TAU
        * shape.cycles
        * (std::f64::consts::TAU * shape.cycles * t).cos())
    .atan2(864.0)
}

fn path_table(shape: PathShape) -> Vec<(f64, f64)> {
    let mut table = Vec::with_capacity(PATH_TABLE_SIZE + 1);
    let (mut previous_x, mut previous_y) = path_point(0.0, shape);
    let mut distance = 0.0;
    table.push((0.0, 0.0));

    for index in 1..=PATH_TABLE_SIZE {
        let t = index as f64 / PATH_TABLE_SIZE as f64;
        let (x, y) = path_point(t, shape);
        distance += (x - previous_x).hypot(y - previous_y);
        table.push((t, distance));
        previous_x = x;
        previous_y = y;
    }

    table
}

fn t_at_distance(table: &[(f64, f64)], target: f64) -> f64 {
    let mut low = 0usize;
    let mut high = table.len() - 1;

    while low + 1 < high {
        let middle = (low + high) / 2;
        if table[middle].1 < target {
            low = middle;
        } else {
            high = middle;
        }
    }

    let (t0, d0) = table[low];
    let (t1, d1) = table[high];
    let fraction = if d1 > d0 {
        (target - d0) / (d1 - d0)
    } else {
        0.0
    };
    t0 + (t1 - t0) * fraction.clamp(0.0, 1.0)
}

fn render_real_stroke_once(
    shape: PathShape,
    brush_size: f64,
    input_rate_hz: f64,
    presets: &BrushPresetEngine,
) -> RealStroke {
    let table = path_table(shape);
    let path_length = table.last().expect("path length").1;

    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = brush_size;
    preset.spacing_ratio = 0.08;
    preset.texture_strength = 0.65;
    preset.wet_mix = 0.35;

    let oil = preset.oil_params.as_mut().expect("oil parameters");
    oil.bristle_grooves = 0.55;
    oil.viscosity = 0.75;
    oil.impasto_depth = 0.65;
    oil.paint_depletion = 0.0;

    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let mut ledger = StrokeInkLedger::new();
    let mut renderer = OilSweptStrokeRenderer::new();

    // Match the established swept-oil benchmark: 1000 document pixels per second.
    let intervals = (path_length / 1000.0 * input_rate_hz).round().max(1.0) as usize;
    let pose_count_target = intervals + 1;
    let pose_spacing = path_length / intervals as f64;
    let started = Instant::now();

    let mut final_dab: Option<DabInstance> = None;
    let mut final_distance = 0.0;

    for pose_index in 0..pose_count_target {
        let distance = if pose_index + 1 == pose_count_target {
            path_length
        } else {
            pose_index as f64 * pose_spacing
        };
        let t = t_at_distance(&table, distance);
        let (x, y) = path_point(t, shape);
        let phase = std::f64::consts::TAU * distance / path_length.max(1.0);
        let sample = PointerSample {
            x,
            y,
            pressure: 0.35 + 0.60 * (0.5 - 0.5 * (phase * 1.5).cos()),
            tilt_x: 22.0 * phase.sin(),
            tilt_y: 16.0 * (phase * 0.7).cos(),
            timestamp_ms: distance,
        };

        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            tangent(t, shape),
            &preset,
            ColorRGBA::new(212, 112, 42, 255),
            CANVAS_WIDTH as f64,
            CANVAS_HEIGHT as f64,
            SymmetryMode::None,
            None,
        );
        assert_eq!(dabs.len(), 1, "oil preset must produce one pose");

        let dab = &dabs[0];
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: CANVAS_WIDTH as f64,
            canvas_height: CANVAS_HEIGHT as f64,
            alpha_lock: false,
            selection: None,
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: distance,
        };

        if pose_index == 0 {
            let _ = renderer.begin(dab, distance, &preset, &mut context);
        } else {
            let _ = renderer.extend(dab, distance, &preset, &mut context);
        }

        final_dab = Some(dab.clone());
        final_distance = distance;
    }

    if let Some(dab) = final_dab.as_ref() {
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: CANVAS_WIDTH as f64,
            canvas_height: CANVAS_HEIGHT as f64,
            alpha_lock: false,
            selection: None,
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: final_distance,
        };
        let _ = renderer.finish(dab, final_distance, &preset, &mut context);
    }

    let render_ms = started.elapsed().as_secs_f64() * 1000.0;
    let metrics = renderer.metrics();

    let mut tiles = Vec::new();
    for ty in 0..CANVAS_HEIGHT.div_ceil(TILE_SIZE) as i32 {
        for tx in 0..CANVAS_WIDTH.div_ceil(TILE_SIZE) as i32 {
            let plane = match ledger.get_plane(tx, ty) {
                Some(plane) => plane,
                None => continue,
            };
            let rgba = grid
                .get_tile(tx, ty)
                .map(|tile| tile.view().to_vec())
                .unwrap_or_else(|| vec![0; TILE_PIXEL_COUNT * 4]);

            tiles.push(ObservedTile {
                key: SparseTileGrid::tile_key(tx, ty),
                tx,
                ty,
                rgba,
                height_f32: plane.coverage.to_vec(),
            });
        }
    }

    assert!(!tiles.is_empty(), "real renderer must produce height tiles");

    RealStroke {
        shape_id: shape.id,
        brush_size,
        input_rate_hz,
        path_length,
        pose_count: pose_count_target,
        render_ms,
        metrics: (
            metrics.tiles_visited,
            metrics.candidate_pixels,
            metrics.covered_pixels,
            metrics.deposited_pixels,
        ),
        tiles,
    }
}
fn stroke_hash(stroke: &RealStroke) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for tile in &stroke.tiles {
        for byte in tile.key.to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        for byte in &tile.rgba {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        for height in &tile.height_f32 {
            for byte in height.to_bits().to_le_bytes() {
                hash ^= byte as u64;
                hash = hash.wrapping_mul(0x100000001b3);
            }
        }
    }
    hash
}

fn render_real_stroke(
    shape: PathShape,
    brush_size: f64,
    input_rate_hz: f64,
    presets: &BrushPresetEngine,
) -> RealStroke {
    // One warm-up, then five measured renders. Both RGBA and raw f32 height
    // must remain bitwise-identical across all repetitions.
    let mut reference = render_real_stroke_once(shape, brush_size, input_rate_hz, presets);
    let expected_hash = stroke_hash(&reference);
    let mut timings = Vec::with_capacity(RENDER_SAMPLES);

    for _ in 0..RENDER_SAMPLES {
        let candidate = render_real_stroke_once(shape, brush_size, input_rate_hz, presets);
        let candidate_hash = stroke_hash(&candidate);
        assert_eq!(
            expected_hash, candidate_hash,
            "real renderer output must be deterministic for the same scene"
        );
        timings.push(candidate.render_ms);
        reference = candidate;
    }

    reference.render_ms = median(timings);
    reference
}
fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let mantissa = bits & 0x7f_ffff;

    if exponent == 0xff {
        if mantissa == 0 {
            return sign | 0x7c00;
        }
        return sign | 0x7c00 | (((mantissa >> 13) as u16).max(1));
    }

    let half_exponent = exponent - 127 + 15;
    if half_exponent >= 31 {
        return sign | 0x7c00;
    }
    if half_exponent <= 0 {
        if half_exponent < -10 {
            return sign;
        }
        let significand = mantissa | 0x80_0000;
        let shift = (14 - half_exponent) as u32;
        let truncated = significand >> shift;
        let remainder = significand & ((1u32 << shift) - 1);
        let halfway = 1u32 << (shift - 1);
        let rounded = truncated
            + u32::from(remainder > halfway || (remainder == halfway && (truncated & 1) != 0));
        return sign | rounded as u16;
    }

    let mut half_mantissa = mantissa >> 13;
    let remainder = mantissa & 0x1fff;
    if remainder > 0x1000 || (remainder == 0x1000 && (half_mantissa & 1) != 0) {
        half_mantissa += 1;
        if half_mantissa == 0x400 {
            let next_exponent = half_exponent + 1;
            if next_exponent >= 31 {
                return sign | 0x7c00;
            }
            return sign | ((next_exponent as u16) << 10);
        }
    }

    sign | ((half_exponent as u16) << 10) | half_mantissa as u16
}

fn f16_to_f32(value: u16) -> f32 {
    let sign = ((value as u32) & 0x8000) << 16;
    let exponent = (value >> 10) & 0x1f;
    let mantissa = (value & 0x03ff) as u32;

    let bits = match exponent {
        0 if mantissa == 0 => sign,
        0 => {
            let mut normalized = mantissa;
            let mut unbiased = -14i32;
            while (normalized & 0x0400) == 0 {
                normalized <<= 1;
                unbiased -= 1;
            }
            normalized &= 0x03ff;
            sign | (((unbiased + 127) as u32) << 23) | (normalized << 13)
        }
        0x1f => sign | 0x7f80_0000 | (mantissa << 13),
        _ => {
            let unbiased = exponent as i32 - 15;
            sign | (((unbiased + 127) as u32) << 23) | (mantissa << 13)
        }
    };

    f32::from_bits(bits)
}

fn validate_f16_codec() {
    assert_eq!(f32_to_f16(0.0), 0x0000);
    assert_eq!(f32_to_f16(1.0), 0x3c00);
    assert_eq!(f32_to_f16(0.5), 0x3800);
    assert_eq!(f32_to_f16(2.0f32.powi(-24)), 0x0001);
    assert_eq!(f32_to_f16(65504.0), 0x7bff);
    assert_eq!(f32_to_f16(65520.0), 0x7c00);
    assert_eq!(f16_to_f32(0x0001), 2.0f32.powi(-24));

    for raw in 0u32..=u16::MAX as u32 {
        let value = raw as u16;
        let exponent = (value >> 10) & 0x1f;
        let mantissa = value & 0x03ff;
        if exponent == 0x1f && mantissa != 0 {
            continue;
        }
        assert_eq!(
            f32_to_f16(f16_to_f32(value)),
            value,
            "binary16 round-trip failed for {value:#06x}"
        );
    }
    println!("binary16 codec exhaustive finite round-trip: PASS");
}

fn height_error(tiles: &[ObservedTile]) -> (f64, f64, f64, f64, usize, usize, usize) {
    let mut max_abs = 0.0f32;
    let mut sum_abs = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut samples = 0usize;
    let mut occupied = 0usize;
    let mut alpha_without_height = 0usize;
    let mut height_without_alpha = 0usize;
    let mut max_height = 0.0f32;

    for tile in tiles {
        for (index, &height) in tile.height_f32.iter().enumerate() {
            let decoded = f16_to_f32(f32_to_f16(height));
            let error = (decoded - height).abs();
            max_abs = max_abs.max(error);
            sum_abs += error as f64;
            sum_sq += (error as f64) * (error as f64);
            samples += 1;
            max_height = max_height.max(height);

            let alpha = tile.rgba[index * 4 + 3];
            if height > 0.002 {
                occupied += 1;
                if alpha == 0 {
                    height_without_alpha += 1;
                }
            } else if alpha > 0 {
                alpha_without_height += 1;
            }
        }
    }

    let mean = sum_abs / samples.max(1) as f64;
    let rms = (sum_sq / samples.max(1) as f64).sqrt();
    let relative = if max_height > 0.0 {
        (max_abs / max_height) as f64
    } else {
        0.0
    };

    (
        max_abs as f64,
        mean,
        rms,
        relative,
        height_without_alpha,
        alpha_without_height,
        occupied,
    )
}

fn height_gradient_error(tiles: &[ObservedTile]) -> (f64, f64, f64, f64) {
    let mut max_delta = 0.0f32;
    let mut sum_delta = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut max_reference_slope = 0.0f32;
    let mut samples = 0usize;

    for tile in tiles {
        for y in 1..(TILE_SIZE - 1) {
            for x in 1..(TILE_SIZE - 1) {
                let index = y * TILE_SIZE + x;
                let left = tile.height_f32[index - 1];
                let right = tile.height_f32[index + 1];
                let up = tile.height_f32[index - TILE_SIZE];
                let down = tile.height_f32[index + TILE_SIZE];
                let dx_f32 = (right - left) * 0.5;
                let dy_f32 = (down - up) * 0.5;
                let dx_f16 = (f16_to_f32(f32_to_f16(right)) - f16_to_f32(f32_to_f16(left))) * 0.5;
                let dy_f16 = (f16_to_f32(f32_to_f16(down)) - f16_to_f32(f32_to_f16(up))) * 0.5;
                let delta_x = dx_f16 - dx_f32;
                let delta_y = dy_f16 - dy_f32;
                let vector_delta = (delta_x * delta_x + delta_y * delta_y).sqrt();
                let reference_slope = (dx_f32 * dx_f32 + dy_f32 * dy_f32).sqrt();
                max_delta = max_delta.max(vector_delta);
                max_reference_slope = max_reference_slope.max(reference_slope);
                sum_delta += vector_delta as f64;
                sum_sq += (vector_delta as f64) * (vector_delta as f64);
                samples += 1;
            }
        }
    }

    (
        max_delta as f64,
        sum_delta / samples.max(1) as f64,
        (sum_sq / samples.max(1) as f64).sqrt(),
        max_reference_slope as f64,
    )
}
fn make_sidecar<T: HeightSample>(stroke: &RealStroke) -> SidecarStore<T> {
    let mut colors = HashMap::with_capacity(stroke.tiles.len());
    let mut heights = HashMap::with_capacity(stroke.tiles.len());

    for tile in &stroke.tiles {
        colors.insert(tile.key, Arc::new(tile.rgba.clone()));
        heights.insert(
            tile.key,
            Arc::new(
                tile.height_f32
                    .iter()
                    .map(|value| T::encode(*value))
                    .collect(),
            ),
        );
    }

    SidecarStore { colors, heights }
}

fn make_interleaved<T: HeightSample>(stroke: &RealStroke) -> InterleavedStore<T> {
    let mut tiles = HashMap::with_capacity(stroke.tiles.len());

    for tile in &stroke.tiles {
        let mut pixels = Vec::with_capacity(TILE_PIXEL_COUNT);
        for (index, rgba) in tile.rgba.chunks_exact(4).enumerate() {
            pixels.push(Pixel {
                rgba: [rgba[0], rgba[1], rgba[2], rgba[3]],
                height: T::encode(tile.height_f32[index]),
            });
        }
        tiles.insert(tile.key, Arc::new(pixels));
    }

    InterleavedStore { tiles }
}

fn report_allocation<T>(label: &str, build: impl FnOnce() -> T) {
    let before = live_bytes();
    let store = build();
    let delta = live_bytes() - before;
    println!(
        "  {label}: +{delta} bytes ({:.2} KiB)",
        delta as f64 / 1024.0
    );
    black_box(&store);
    drop(store);
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn sidecar_cow_once<T: HeightSample>(stroke: &RealStroke) -> (isize, f64) {
    let mut current = make_sidecar::<T>(stroke);
    let before = live_bytes();
    let started = Instant::now();
    let mut history = Vec::with_capacity(HISTORY_VERSIONS);

    for version in 0..HISTORY_VERSIONS {
        history.push(current.clone());
        for tile in &stroke.tiles {
            let height = Arc::make_mut(current.heights.get_mut(&tile.key).unwrap());
            let index = (version * 977 + tile.key as usize) % TILE_PIXEL_COUNT;
            height[index] = T::encode(0.2 + version as f32 * 0.001);
        }
    }

    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    let delta = live_bytes() - before;
    black_box((&history, &current));
    (delta, elapsed)
}

fn interleaved_cow_once<T: HeightSample>(stroke: &RealStroke) -> (isize, f64) {
    let mut current = make_interleaved::<T>(stroke);
    let before = live_bytes();
    let started = Instant::now();
    let mut history = Vec::with_capacity(HISTORY_VERSIONS);

    for version in 0..HISTORY_VERSIONS {
        history.push(current.clone());
        for tile in &stroke.tiles {
            let pixels = Arc::make_mut(current.tiles.get_mut(&tile.key).unwrap());
            let index = (version * 977 + tile.key as usize) % TILE_PIXEL_COUNT;
            pixels[index].height = T::encode(0.2 + version as f32 * 0.001);
        }
    }

    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    let delta = live_bytes() - before;
    black_box((&history, &current));
    (delta, elapsed)
}

fn report_cow<T: HeightSample>(stroke: &RealStroke) {
    // Warm allocator and page mappings before recording the repeated samples.
    for _ in 0..BENCH_WARMUPS {
        black_box(sidecar_cow_once::<T>(stroke));
        black_box(interleaved_cow_once::<T>(stroke));
    }

    let mut sidecar_times = Vec::with_capacity(BENCH_SAMPLES);
    let mut interleaved_times = Vec::with_capacity(BENCH_SAMPLES);
    let mut sidecar_bytes = 0isize;
    let mut interleaved_bytes = 0isize;

    for _ in 0..BENCH_SAMPLES {
        let (bytes, elapsed) = sidecar_cow_once::<T>(stroke);
        sidecar_bytes = bytes;
        sidecar_times.push(elapsed);

        let (bytes, elapsed) = interleaved_cow_once::<T>(stroke);
        interleaved_bytes = bytes;
        interleaved_times.push(elapsed);
    }

    println!(
        "  COW {}: sidecar +{} KiB / {:.3} ms; AoS +{} KiB / {:.3} ms ({} warmups + {} measured)",
        T::LABEL,
        sidecar_bytes / 1024,
        median(sidecar_times),
        interleaved_bytes / 1024,
        median(interleaved_times),
        BENCH_WARMUPS,
        BENCH_SAMPLES
    );
}

fn scan_sidecar<T: HeightSample>(store: &SidecarStore<T>) -> f64 {
    let mut sum = 0.0f64;
    for (key, heights) in &store.heights {
        let colors = &store.colors[key];
        for y in 1..(TILE_SIZE - 1) {
            for x in 1..(TILE_SIZE - 1) {
                let index = y * TILE_SIZE + x;
                let center = heights[index].decode();
                let dx = heights[index + 1].decode() - heights[index - 1].decode();
                let dy = heights[index + TILE_SIZE].decode() - heights[index - TILE_SIZE].decode();
                let alpha = colors[index * 4 + 3] as f32 * (1.0 / 255.0);
                sum += ((center + (dx + dy) * 0.125) * alpha) as f64;
            }
        }
    }
    black_box(sum)
}

fn scan_interleaved<T: HeightSample>(store: &InterleavedStore<T>) -> f64 {
    let mut sum = 0.0f64;
    for pixels in store.tiles.values() {
        for y in 1..(TILE_SIZE - 1) {
            for x in 1..(TILE_SIZE - 1) {
                let index = y * TILE_SIZE + x;
                let center = pixels[index].height.decode();
                let dx = pixels[index + 1].height.decode() - pixels[index - 1].height.decode();
                let dy = pixels[index + TILE_SIZE].height.decode()
                    - pixels[index - TILE_SIZE].height.decode();
                let alpha = pixels[index].rgba[3] as f32 * (1.0 / 255.0);
                sum += ((center + (dx + dy) * 0.125) * alpha) as f64;
            }
        }
    }
    black_box(sum)
}

fn report_cpu<T: HeightSample>(stroke: &RealStroke) {
    let sidecar = make_sidecar::<T>(stroke);
    let interleaved = make_interleaved::<T>(stroke);
    black_box(scan_sidecar(&sidecar));
    black_box(scan_interleaved(&interleaved));

    let sidecar_ms = median(
        (0..BENCH_SAMPLES)
            .map(|_| {
                let started = Instant::now();
                black_box(scan_sidecar(&sidecar));
                started.elapsed().as_secs_f64() * 1000.0
            })
            .collect(),
    );
    let interleaved_ms = median(
        (0..BENCH_SAMPLES)
            .map(|_| {
                let started = Instant::now();
                black_box(scan_interleaved(&interleaved));
                started.elapsed().as_secs_f64() * 1000.0
            })
            .collect(),
    );
    println!(
        "  CPU scan {}: sidecar {:.3} ms; AoS {:.3} ms; AoS/SoA {:.3}x (warm scan + {} measured)",
        T::LABEL,
        sidecar_ms,
        interleaved_ms,
        interleaved_ms / sidecar_ms.max(f64::MIN_POSITIVE),
        BENCH_SAMPLES
    );
}

fn report_stroke(stroke: &RealStroke) {
    let mut occupied = 0usize;
    let mut alpha_occupied = 0usize;
    let mut height_sum = 0.0f64;
    let mut height_max = 0.0f32;
    let mut height_values = Vec::new();

    for tile in &stroke.tiles {
        for (index, height) in tile.height_f32.iter().enumerate() {
            if *height > 0.002 {
                occupied += 1;
                height_sum += *height as f64;
                height_max = height_max.max(*height);
                height_values.push(*height);
            }
            if tile.rgba[index * 4 + 3] > 0 {
                alpha_occupied += 1;
            }
        }
    }

    height_values.sort_by(f32::total_cmp);
    let p95 = if height_values.is_empty() {
        0.0
    } else {
        height_values[(height_values.len() - 1) * 95 / 100]
    };
    let mean = height_sum / occupied.max(1) as f64;
    let (
        max_error,
        mean_error,
        rms_error,
        max_relative_error,
        height_without_alpha,
        alpha_without_height,
        occupied_from_error,
    ) = height_error(&stroke.tiles);
    assert_eq!(occupied, occupied_from_error);
    assert_eq!(
        occupied, alpha_occupied,
        "height and visible-alpha occupancy must match"
    );

    let (max_slope_delta, mean_slope_delta, rms_slope_delta, max_reference_slope) =
        height_gradient_error(&stroke.tiles);
    let min_tx = stroke.tiles.iter().map(|tile| tile.tx).min().unwrap();
    let max_tx = stroke.tiles.iter().map(|tile| tile.tx).max().unwrap();
    let min_ty = stroke.tiles.iter().map(|tile| tile.ty).min().unwrap();
    let max_ty = stroke.tiles.iter().map(|tile| tile.ty).max().unwrap();
    let tile_density = occupied as f64 / (stroke.tiles.len() * TILE_PIXEL_COUNT) as f64 * 100.0;

    println!(
        "\nSCENE path={} brush={}px input={}Hz length={:.1}px poses={} render_median={:.3}ms render_hash={:016x}",
        stroke.shape_id,
        stroke.brush_size,
        stroke.input_rate_hz,
        stroke.path_length,
        stroke.pose_count,
        stroke.render_ms,
        stroke_hash(stroke)
    );
    println!(
        "  tiles={} bounds=({},{})-({},{}) occupied_height_pixels={} density={:.2}% alpha_pixels={} mean_height={:.6} p95={:.6} max={:.6}",
        stroke.tiles.len(),
        min_tx,
        min_ty,
        max_tx,
        max_ty,
        occupied,
        tile_density,
        alpha_occupied,
        mean,
        p95,
        height_max
    );
    println!(
        "  mismatch height_without_alpha={} alpha_without_height={}",
        height_without_alpha, alpha_without_height
    );
    println!(
        "  f16 actual-stroke error: max={:.9} mean={:.9} RMS={:.9} max_error/max_height={:.6}%",
        max_error,
        mean_error,
        rms_error,
        max_relative_error * 100.0
    );
    println!(
        "  renderer metrics: tiles_visited={} candidate_pixels={} covered_pixels={} deposited_pixels={}",
        stroke.metrics.0, stroke.metrics.1, stroke.metrics.2, stroke.metrics.3
    );
    println!(
        "  f16 gradient error (central-difference vector): max={:.9} mean={:.9} RMS={:.9}; max f32 reference slope={:.6}",
        max_slope_delta,
        mean_slope_delta,
        rms_slope_delta,
        max_reference_slope
    );

    report_allocation("sidecar f16", || make_sidecar::<u16>(stroke));
    report_allocation("AoS RGBA8+f16", || make_interleaved::<u16>(stroke));
    report_allocation("sidecar f32", || make_sidecar::<f32>(stroke));
    report_allocation("AoS RGBA8+f32", || make_interleaved::<f32>(stroke));

    report_cow::<u16>(stroke);
    report_cow::<f32>(stroke);
    report_cpu::<u16>(stroke);
    report_cpu::<f32>(stroke);
}
fn run() {
    println!("Heightfield real-oil workload benchmark (isolated research harness)");
    validate_f16_codec();
    println!(
        "canvas={}x{}; tile={}x{}; active path set={}; rates={:?}; brush sizes={:?}",
        CANVAS_WIDTH,
        CANVAS_HEIGHT,
        TILE_SIZE,
        TILE_SIZE,
        PATHS.len(),
        INPUT_RATES_HZ,
        BRUSH_SIZES
    );
    println!(
        "Pixel<T> sizes: f16={} bytes; f32={} bytes",
        size_of::<Pixel<u16>>(),
        size_of::<Pixel<f32>>()
    );

    let presets = BrushPresetEngine::new();
    let mut completed = 0usize;

    for shape in PATHS {
        for brush_size in BRUSH_SIZES {
            for input_rate in INPUT_RATES_HZ {
                let stroke = render_real_stroke(shape, brush_size, input_rate, &presets);
                report_stroke(&stroke);
                completed += 1;
            }
        }
    }

    println!("\nCompleted real-renderer scenes: {completed}");
}

fn main() {
    std::thread::Builder::new()
        .name("heightfield-real-oil-workload".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(run)
        .expect("failed to start real-oil workload benchmark")
        .join()
        .expect("real-oil workload benchmark panicked");
}
