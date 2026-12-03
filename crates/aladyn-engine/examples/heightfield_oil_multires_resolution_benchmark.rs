//! Multi-resolution Heightfield benchmark using direct subpixel phases of the real oil renderer.
//! 1x, 2x and 4x candidates are independently rendered; no upsampling creates the reference.
//! The sampled signal is StrokeInkLedger.coverage, not persistent surface height or micrometers.
//! This measures software sampling and storage behavior, not physical paint topography.

use aladyn_engine::brush::materials::{
    MaterialRenderContext, OilSweptStrokeRenderer, StrokeInkLedger,
};
use aladyn_engine::brush::tip_shape::{TipShapeEngine, TipShapeId};
use aladyn_engine::brush::{BrushEngine, BrushPresetEngine};
use aladyn_engine::canvas::{SparseTileGrid, TILE_SIZE};
use aladyn_engine::texture::TextureEngine;
use aladyn_engine::utils::{ColorRGBA, DabInstance, PixelFormat, PointerSample, SymmetryMode};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::mem::size_of;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

const CANVAS: usize = 512;
const PATH_START_X: f64 = 64.0;
const PATH_END_X: f64 = 448.0;
const PATH_CENTER_Y: f64 = 256.0;
const REGION_X0: usize = 32;
const REGION_X1: usize = 480;
const REGION_Y0: usize = 192;
const REGION_Y1: usize = 320;
const BRUSH_SIZES: [f64; 3] = [12.0, 36.0, 72.0];
const PRESSURES: [f64; 2] = [0.30, 0.95];
const HISTORY_VERSIONS: usize = 50;
const COW_WARMUPS: usize = 2;
const COW_SAMPLES: usize = 5;
const SELECTIVE_THRESHOLDS: [f64; 3] = [0.005, 0.01, 0.02];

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

trait Sample: Copy + Default + Send + Sync + 'static {
    const LABEL: &'static str;
    fn encode(value: f32) -> Self;
    fn decode(self) -> f32;
}

impl Sample for f32 {
    const LABEL: &'static str = "f32";
    fn encode(value: f32) -> Self {
        value
    }
    fn decode(self) -> f32 {
        self
    }
}

impl Sample for u16 {
    const LABEL: &'static str = "f16";
    fn encode(value: f32) -> Self {
        f32_to_f16(value)
    }
    fn decode(self) -> f32 {
        f16_to_f32(self)
    }
}

#[derive(Clone)]
struct Candidate<T: Sample> {
    scale: usize,
    tiles: HashMap<u32, Vec<T>>,
    render_ms: f64,
}

#[derive(Clone)]
struct MixedCandidate<T: Sample> {
    tiles: HashMap<u32, Vec<T>>,
    scales: HashMap<u32, usize>,
}

#[derive(Default, Clone, Copy)]
struct ErrorStats {
    samples: usize,
    sum_abs: f64,
    sum_sq: f64,
    max_abs: f64,
}

impl ErrorStats {
    fn add(&mut self, error: f64) {
        self.samples += 1;
        self.sum_abs += error.abs();
        self.sum_sq += error * error;
        self.max_abs = self.max_abs.max(error.abs());
    }
    fn rmse(self) -> f64 {
        (self.sum_sq / self.samples.max(1) as f64).sqrt()
    }
    fn mae(self) -> f64 {
        self.sum_abs / self.samples.max(1) as f64
    }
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
        return sign | 0x7c00 | ((mantissa >> 13) as u16).max(1);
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
        _ => sign | (((exponent as i32 - 15 + 127) as u32) << 23) | (mantissa << 13),
    };
    f32::from_bits(bits)
}

fn validate_f16() {
    for raw in 0u32..=u16::MAX as u32 {
        let value = raw as u16;
        if (value >> 10) & 0x1f == 0x1f && value & 0x03ff != 0 {
            continue;
        }
        assert_eq!(
            f32_to_f16(f16_to_f32(value)),
            value,
            "f16 round-trip {value:#06x}"
        );
    }
    println!("binary16 finite round-trip: PASS");
}
fn render_phase(
    brush_size: f64,
    pressure: f64,
    scale: usize,
    phase_x: usize,
    phase_y: usize,
    presets: &BrushPresetEngine,
) -> StrokeInkLedger {
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = brush_size;
    preset.texture_id = "none".to_string();
    preset.texture_strength = 0.0;
    preset.wet_mix = 0.0;
    preset.spacing_ratio = 0.08;

    let shift_x = 0.5 - (phase_x as f64 + 0.5) / scale as f64;
    let shift_y = 0.5 - (phase_y as f64 + 0.5) / scale as f64;
    let start_x = PATH_START_X + shift_x;
    let end_x = PATH_END_X + shift_x;
    let center_y = PATH_CENTER_Y + shift_y;
    let spacing =
        OilSweptStrokeRenderer::recommended_pose_spacing_px(brush_size, preset.spacing_ratio);
    let intervals = ((end_x - start_x) / spacing).ceil().max(1.0) as usize;

    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let mut ledger = StrokeInkLedger::new();
    let mut renderer = OilSweptStrokeRenderer::new();

    for pose in 0..=intervals {
        let distance = ((end_x - start_x).min(pose as f64 * spacing)).max(0.0);
        let sample = PointerSample {
            x: start_x + distance,
            y: center_y,
            pressure,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms: distance,
        };
        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            0.0,
            &preset,
            ColorRGBA::new(180, 90, 40, 255),
            CANVAS as f64,
            CANVAS as f64,
            SymmetryMode::None,
            None,
        );
        assert_eq!(dabs.len(), 1, "oil preset must produce one dab per pose");
        let dab = &dabs[0];
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: CANVAS as f64,
            canvas_height: CANVAS as f64,
            alpha_lock: false,
            selection: None,
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: distance,
        };
        if pose == 0 {
            let _ = renderer.begin(dab, distance, &preset, &mut context);
        } else {
            let _ = renderer.extend(dab, distance, &preset, &mut context);
        }
    }

    let mut context = MaterialRenderContext {
        grid: &mut grid,
        canvas_width: CANVAS as f64,
        canvas_height: CANVAS as f64,
        alpha_lock: false,
        selection: None,
        ledger: Some(&mut ledger),
        scratch_grid: None,
        base_grid: Some(&base_grid),
        paper_color: None,
        stroke_distance_px: end_x - start_x,
    };
    let _ = renderer.finish_last(&preset, &mut context);
    ledger
}

fn region_tile_bounds() -> (usize, usize, usize, usize) {
    (
        REGION_X0 / TILE_SIZE,
        (REGION_X1 - 1) / TILE_SIZE,
        REGION_Y0 / TILE_SIZE,
        (REGION_Y1 - 1) / TILE_SIZE,
    )
}

fn build_candidate<T: Sample>(
    scale: usize,
    brush_size: f64,
    pressure: f64,
    presets: &BrushPresetEngine,
) -> Candidate<T> {
    assert!(scale == 1 || scale == 2 || scale == 4 || scale == 8 || scale == 16);
    let started = Instant::now();
    let tile_side = TILE_SIZE * scale;
    let (min_tx, max_tx, min_ty, max_ty) = region_tile_bounds();
    let mut tiles = HashMap::new();

    for ty in min_ty..=max_ty {
        for tx in min_tx..=max_tx {
            let key = SparseTileGrid::tile_key(tx as i32, ty as i32);
            tiles.insert(key, vec![T::default(); tile_side * tile_side]);
        }
    }

    for phase_y in 0..scale {
        for phase_x in 0..scale {
            let ledger = render_phase(brush_size, pressure, scale, phase_x, phase_y, presets);
            for ty in min_ty..=max_ty {
                for tx in min_tx..=max_tx {
                    let plane = match ledger.get_plane(tx as i32, ty as i32) {
                        Some(plane) => plane,
                        None => continue,
                    };
                    let key = SparseTileGrid::tile_key(tx as i32, ty as i32);
                    let target = tiles.get_mut(&key).unwrap();
                    let x0 = REGION_X0.max(tx * TILE_SIZE);
                    let x1 = REGION_X1.min((tx + 1) * TILE_SIZE);
                    let y0 = REGION_Y0.max(ty * TILE_SIZE);
                    let y1 = REGION_Y1.min((ty + 1) * TILE_SIZE);
                    for py in y0..y1 {
                        let local_y = py % TILE_SIZE;
                        let out_y = local_y * scale + phase_y;
                        for px in x0..x1 {
                            let local_x = px % TILE_SIZE;
                            let out_x = local_x * scale + phase_x;
                            let src = local_y * TILE_SIZE + local_x;
                            target[out_y * tile_side + out_x] = T::encode(plane.coverage[src]);
                        }
                    }
                }
            }
        }
    }

    Candidate {
        scale,
        tiles,
        render_ms: started.elapsed().as_secs_f64() * 1000.0,
    }
}

fn convert_candidate<A: Sample, B: Sample>(source: &Candidate<A>) -> Candidate<B> {
    Candidate {
        scale: source.scale,
        tiles: source
            .tiles
            .iter()
            .map(|(key, values)| {
                (
                    *key,
                    values
                        .iter()
                        .map(|value| B::encode(value.decode()))
                        .collect(),
                )
            })
            .collect(),
        render_ms: source.render_ms,
    }
}

fn payload_bytes<T: Sample>(tiles: &HashMap<u32, Vec<T>>) -> usize {
    tiles
        .values()
        .map(|tile| tile.capacity() * size_of::<T>())
        .sum()
}

fn interpolate_tile<T: Sample>(
    tile: &[T],
    scale: usize,
    target_scale: usize,
    target_x: usize,
    target_y: usize,
) -> f32 {
    let side = TILE_SIZE * scale;
    let gx = (((target_x as f64 + 0.5) * scale as f64 / target_scale as f64) - 0.5)
        .clamp(0.0, (side - 1) as f64);
    let gy = (((target_y as f64 + 0.5) * scale as f64 / target_scale as f64) - 0.5)
        .clamp(0.0, (side - 1) as f64);
    let x0 = gx.floor() as usize;
    let y0 = gy.floor() as usize;
    let x1 = (x0 + 1).min(side - 1);
    let y1 = (y0 + 1).min(side - 1);
    let fx = (gx - x0 as f64) as f32;
    let fy = (gy - y0 as f64) as f32;
    let a = tile[y0 * side + x0].decode();
    let b = tile[y0 * side + x1].decode();
    let c = tile[y1 * side + x0].decode();
    let d = tile[y1 * side + x1].decode();
    let top = a + (b - a) * fx;
    let bottom = c + (d - c) * fx;
    top + (bottom - top) * fy
}
fn compare_tile<T: Sample>(
    candidate: &[T],
    scale: usize,
    reference: &[f32],
    reference_scale: usize,
) -> ErrorStats {
    let side = TILE_SIZE * reference_scale;
    let mut stats = ErrorStats::default();
    for y in 0..side {
        for x in 0..side {
            let target = reference[y * side + x];
            let predicted = interpolate_tile(candidate, scale, reference_scale, x, y);
            if target > 0.002 || predicted > 0.002 {
                stats.add(predicted as f64 - target as f64);
            }
        }
    }
    stats
}

fn compare_gradient_tile<T: Sample>(
    candidate: &[T],
    scale: usize,
    reference: &[f32],
    reference_scale: usize,
) -> ErrorStats {
    let side = TILE_SIZE * reference_scale;
    let mut stats = ErrorStats::default();
    for y in 1..(side - 1) {
        for x in 1..(side - 1) {
            let index = y * side + x;
            let target = reference[index];
            let predicted = interpolate_tile(candidate, scale, reference_scale, x, y);
            if target <= 0.002 && predicted <= 0.002 {
                continue;
            }
            let derivative_scale = reference_scale as f32 * 0.5;
            let ref_dx = (reference[index + 1] - reference[index - 1]) * derivative_scale;
            let ref_dy = (reference[index + side] - reference[index - side]) * derivative_scale;
            let pred_dx = (interpolate_tile(candidate, scale, reference_scale, x + 1, y)
                - interpolate_tile(candidate, scale, reference_scale, x - 1, y))
                * derivative_scale;
            let pred_dy = (interpolate_tile(candidate, scale, reference_scale, x, y + 1)
                - interpolate_tile(candidate, scale, reference_scale, x, y - 1))
                * derivative_scale;
            let dx = pred_dx - ref_dx;
            let dy = pred_dy - ref_dy;
            stats.add((dx * dx + dy * dy).sqrt() as f64);
        }
    }
    stats
}

fn compare_tile_fixed_reference_mask<T: Sample>(
    candidate: &[T],
    scale: usize,
    reference: &[f32],
    reference_scale: usize,
) -> ErrorStats {
    let side = TILE_SIZE * reference_scale;
    let mut stats = ErrorStats::default();
    for y in 0..side {
        for x in 0..side {
            let target = reference[y * side + x];
            if target <= 0.002 {
                continue;
            }
            let predicted = interpolate_tile(candidate, scale, reference_scale, x, y);
            stats.add(predicted as f64 - target as f64);
        }
    }
    stats
}

fn compare_gradient_tile_fixed_reference_mask<T: Sample>(
    candidate: &[T],
    scale: usize,
    reference: &[f32],
    reference_scale: usize,
) -> ErrorStats {
    let side = TILE_SIZE * reference_scale;
    let mut stats = ErrorStats::default();
    for y in 1..(side - 1) {
        for x in 1..(side - 1) {
            let index = y * side + x;
            if reference[index] <= 0.002 {
                continue;
            }
            let derivative_scale = reference_scale as f32 * 0.5;
            let ref_dx = (reference[index + 1] - reference[index - 1]) * derivative_scale;
            let ref_dy = (reference[index + side] - reference[index - side]) * derivative_scale;
            let pred_dx = (interpolate_tile(candidate, scale, reference_scale, x + 1, y)
                - interpolate_tile(candidate, scale, reference_scale, x - 1, y))
                * derivative_scale;
            let pred_dy = (interpolate_tile(candidate, scale, reference_scale, x, y + 1)
                - interpolate_tile(candidate, scale, reference_scale, x, y - 1))
                * derivative_scale;
            let dx = pred_dx - ref_dx;
            let dy = pred_dy - ref_dy;
            stats.add((dx * dx + dy * dy).sqrt() as f64);
        }
    }
    stats
}

fn compare_gradient_candidate<T: Sample>(
    candidate: &Candidate<T>,
    reference: &Candidate<f32>,
) -> ErrorStats {
    let mut total = ErrorStats::default();
    for (key, ref_tile) in &reference.tiles {
        let stats = compare_gradient_tile(
            candidate.tiles.get(key).unwrap(),
            candidate.scale,
            ref_tile,
            reference.scale,
        );
        total.samples += stats.samples;
        total.sum_abs += stats.sum_abs;
        total.sum_sq += stats.sum_sq;
        total.max_abs = total.max_abs.max(stats.max_abs);
    }
    total
}

fn compare_gradient_mixed<T: Sample>(
    candidate: &MixedCandidate<T>,
    reference: &Candidate<f32>,
) -> ErrorStats {
    let mut total = ErrorStats::default();
    for (key, ref_tile) in &reference.tiles {
        let stats = compare_gradient_tile(
            candidate.tiles.get(key).unwrap(),
            *candidate.scales.get(key).unwrap(),
            ref_tile,
            reference.scale,
        );
        total.samples += stats.samples;
        total.sum_abs += stats.sum_abs;
        total.sum_sq += stats.sum_sq;
        total.max_abs = total.max_abs.max(stats.max_abs);
    }
    total
}

fn compare_candidate<T: Sample>(
    candidate: &Candidate<T>,
    reference: &Candidate<f32>,
) -> (ErrorStats, HashMap<u32, ErrorStats>) {
    let mut total = ErrorStats::default();
    let mut per_tile = HashMap::new();
    for (key, ref_tile) in &reference.tiles {
        let stats = compare_tile(
            candidate.tiles.get(key).unwrap(),
            candidate.scale,
            ref_tile,
            reference.scale,
        );
        total.samples += stats.samples;
        total.sum_abs += stats.sum_abs;
        total.sum_sq += stats.sum_sq;
        total.max_abs = total.max_abs.max(stats.max_abs);
        per_tile.insert(*key, stats);
    }
    (total, per_tile)
}

fn compare_mixed<T: Sample>(
    candidate: &MixedCandidate<T>,
    reference: &Candidate<f32>,
) -> ErrorStats {
    let mut total = ErrorStats::default();
    for (key, ref_tile) in &reference.tiles {
        let stats = compare_tile(
            candidate.tiles.get(key).unwrap(),
            *candidate.scales.get(key).unwrap(),
            ref_tile,
            reference.scale,
        );
        total.samples += stats.samples;
        total.sum_abs += stats.sum_abs;
        total.sum_sq += stats.sum_sq;
        total.max_abs = total.max_abs.max(stats.max_abs);
    }
    total
}

fn make_mixed(
    coarse: &Candidate<u16>,
    fine: &Candidate<u16>,
    coarse_errors: &HashMap<u32, ErrorStats>,
    threshold: f64,
) -> (MixedCandidate<u16>, usize) {
    let mut tiles = HashMap::new();
    let mut scales = HashMap::new();
    let mut promoted = 0usize;
    for key in coarse.tiles.keys() {
        let use_fine = coarse_errors.get(key).unwrap().rmse() > threshold;
        let source = if use_fine { fine } else { coarse };
        let scale = source.scale;
        if use_fine {
            promoted += 1;
        }
        tiles.insert(*key, source.tiles.get(key).unwrap().clone());
        scales.insert(*key, scale);
    }
    (MixedCandidate { tiles, scales }, promoted)
}

fn cow_once<T: Sample>(tiles: &HashMap<u32, Vec<T>>) -> (usize, f64) {
    let mut current: HashMap<u32, Arc<Vec<T>>> = tiles
        .iter()
        .map(|(key, values)| (*key, Arc::new(values.clone())))
        .collect();
    let key = tiles
        .iter()
        .max_by_key(|(_, values)| values.len())
        .unwrap()
        .0;
    let before = live_bytes();
    let started = Instant::now();
    let mut history = Vec::with_capacity(HISTORY_VERSIONS);
    for version in 0..HISTORY_VERSIONS {
        history.push(current.clone());
        let tile = Arc::make_mut(current.get_mut(key).unwrap());
        let index = (version * 977 + 13) % tile.len();
        tile[index] = T::encode(0.2 + version as f32 * 0.001);
    }
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    let allocated = (live_bytes() - before).max(0) as usize;
    black_box((&history, &current));
    (allocated, elapsed)
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn report_cow<T: Sample>(label: &str, tiles: &HashMap<u32, Vec<T>>) {
    for _ in 0..COW_WARMUPS {
        black_box(cow_once(tiles));
    }
    let mut times = Vec::with_capacity(COW_SAMPLES);
    let mut allocations = 0usize;
    for _ in 0..COW_SAMPLES {
        let (bytes, elapsed) = cow_once(tiles);
        allocations = bytes;
        times.push(elapsed);
    }
    println!("  COW {label}: {HISTORY_VERSIONS} snapshots, largest tile detach; alloc={:.1} KiB median={:.3} ms",
        allocations as f64 / 1024.0, median(&mut times));
}

fn report_candidate<T: Sample>(
    label: &str,
    candidate: &Candidate<T>,
    reference: &Candidate<f32>,
    measure_cow: bool,
) -> (ErrorStats, HashMap<u32, ErrorStats>) {
    let (error, tile_errors) = compare_candidate(candidate, reference);
    let gradient = compare_gradient_candidate(candidate, reference);
    println!("  {label}: samples/pixel={} type={} payload={:.1} KiB render_phases={:.2} ms ROI_n={} RMSE={:.7} MAE={:.7} MAX={:.7} GRAD_RMSE={:.7} GRAD_MAX={:.7}",
        candidate.scale * candidate.scale, T::LABEL,
        payload_bytes(&candidate.tiles) as f64 / 1024.0, candidate.render_ms,
        error.samples, error.rmse(), error.mae(), error.max_abs, gradient.rmse(), gradient.max_abs);
    if measure_cow {
        report_cow(label, &candidate.tiles);
    }
    (error, tile_errors)
}

fn report_mixed(
    label: &str,
    candidate: &MixedCandidate<u16>,
    reference: &Candidate<f32>,
    promoted: usize,
    threshold: f64,
) -> ErrorStats {
    let error = compare_mixed(candidate, reference);
    let gradient = compare_gradient_mixed(candidate, reference);
    let bytes = payload_bytes(&candidate.tiles);
    println!("  {label}: threshold={threshold:.3} promoted_tiles={promoted}/{} payload={:.1} KiB ROI_RMSE={:.7} MAE={:.7} MAX={:.7} GRAD_RMSE={:.7} GRAD_MAX={:.7}",
        candidate.tiles.len(), bytes as f64 / 1024.0, error.rmse(), error.mae(), error.max_abs,
        gradient.rmse(), gradient.max_abs);
    report_cow(label, &candidate.tiles);
    error
}
fn run_scene(brush_size: f64, pressure: f64, presets: &BrushPresetEngine) {
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = brush_size;
    let size_factor = BrushEngine::calculate_size_factor(pressure, None, &preset);
    let radius = brush_size * size_factor * 0.5;
    let bundles = ((radius / 3.0).round() as i32).clamp(3, 14);
    println!("\nSCENE brush={brush_size:.0}px pressure={pressure:.2} radius={radius:.3}px estimated_bundles={bundles}");

    let native: Candidate<f32> = build_candidate(1, brush_size, pressure, presets);
    let double: Candidate<f32> = build_candidate(2, brush_size, pressure, presets);
    let reference: Candidate<f32> = build_candidate(4, brush_size, pressure, presets);
    let double_f16: Candidate<u16> = convert_candidate(&double);
    let reference_f16: Candidate<u16> = convert_candidate(&reference);
    assert!(
        reference
            .tiles
            .values()
            .any(|tile| tile.iter().any(|value| *value > 0.002)),
        "4x reference must contain real renderer coverage"
    );

    let native_error = report_candidate("1x f32", &native, &reference, true).0;
    let double_f16_result = report_candidate("2x f16", &double_f16, &reference, true);
    let double_f32_result = report_candidate("2x f32", &double, &reference, true);
    let fine_f16_result = report_candidate("4x f16", &reference_f16, &reference, true);
    let _fine_f32_result = report_candidate("4x f32 reference", &reference, &reference, false).0;
    assert!(
        double_f16_result.0.rmse() <= native_error.rmse() + 1e-6,
        "2x f16 should not be less accurate than 1x f32 for this sampling reference"
    );
    assert!(
        double_f32_result.0.rmse() <= double_f16_result.0.rmse() + 1e-6,
        "2x f32 should not be less accurate than 2x f16"
    );
    assert!(
        fine_f16_result.0.rmse() < double_f16_result.0.rmse() + 1e-6,
        "4x f16 should be at least as accurate as 2x f16"
    );

    println!("  SELECTIVE 2x f16 base -> tile promotion to 4x f16");
    let (_, per_tile_errors) = compare_candidate(&double_f16, &reference);
    let mut previous_promotions = usize::MAX;
    for threshold in SELECTIVE_THRESHOLDS {
        let (mixed, promoted) =
            make_mixed(&double_f16, &reference_f16, &per_tile_errors, threshold);
        assert!(
            promoted <= previous_promotions,
            "higher threshold cannot promote more tiles"
        );
        previous_promotions = promoted;
        report_mixed("selective f16", &mixed, &reference, promoted, threshold);
    }
}

fn run_reference_convergence(brush_size: f64, pressure: f64, presets: &BrushPresetEngine) {
    println!("\nREFERENCE CONVERGENCE brush={brush_size:.0}px pressure={pressure:.2}");
    let four: Candidate<f32> = build_candidate(4, brush_size, pressure, presets);
    let eight: Candidate<f32> = build_candidate(8, brush_size, pressure, presets);
    let four_f16: Candidate<u16> = convert_candidate(&four);

    let (four_error, _) = compare_candidate(&four, &eight);
    let four_gradient = compare_gradient_candidate(&four, &eight);
    let (four_f16_error, _) = compare_candidate(&four_f16, &eight);
    let four_f16_gradient = compare_gradient_candidate(&four_f16, &eight);
    println!(
        "  4x f32 vs direct 8x f32: value RMSE={:.7} MAE={:.7} MAX={:.7}; gradient RMSE={:.7} MAX={:.7}; phases 16+64; render={:.2}+{:.2} ms",
        four_error.rmse(), four_error.mae(), four_error.max_abs,
        four_gradient.rmse(), four_gradient.max_abs,
        four.render_ms, eight.render_ms
    );
    println!(
        "  4x f16 vs direct 8x f32: value RMSE={:.7} MAE={:.7} MAX={:.7}; gradient RMSE={:.7} MAX={:.7}",
        four_f16_error.rmse(), four_f16_error.mae(), four_f16_error.max_abs,
        four_f16_gradient.rmse(), four_f16_gradient.max_abs
    );
    assert!(four_error.rmse().is_finite() && four_f16_error.rmse().is_finite());
    assert!(four_gradient.rmse().is_finite() && four_f16_gradient.rmse().is_finite());
}

fn run_critical_reference_16(presets: &BrushPresetEngine) {
    let brush_size = 12.0;
    let pressure = 0.30;
    println!("\nCRITICAL 8x vs 16x convergence brush=12px pressure=0.30");
    let eight: Candidate<f32> = build_candidate(8, brush_size, pressure, presets);
    let sixteen: Candidate<f32> = build_candidate(16, brush_size, pressure, presets);
    let eight_f16: Candidate<u16> = convert_candidate(&eight);
    let tile_key = SparseTileGrid::tile_key(2, 2);
    let reference = sixteen
        .tiles
        .get(&tile_key)
        .expect("critical reference tile");
    let coarse = eight.tiles.get(&tile_key).expect("critical 8x tile");
    let coarse_f16 = eight_f16
        .tiles
        .get(&tile_key)
        .expect("critical 8x f16 tile");

    let value = compare_tile(coarse, 8, reference, 16);
    let gradient = compare_gradient_tile(coarse, 8, reference, 16);
    let value_f16 = compare_tile(coarse_f16, 8, reference, 16);
    let gradient_f16 = compare_gradient_tile(coarse_f16, 8, reference, 16);
    println!(
        "  tile=(2,2) 8x f32 vs direct 16x f32: value RMSE={:.7} MAE={:.7} MAX={:.7}; gradient RMSE={:.7} MAX={:.7}; phases 64+256; render={:.2}+{:.2} ms",
        value.rmse(), value.mae(), value.max_abs, gradient.rmse(), gradient.max_abs,
        eight.render_ms, sixteen.render_ms
    );
    println!(
        "  tile=(2,2) 8x f16 vs direct 16x f32: value RMSE={:.7} MAE={:.7} MAX={:.7}; gradient RMSE={:.7} MAX={:.7}",
        value_f16.rmse(), value_f16.mae(), value_f16.max_abs,
        gradient_f16.rmse(), gradient_f16.max_abs
    );
    assert!(value.rmse().is_finite() && gradient.rmse().is_finite());
    assert!(value_f16.rmse().is_finite() && gradient_f16.rmse().is_finite());
}

fn run() {
    validate_f16();
    let presets = BrushPresetEngine::new();

    if std::env::args().any(|argument| argument == "--bundle-gradient-blend-holdout-only") {
        run_bundle_gradient_blend_holdout_matrix(&presets)
            .expect("bundle gradient blend holdout matrix failed");
        return;
    }
    if std::env::args().any(|argument| argument == "--bundle-gradient-motion-cadence-holdout-only")
    {
        run_bundle_gradient_motion_cadence_holdout_matrix(&presets)
            .expect("bundle gradient motion/cadence holdout matrix failed");
        return;
    }
    if std::env::args().any(|argument| argument == "--bundle-gradient-blend-cost-only") {
        run_bundle_gradient_blend_cost_matrix(&presets)
            .expect("bundle gradient blend cost matrix failed");
        return;
    }
    if std::env::args().any(|argument| argument == "--bundle-gradient-blend-only") {
        run_bundle_gradient_blend_matrix(&presets).expect("bundle gradient blend matrix failed");
        return;
    }
    if std::env::args().any(|argument| argument == "--bundle-gradient-disagreement-only") {
        run_bundle_gradient_disagreement_audit(&presets)
            .expect("bundle gradient disagreement audit failed");
        return;
    }
    if std::env::args().any(|argument| argument == "--bundle-gradient-cost-only") {
        run_bundle_gradient_cost_matrix(&presets).expect("bundle gradient cost matrix failed");
        return;
    }
    if std::env::args().any(|argument| argument == "--bundle-material-robustness-only") {
        run_bundle_material_robustness_matrix(&presets)
            .expect("bundle material robustness matrix failed");
        return;
    }
    if std::env::args().any(|argument| argument == "--bundle-gradient-estimator-matrix-only") {
        run_bundle_gradient_estimator_matrix(&presets)
            .expect("bundle gradient estimator matrix failed");
        return;
    }
    if std::env::args().any(|argument| argument == "--bundle-fullstroke-shading-candidates-only") {
        run_bundle_fullstroke_shading_candidates(&presets)
            .expect("full-stroke shading candidate matrix failed");
        return;
    }
    if std::env::args().any(|argument| argument == "--bundle-fullstroke-candidates-only") {
        run_bundle_fullstroke_candidates(&presets)
            .expect("full-stroke bundle candidate matrix failed");
        return;
    }
    if std::env::args().any(|argument| argument == "--projection-audit-only") {
        run_hermite_projection_audit(&presets);
        return;
    }
    if std::env::args().any(|argument| argument == "--high-curvature-only") {
        println!("High-curvature cadence and reference-only matrix");
        run_stress_curve_cadence_and_resolution(&presets);
        run_hermite_projection_audit(&presets);
        println!(
            "Completed high-curvature-only matrix; no physical units or calibration are implied."
        );
        return;
    }

    println!("Heightfield multi-resolution benchmark (real renderer, isolated research harness)");
    println!(
        "ROI={}x{} document px; tile={}px; render phases: 1x=1, 2x=4, 4x=16",
        REGION_X1 - REGION_X0,
        REGION_Y1 - REGION_Y0,
        TILE_SIZE
    );
    println!("Errors are against direct 4x subpixel-phase samples, only where reference or reconstruction > 0.002.");
    for brush_size in BRUSH_SIZES {
        for pressure in PRESSURES {
            run_scene(brush_size, pressure, &presets);
        }
    }
    println!("\nReference convergence check against 8x subpixel phases:");
    run_reference_convergence(12.0, 0.30, &presets);
    run_reference_convergence(12.0, 0.95, &presets);
    run_reference_convergence(36.0, 0.30, &presets);
    run_critical_reference_16(&presets);
    run_curved_variable_input_matrix(&presets);
    run_stress_curve_cadence_and_resolution(&presets);
    println!("\nCompleted native resolution, reference-convergence, curved/variable-input and high-curvature cadence matrices; no physical units or calibration are implied.");
}

fn main() {
    std::thread::Builder::new()
        .name("heightfield-multires-resolution".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(run)
        .expect("failed to start multi-resolution benchmark")
        .join()
        .expect("multi-resolution benchmark panicked");
}
#[derive(Clone, Copy)]
struct VariableEffects {
    label: &'static str,
    texture_strength: f64,
    wet_mix: f64,
    depletion: f64,
}

struct VariableRender {
    grid: SparseTileGrid,
    ledger: StrokeInkLedger,
    path_length: f64,
    pose_count: usize,
    min_pressure: f64,
    max_pressure: f64,
    min_radius: f64,
    max_radius: f64,
}

fn curved_path_point(t: f64, shift_x: f64, shift_y: f64) -> (f64, f64) {
    let phase = std::f64::consts::TAU * 0.75 * t;
    let secondary = std::f64::consts::TAU * 1.5 * t;
    (
        PATH_START_X + (PATH_END_X - PATH_START_X) * t + shift_x,
        PATH_CENTER_Y + 34.0 * phase.sin() + 8.0 * secondary.sin() + shift_y,
    )
}

fn curved_path_table() -> Vec<(f64, f64)> {
    const STEPS: usize = 8192;
    let mut table = Vec::with_capacity(STEPS + 1);
    let mut previous = curved_path_point(0.0, 0.0, 0.0);
    let mut distance = 0.0;
    table.push((0.0, 0.0));
    for index in 1..=STEPS {
        let t = index as f64 / STEPS as f64;
        let current = curved_path_point(t, 0.0, 0.0);
        distance += (current.0 - previous.0).hypot(current.1 - previous.1);
        table.push((t, distance));
        previous = current;
    }
    table
}

fn curved_parameter_at_distance(table: &[(f64, f64)], target: f64) -> f64 {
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

fn curved_path_tangent(t: f64) -> f64 {
    let phase = std::f64::consts::TAU * 0.75 * t;
    let secondary = std::f64::consts::TAU * 1.5 * t;
    let dx = PATH_END_X - PATH_START_X;
    let dy = 34.0 * std::f64::consts::TAU * 0.75 * phase.cos()
        + 8.0 * std::f64::consts::TAU * 1.5 * secondary.cos();
    dy.atan2(dx)
}

fn make_prepainted_base() -> SparseTileGrid {
    let mut base = SparseTileGrid::new(PixelFormat::RGBA8);
    let colors = [
        ColorRGBA::new(32, 68, 132, 255),
        ColorRGBA::new(178, 72, 42, 255),
        ColorRGBA::new(46, 126, 96, 255),
        ColorRGBA::new(194, 156, 62, 255),
    ];
    for y in 0..CANVAS {
        for x in 0..CANVAS {
            let band = (x / 64) % colors.len();
            let mut color = colors[band];
            let shade = ((y / 32) % 2) as u8 * 12;
            color.r = color.r.saturating_add(shade);
            color.g = color.g.saturating_add(shade);
            color.b = color.b.saturating_add(shade);
            base.write_pixel(x as f64, y as f64, color);
        }
    }
    base
}
fn render_curved_variable_phase(
    scale: usize,
    phase_x: usize,
    phase_y: usize,
    effects: VariableEffects,
    base_grid: &SparseTileGrid,
    presets: &BrushPresetEngine,
) -> VariableRender {
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = 36.0;
    preset.spacing_ratio = 0.08;
    preset.texture_id = if effects.texture_strength > 0.001 {
        "canvas-weave".to_string()
    } else {
        "none".to_string()
    };
    preset.texture_strength = effects.texture_strength;
    preset.wet_mix = effects.wet_mix;
    let oil = preset
        .oil_params
        .as_mut()
        .expect("flat oil preset parameters");
    oil.paint_depletion = effects.depletion;
    oil.viscosity = 0.75;

    let shift_x = 0.5 - (phase_x as f64 + 0.5) / scale as f64;
    let shift_y = 0.5 - (phase_y as f64 + 0.5) / scale as f64;
    let table = curved_path_table();
    let path_length = table.last().expect("curved path length").1;
    let minimum_pressure = 0.28;
    let minimum_size = preset.size_px * (0.30 + 0.70 * minimum_pressure);
    let spacing =
        OilSweptStrokeRenderer::recommended_pose_spacing_px(minimum_size, preset.spacing_ratio);
    let intervals = (path_length / spacing).ceil().max(1.0) as usize;

    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let mut ledger = StrokeInkLedger::new();
    let mut renderer = OilSweptStrokeRenderer::new();
    let mut min_pressure = f64::INFINITY;
    let mut max_pressure = f64::NEG_INFINITY;
    let mut min_radius = f64::INFINITY;
    let mut max_radius = f64::NEG_INFINITY;

    for pose_index in 0..=intervals {
        let distance = if pose_index == intervals {
            path_length
        } else {
            (pose_index as f64 * spacing).min(path_length)
        };
        let t = curved_parameter_at_distance(&table, distance);
        let (x, y) = curved_path_point(t, shift_x, shift_y);
        let pressure = minimum_pressure + 0.67 * t;
        let sample = PointerSample {
            x,
            y,
            pressure,
            tilt_x: 48.0 * (std::f64::consts::TAU * 0.80 * t).sin(),
            tilt_y: 35.0 * (std::f64::consts::TAU * 0.60 * t).cos(),
            timestamp_ms: distance,
        };
        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            curved_path_tangent(t),
            &preset,
            ColorRGBA::new(212, 112, 42, 255),
            CANVAS as f64,
            CANVAS as f64,
            SymmetryMode::None,
            None,
        );
        assert_eq!(
            dabs.len(),
            1,
            "flat oil preset must produce one dab per pose"
        );
        let dab = &dabs[0];
        min_pressure = min_pressure.min(pressure);
        max_pressure = max_pressure.max(pressure);
        min_radius = min_radius.min(dab.radius);
        max_radius = max_radius.max(dab.radius);

        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: CANVAS as f64,
            canvas_height: CANVAS as f64,
            alpha_lock: false,
            selection: None,
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(base_grid),
            paper_color: None,
            stroke_distance_px: distance,
        };
        if pose_index == 0 {
            let _ = renderer.begin(dab, distance, &preset, &mut context);
        } else {
            let _ = renderer.extend(dab, distance, &preset, &mut context);
        }
    }

    let mut finish_context = MaterialRenderContext {
        grid: &mut grid,
        canvas_width: CANVAS as f64,
        canvas_height: CANVAS as f64,
        alpha_lock: false,
        selection: None,
        ledger: Some(&mut ledger),
        scratch_grid: None,
        base_grid: Some(base_grid),
        paper_color: None,
        stroke_distance_px: path_length,
    };
    let _ = renderer.finish_last(&preset, &mut finish_context);

    VariableRender {
        grid,
        ledger,
        path_length,
        pose_count: intervals + 1,
        min_pressure,
        max_pressure,
        min_radius,
        max_radius,
    }
}
fn build_curved_candidate<T: Sample>(
    scale: usize,
    effects: VariableEffects,
    base_grid: &SparseTileGrid,
    presets: &BrushPresetEngine,
) -> Candidate<T> {
    assert!(scale == 1 || scale == 2 || scale == 4);
    let started = Instant::now();
    let tile_side = TILE_SIZE * scale;
    let (min_tx, max_tx, min_ty, max_ty) = region_tile_bounds();
    let mut tiles = HashMap::new();
    for ty in min_ty..=max_ty {
        for tx in min_tx..=max_tx {
            let key = SparseTileGrid::tile_key(tx as i32, ty as i32);
            tiles.insert(key, vec![T::default(); tile_side * tile_side]);
        }
    }

    for phase_y in 0..scale {
        for phase_x in 0..scale {
            let rendered =
                render_curved_variable_phase(scale, phase_x, phase_y, effects, base_grid, presets);
            for ty in min_ty..=max_ty {
                for tx in min_tx..=max_tx {
                    let plane = match rendered.ledger.get_plane(tx as i32, ty as i32) {
                        Some(plane) => plane,
                        None => continue,
                    };
                    let key = SparseTileGrid::tile_key(tx as i32, ty as i32);
                    let target = tiles.get_mut(&key).unwrap();
                    let x0 = REGION_X0.max(tx * TILE_SIZE);
                    let x1 = REGION_X1.min((tx + 1) * TILE_SIZE);
                    let y0 = REGION_Y0.max(ty * TILE_SIZE);
                    let y1 = REGION_Y1.min((ty + 1) * TILE_SIZE);
                    for py in y0..y1 {
                        let local_y = py % TILE_SIZE;
                        let out_y = local_y * scale + phase_y;
                        for px in x0..x1 {
                            let local_x = px % TILE_SIZE;
                            let out_x = local_x * scale + phase_x;
                            let source = local_y * TILE_SIZE + local_x;
                            target[out_y * tile_side + out_x] = T::encode(plane.coverage[source]);
                        }
                    }
                }
            }
        }
    }

    Candidate {
        scale,
        tiles,
        render_ms: started.elapsed().as_secs_f64() * 1000.0,
    }
}

fn coverage_at(ledger: &StrokeInkLedger, x: usize, y: usize) -> f32 {
    let tx = (x / TILE_SIZE) as i32;
    let ty = (y / TILE_SIZE) as i32;
    ledger
        .get_plane(tx, ty)
        .map(|plane| plane.coverage[(y % TILE_SIZE) * TILE_SIZE + (x % TILE_SIZE)])
        .unwrap_or(0.0)
}

fn coverage_difference(
    reference: &VariableRender,
    candidate: &VariableRender,
) -> (usize, f64, f64) {
    let mut changed = 0usize;
    let mut sum_abs = 0.0f64;
    let mut max_abs = 0.0f64;
    let mut samples = 0usize;
    for y in REGION_Y0..REGION_Y1 {
        for x in REGION_X0..REGION_X1 {
            let delta = (coverage_at(&reference.ledger, x, y)
                - coverage_at(&candidate.ledger, x, y))
            .abs() as f64;
            if delta > 1e-6 {
                changed += 1;
            }
            sum_abs += delta;
            max_abs = max_abs.max(delta);
            samples += 1;
        }
    }
    (changed, sum_abs / samples.max(1) as f64, max_abs)
}

fn color_difference(reference: &VariableRender, candidate: &VariableRender) -> (usize, f64, u64) {
    let mut changed = 0usize;
    let mut sum_abs = 0u64;
    let mut samples = 0usize;
    for y in REGION_Y0..REGION_Y1 {
        for x in REGION_X0..REGION_X1 {
            let a = reference.grid.read_pixel(x as f64, y as f64);
            let b = candidate.grid.read_pixel(x as f64, y as f64);
            let delta = (a.r.abs_diff(b.r) as u64)
                + (a.g.abs_diff(b.g) as u64)
                + (a.b.abs_diff(b.b) as u64);
            if delta > 0 {
                changed += 1;
            }
            sum_abs += delta;
            samples += 3;
        }
    }
    (changed, sum_abs as f64 / samples.max(1) as f64, sum_abs)
}

fn mean_coverage_x_band(rendered: &VariableRender, x0: usize, x1: usize) -> f64 {
    let mut sum = 0.0f64;
    let mut samples = 0usize;
    for y in REGION_Y0..REGION_Y1 {
        for x in x0..x1 {
            sum += coverage_at(&rendered.ledger, x, y) as f64;
            samples += 1;
        }
    }
    sum / samples.max(1) as f64
}
fn audit_oil_tilt_input(presets: &BrushPresetEngine) {
    let preset = presets.get_preset("flat-oil-impasto");
    let t = 0.5;
    let (x, y) = curved_path_point(t, 0.0, 0.0);
    let no_tilt = PointerSample {
        x,
        y,
        pressure: 0.60,
        tilt_x: 0.0,
        tilt_y: 0.0,
        timestamp_ms: 100.0,
    };
    let mut with_tilt = no_tilt.clone();
    with_tilt.tilt_x = 48.0;
    with_tilt.tilt_y = -35.0;
    let trajectory = curved_path_tangent(t);
    let no_tilt_dabs = BrushEngine::build_dabs_for_sample(
        &no_tilt,
        trajectory,
        &preset,
        ColorRGBA::new(212, 112, 42, 255),
        CANVAS as f64,
        CANVAS as f64,
        SymmetryMode::None,
        None,
    );
    let with_tilt_dabs = BrushEngine::build_dabs_for_sample(
        &with_tilt,
        trajectory,
        &preset,
        ColorRGBA::new(212, 112, 42, 255),
        CANVAS as f64,
        CANVAS as f64,
        SymmetryMode::None,
        None,
    );
    assert_eq!(no_tilt_dabs.len(), 1);
    assert_eq!(with_tilt_dabs.len(), 1);
    let a = &no_tilt_dabs[0];
    let b = &with_tilt_dabs[0];
    let geometry_delta = (a.radius - b.radius).abs()
        + (a.roundness - b.roundness).abs()
        + (a.angle_rad - b.angle_rad).abs();
    println!(
        "  stylus tilt audit: pencil_params_present={} tilt=(48,-35) dab_geometry_delta={geometry_delta:.9} status={}",
        preset.pencil_params.is_some(),
        if geometry_delta <= 1e-9 { "NO_EFFECT_IN_FLAT_OIL_PRESET" } else { "MAPPED" }
    );
    assert!(
        geometry_delta <= 1e-9,
        "the current flat-oil preset is expected not to map stylus tilt"
    );
}

fn report_curved_effect_delta(baseline: &VariableRender, candidate: &VariableRender, label: &str) {
    let (height_changed, height_mae, height_max) = coverage_difference(baseline, candidate);
    let (color_changed, color_mae, color_sum) = color_difference(baseline, candidate);
    println!(
        "  effect delta {label}: coverage_changed_pixels={height_changed} coverage_MAE={height_mae:.7} coverage_MAX={height_max:.7}; rgba_changed_pixels={color_changed} rgb_MAE={color_mae:.4} rgb_abs_sum={color_sum}"
    );
    match label {
        "canvas-weave" => {
            assert!(
                height_changed > 0 && color_changed > 0,
                "canvas-weave must modulate both height coverage and rendered color"
            );
        }
        "wet-pickup" => {
            assert_eq!(
                height_changed, 0,
                "wet pickup must not alter the impasto coverage field"
            );
            assert!(
                color_changed > 0,
                "wet pickup must change color when the immutable base layer contains pigment"
            );
        }
        "paint-depletion" => {
            assert!(
                height_changed > 0 && color_changed > 0,
                "paint depletion must reduce both relief coverage and rendered color"
            );
        }
        _ => panic!("unrecognized effect isolation label: {label}"),
    }
}

fn run_curved_variable_scene(
    effects: VariableEffects,
    base_grid: &SparseTileGrid,
    presets: &BrushPresetEngine,
) {
    println!(
        "\nCURVED VARIABLE-PRESSURE SCENE effects={} texture={:.2} wet={:.2} depletion={:.2}",
        effects.label, effects.texture_strength, effects.wet_mix, effects.depletion
    );
    let native: Candidate<f32> = build_curved_candidate(1, effects, base_grid, presets);
    let double: Candidate<f32> = build_curved_candidate(2, effects, base_grid, presets);
    let reference: Candidate<f32> = build_curved_candidate(4, effects, base_grid, presets);
    let double_f16: Candidate<u16> = convert_candidate(&double);
    let reference_f16: Candidate<u16> = convert_candidate(&reference);
    let native_error = report_candidate("curved 1x f32", &native, &reference, false).0;
    let double_f16_error = report_candidate("curved 2x f16", &double_f16, &reference, false).0;
    let double_f32_error = report_candidate("curved 2x f32", &double, &reference, false).0;
    let fine_f16_error = report_candidate("curved 4x f16", &reference_f16, &reference, false).0;
    assert!(
        double_f16_error.rmse() < native_error.rmse(),
        "curved 2x f16 must improve value reconstruction over 1x f32"
    );
    assert!(
        (double_f16_error.rmse() - double_f32_error.rmse()).abs() < 1e-5,
        "curved 2x f16 and 2x f32 should remain numerically close"
    );
    assert!(
        fine_f16_error.rmse() < double_f16_error.rmse(),
        "curved 4x f16 must improve value reconstruction over 2x f16"
    );
    println!(
        "  payload per 8 document tiles: 1x f32={:.1} KiB; 2x f16={:.1} KiB; 4x f16={:.1} KiB",
        payload_bytes(&native.tiles) as f64 / 1024.0,
        payload_bytes(&double_f16.tiles) as f64 / 1024.0,
        payload_bytes(&reference_f16.tiles) as f64 / 1024.0
    );
}

fn run_curved_variable_input_matrix(presets: &BrushPresetEngine) {
    let base_grid = make_prepainted_base();
    let baseline_effects = VariableEffects {
        label: "curved-pressure-control",
        texture_strength: 0.0,
        wet_mix: 0.0,
        depletion: 0.0,
    };
    let texture_effects = VariableEffects {
        label: "canvas-weave",
        texture_strength: 0.65,
        wet_mix: 0.0,
        depletion: 0.0,
    };
    let wet_effects = VariableEffects {
        label: "wet-pickup",
        texture_strength: 0.0,
        wet_mix: 0.80,
        depletion: 0.0,
    };
    let depletion_effects = VariableEffects {
        label: "full-depletion",
        texture_strength: 0.0,
        wet_mix: 0.0,
        depletion: 1.0,
    };
    let combined_effects = VariableEffects {
        label: "preset-default-effects",
        texture_strength: 0.65,
        wet_mix: 0.35,
        depletion: 0.15,
    };

    audit_oil_tilt_input(presets);
    for effects in [
        baseline_effects,
        texture_effects,
        wet_effects,
        depletion_effects,
        combined_effects,
    ] {
        run_curved_variable_scene(effects, &base_grid, presets);
    }

    println!("\nEFFECT ISOLATION (same curved path, same variable pressure, native 1x phase)");
    let baseline = render_curved_variable_phase(1, 0, 0, baseline_effects, &base_grid, presets);
    let texture = render_curved_variable_phase(1, 0, 0, texture_effects, &base_grid, presets);
    let wet = render_curved_variable_phase(1, 0, 0, wet_effects, &base_grid, presets);
    let depletion = render_curved_variable_phase(1, 0, 0, depletion_effects, &base_grid, presets);
    println!(
        "  input envelope: path_length={:.2}px poses={} pressure={:.3}..{:.3} dab_radius={:.3}..{:.3}px",
        baseline.path_length,
        baseline.pose_count,
        baseline.min_pressure,
        baseline.max_pressure,
        baseline.min_radius,
        baseline.max_radius
    );
    assert!(baseline.pose_count > 2);
    assert!(baseline.max_pressure > baseline.min_pressure);
    assert!(
        baseline.max_radius > baseline.min_radius,
        "variable pressure must change the actual dab radius in the oil preset"
    );
    report_curved_effect_delta(&baseline, &texture, "canvas-weave");
    report_curved_effect_delta(&baseline, &wet, "wet-pickup");
    report_curved_effect_delta(&baseline, &depletion, "paint-depletion");

    println!("  mean coverage by document-X band (all pixels, including untouched):");
    for (x0, x1) in [(64, 160), (160, 256), (256, 352), (352, 448)] {
        println!(
            "    x={x0}..{x1}: no-depletion={:.6}; full-depletion={:.6}",
            mean_coverage_x_band(&baseline, x0, x1),
            mean_coverage_x_band(&depletion, x0, x1)
        );
    }
}

#[derive(Clone, Copy)]
enum StressCurve {
    TightCompoundInflections,
    FigureEightCrossing,
    RoundedZigzag,
    InwardSpiral,
    MultiLoopCrossing,
}

fn stress_path_point(t: f64, shift_x: f64, shift_y: f64, curve: StressCurve) -> (f64, f64) {
    let tau = std::f64::consts::TAU;
    match curve {
        StressCurve::TightCompoundInflections => (
            PATH_START_X + (PATH_END_X - PATH_START_X) * t + 12.0 * (tau * 2.0 * t).sin() + shift_x,
            PATH_CENTER_Y + 54.0 * (tau * 1.25 * t).sin() + 18.0 * (tau * 3.0 * t).sin() + shift_y,
        ),
        StressCurve::FigureEightCrossing => (
            256.0 + 132.0 * (tau * t).sin() + shift_x,
            256.0 + 105.0 * (tau * 2.0 * t).sin() + shift_y,
        ),
        StressCurve::RoundedZigzag => (
            80.0 + 352.0 * t + shift_x,
            256.0 + 58.0 * (tau * 2.0 * t).sin() + 14.0 * (tau * 5.0 * t).sin() + shift_y,
        ),
        StressCurve::InwardSpiral => {
            let angle = tau * 1.5 * t + std::f64::consts::FRAC_PI_4;
            let radius = 128.0 - 94.0 * t;
            (
                256.0 + radius * angle.cos() + shift_x,
                256.0 + radius * angle.sin() + shift_y,
            )
        }
        StressCurve::MultiLoopCrossing => {
            let angle = tau * t;
            (
                256.0 + 112.0 * angle.sin() + 24.0 * (3.0 * angle).sin() + shift_x,
                256.0 + 82.0 * (2.0 * angle).sin() + 20.0 * (3.0 * angle).cos() + shift_y,
            )
        }
    }
}

fn stress_path_table(curve: StressCurve) -> Vec<(f64, f64)> {
    const STEPS: usize = 16384;
    let mut table = Vec::with_capacity(STEPS + 1);
    let mut previous = stress_path_point(0.0, 0.0, 0.0, curve);
    let mut distance = 0.0;
    table.push((0.0, 0.0));
    for index in 1..=STEPS {
        let t = index as f64 / STEPS as f64;
        let current = stress_path_point(t, 0.0, 0.0, curve);
        distance += (current.0 - previous.0).hypot(current.1 - previous.1);
        table.push((t, distance));
        previous = current;
    }
    table
}

fn stress_path_tangent(t: f64, curve: StressCurve) -> f64 {
    let epsilon = 1e-5;
    let before = stress_path_point((t - epsilon).max(0.0), 0.0, 0.0, curve);
    let after = stress_path_point((t + epsilon).min(1.0), 0.0, 0.0, curve);
    (after.1 - before.1).atan2(after.0 - before.0)
}

fn stress_pressure(t: f64) -> f64 {
    let pulse = (std::f64::consts::TAU * t).sin().powi(2);
    0.28 + 0.67 * pulse
}

fn stress_curve_max_curvature(table: &[(f64, f64)], curve: StressCurve) -> f64 {
    let mut maximum = 0.0f64;
    for pair in table.windows(2) {
        let (t0, d0) = pair[0];
        let (t1, d1) = pair[1];
        let distance = d1 - d0;
        if distance <= 1e-9 {
            continue;
        }
        let angle0 = stress_path_tangent(t0, curve);
        let angle1 = stress_path_tangent(t1, curve);
        let delta = (angle1 - angle0 + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
            - std::f64::consts::PI;
        maximum = maximum.max(delta.abs() / distance);
    }
    maximum
}

fn render_stress_phase(
    scale: usize,
    phase_x: usize,
    phase_y: usize,
    cadence_factor: f64,
    curve: StressCurve,
    base_grid: &SparseTileGrid,
    presets: &BrushPresetEngine,
) -> VariableRender {
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = 36.0;
    preset.spacing_ratio = 0.08;
    preset.texture_id = "none".to_string();
    preset.texture_strength = 0.0;
    preset.wet_mix = 0.0;
    let oil = preset
        .oil_params
        .as_mut()
        .expect("flat oil preset parameters");
    oil.paint_depletion = 0.0;
    oil.viscosity = 0.75;

    let shift_x = 0.5 - (phase_x as f64 + 0.5) / scale as f64;
    let shift_y = 0.5 - (phase_y as f64 + 0.5) / scale as f64;
    let table = stress_path_table(curve);
    let path_length = table.last().expect("stress path length").1;
    let minimum_pressure = 0.28;
    let minimum_size = preset.size_px * (0.30 + 0.70 * minimum_pressure);
    let recommended_spacing =
        OilSweptStrokeRenderer::recommended_pose_spacing_px(minimum_size, preset.spacing_ratio);
    let event_spacing = recommended_spacing * cadence_factor;
    let intervals = (path_length / event_spacing).ceil().max(1.0) as usize;

    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let mut ledger = StrokeInkLedger::new();
    let mut renderer = OilSweptStrokeRenderer::new();
    let mut min_pressure = f64::INFINITY;
    let mut max_pressure = f64::NEG_INFINITY;
    let mut min_radius = f64::INFINITY;
    let mut max_radius = f64::NEG_INFINITY;

    for pose_index in 0..=intervals {
        let distance = if pose_index == intervals {
            path_length
        } else {
            (pose_index as f64 * event_spacing).min(path_length)
        };
        let t = curved_parameter_at_distance(&table, distance);
        let (x, y) = stress_path_point(t, shift_x, shift_y, curve);
        let pressure = stress_pressure(t);
        let sample = PointerSample {
            x,
            y,
            pressure,
            tilt_x: 48.0 * (std::f64::consts::TAU * 0.80 * t).sin(),
            tilt_y: 35.0 * (std::f64::consts::TAU * 0.60 * t).cos(),
            timestamp_ms: distance,
        };
        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            stress_path_tangent(t, curve),
            &preset,
            ColorRGBA::new(212, 112, 42, 255),
            CANVAS as f64,
            CANVAS as f64,
            SymmetryMode::None,
            None,
        );
        assert_eq!(
            dabs.len(),
            1,
            "flat oil preset must produce one dab per stress pose"
        );
        let dab = &dabs[0];
        min_pressure = min_pressure.min(pressure);
        max_pressure = max_pressure.max(pressure);
        min_radius = min_radius.min(dab.radius);
        max_radius = max_radius.max(dab.radius);

        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: CANVAS as f64,
            canvas_height: CANVAS as f64,
            alpha_lock: false,
            selection: None,
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(base_grid),
            paper_color: None,
            stroke_distance_px: distance,
        };
        if pose_index == 0 {
            let _ = renderer.begin(dab, distance, &preset, &mut context);
        } else {
            let _ = renderer.extend(dab, distance, &preset, &mut context);
        }
    }

    let mut finish_context = MaterialRenderContext {
        grid: &mut grid,
        canvas_width: CANVAS as f64,
        canvas_height: CANVAS as f64,
        alpha_lock: false,
        selection: None,
        ledger: Some(&mut ledger),
        scratch_grid: None,
        base_grid: Some(base_grid),
        paper_color: None,
        stroke_distance_px: path_length,
    };
    let _ = renderer.finish_last(&preset, &mut finish_context);

    VariableRender {
        grid,
        ledger,
        path_length,
        pose_count: intervals + 1,
        min_pressure,
        max_pressure,
        min_radius,
        max_radius,
    }
}

fn build_stress_candidate<T: Sample>(
    scale: usize,
    cadence_factor: f64,
    curve: StressCurve,
    base_grid: &SparseTileGrid,
    presets: &BrushPresetEngine,
) -> Candidate<T> {
    assert!(scale == 1 || scale == 2 || scale == 4);
    let started = Instant::now();
    let tile_side = TILE_SIZE * scale;
    let (min_tx, max_tx, min_ty, max_ty) = region_tile_bounds();
    let mut tiles = HashMap::new();
    for ty in min_ty..=max_ty {
        for tx in min_tx..=max_tx {
            let key = SparseTileGrid::tile_key(tx as i32, ty as i32);
            tiles.insert(key, vec![T::default(); tile_side * tile_side]);
        }
    }

    for phase_y in 0..scale {
        for phase_x in 0..scale {
            let rendered = render_stress_phase(
                scale,
                phase_x,
                phase_y,
                cadence_factor,
                curve,
                base_grid,
                presets,
            );
            for ty in min_ty..=max_ty {
                for tx in min_tx..=max_tx {
                    let plane = match rendered.ledger.get_plane(tx as i32, ty as i32) {
                        Some(plane) => plane,
                        None => continue,
                    };
                    let key = SparseTileGrid::tile_key(tx as i32, ty as i32);
                    let target = tiles.get_mut(&key).unwrap();
                    let x0 = REGION_X0.max(tx * TILE_SIZE);
                    let x1 = REGION_X1.min((tx + 1) * TILE_SIZE);
                    let y0 = REGION_Y0.max(ty * TILE_SIZE);
                    let y1 = REGION_Y1.min((ty + 1) * TILE_SIZE);
                    for py in y0..y1 {
                        let local_y = py % TILE_SIZE;
                        let out_y = local_y * scale + phase_y;
                        for px in x0..x1 {
                            let local_x = px % TILE_SIZE;
                            let out_x = local_x * scale + phase_x;
                            let source = local_y * TILE_SIZE + local_x;
                            target[out_y * tile_side + out_x] = T::encode(plane.coverage[source]);
                        }
                    }
                }
            }
        }
    }

    Candidate {
        scale,
        tiles,
        render_ms: started.elapsed().as_secs_f64() * 1000.0,
    }
}

fn run_stress_curve_cadence_and_resolution(presets: &BrushPresetEngine) {
    let curve = StressCurve::TightCompoundInflections;
    let base_grid = make_prepainted_base();
    let table = stress_path_table(curve);
    let path_length = table.last().expect("stress path distance").1;
    let max_curvature = stress_curve_max_curvature(&table, curve);

    println!("\nHIGH-CURVATURE STRESS: compound inflections + non-monotonic pressure");
    println!(
        "  geometry: path_length={path_length:.2}px max_abs_curvature={max_curvature:.5} px^-1; pressure=0.28..0.95 with two pulses"
    );

    let fine = render_stress_phase(1, 0, 0, 0.5, curve, &base_grid, presets);
    let cadence_quarter_started = Instant::now();
    let quarter = render_stress_phase(1, 0, 0, 0.25, curve, &base_grid, presets);
    let cadence_quarter_ms = cadence_quarter_started.elapsed().as_secs_f64() * 1000.0;
    let cadence_eighth_started = Instant::now();
    let eighth = render_stress_phase(1, 0, 0, 0.125, curve, &base_grid, presets);
    let cadence_eighth_ms = cadence_eighth_started.elapsed().as_secs_f64() * 1000.0;
    let nominal = render_stress_phase(1, 0, 0, 1.0, curve, &base_grid, presets);
    let coarse = render_stress_phase(1, 0, 0, 2.0, curve, &base_grid, presets);
    println!(
        "  cadence envelope: 2.0x poses={} pressure={:.4}..{:.4}; 1.0x poses={} pressure={:.4}..{:.4}; 0.5x poses={} pressure={:.4}..{:.4}; 0.25x poses={} pressure={:.4}..{:.4}; 0.125x poses={} pressure={:.4}..{:.4}",
        coarse.pose_count, coarse.min_pressure, coarse.max_pressure,
        nominal.pose_count, nominal.min_pressure, nominal.max_pressure,
        fine.pose_count, fine.min_pressure, fine.max_pressure,
        quarter.pose_count, quarter.min_pressure, quarter.max_pressure,
        eighth.pose_count, eighth.min_pressure, eighth.max_pressure
    );
    println!(
        "  refined cadence render time: 0.25x={cadence_quarter_ms:.2} ms; 0.125x={cadence_eighth_ms:.2} ms"
    );
    assert!(coarse.pose_count < nominal.pose_count);
    assert!(nominal.pose_count < fine.pose_count);
    assert!(fine.pose_count < quarter.pose_count);
    assert!(quarter.pose_count < eighth.pose_count);
    for rendered in [&coarse, &nominal, &fine, &quarter, &eighth] {
        assert!((rendered.path_length - path_length).abs() < 1e-6);
        assert!((rendered.min_pressure - 0.28).abs() < 1e-6);
        assert!(rendered.max_pressure <= 0.95 + 1e-6);
        assert!(rendered.max_pressure > rendered.min_pressure);
    }

    for (label, candidate) in [
        ("2.0x vs 1.0x", &coarse),
        ("0.5x vs 1.0x", &fine),
        ("0.25x vs 0.5x", &quarter),
        ("0.125x vs 0.25x", &eighth),
    ] {
        let reference = if label == "2.0x vs 1.0x" || label == "0.5x vs 1.0x" {
            &nominal
        } else if label == "0.25x vs 0.5x" {
            &fine
        } else {
            &quarter
        };
        let (changed, mae, max) = coverage_difference(reference, candidate);
        let (color_changed, color_mae, color_sum) = color_difference(reference, candidate);
        println!(
            "  successive cadence delta {label}: coverage_changed_pixels={changed} coverage_MAE={mae:.7} coverage_MAX={max:.7}; rgba_changed_pixels={color_changed} rgb_MAE={color_mae:.4} rgb_abs_sum={color_sum}"
        );
    }

    println!("\nHIGH-CURVATURE RESOLUTION MATRIX (1x/2x against direct 4x phases; nominal event cadence)");
    let native: Candidate<f32> = build_stress_candidate(1, 1.0, curve, &base_grid, presets);
    let double: Candidate<f32> = build_stress_candidate(2, 1.0, curve, &base_grid, presets);
    let reference: Candidate<f32> = build_stress_candidate(4, 1.0, curve, &base_grid, presets);
    let double_f16: Candidate<u16> = convert_candidate(&double);
    let reference_f16: Candidate<u16> = convert_candidate(&reference);
    let native_error = report_candidate("stress 1x f32", &native, &reference, false).0;
    let double_error = report_candidate("stress 2x f16", &double_f16, &reference, false).0;
    let double_f32_error = report_candidate("stress 2x f32", &double, &reference, false).0;
    let fine_error = report_candidate("stress 4x f16", &reference_f16, &reference, false).0;
    assert!(native_error.rmse().is_finite());
    assert!(double_error.rmse().is_finite());
    assert!(double_f32_error.rmse().is_finite());
    assert!(fine_error.rmse().is_finite());
    println!(
        "  2x precision delta f16-f32 RMSE={:.9}; 2x f16 improvement vs 1x f32={:.2}%",
        double_error.rmse() - double_f32_error.rmse(),
        if native_error.rmse() > 0.0 {
            (1.0 - double_error.rmse() / native_error.rmse()) * 100.0
        } else {
            0.0
        }
    );

    let (tile_tx, tile_ty, tile_coverage_sum, active_pixels) =
        select_critical_stress_tile(&nominal.ledger);
    report_stress_tile_convergence(
        curve,
        &base_grid,
        presets,
        tile_tx,
        tile_ty,
        tile_coverage_sum,
        active_pixels,
    );

    if let Some((gradient_tx, gradient_ty, gradient_sum, max_gradient, gradient_pixels)) =
        select_secondary_gradient_tile(&nominal.ledger, tile_tx, tile_ty)
    {
        println!(
            "\nSECONDARY TILE SELECTED BY NATIVE GRADIENT: tile=({gradient_tx},{gradient_ty}) gradient_sum={gradient_sum:.6} max_gradient={max_gradient:.6} active_gradient_pixels={gradient_pixels}"
        );
        let (hotspot_x, hotspot_y) = report_stress_tile_convergence(
            curve,
            &base_grid,
            presets,
            gradient_tx,
            gradient_ty,
            gradient_sum,
            gradient_pixels,
        );
        run_local_hotspot_128_reference(
            curve,
            &base_grid,
            presets,
            gradient_tx,
            gradient_ty,
            hotspot_x,
            hotspot_y,
        );
    } else {
        println!("  no secondary gradient tile available outside the coverage-selected tile");
    }

    run_independent_geometry_matrix(presets);
}

fn run_independent_geometry_matrix(presets: &BrushPresetEngine) {
    let curve = StressCurve::FigureEightCrossing;
    let base_grid = make_prepainted_base();
    let table = stress_path_table(curve);
    let path_length = table.last().expect("figure-eight path distance").1;
    let max_curvature = stress_curve_max_curvature(&table, curve);
    println!(
        "\nINDEPENDENT GEOMETRY: figure-eight self-crossing path_length={path_length:.2}px max_abs_curvature={max_curvature:.5} px^-1"
    );

    let nominal = render_stress_phase(1, 0, 0, 1.0, curve, &base_grid, presets);
    let half = render_stress_phase(1, 0, 0, 0.5, curve, &base_grid, presets);
    let quarter = render_stress_phase(1, 0, 0, 0.25, curve, &base_grid, presets);
    let (half_changed, half_mae, half_max) = coverage_difference(&nominal, &half);
    let (quarter_changed, quarter_mae, quarter_max) = coverage_difference(&half, &quarter);
    println!(
        "  input: nominal_poses={} half_poses={} quarter_poses={} pressure={:.4}..{:.4}",
        nominal.pose_count,
        half.pose_count,
        quarter.pose_count,
        nominal.min_pressure,
        nominal.max_pressure
    );
    println!(
        "  cadence deltas: 1.0x vs 0.5x changed_pixels={half_changed} MAE={half_mae:.7} MAX={half_max:.7}; 0.5x vs 0.25x changed_pixels={quarter_changed} MAE={quarter_mae:.7} MAX={quarter_max:.7}"
    );
    assert!(half.pose_count > nominal.pose_count);
    assert!(quarter.pose_count > half.pose_count);
    assert!((nominal.path_length - path_length).abs() < 1e-6);
    assert!((half.path_length - path_length).abs() < 1e-6);
    assert!((quarter.path_length - path_length).abs() < 1e-6);

    let Some((tile_tx, tile_ty, gradient_sum, max_gradient, active_pixels)) =
        select_secondary_gradient_tile(&nominal.ledger, -1, -1)
    else {
        panic!("figure-eight path must allocate a tile with active gradients");
    };
    println!(
        "  critical tile by native gradient: ({tile_tx},{tile_ty}) sum={gradient_sum:.6} max={max_gradient:.6} active_pixels={active_pixels}"
    );
    let _ = report_stress_tile_convergence(
        curve,
        &base_grid,
        presets,
        tile_tx,
        tile_ty,
        gradient_sum,
        active_pixels,
    );
}

fn select_critical_stress_tile(ledger: &StrokeInkLedger) -> (i32, i32, f64, usize) {
    let tile_count = CANVAS / TILE_SIZE;
    let mut selected = (0i32, 0i32, f64::NEG_INFINITY, 0usize);
    for ty in 0..tile_count {
        for tx in 0..tile_count {
            let Some(plane) = ledger.get_plane(tx as i32, ty as i32) else {
                continue;
            };
            let mut coverage_sum = 0.0f64;
            let mut active_pixels = 0usize;
            for value in &plane.coverage {
                coverage_sum += *value as f64;
                if *value > 0.002 {
                    active_pixels += 1;
                }
            }
            if coverage_sum > selected.2 {
                selected = (tx as i32, ty as i32, coverage_sum, active_pixels);
            }
        }
    }
    assert!(selected.2.is_finite() && selected.2 > 0.0);
    selected
}

fn build_stress_tile_candidate<T: Sample>(
    scale: usize,
    cadence_factor: f64,
    curve: StressCurve,
    tile_tx: i32,
    tile_ty: i32,
    base_grid: &SparseTileGrid,
    presets: &BrushPresetEngine,
) -> Candidate<T> {
    assert!(scale == 8 || scale == 16 || scale == 32);
    let started = Instant::now();
    let key = SparseTileGrid::tile_key(tile_tx, tile_ty);
    let tile_side = TILE_SIZE * scale;
    let mut tiles = HashMap::new();
    tiles.insert(key, vec![T::default(); tile_side * tile_side]);

    for phase_y in 0..scale {
        for phase_x in 0..scale {
            let rendered = render_stress_phase(
                scale,
                phase_x,
                phase_y,
                cadence_factor,
                curve,
                base_grid,
                presets,
            );
            let Some(plane) = rendered.ledger.get_plane(tile_tx, tile_ty) else {
                continue;
            };
            let target = tiles.get_mut(&key).expect("selected reference tile");
            for local_y in 0..TILE_SIZE {
                let out_y = local_y * scale + phase_y;
                let source_row = local_y * TILE_SIZE;
                let target_row = out_y * tile_side;
                for local_x in 0..TILE_SIZE {
                    let out_x = local_x * scale + phase_x;
                    target[target_row + out_x] = T::encode(plane.coverage[source_row + local_x]);
                }
            }
        }
    }

    Candidate {
        scale,
        tiles,
        render_ms: started.elapsed().as_secs_f64() * 1000.0,
    }
}

fn report_stress_tile_convergence(
    curve: StressCurve,
    base_grid: &SparseTileGrid,
    presets: &BrushPresetEngine,
    tile_tx: i32,
    tile_ty: i32,
    selection_score: f64,
    active_pixels: usize,
) -> (f64, f64) {
    println!(
        "\nHIGH-CURVATURE DIRECT REFERENCE CONVERGENCE tile=({tile_tx},{tile_ty}) selection_score={selection_score:.3} active_pixels={active_pixels}"
    );
    println!(
        "  one logical tile only; every subpixel phase is rendered directly at its stated scale"
    );
    let eight: Candidate<f32> =
        build_stress_tile_candidate(8, 1.0, curve, tile_tx, tile_ty, base_grid, presets);
    let sixteen: Candidate<f32> =
        build_stress_tile_candidate(16, 1.0, curve, tile_tx, tile_ty, base_grid, presets);
    let thirty_two: Candidate<f32> =
        build_stress_tile_candidate(32, 1.0, curve, tile_tx, tile_ty, base_grid, presets);
    let eight_f16: Candidate<u16> = convert_candidate(&eight);
    let sixteen_f16: Candidate<u16> = convert_candidate(&sixteen);

    println!(
        "  direct phases: 8x=64 render={:.2}ms payload={:.1}MiB; 16x=256 render={:.2}ms payload={:.1}MiB; 32x=1024 render={:.2}ms payload={:.1}MiB",
        eight.render_ms,
        payload_bytes(&eight.tiles) as f64 / (1024.0 * 1024.0),
        sixteen.render_ms,
        payload_bytes(&sixteen.tiles) as f64 / (1024.0 * 1024.0),
        thirty_two.render_ms,
        payload_bytes(&thirty_two.tiles) as f64 / (1024.0 * 1024.0)
    );

    let (eight_to_sixteen, _) = compare_candidate(&eight, &sixteen);
    let eight_to_sixteen_gradient = compare_gradient_candidate(&eight, &sixteen);
    let (sixteen_to_thirty_two, _) = compare_candidate(&sixteen, &thirty_two);
    let sixteen_to_thirty_two_gradient = compare_gradient_candidate(&sixteen, &thirty_two);
    let (eight_f16_to_sixteen, _) = compare_candidate(&eight_f16, &sixteen);
    let eight_f16_to_sixteen_gradient = compare_gradient_candidate(&eight_f16, &sixteen);
    let (eight_to_thirty_two, _) = compare_candidate(&eight, &thirty_two);
    let eight_to_thirty_two_gradient = compare_gradient_candidate(&eight, &thirty_two);
    let (eight_f16_to_thirty_two, _) = compare_candidate(&eight_f16, &thirty_two);
    let eight_f16_to_thirty_two_gradient = compare_gradient_candidate(&eight_f16, &thirty_two);
    let (sixteen_f16_to_thirty_two, _) = compare_candidate(&sixteen_f16, &thirty_two);
    let sixteen_f16_to_thirty_two_gradient = compare_gradient_candidate(&sixteen_f16, &thirty_two);

    let tile_key = SparseTileGrid::tile_key(tile_tx, tile_ty);
    let reference_32 = thirty_two.tiles.get(&tile_key).expect("32x reference tile");
    let eight_32 = eight.tiles.get(&tile_key).expect("8x tile");
    let sixteen_32 = sixteen.tiles.get(&tile_key).expect("16x tile");
    let eight_fixed = compare_tile_fixed_reference_mask(eight_32, 8, reference_32, 32);
    let eight_fixed_gradient =
        compare_gradient_tile_fixed_reference_mask(eight_32, 8, reference_32, 32);
    let sixteen_fixed = compare_tile_fixed_reference_mask(sixteen_32, 16, reference_32, 32);
    let sixteen_fixed_gradient =
        compare_gradient_tile_fixed_reference_mask(sixteen_32, 16, reference_32, 32);
    assert_eq!(
        eight_fixed.samples, sixteen_fixed.samples,
        "fixed 32x reference mask must use the same value sample count"
    );
    assert_eq!(
        eight_fixed_gradient.samples, sixteen_fixed_gradient.samples,
        "fixed 32x reference mask must use the same gradient sample count"
    );

    println!(
        "  common 32x reference-only mask: value n={} 8x RMSE={:.7} MAE={:.7} MAX={:.7}; 16x RMSE={:.7} MAE={:.7} MAX={:.7}",
        eight_fixed.samples,
        eight_fixed.rmse(),
        eight_fixed.mae(),
        eight_fixed.max_abs,
        sixteen_fixed.rmse(),
        sixteen_fixed.mae(),
        sixteen_fixed.max_abs
    );
    println!(
        "  common 32x reference-only mask: gradient n={} 8x RMSE={:.7} MAX={:.7}; 16x RMSE={:.7} MAX={:.7}",
        eight_fixed_gradient.samples,
        eight_fixed_gradient.rmse(),
        eight_fixed_gradient.max_abs,
        sixteen_fixed_gradient.rmse(),
        sixteen_fixed_gradient.max_abs
    );

    let eight_value_peak = max_value_error_location(eight_32, 8, reference_32, 32);
    let sixteen_value_peak = max_value_error_location(sixteen_32, 16, reference_32, 32);
    let eight_gradient_peak = max_gradient_error_location(eight_32, 8, reference_32, 32);
    let sixteen_gradient_peak = max_gradient_error_location(sixteen_32, 16, reference_32, 32);
    assert!((eight_value_peak.0 - eight_fixed.max_abs).abs() < 1e-6);
    assert!((sixteen_value_peak.0 - sixteen_fixed.max_abs).abs() < 1e-6);
    assert!((eight_gradient_peak.0 - eight_fixed_gradient.max_abs).abs() < 1e-5);
    assert!((sixteen_gradient_peak.0 - sixteen_fixed_gradient.max_abs).abs() < 1e-5);
    let document_point = |x: usize, y: usize| {
        (
            tile_tx as f64 * TILE_SIZE as f64 + x as f64 / 32.0,
            tile_ty as f64 * TILE_SIZE as f64 + y as f64 / 32.0,
        )
    };
    let (eight_value_x, eight_value_y) = document_point(eight_value_peak.1, eight_value_peak.2);
    let (sixteen_value_x, sixteen_value_y) =
        document_point(sixteen_value_peak.1, sixteen_value_peak.2);
    let (eight_gradient_x, eight_gradient_y) =
        document_point(eight_gradient_peak.1, eight_gradient_peak.2);
    let (sixteen_gradient_x, sixteen_gradient_y) =
        document_point(sixteen_gradient_peak.1, sixteen_gradient_peak.2);
    println!(
        "  max-error locations vs 32x: 8x value={:.7} at ({:.3},{:.3})px gradient={:.7} at ({:.3},{:.3})px",
        eight_value_peak.0, eight_value_x, eight_value_y,
        eight_gradient_peak.0, eight_gradient_x, eight_gradient_y
    );
    println!(
        "  max-error locations vs 32x: 16x value={:.7} at ({:.3},{:.3})px gradient={:.7} at ({:.3},{:.3})px",
        sixteen_value_peak.0, sixteen_value_x, sixteen_value_y,
        sixteen_gradient_peak.0, sixteen_gradient_x, sixteen_gradient_y
    );

    println!(
        "  8x f32 vs direct 16x f32: value RMSE={:.7} MAE={:.7} MAX={:.7}; gradient RMSE={:.7} MAX={:.7}",
        eight_to_sixteen.rmse(),
        eight_to_sixteen.mae(),
        eight_to_sixteen.max_abs,
        eight_to_sixteen_gradient.rmse(),
        eight_to_sixteen_gradient.max_abs
    );
    println!(
        "  16x f32 vs direct 32x f32: value n={} RMSE={:.7} MAE={:.7} MAX={:.7}; gradient n={} RMSE={:.7} MAX={:.7}",
        sixteen_to_thirty_two.samples,
        sixteen_to_thirty_two.rmse(),
        sixteen_to_thirty_two.mae(),
        sixteen_to_thirty_two.max_abs,
        sixteen_to_thirty_two_gradient.samples,
        sixteen_to_thirty_two_gradient.rmse(),
        sixteen_to_thirty_two_gradient.max_abs
    );
    println!(
        "  8x f32 vs direct 32x f32: value n={} RMSE={:.7} MAE={:.7} MAX={:.7}; gradient n={} RMSE={:.7} MAX={:.7}",
        eight_to_thirty_two.samples,
        eight_to_thirty_two.rmse(),
        eight_to_thirty_two.mae(),
        eight_to_thirty_two.max_abs,
        eight_to_thirty_two_gradient.samples,
        eight_to_thirty_two_gradient.rmse(),
        eight_to_thirty_two_gradient.max_abs
    );
    println!(
        "  8x f16 vs direct 16x f32: value RMSE={:.7}; gradient RMSE={:.7}",
        eight_f16_to_sixteen.rmse(),
        eight_f16_to_sixteen_gradient.rmse()
    );
    println!(
        "  8x f16 vs direct 32x f32: value RMSE={:.7}; gradient RMSE={:.7}",
        eight_f16_to_thirty_two.rmse(),
        eight_f16_to_thirty_two_gradient.rmse()
    );
    println!(
        "  16x f16 vs direct 32x f32: value RMSE={:.7}; gradient RMSE={:.7}",
        sixteen_f16_to_thirty_two.rmse(),
        sixteen_f16_to_thirty_two_gradient.rmse()
    );

    for error in [
        eight_to_sixteen.rmse(),
        sixteen_to_thirty_two.rmse(),
        eight_to_thirty_two.rmse(),
        eight_f16_to_sixteen.rmse(),
        eight_f16_to_thirty_two.rmse(),
        sixteen_f16_to_thirty_two.rmse(),
        eight_to_sixteen_gradient.rmse(),
        sixteen_to_thirty_two_gradient.rmse(),
        eight_to_thirty_two_gradient.rmse(),
    ] {
        assert!(
            error.is_finite(),
            "reference convergence error must be finite"
        );
    }

    (sixteen_gradient_x, sixteen_gradient_y)
}

fn max_value_error_location<T: Sample>(
    candidate: &[T],
    scale: usize,
    reference: &[f32],
    reference_scale: usize,
) -> (f64, usize, usize) {
    let side = TILE_SIZE * reference_scale;
    let mut maximum = (0.0f64, 0usize, 0usize);
    for y in 0..side {
        for x in 0..side {
            let target = reference[y * side + x];
            if target <= 0.002 {
                continue;
            }
            let predicted = interpolate_tile(candidate, scale, reference_scale, x, y);
            let error = (predicted as f64 - target as f64).abs();
            if error > maximum.0 {
                maximum = (error, x, y);
            }
        }
    }
    maximum
}

fn max_gradient_error_location<T: Sample>(
    candidate: &[T],
    scale: usize,
    reference: &[f32],
    reference_scale: usize,
) -> (f64, usize, usize) {
    let side = TILE_SIZE * reference_scale;
    let mut maximum = (0.0f64, 0usize, 0usize);
    let derivative_scale = reference_scale as f32 * 0.5;
    for y in 1..(side - 1) {
        for x in 1..(side - 1) {
            let index = y * side + x;
            if reference[index] <= 0.002 {
                continue;
            }
            let ref_dx = (reference[index + 1] - reference[index - 1]) * derivative_scale;
            let ref_dy = (reference[index + side] - reference[index - side]) * derivative_scale;
            let pred_dx = (interpolate_tile(candidate, scale, reference_scale, x + 1, y)
                - interpolate_tile(candidate, scale, reference_scale, x - 1, y))
                * derivative_scale;
            let pred_dy = (interpolate_tile(candidate, scale, reference_scale, x, y + 1)
                - interpolate_tile(candidate, scale, reference_scale, x, y - 1))
                * derivative_scale;
            let dx = pred_dx - ref_dx;
            let dy = pred_dy - ref_dy;
            let error = (dx * dx + dy * dy).sqrt() as f64;
            if error > maximum.0 {
                maximum = (error, x, y);
            }
        }
    }
    maximum
}

fn select_secondary_gradient_tile(
    ledger: &StrokeInkLedger,
    excluded_tx: i32,
    excluded_ty: i32,
) -> Option<(i32, i32, f64, f64, usize)> {
    let tile_count = CANVAS / TILE_SIZE;
    let mut selected: Option<(i32, i32, f64, f64, usize)> = None;

    for ty in 0..tile_count as i32 {
        for tx in 0..tile_count as i32 {
            if tx == excluded_tx && ty == excluded_ty {
                continue;
            }
            let Some(plane) = ledger.get_plane(tx, ty) else {
                continue;
            };
            let mut gradient_sum = 0.0f64;
            let mut maximum_gradient = 0.0f64;
            let mut active_gradient_pixels = 0usize;

            for y in 1..(TILE_SIZE - 1) {
                for x in 1..(TILE_SIZE - 1) {
                    let index = y * TILE_SIZE + x;
                    let center = plane.coverage[index];
                    if center <= 0.002 {
                        continue;
                    }
                    let dx = (plane.coverage[index + 1] - plane.coverage[index - 1]) * 0.5;
                    let dy = (plane.coverage[index + TILE_SIZE]
                        - plane.coverage[index - TILE_SIZE])
                        * 0.5;
                    let magnitude = (dx * dx + dy * dy).sqrt() as f64;
                    gradient_sum += magnitude;
                    maximum_gradient = maximum_gradient.max(magnitude);
                    active_gradient_pixels += 1;
                }
            }

            if active_gradient_pixels == 0 {
                continue;
            }
            if selected
                .as_ref()
                .is_none_or(|current| gradient_sum > current.2)
            {
                selected = Some((
                    tx,
                    ty,
                    gradient_sum,
                    maximum_gradient,
                    active_gradient_pixels,
                ));
            }
        }
    }
    selected
}

struct StressRoiCandidate<T: Sample> {
    scale: usize,
    width_px: usize,
    height_px: usize,
    values: Vec<T>,
    render_ms: f64,
}

fn build_stress_roi_candidate<T: Sample>(
    scale: usize,
    curve: StressCurve,
    tile_tx: i32,
    tile_ty: i32,
    roi_x0: usize,
    roi_y0: usize,
    width_px: usize,
    height_px: usize,
    base_grid: &SparseTileGrid,
    presets: &BrushPresetEngine,
) -> StressRoiCandidate<T> {
    assert!(scale == 16 || scale == 32 || scale == 64 || scale == 128);
    assert!(width_px > 0 && height_px > 0);
    assert_eq!(roi_x0 / TILE_SIZE, tile_tx as usize);
    assert_eq!(roi_y0 / TILE_SIZE, tile_ty as usize);
    assert_eq!((roi_x0 + width_px - 1) / TILE_SIZE, tile_tx as usize);
    assert_eq!((roi_y0 + height_px - 1) / TILE_SIZE, tile_ty as usize);
    assert!(roi_x0 + width_px <= CANVAS && roi_y0 + height_px <= CANVAS);

    let started = Instant::now();
    let sample_width = width_px * scale;
    let sample_height = height_px * scale;
    let mut values = vec![T::default(); sample_width * sample_height];

    for phase_y in 0..scale {
        for phase_x in 0..scale {
            let rendered =
                render_stress_phase(scale, phase_x, phase_y, 1.0, curve, base_grid, presets);
            let Some(plane) = rendered.ledger.get_plane(tile_tx, tile_ty) else {
                continue;
            };
            for roi_y in 0..height_px {
                let document_y = roi_y0 + roi_y;
                let local_y = document_y % TILE_SIZE;
                let source_row = local_y * TILE_SIZE;
                let target_y = roi_y * scale + phase_y;
                let target_row = target_y * sample_width;
                for roi_x in 0..width_px {
                    let document_x = roi_x0 + roi_x;
                    let local_x = document_x % TILE_SIZE;
                    let target_x = roi_x * scale + phase_x;
                    values[target_row + target_x] = T::encode(plane.coverage[source_row + local_x]);
                }
            }
        }
    }

    StressRoiCandidate {
        scale,
        width_px,
        height_px,
        values,
        render_ms: started.elapsed().as_secs_f64() * 1000.0,
    }
}

fn interpolate_stress_roi<T: Sample>(
    candidate: &StressRoiCandidate<T>,
    target_scale: usize,
    target_x: usize,
    target_y: usize,
) -> f32 {
    let side_x = candidate.width_px * candidate.scale;
    let side_y = candidate.height_px * candidate.scale;
    let gx = (((target_x as f64 + 0.5) * candidate.scale as f64 / target_scale as f64) - 0.5)
        .clamp(0.0, (side_x - 1) as f64);
    let gy = (((target_y as f64 + 0.5) * candidate.scale as f64 / target_scale as f64) - 0.5)
        .clamp(0.0, (side_y - 1) as f64);
    let x0 = gx.floor() as usize;
    let y0 = gy.floor() as usize;
    let x1 = (x0 + 1).min(side_x - 1);
    let y1 = (y0 + 1).min(side_y - 1);
    let fx = (gx - x0 as f64) as f32;
    let fy = (gy - y0 as f64) as f32;
    let a = candidate.values[y0 * side_x + x0].decode();
    let b = candidate.values[y0 * side_x + x1].decode();
    let c = candidate.values[y1 * side_x + x0].decode();
    let d = candidate.values[y1 * side_x + x1].decode();
    let top = a + (b - a) * fx;
    let bottom = c + (d - c) * fx;
    top + (bottom - top) * fy
}

fn compare_stress_roi_fixed_reference_mask<T: Sample>(
    candidate: &StressRoiCandidate<T>,
    reference: &StressRoiCandidate<f32>,
) -> ErrorStats {
    assert_eq!(candidate.width_px, reference.width_px);
    assert_eq!(candidate.height_px, reference.height_px);
    let side_x = reference.width_px * reference.scale;
    let side_y = reference.height_px * reference.scale;
    let mut stats = ErrorStats::default();
    for y in 0..side_y {
        for x in 0..side_x {
            let target = reference.values[y * side_x + x];
            if target <= 0.002 {
                continue;
            }
            let predicted = interpolate_stress_roi(candidate, reference.scale, x, y);
            stats.add(predicted as f64 - target as f64);
        }
    }
    stats
}

fn compare_stress_roi_gradient_fixed_reference_mask<T: Sample>(
    candidate: &StressRoiCandidate<T>,
    reference: &StressRoiCandidate<f32>,
) -> ErrorStats {
    assert_eq!(candidate.width_px, reference.width_px);
    assert_eq!(candidate.height_px, reference.height_px);
    let side_x = reference.width_px * reference.scale;
    let side_y = reference.height_px * reference.scale;
    let derivative_scale = reference.scale as f32 * 0.5;
    let mut stats = ErrorStats::default();

    for y in 1..(side_y - 1) {
        for x in 1..(side_x - 1) {
            let index = y * side_x + x;
            if reference.values[index] <= 0.002 {
                continue;
            }
            let ref_dx =
                (reference.values[index + 1] - reference.values[index - 1]) * derivative_scale;
            let ref_dy = (reference.values[index + side_x] - reference.values[index - side_x])
                * derivative_scale;
            let pred_dx = (interpolate_stress_roi(candidate, reference.scale, x + 1, y)
                - interpolate_stress_roi(candidate, reference.scale, x - 1, y))
                * derivative_scale;
            let pred_dy = (interpolate_stress_roi(candidate, reference.scale, x, y + 1)
                - interpolate_stress_roi(candidate, reference.scale, x, y - 1))
                * derivative_scale;
            let dx = pred_dx - ref_dx;
            let dy = pred_dy - ref_dy;
            stats.add((dx * dx + dy * dy).sqrt() as f64);
        }
    }
    stats
}

fn max_stress_roi_gradient_error<T: Sample>(
    candidate: &StressRoiCandidate<T>,
    reference: &StressRoiCandidate<f32>,
) -> (f64, usize, usize) {
    let side_x = reference.width_px * reference.scale;
    let side_y = reference.height_px * reference.scale;
    let derivative_scale = reference.scale as f32 * 0.5;
    let mut maximum = (0.0f64, 0usize, 0usize);

    for y in 1..(side_y - 1) {
        for x in 1..(side_x - 1) {
            let index = y * side_x + x;
            if reference.values[index] <= 0.002 {
                continue;
            }
            let ref_dx =
                (reference.values[index + 1] - reference.values[index - 1]) * derivative_scale;
            let ref_dy = (reference.values[index + side_x] - reference.values[index - side_x])
                * derivative_scale;
            let pred_dx = (interpolate_stress_roi(candidate, reference.scale, x + 1, y)
                - interpolate_stress_roi(candidate, reference.scale, x - 1, y))
                * derivative_scale;
            let pred_dy = (interpolate_stress_roi(candidate, reference.scale, x, y + 1)
                - interpolate_stress_roi(candidate, reference.scale, x, y - 1))
                * derivative_scale;
            let dx = pred_dx - ref_dx;
            let dy = pred_dy - ref_dy;
            let error = (dx * dx + dy * dy).sqrt() as f64;
            if error > maximum.0 {
                maximum = (error, x, y);
            }
        }
    }
    maximum
}

fn run_local_hotspot_128_reference(
    curve: StressCurve,
    base_grid: &SparseTileGrid,
    presets: &BrushPresetEngine,
    tile_tx: i32,
    tile_ty: i32,
    hotspot_x: f64,
    hotspot_y: f64,
) {
    const ROI_WIDTH: usize = 16;
    const ROI_HEIGHT: usize = 16;
    let tile_x0 = tile_tx as usize * TILE_SIZE;
    let tile_y0 = tile_ty as usize * TILE_SIZE;
    let roi_x0 = (hotspot_x - ROI_WIDTH as f64 * 0.5)
        .floor()
        .max(tile_x0 as f64)
        .min((tile_x0 + TILE_SIZE - ROI_WIDTH) as f64) as usize;
    let roi_y0 = (hotspot_y - ROI_HEIGHT as f64 * 0.5)
        .floor()
        .max(tile_y0 as f64)
        .min((tile_y0 + TILE_SIZE - ROI_HEIGHT) as f64) as usize;

    println!(
        "\nLOCAL HOTSPOT DIRECT REFERENCE: tile=({tile_tx},{tile_ty}) hotspot=({hotspot_x:.3},{hotspot_y:.3})px ROI=({roi_x0},{roi_y0}) {ROI_WIDTH}x{ROI_HEIGHT}px"
    );
    println!(
        "  direct 16x/32x/64x/128x references; all phases rendered from the same stroke input"
    );

    let sixteen: StressRoiCandidate<f32> = build_stress_roi_candidate(
        16, curve, tile_tx, tile_ty, roi_x0, roi_y0, ROI_WIDTH, ROI_HEIGHT, base_grid, presets,
    );
    let thirty_two: StressRoiCandidate<f32> = build_stress_roi_candidate(
        32, curve, tile_tx, tile_ty, roi_x0, roi_y0, ROI_WIDTH, ROI_HEIGHT, base_grid, presets,
    );
    let sixty_four: StressRoiCandidate<f32> = build_stress_roi_candidate(
        64, curve, tile_tx, tile_ty, roi_x0, roi_y0, ROI_WIDTH, ROI_HEIGHT, base_grid, presets,
    );
    let one_twenty_eight: StressRoiCandidate<f32> = build_stress_roi_candidate(
        128, curve, tile_tx, tile_ty, roi_x0, roi_y0, ROI_WIDTH, ROI_HEIGHT, base_grid, presets,
    );

    let sixteen_payload = sixteen.values.capacity() * size_of::<f32>();
    let thirty_two_payload = thirty_two.values.capacity() * size_of::<f32>();
    let sixty_four_payload = sixty_four.values.capacity() * size_of::<f32>();
    let one_twenty_eight_payload = one_twenty_eight.values.capacity() * size_of::<f32>();
    println!(
        "  phases/payload/time: 16x=256/{:.2}MiB/{:.2}ms; 32x=1024/{:.2}MiB/{:.2}ms; 64x=4096/{:.2}MiB/{:.2}ms; 128x=16384/{:.2}MiB/{:.2}ms",
        sixteen_payload as f64 / (1024.0 * 1024.0),
        sixteen.render_ms,
        thirty_two_payload as f64 / (1024.0 * 1024.0),
        thirty_two.render_ms,
        sixty_four_payload as f64 / (1024.0 * 1024.0),
        sixty_four.render_ms,
        one_twenty_eight_payload as f64 / (1024.0 * 1024.0),
        one_twenty_eight.render_ms
    );

    let sixteen_to_128 = compare_stress_roi_fixed_reference_mask(&sixteen, &one_twenty_eight);
    let thirty_two_to_128 = compare_stress_roi_fixed_reference_mask(&thirty_two, &one_twenty_eight);
    let sixty_four_to_128 = compare_stress_roi_fixed_reference_mask(&sixty_four, &one_twenty_eight);
    let sixteen_gradient =
        compare_stress_roi_gradient_fixed_reference_mask(&sixteen, &one_twenty_eight);
    let thirty_two_gradient =
        compare_stress_roi_gradient_fixed_reference_mask(&thirty_two, &one_twenty_eight);
    let sixty_four_gradient =
        compare_stress_roi_gradient_fixed_reference_mask(&sixty_four, &one_twenty_eight);
    assert_eq!(
        sixteen_to_128.samples, thirty_two_to_128.samples,
        "fixed 128x ROI value mask must use the same sample count"
    );
    assert_eq!(
        sixteen_to_128.samples, sixty_four_to_128.samples,
        "fixed 128x ROI value mask must use the same sample count"
    );
    assert_eq!(
        sixteen_gradient.samples, thirty_two_gradient.samples,
        "fixed 128x ROI gradient mask must use the same sample count"
    );
    assert_eq!(
        sixteen_gradient.samples, sixty_four_gradient.samples,
        "fixed 128x ROI gradient mask must use the same sample count"
    );
    assert!(sixteen_to_128.samples > 0);
    assert!(sixteen_gradient.samples > 0);

    println!(
        "  common 128x reference-only mask: value n={} 16x RMSE={:.8} MAE={:.8} MAX={:.8}; 32x RMSE={:.8} MAE={:.8} MAX={:.8}; 64x RMSE={:.8} MAE={:.8} MAX={:.8}",
        sixteen_to_128.samples,
        sixteen_to_128.rmse(),
        sixteen_to_128.mae(),
        sixteen_to_128.max_abs,
        thirty_two_to_128.rmse(),
        thirty_two_to_128.mae(),
        thirty_two_to_128.max_abs,
        sixty_four_to_128.rmse(),
        sixty_four_to_128.mae(),
        sixty_four_to_128.max_abs
    );
    println!(
        "  common 128x reference-only mask: gradient n={} 16x RMSE={:.8} MAX={:.8}; 32x RMSE={:.8} MAX={:.8}; 64x RMSE={:.8} MAX={:.8}",
        sixteen_gradient.samples,
        sixteen_gradient.rmse(),
        sixteen_gradient.max_abs,
        thirty_two_gradient.rmse(),
        thirty_two_gradient.max_abs,
        sixty_four_gradient.rmse(),
        sixty_four_gradient.max_abs
    );

    let sixteen_peak = max_stress_roi_gradient_error(&sixteen, &one_twenty_eight);
    let thirty_two_peak = max_stress_roi_gradient_error(&thirty_two, &one_twenty_eight);
    let sixty_four_peak = max_stress_roi_gradient_error(&sixty_four, &one_twenty_eight);
    let to_document = |x: usize, y: usize| {
        (
            roi_x0 as f64 + x as f64 / 128.0,
            roi_y0 as f64 + y as f64 / 128.0,
        )
    };
    let (sixteen_peak_x, sixteen_peak_y) = to_document(sixteen_peak.1, sixteen_peak.2);
    let (thirty_two_peak_x, thirty_two_peak_y) = to_document(thirty_two_peak.1, thirty_two_peak.2);
    let (sixty_four_peak_x, sixty_four_peak_y) = to_document(sixty_four_peak.1, sixty_four_peak.2);
    println!(
        "  ROI max gradient error: 16x={:.8} at ({sixteen_peak_x:.4},{sixteen_peak_y:.4})px; 32x={:.8} at ({thirty_two_peak_x:.4},{thirty_two_peak_y:.4})px; 64x={:.8} at ({sixty_four_peak_x:.4},{sixty_four_peak_y:.4})px",
        sixteen_peak.0, thirty_two_peak.0, sixty_four_peak.0
    );
    for error in [
        sixteen_to_128.rmse(),
        thirty_two_to_128.rmse(),
        sixty_four_to_128.rmse(),
        sixteen_gradient.rmse(),
        thirty_two_gradient.rmse(),
        sixty_four_gradient.rmse(),
        sixteen_peak.0,
        thirty_two_peak.0,
        sixty_four_peak.0,
    ] {
        assert!(
            error.is_finite(),
            "local 128x hotspot errors must be finite"
        );
    }

    export_stress_roi_diagnostics(
        "compound",
        curve,
        tile_tx,
        tile_ty,
        hotspot_x,
        hotspot_y,
        roi_x0,
        roi_y0,
        ROI_WIDTH,
        ROI_HEIGHT,
        &sixteen,
        &thirty_two,
        &sixty_four,
        &one_twenty_eight,
    )
    .expect("write reproducible oil hotspot diagnostic profiles and map");
}

fn nearest_stress_path_sample(
    table: &[(f64, f64)],
    curve: StressCurve,
    x: f64,
    y: f64,
) -> (f64, f64) {
    let mut nearest = (f64::INFINITY, 0.0f64);
    for (t, _) in table.iter().step_by(32) {
        let (path_x, path_y) = stress_path_point(*t, 0.0, 0.0, curve);
        let distance = (path_x - x).hypot(path_y - y);
        if distance < nearest.0 {
            nearest = (distance, *t);
        }
    }
    nearest
}

fn map_gradient(values: &[f32], side: usize, x: usize, y: usize) -> f64 {
    if x == 0 || y == 0 || x + 1 >= side || y + 1 >= side {
        return 0.0;
    }
    let index = y * side + x;
    let dx = (values[index + 1] - values[index - 1]) * 8.0;
    let dy = (values[index + side] - values[index - side]) * 8.0;
    (dx as f64).hypot(dy as f64)
}

fn export_stress_roi_diagnostics(
    label: &str,
    curve: StressCurve,
    tile_tx: i32,
    tile_ty: i32,
    hotspot_x: f64,
    hotspot_y: f64,
    roi_x0: usize,
    roi_y0: usize,
    width_px: usize,
    height_px: usize,
    sixteen: &StressRoiCandidate<f32>,
    thirty_two: &StressRoiCandidate<f32>,
    sixty_four: &StressRoiCandidate<f32>,
    reference: &StressRoiCandidate<f32>,
) -> std::io::Result<()> {
    const MAP_SCALE: usize = 16;
    const REFERENCE_SCALE: usize = 128;
    const BLOCK: usize = REFERENCE_SCALE / MAP_SCALE;

    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;

    let map_width = width_px * MAP_SCALE;
    let map_height = height_px * MAP_SCALE;
    let reference_width = width_px * REFERENCE_SCALE;
    let reference_height = height_px * REFERENCE_SCALE;
    let mut map_128 = vec![0.0f32; map_width * map_height];
    let mut map_16 = vec![0.0f32; map_width * map_height];
    let mut map_32 = vec![0.0f32; map_width * map_height];
    let mut map_64 = vec![0.0f32; map_width * map_height];

    for map_y in 0..map_height {
        for map_x in 0..map_width {
            let mut sum_128 = 0.0f64;
            let mut sum_16 = 0.0f64;
            let mut sum_32 = 0.0f64;
            let mut sum_64 = 0.0f64;
            for block_y in 0..BLOCK {
                for block_x in 0..BLOCK {
                    let source_x = map_x * BLOCK + block_x;
                    let source_y = map_y * BLOCK + block_y;
                    let source_index = source_y * reference_width + source_x;
                    sum_128 += reference.values[source_index] as f64;
                    sum_16 +=
                        interpolate_stress_roi(sixteen, REFERENCE_SCALE, source_x, source_y) as f64;
                    sum_32 +=
                        interpolate_stress_roi(thirty_two, REFERENCE_SCALE, source_x, source_y)
                            as f64;
                    sum_64 +=
                        interpolate_stress_roi(sixty_four, REFERENCE_SCALE, source_x, source_y)
                            as f64;
                }
            }
            let divisor = (BLOCK * BLOCK) as f64;
            let index = map_y * map_width + map_x;
            map_128[index] = (sum_128 / divisor) as f32;
            map_16[index] = (sum_16 / divisor) as f32;
            map_32[index] = (sum_32 / divisor) as f32;
            map_64[index] = (sum_64 / divisor) as f32;
        }
    }

    let map_path = output_dir.join(format!(
        "oil_{label}_tile_{tile_tx}_{tile_ty}_coverage_map_16x.csv"
    ));
    let mut map_writer = BufWriter::new(File::create(&map_path)?);
    writeln!(
        map_writer,
        "doc_x,doc_y,coverage_128,coverage_16,coverage_32,coverage_64,residual_64,gradient_128,gradient_64,gradient_error,reference_mask,path_distance_px,nearest_t,pressure"
    )?;
    let table = stress_path_table(curve);
    for map_y in 0..map_height {
        for map_x in 0..map_width {
            let index = map_y * map_width + map_x;
            let doc_x = roi_x0 as f64 + (map_x as f64 + 0.5) / MAP_SCALE as f64;
            let doc_y = roi_y0 as f64 + (map_y as f64 + 0.5) / MAP_SCALE as f64;
            let gradient_128 = map_gradient(&map_128, map_width, map_x, map_y);
            let gradient_64 = map_gradient(&map_64, map_width, map_x, map_y);
            let (path_distance, nearest_t) =
                nearest_stress_path_sample(&table, curve, doc_x, doc_y);
            writeln!(
                map_writer,
                "{doc_x:.6},{doc_y:.6},{:.8},{:.8},{:.8},{:.8},{:.8},{gradient_128:.8},{gradient_64:.8},{:.8},{},{path_distance:.6},{nearest_t:.8},{:.8}",
                map_128[index],
                map_16[index],
                map_32[index],
                map_64[index],
                map_64[index] - map_128[index],
                (gradient_64 - gradient_128).abs(),
                u8::from(map_128[index] > 0.002),
                stress_pressure(nearest_t)
            )?;
        }
    }
    map_writer.flush()?;

    let hotspot_ix = ((hotspot_x - roi_x0 as f64) * REFERENCE_SCALE as f64)
        .round()
        .clamp(0.0, (reference_width - 1) as f64) as usize;
    let hotspot_iy = ((hotspot_y - roi_y0 as f64) * REFERENCE_SCALE as f64)
        .round()
        .clamp(0.0, (reference_height - 1) as f64) as usize;

    let profiles_path = output_dir.join(format!(
        "oil_{label}_tile_{tile_tx}_{tile_ty}_profiles_128x.csv"
    ));
    let mut profiles_writer = BufWriter::new(File::create(&profiles_path)?);
    writeln!(
        profiles_writer,
        "direction,sample_index,doc_x,doc_y,coverage_128,coverage_16,coverage_32,coverage_64,residual_64,gradient_128,gradient_64,gradient_error,reference_mask"
    )?;

    for (direction, fixed_index) in [("horizontal", hotspot_iy), ("vertical", hotspot_ix)] {
        let length = if direction == "horizontal" {
            reference_width
        } else {
            reference_height
        };
        for sample_index in 0..length {
            let (sample_x, sample_y) = if direction == "horizontal" {
                (sample_index, fixed_index)
            } else {
                (fixed_index, sample_index)
            };
            let reference_index = sample_y * reference_width + sample_x;
            let value_128 = reference.values[reference_index];
            let value_16 = interpolate_stress_roi(sixteen, REFERENCE_SCALE, sample_x, sample_y);
            let value_32 = interpolate_stress_roi(thirty_two, REFERENCE_SCALE, sample_x, sample_y);
            let value_64 = interpolate_stress_roi(sixty_four, REFERENCE_SCALE, sample_x, sample_y);
            let (gradient_128, gradient_64) = if sample_index > 0 && sample_index + 1 < length {
                let (before_x, before_y, after_x, after_y) = if direction == "horizontal" {
                    (sample_x - 1, sample_y, sample_x + 1, sample_y)
                } else {
                    (sample_x, sample_y - 1, sample_x, sample_y + 1)
                };
                let before_index = before_y * reference_width + before_x;
                let after_index = after_y * reference_width + after_x;
                let gradient_ref = (reference.values[after_index] - reference.values[before_index])
                    * (REFERENCE_SCALE as f32 * 0.5);
                let gradient_candidate =
                    (interpolate_stress_roi(sixty_four, REFERENCE_SCALE, after_x, after_y)
                        - interpolate_stress_roi(sixty_four, REFERENCE_SCALE, before_x, before_y))
                        * (REFERENCE_SCALE as f32 * 0.5);
                (gradient_ref as f64, gradient_candidate as f64)
            } else {
                (0.0, 0.0)
            };
            let doc_x = roi_x0 as f64 + (sample_x as f64 + 0.5) / REFERENCE_SCALE as f64;
            let doc_y = roi_y0 as f64 + (sample_y as f64 + 0.5) / REFERENCE_SCALE as f64;
            writeln!(
                profiles_writer,
                "{direction},{sample_index},{doc_x:.6},{doc_y:.6},{value_128:.8},{value_16:.8},{value_32:.8},{value_64:.8},{:.8},{gradient_128:.8},{gradient_64:.8},{:.8},{}",
                value_64 - value_128,
                (gradient_64 - gradient_128).abs(),
                u8::from(value_128 > 0.002)
            )?;
        }
    }
    profiles_writer.flush()?;

    println!(
        "  diagnostics exported: {} (map {}x{} at 16 samples/document-px; profiles through hotspot {:.3},{:.3})",
        output_dir.display(),
        map_width,
        map_height,
        hotspot_x,
        hotspot_y
    );
    println!(
        "  map CSV: {}; profile CSV: {}",
        map_path.file_name().unwrap().to_string_lossy(),
        profiles_path.file_name().unwrap().to_string_lossy()
    );
    Ok(())
}

fn research_hermite_position(
    p0: (f64, f64),
    p1: (f64, f64),
    m0: (f64, f64),
    m1: (f64, f64),
    t: f64,
) -> (f64, f64) {
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    (
        h00 * p0.0 + h10 * m0.0 + h01 * p1.0 + h11 * m1.0,
        h00 * p0.1 + h10 * m0.1 + h01 * p1.1 + h11 * m1.1,
    )
}

fn research_hermite_derivatives(
    p0: (f64, f64),
    p1: (f64, f64),
    m0: (f64, f64),
    m1: (f64, f64),
    t: f64,
) -> ((f64, f64), (f64, f64)) {
    let t2 = t * t;
    let first = (
        (6.0 * t2 - 6.0 * t) * p0.0
            + (3.0 * t2 - 4.0 * t + 1.0) * m0.0
            + (-6.0 * t2 + 6.0 * t) * p1.0
            + (3.0 * t2 - 2.0 * t) * m1.0,
        (6.0 * t2 - 6.0 * t) * p0.1
            + (3.0 * t2 - 4.0 * t + 1.0) * m0.1
            + (-6.0 * t2 + 6.0 * t) * p1.1
            + (3.0 * t2 - 2.0 * t) * m1.1,
    );
    let second = (
        (12.0 * t - 6.0) * p0.0
            + (6.0 * t - 4.0) * m0.0
            + (-12.0 * t + 6.0) * p1.0
            + (6.0 * t - 2.0) * m1.0,
        (12.0 * t - 6.0) * p0.1
            + (6.0 * t - 4.0) * m0.1
            + (-12.0 * t + 6.0) * p1.1
            + (6.0 * t - 2.0) * m1.1,
    );
    (first, second)
}

fn research_hermite_newton(
    point: (f64, f64),
    p0: (f64, f64),
    p1: (f64, f64),
    m0: (f64, f64),
    m1: (f64, f64),
    initial_t: f64,
    iterations: usize,
) -> f64 {
    let mut t = initial_t.clamp(0.0, 1.0);
    for _ in 0..iterations {
        let position = research_hermite_position(p0, p1, m0, m1, t);
        let (first, second) = research_hermite_derivatives(p0, p1, m0, m1, t);
        let dx = position.0 - point.0;
        let dy = position.1 - point.1;
        let numerator = dx * first.0 + dy * first.1;
        let denominator = first.0 * first.0 + first.1 * first.1 + dx * second.0 + dy * second.1;
        if denominator.abs() <= 1e-9 {
            break;
        }
        let next = (t - numerator / denominator).clamp(0.0, 1.0);
        if (next - t).abs() < 1e-6 {
            t = next;
            break;
        }
        t = next;
    }
    t
}

fn research_hermite_dense_minimum(
    point: (f64, f64),
    p0: (f64, f64),
    p1: (f64, f64),
    m0: (f64, f64),
    m1: (f64, f64),
) -> (f64, f64) {
    const STEPS: usize = 8192;
    let mut best = (f64::INFINITY, 0.0f64);
    for index in 0..=STEPS {
        let t = index as f64 / STEPS as f64;
        let position = research_hermite_position(p0, p1, m0, m1, t);
        let distance_sq = (position.0 - point.0).powi(2) + (position.1 - point.1).powi(2);
        if distance_sq < best.0 {
            best = (distance_sq, t);
        }
    }
    (best.1, best.0.sqrt())
}

fn stress_distance_at_parameter(table: &[(f64, f64)], t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let upper = table
        .partition_point(|entry| entry.0 < t)
        .min(table.len() - 1);
    if upper == 0 {
        return table[0].1;
    }
    let lower = upper - 1;
    let (t0, d0) = table[lower];
    let (t1, d1) = table[upper];
    if t1 <= t0 {
        d0
    } else {
        d0 + (d1 - d0) * ((t - t0) / (t1 - t0))
    }
}

fn run_hermite_projection_audit(presets: &BrushPresetEngine) {
    let curve = StressCurve::TightCompoundInflections;
    let base_grid = make_prepainted_base();
    let table = stress_path_table(curve);
    let path_length = table.last().expect("projection audit path length").1;
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = 36.0;
    preset.spacing_ratio = 0.08;
    preset.texture_id = "none".to_string();
    preset.texture_strength = 0.0;
    preset.wet_mix = 0.0;
    let oil = preset.oil_params.as_mut().expect("oil preset parameters");
    oil.paint_depletion = 0.0;
    oil.viscosity = 0.75;

    let minimum_pressure = 0.28;
    let minimum_size = preset.size_px * (0.30 + 0.70 * minimum_pressure);
    let event_spacing =
        OilSweptStrokeRenderer::recommended_pose_spacing_px(minimum_size, preset.spacing_ratio);
    let intervals = (path_length / event_spacing).ceil().max(1.0) as usize;
    let nearest_t = 0.30078125;
    let nearest_distance = stress_distance_at_parameter(&table, nearest_t);
    let segment_index = ((nearest_distance / event_spacing).floor() as usize).min(intervals - 1);
    let from_distance = segment_index as f64 * event_spacing;
    let to_distance = ((segment_index + 1) as f64 * event_spacing).min(path_length);

    let dab_at_distance = |distance: f64| {
        let t = curved_parameter_at_distance(&table, distance);
        let (x, y) = stress_path_point(t, 0.0, 0.0, curve);
        let sample = PointerSample {
            x,
            y,
            pressure: stress_pressure(t),
            tilt_x: 48.0 * (std::f64::consts::TAU * 0.80 * t).sin(),
            tilt_y: 35.0 * (std::f64::consts::TAU * 0.60 * t).cos(),
            timestamp_ms: distance,
        };
        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            stress_path_tangent(t, curve),
            &preset,
            ColorRGBA::new(212, 112, 42, 255),
            CANVAS as f64,
            CANVAS as f64,
            SymmetryMode::None,
            None,
        );
        assert_eq!(dabs.len(), 1);
        dabs.into_iter().next().expect("one stress dab")
    };

    let from = dab_at_distance(from_distance);
    let to = dab_at_distance(to_distance);
    let shifted_dab_at_distance = |distance: f64, shift_x: f64, shift_y: f64| {
        let t = curved_parameter_at_distance(&table, distance);
        let (x, y) = stress_path_point(t, shift_x, shift_y, curve);
        let sample = PointerSample {
            x,
            y,
            pressure: stress_pressure(t),
            tilt_x: 48.0 * (std::f64::consts::TAU * 0.80 * t).sin(),
            tilt_y: 35.0 * (std::f64::consts::TAU * 0.60 * t).cos(),
            timestamp_ms: distance,
        };
        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            stress_path_tangent(t, curve),
            &preset,
            ColorRGBA::new(212, 112, 42, 255),
            CANVAS as f64,
            CANVAS as f64,
            SymmetryMode::None,
            None,
        );
        assert_eq!(dabs.len(), 1);
        dabs.into_iter().next().expect("one shifted dab")
    };
    let p0 = (from.x, from.y);
    let p1 = (to.x, to.y);
    let segment_x = p1.0 - p0.0;
    let segment_y = p1.1 - p0.1;
    let segment_length = segment_x.hypot(segment_y);
    let base_angle = preset.angle_deg.to_radians();
    let angle0 = from.angle_rad - base_angle;
    let angle1 = to.angle_rad - base_angle;
    let m0 = (angle0.cos() * segment_length, angle0.sin() * segment_length);
    let m1 = (angle1.cos() * segment_length, angle1.sin() * segment_length);

    println!(
        "\nHERMITE CLOSEST-PROJECTION AUDIT: compound segment={segment_index} event_distance={from_distance:.5}..{to_distance:.5}px; nearest_path_t={nearest_t:.8} distance={nearest_distance:.5}px"
    );
    println!(
        "  endpoint chord=({:.4},{:.4})->({:.4},{:.4}); tangent_handles=({:.4},{:.4})/({:.4},{:.4})",
        p0.0, p0.1, p1.0, p1.1, m0.0, m0.1, m1.0, m1.1
    );

    let mut max_t4_error = 0.0f64;
    let mut max_t12_error = 0.0f64;
    let mut max_position4_error = 0.0f64;
    let mut max_position12_error = 0.0f64;
    let mut max_step_t4 = 0.0f64;
    let mut max_step_dense = 0.0f64;
    let mut previous_t4: Option<f64> = None;
    let mut previous_dense: Option<f64> = None;
    let mut problematic_samples = 0usize;

    for index in 1024..=1044 {
        let y = 266.0 + (index as f64 + 0.5) / 128.0;
        let point = (171.75390625, y);
        let relative_x = point.0 - p0.0;
        let relative_y = point.1 - p0.1;
        let raw_t = ((relative_x * segment_x + relative_y * segment_y)
            / (segment_length * segment_length))
            .clamp(0.0, 1.0);
        let t4 = research_hermite_newton(point, p0, p1, m0, m1, raw_t, 4);
        let t12 = research_hermite_newton(point, p0, p1, m0, m1, raw_t, 12);
        let (dense_t, dense_distance) = research_hermite_dense_minimum(point, p0, p1, m0, m1);
        let pos4 = research_hermite_position(p0, p1, m0, m1, t4);
        let pos12 = research_hermite_position(p0, p1, m0, m1, t12);
        let pos4_error = (pos4.0 - point.0).hypot(pos4.1 - point.1);
        let pos12_error = (pos12.0 - point.0).hypot(pos12.1 - point.1);
        let t4_error = (t4 - dense_t).abs();
        let t12_error = (t12 - dense_t).abs();
        max_t4_error = max_t4_error.max(t4_error);
        max_t12_error = max_t12_error.max(t12_error);
        max_position4_error = max_position4_error.max(pos4_error - dense_distance);
        max_position12_error = max_position12_error.max(pos12_error - dense_distance);
        if let Some(previous) = previous_t4 {
            max_step_t4 = max_step_t4.max((t4 - previous).abs());
        }
        if let Some(previous) = previous_dense {
            max_step_dense = max_step_dense.max((dense_t - previous).abs());
        }
        previous_t4 = Some(t4);
        previous_dense = Some(dense_t);
        if t4_error > 0.002 || pos4_error - dense_distance > 0.01 {
            problematic_samples += 1;
        }
        println!(
            "  y={y:.6} raw_t={raw_t:.7} newton4_t={t4:.7} newton12_t={t12:.7} dense_t={dense_t:.7} delta_t4={t4_error:.7} closest_gap4={:.7} closest_gap12={:.7}",
            pos4_error - dense_distance,
            pos12_error - dense_distance
        );
    }

    println!(
        "  audit summary: problematic_samples={problematic_samples}/21 max_delta_t_4_vs_dense={max_t4_error:.7} max_delta_t_12_vs_dense={max_t12_error:.7} max_extra_distance_4={max_position4_error:.7}px max_extra_distance_12={max_position12_error:.7}px max_adjacent_delta_t_4={max_step_t4:.7} dense={max_step_dense:.7}"
    );
    assert!(max_t4_error.is_finite() && max_t12_error.is_finite());
    assert!(max_position4_error.is_finite() && max_position12_error.is_finite());

    println!("  per-segment contribution trace at logical pixel (171,274), subpixel phases x=96 and y=7/8:");
    for phase_y in [7usize, 8usize] {
        let trace =
            trace_stress_pixel_phase(curve, &base_grid, presets, 128, 96, phase_y, 171, 274);
        let final_coverage = trace.last().expect("trace final sample").2;
        println!("  phase_y={phase_y} final_coverage={final_coverage:.8}; segment contributions:");
        for (pose_index, distance, coverage) in trace
            .iter()
            .filter(|(index, _, _)| (32..=42).contains(index))
        {
            println!("    pose={pose_index:3} distance={distance:.5} coverage={coverage:.8}");
        }
        let shift_x = 0.5 - (96.5 / 128.0);
        let shift_y = 0.5 - (phase_y as f64 + 0.5) / 128.0;
        let from_shifted = shifted_dab_at_distance(from_distance, shift_x, shift_y);
        let to_shifted = shifted_dab_at_distance(to_distance, shift_x, shift_y);
        let terms = research_swept_pixel_terms(
            &from_shifted,
            &to_shifted,
            from_distance,
            to_distance,
            (171.5, 274.5),
            preset.angle_deg,
        );
        println!(
            "    evaluated segment 36->37: t={:.8} radius={:.8} ratio={:.8} bundles={} across_norm={:.8} cross_radius={:.8} norm_dist={:.8} falloff={:.8} base_dome={:.8} bristle_phase={:.8} bristle_sin={:.8} fixed5_sin={:.8} fixed6_sin={:.8} continuous_sin={:.8} bristle_relief={:.8} legacy_height={:.8} continuous_height={:.8} crossfade_height={:.8}",
            terms.0, terms.10, terms.15, terms.11 as i32, terms.1, terms.2, terms.3, terms.4,
            terms.5, terms.12, terms.6, terms.13, terms.14, terms.16, terms.7, terms.9,
            terms.17, terms.18
        );
    }
    run_bundle_quantization_profile(presets)
        .expect("bundle quantization profile must compare candidate bristle transitions");
    run_bundle_threshold_matrix()
        .expect("bundle threshold matrix must compare all discrete bristle transitions");
    run_bundle_count_stroke_input_audit(presets)
        .expect("stroke input audit must compare bundle counts across brush sizes");
}

fn trace_stress_pixel_phase(
    curve: StressCurve,
    base_grid: &SparseTileGrid,
    presets: &BrushPresetEngine,
    scale: usize,
    phase_x: usize,
    phase_y: usize,
    pixel_x: usize,
    pixel_y: usize,
) -> Vec<(usize, f64, f32)> {
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = 36.0;
    preset.spacing_ratio = 0.08;
    preset.texture_id = "none".to_string();
    preset.texture_strength = 0.0;
    preset.wet_mix = 0.0;
    let oil = preset
        .oil_params
        .as_mut()
        .expect("flat oil preset parameters");
    oil.paint_depletion = 0.0;
    oil.viscosity = 0.75;

    let shift_x = 0.5 - (phase_x as f64 + 0.5) / scale as f64;
    let shift_y = 0.5 - (phase_y as f64 + 0.5) / scale as f64;
    let table = stress_path_table(curve);
    let path_length = table.last().expect("trace path length").1;
    let minimum_size = preset.size_px * (0.30 + 0.70 * 0.28);
    let event_spacing =
        OilSweptStrokeRenderer::recommended_pose_spacing_px(minimum_size, preset.spacing_ratio);
    let intervals = (path_length / event_spacing).ceil().max(1.0) as usize;
    let tile_tx = pixel_x / TILE_SIZE;
    let tile_ty = pixel_y / TILE_SIZE;
    let pixel_index = (pixel_y % TILE_SIZE) * TILE_SIZE + (pixel_x % TILE_SIZE);

    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let mut ledger = StrokeInkLedger::new();
    let mut renderer = OilSweptStrokeRenderer::new();
    let mut trace = Vec::with_capacity(intervals + 2);

    for pose_index in 0..=intervals {
        let distance = if pose_index == intervals {
            path_length
        } else {
            (pose_index as f64 * event_spacing).min(path_length)
        };
        let t = curved_parameter_at_distance(&table, distance);
        let (x, y) = stress_path_point(t, shift_x, shift_y, curve);
        let sample = PointerSample {
            x,
            y,
            pressure: stress_pressure(t),
            tilt_x: 48.0 * (std::f64::consts::TAU * 0.80 * t).sin(),
            tilt_y: 35.0 * (std::f64::consts::TAU * 0.60 * t).cos(),
            timestamp_ms: distance,
        };
        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            stress_path_tangent(t, curve),
            &preset,
            ColorRGBA::new(212, 112, 42, 255),
            CANVAS as f64,
            CANVAS as f64,
            SymmetryMode::None,
            None,
        );
        assert_eq!(dabs.len(), 1, "trace expects one dab per pose");
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: CANVAS as f64,
            canvas_height: CANVAS as f64,
            alpha_lock: false,
            selection: None,
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(base_grid),
            paper_color: None,
            stroke_distance_px: distance,
        };
        if pose_index == 0 {
            let _ = renderer.begin(&dabs[0], distance, &preset, &mut context);
        } else {
            let _ = renderer.extend(&dabs[0], distance, &preset, &mut context);
        }
        let coverage = ledger
            .get_plane(tile_tx as i32, tile_ty as i32)
            .map(|plane| plane.coverage[pixel_index])
            .unwrap_or(0.0);
        trace.push((pose_index, distance, coverage));
    }

    let mut finish_context = MaterialRenderContext {
        grid: &mut grid,
        canvas_width: CANVAS as f64,
        canvas_height: CANVAS as f64,
        alpha_lock: false,
        selection: None,
        ledger: Some(&mut ledger),
        scratch_grid: None,
        base_grid: Some(base_grid),
        paper_color: None,
        stroke_distance_px: path_length,
    };
    let _ = renderer.finish_last(&preset, &mut finish_context);
    let final_coverage = ledger
        .get_plane(tile_tx as i32, tile_ty as i32)
        .map(|plane| plane.coverage[pixel_index])
        .unwrap_or(0.0);
    trace.push((intervals + 1, path_length, final_coverage));
    trace
}

fn research_lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn research_stable_subpixel(value: f64) -> f64 {
    (value * 4096.0).round() / 4096.0
}

fn research_clamp_i32(value: i32, minimum: i32, maximum: i32) -> i32 {
    value.max(minimum).min(maximum)
}

fn research_swept_pixel_terms(
    from: &DabInstance,
    to: &DabInstance,
    from_distance: f64,
    to_distance: f64,
    sample: (f64, f64),
    preset_angle_deg: f64,
) -> (
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
) {
    let p0 = (from.x, from.y);
    let p1 = (to.x, to.y);
    let segment_x = p1.0 - p0.0;
    let segment_y = p1.1 - p0.1;
    let segment_length_sq = segment_x * segment_x + segment_y * segment_y;
    let segment_length = segment_length_sq.sqrt();
    let base_angle = preset_angle_deg.to_radians();
    let angle0 = from.angle_rad - base_angle;
    let angle1 = to.angle_rad - base_angle;
    let m0 = (angle0.cos() * segment_length, angle0.sin() * segment_length);
    let m1 = (angle1.cos() * segment_length, angle1.sin() * segment_length);
    let relative_x = sample.0 - p0.0;
    let relative_y = sample.1 - p0.1;
    let raw_t = if segment_length_sq > 1e-9 {
        ((relative_x * segment_x + relative_y * segment_y) / segment_length_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let t = research_hermite_newton(sample, p0, p1, m0, m1, raw_t, 4);
    let center = research_hermite_position(p0, p1, m0, m1, t);
    let (path_vector, _) = research_hermite_derivatives(p0, p1, m0, m1, t);
    let path_length = path_vector.0.hypot(path_vector.1);
    let path_cosine = research_stable_subpixel(path_vector.0 / path_length);
    let path_sine = research_stable_subpixel(path_vector.1 / path_length);
    let mut brush_axis_x =
        research_stable_subpixel(research_lerp(from.angle_rad.cos(), to.angle_rad.cos(), t));
    let mut brush_axis_y =
        research_stable_subpixel(research_lerp(from.angle_rad.sin(), to.angle_rad.sin(), t));
    let brush_axis_length = brush_axis_x.hypot(brush_axis_y);
    brush_axis_x /= brush_axis_length;
    brush_axis_y /= brush_axis_length;
    let offset_cosine = path_cosine * brush_axis_x + path_sine * brush_axis_y;
    let offset_sine = path_cosine * brush_axis_y - path_sine * brush_axis_x;
    let radius = research_lerp(from.radius, to.radius, t).max(0.5);
    let roundness = research_lerp(from.roundness, to.roundness, t).clamp(0.15, 1.0);
    let cross_radius = (radius
        * (offset_sine * offset_sine + roundness * roundness * offset_cosine * offset_cosine)
            .sqrt())
    .max(0.5);
    let dx = sample.0 - center.0;
    let dy = sample.1 - center.1;
    let across_px = -dx * path_sine + dy * path_cosine;
    let across_norm = research_stable_subpixel(across_px / cross_radius);
    let norm_d2 = across_norm * across_norm;
    let norm_dist = norm_d2.sqrt();
    let falloff = if norm_dist <= 0.85 {
        1.0
    } else if norm_dist >= 1.0 {
        0.0
    } else {
        let edge_t = (norm_dist - 0.85) / 0.15;
        1.0 - edge_t * edge_t * (3.0 - 2.0 * edge_t)
    };
    let distance_px = research_lerp(from_distance, to_distance, t).max(0.0);
    let bundle_ratio = (radius / 3.0).clamp(3.0, 14.0);
    let bundle_count = research_clamp_i32(bundle_ratio.round() as i32, 3, 14);
    let filament_distance = research_stable_subpixel(distance_px);
    let viscosity = 0.75;
    let grooves = 0.55;
    let groove_retention = 0.55 + 0.45 * viscosity;
    let bristle_components = |count: f64| {
        let filament_coordinate = across_norm.clamp(-1.0, 1.0) * count;
        let long_wave = (filament_distance * 0.115 + filament_coordinate * 2.365).sin();
        let fine_wave = (filament_distance * 0.043 + filament_coordinate * 1.0585 + 0.7).sin();
        let cross_wave = (filament_distance * 0.019 + filament_coordinate * 3.9565).sin();
        let phase_offset =
            long_wave * (0.12 + (1.0 - viscosity) * 0.12) + fine_wave * 0.045 + cross_wave * 0.025;
        let phase = across_norm * count * std::f64::consts::PI + phase_offset;
        let gain: f64 = (0.88 + long_wave * 0.045 + fine_wave * 0.025).clamp(0.78, 0.98);
        let relief = phase.sin() * grooves * groove_retention * gain * 0.40;
        (phase, phase.sin(), gain, relief)
    };
    let (bristle_phase, natural_sin, _filament_gain, bristle_relief) =
        bristle_components(bundle_count as f64);
    let (_, fixed_5_sin, _, fixed_5_relief) = bristle_components(5.0);
    let (_, fixed_6_sin, _, fixed_6_relief) = bristle_components(6.0);
    let (_, continuous_sin, _, continuous_relief) = bristle_components(bundle_ratio);
    let lower_bundle = bundle_ratio.floor().clamp(3.0, 13.0);
    let upper_bundle = (lower_bundle + 1.0).min(14.0);
    let blend = (bundle_ratio - lower_bundle).clamp(0.0, 1.0);
    let (_, _, _, lower_relief) = bristle_components(lower_bundle);
    let (_, _, _, upper_relief) = bristle_components(upper_bundle);
    let crossfade_relief = research_lerp(lower_relief, upper_relief, blend);
    let base_dome = 1.0 - norm_d2;
    let height_from_relief = |relief: f64| {
        ((base_dome + relief).max(0.0) * 0.65 * falloff * (0.80 + 0.20 * viscosity)) as f32 as f64
    };
    let raw_height =
        (base_dome + bristle_relief).max(0.0) * 0.65 * falloff * (0.80 + 0.20 * viscosity);
    let height = raw_height as f32 as f64;
    let continuous_height = height_from_relief(continuous_relief);
    let crossfade_height = height_from_relief(crossfade_relief);
    let fixed_5_height = height_from_relief(fixed_5_relief);
    let fixed_6_height = height_from_relief(fixed_6_relief);
    (
        t,
        across_norm,
        cross_radius,
        norm_dist,
        falloff,
        base_dome,
        natural_sin,
        bristle_relief,
        raw_height,
        height,
        radius,
        bundle_count as f64,
        bristle_phase,
        fixed_5_sin,
        fixed_6_sin,
        bundle_ratio,
        continuous_sin,
        continuous_height,
        crossfade_height,
        fixed_5_height,
        fixed_6_height,
    )
}

fn run_bundle_quantization_profile(presets: &BrushPresetEngine) -> std::io::Result<()> {
    let curve = StressCurve::TightCompoundInflections;
    let table = stress_path_table(curve);
    let path_length = table.last().expect("bundle profile path length").1;
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = 36.0;
    preset.spacing_ratio = 0.08;
    preset.texture_id = "none".to_string();
    preset.texture_strength = 0.0;
    preset.wet_mix = 0.0;
    let oil = preset
        .oil_params
        .as_mut()
        .expect("oil bundle profile preset");
    oil.paint_depletion = 0.0;
    oil.viscosity = 0.75;

    let minimum_size = preset.size_px * (0.30 + 0.70 * 0.28);
    let event_spacing =
        OilSweptStrokeRenderer::recommended_pose_spacing_px(minimum_size, preset.spacing_ratio);
    let intervals = (path_length / event_spacing).ceil().max(1.0) as usize;
    let hotspot_t = 0.30078125;
    let hotspot_distance = stress_distance_at_parameter(&table, hotspot_t);
    let segment_index = ((hotspot_distance / event_spacing).floor() as usize).min(intervals - 1);
    let from_distance = segment_index as f64 * event_spacing;
    let to_distance = ((segment_index + 1) as f64 * event_spacing).min(path_length);

    let shifted_dab_at_distance = |distance: f64, shift_x: f64, shift_y: f64| {
        let t = curved_parameter_at_distance(&table, distance);
        let (x, y) = stress_path_point(t, shift_x, shift_y, curve);
        let sample = PointerSample {
            x,
            y,
            pressure: stress_pressure(t),
            tilt_x: 48.0 * (std::f64::consts::TAU * 0.80 * t).sin(),
            tilt_y: 35.0 * (std::f64::consts::TAU * 0.60 * t).cos(),
            timestamp_ms: distance,
        };
        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            stress_path_tangent(t, curve),
            &preset,
            ColorRGBA::new(212, 112, 42, 255),
            CANVAS as f64,
            CANVAS as f64,
            SymmetryMode::None,
            None,
        );
        assert_eq!(dabs.len(), 1);
        dabs.into_iter().next().expect("single bundle profile dab")
    };

    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_bundle_quantization_profile.csv");
    let full_stroke_reference_path =
        output_dir.join("oil_bristle_bundle_quantization_profile_full_stroke.csv");
    let full_stroke_reference = if full_stroke_reference_path.exists() {
        let contents = fs::read_to_string(&full_stroke_reference_path)?;
        let header = contents.lines().next().unwrap_or_default();
        if !header.starts_with("phase_y,doc_x,doc_y,actual_ledger,") {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "full-stroke profile reference header does not match the expected schema",
            ));
        }
        let mut values = Vec::with_capacity(128);
        for (expected_phase, line) in contents.lines().skip(1).enumerate() {
            let fields = line.split(',').collect::<Vec<_>>();
            if fields.len() < 4 || fields[0].parse::<usize>().ok() != Some(expected_phase) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "full-stroke profile reference is malformed",
                ));
            }
            values.push(fields[3].parse::<f64>().map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "full-stroke profile contains a non-numeric ledger value",
                )
            })?);
        }
        if values.len() != 128 || values.iter().any(|value| !value.is_finite()) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "full-stroke profile reference must contain 128 finite phases",
            ));
        }
        if (values[7] - 0.36068144).abs() > 1e-5 || (values[8] - 0.16321546).abs() > 1e-5 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "full-stroke profile reference does not match the validated radius 16.5px threshold case",
            ));
        }
        Some(values)
    } else {
        None
    };
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "phase_y,doc_x,doc_y,actual_ledger,legacy_reconstructed,radius,bundle_ratio,rounded_bundles,across_norm,legacy_sin,fixed5_sin,fixed6_sin,continuous_sin,legacy_height,continuous_height,crossfade_height,fixed6_stroke_height,legacy_residual,continuous_delta,crossfade_delta,fixed6_stroke_delta"
    )?;

    let mut legacy_sq = 0.0f64;
    let mut continuous_sq = 0.0f64;
    let mut crossfade_sq = 0.0f64;
    let mut fixed6_sq = 0.0f64;
    let mut legacy_abs = 0.0f64;
    let mut continuous_abs = 0.0f64;
    let mut crossfade_abs = 0.0f64;
    let mut fixed6_abs = 0.0f64;
    let mut legacy_max = 0.0f64;
    let mut continuous_max = 0.0f64;
    let mut crossfade_max = 0.0f64;
    let mut fixed6_max = 0.0f64;
    let mut max_actual_step = 0.0f64;
    let mut max_continuous_step = 0.0f64;
    let mut max_crossfade_step = 0.0f64;
    let mut max_fixed6_step = 0.0f64;
    let mut max_legacy_reconstruction = 0.0f64;
    let base_grid = make_prepainted_base();
    let mut previous_actual: Option<f64> = None;
    let mut previous_continuous: Option<f64> = None;
    let mut previous_crossfade: Option<f64> = None;
    let mut previous_fixed6: Option<f64> = None;

    for phase_y in 0..128usize {
        let actual = if let Some(reference) = &full_stroke_reference {
            reference[phase_y]
        } else {
            let trace =
                trace_stress_pixel_phase(curve, &base_grid, presets, 128, 96, phase_y, 171, 274);
            trace.last().expect("bundle profile final ledger sample").2 as f64
        };
        let shift_x = 0.5 - (96.5 / 128.0);
        let shift_y = 0.5 - (phase_y as f64 + 0.5) / 128.0;
        let from = shifted_dab_at_distance(from_distance, shift_x, shift_y);
        let to = shifted_dab_at_distance(to_distance, shift_x, shift_y);
        let terms = research_swept_pixel_terms(
            &from,
            &to,
            from_distance,
            to_distance,
            (171.5, 274.5),
            preset.angle_deg,
        );
        let legacy = terms.9;
        let continuous = terms.17;
        let crossfade = terms.18;
        let fixed6 = terms.20;
        let legacy_residual = actual - legacy;
        let continuous_delta = continuous - legacy;
        let crossfade_delta = crossfade - legacy;
        let fixed6_delta = fixed6 - legacy;
        legacy_sq += legacy_residual * legacy_residual;
        legacy_abs += legacy_residual.abs();
        legacy_max = legacy_max.max(legacy_residual.abs());
        max_legacy_reconstruction = max_legacy_reconstruction.max(legacy_residual.abs());
        continuous_sq += continuous_delta * continuous_delta;
        continuous_abs += continuous_delta.abs();
        continuous_max = continuous_max.max(continuous_delta.abs());
        crossfade_sq += crossfade_delta * crossfade_delta;
        crossfade_abs += crossfade_delta.abs();
        crossfade_max = crossfade_max.max(crossfade_delta.abs());
        fixed6_sq += fixed6_delta * fixed6_delta;
        fixed6_abs += fixed6_delta.abs();
        fixed6_max = fixed6_max.max(fixed6_delta.abs());
        if let Some(previous) = previous_actual {
            max_actual_step = max_actual_step.max((actual - previous).abs());
        }
        if let Some(previous) = previous_continuous {
            max_continuous_step = max_continuous_step.max((continuous - previous).abs());
        }
        if let Some(previous) = previous_crossfade {
            max_crossfade_step = max_crossfade_step.max((crossfade - previous).abs());
        }
        if let Some(previous) = previous_fixed6 {
            max_fixed6_step = max_fixed6_step.max((fixed6 - previous).abs());
        }
        previous_actual = Some(actual);
        previous_continuous = Some(continuous);
        previous_crossfade = Some(crossfade);
        previous_fixed6 = Some(fixed6);
        let doc_x = 171.0 + (96.5 / 128.0);
        let doc_y = 274.0 + (phase_y as f64 + 0.5) / 128.0;
        writeln!(
            writer,
            "{phase_y},{doc_x:.8},{doc_y:.8},{actual:.8},{legacy:.8},{:.8},{:.8},{},{:.8},{:.8},{:.8},{:.8},{:.8},{:.8},{continuous:.8},{crossfade:.8},{fixed6:.8},{legacy_residual:.8},{continuous_delta:.8},{crossfade_delta:.8},{fixed6_delta:.8}",
            terms.10,
            terms.15,
            terms.11 as i32,
            terms.1,
            terms.6,
            terms.13,
            terms.14,
            terms.16,
            terms.8
        )?;
    }
    writer.flush()?;

    let count = 128.0;
    println!(
        "\nBRISTLE BUNDLE QUANTIZATION PROFILE: 128 direct renderer phases across 1px; threshold radius=16.5px (5.5 bundles)"
    );
    println!(
        "  legacy model reconstruction: MAE={:.9} RMSE={:.9} MAX={:.9}",
        legacy_abs / count,
        (legacy_sq / count).sqrt(),
        legacy_max
    );
    println!(
        "  legacy actual max adjacent step={max_actual_step:.9}; continuous-count candidate step={max_continuous_step:.9}; crossfade candidate step={max_crossfade_step:.9}; stroke-constant-6 candidate step={max_fixed6_step:.9}"
    );
    println!(
        "  candidate-vs-legacy delta: continuous MAE={:.9} RMSE={:.9} MAX={:.9}; crossfade MAE={:.9} RMSE={:.9} MAX={:.9}; stroke-constant-6 MAE={:.9} RMSE={:.9} MAX={:.9}",
        continuous_abs / count,
        (continuous_sq / count).sqrt(),
        continuous_max,
        crossfade_abs / count,
        (crossfade_sq / count).sqrt(),
        crossfade_max,
        fixed6_abs / count,
        (fixed6_sq / count).sqrt(),
        fixed6_max
    );
    println!(
        "  actual-ledger source: {}",
        if full_stroke_reference.is_some() {
            "validated full-stroke CSV reference"
        } else {
            "fresh full-stroke renderer passes"
        }
    );
    println!("  CSV: {}", output_path.display());
    assert!(
        max_legacy_reconstruction < 0.001,
        "research model must reproduce renderer output within the sub-millithreshold tolerance"
    );
    assert!(max_continuous_step < max_actual_step);
    assert!(max_crossfade_step < max_actual_step);
    assert!(max_fixed6_step < max_actual_step);
    Ok(())
}

fn research_bristle_profile_terms(
    across_norm: f64,
    stroke_distance_px: f64,
    bundle_count: f64,
    viscosity: f64,
) -> (f64, f64) {
    let filament_coordinate = across_norm.clamp(-1.0, 1.0) * bundle_count;
    let distance = research_stable_subpixel(stroke_distance_px.max(0.0));
    let long_wave = (distance * 0.115 + filament_coordinate * 2.365).sin();
    let fine_wave = (distance * 0.043 + filament_coordinate * 1.0585 + 0.7).sin();
    let cross_wave = (distance * 0.019 + filament_coordinate * 3.9565).sin();
    let phase_offset =
        long_wave * (0.12 + (1.0 - viscosity) * 0.12) + fine_wave * 0.045 + cross_wave * 0.025;
    let phase = across_norm * bundle_count * std::f64::consts::PI + phase_offset;
    let amplitude = (0.88 + long_wave * 0.045 + fine_wave * 0.025).clamp(0.78, 0.98);
    (phase, amplitude)
}

fn research_bristle_relief(
    across_norm: f64,
    stroke_distance_px: f64,
    bundle_count: f64,
    viscosity: f64,
    grooves: f64,
) -> f64 {
    let (phase, amplitude) =
        research_bristle_profile_terms(across_norm, stroke_distance_px, bundle_count, viscosity);
    phase.sin() * grooves * (0.55 + 0.45 * viscosity) * amplitude * 0.40
}

fn research_bristle_relief_and_derivative(
    across_norm: f64,
    stroke_distance_px: f64,
    bundle_count: f64,
    viscosity: f64,
    grooves: f64,
) -> (f64, f64) {
    let lane_scale = if across_norm.abs() < 1.0 {
        bundle_count
    } else {
        0.0
    };
    let filament_coordinate = across_norm.clamp(-1.0, 1.0) * bundle_count;
    let distance = research_stable_subpixel(stroke_distance_px.max(0.0));
    let long_phase = distance * 0.115 + filament_coordinate * 2.365;
    let fine_phase = distance * 0.043 + filament_coordinate * 1.0585 + 0.7;
    let cross_phase = distance * 0.019 + filament_coordinate * 3.9565;
    let long_wave = long_phase.sin();
    let fine_wave = fine_phase.sin();
    let cross_wave = cross_phase.sin();
    let long_derivative = long_phase.cos() * lane_scale * 2.365;
    let fine_derivative = fine_phase.cos() * lane_scale * 1.0585;
    let cross_derivative = cross_phase.cos() * lane_scale * 3.9565;
    let offset_gain = 0.12 + (1.0 - viscosity) * 0.12;
    let phase_offset = long_wave * offset_gain + fine_wave * 0.045 + cross_wave * 0.025;
    let phase = across_norm * bundle_count * std::f64::consts::PI + phase_offset;
    let phase_derivative = lane_scale * std::f64::consts::PI
        + long_derivative * offset_gain
        + fine_derivative * 0.045
        + cross_derivative * 0.025;
    let raw_amplitude = 0.88 + long_wave * 0.045 + fine_wave * 0.025;
    let amplitude = raw_amplitude.clamp(0.78, 0.98);
    let amplitude_derivative = if raw_amplitude > 0.78 && raw_amplitude < 0.98 {
        long_derivative * 0.045 + fine_derivative * 0.025
    } else {
        0.0
    };
    let scale = grooves * (0.55 + 0.45 * viscosity) * 0.40;
    let relief = phase.sin() * scale * amplitude;
    let derivative =
        scale * (phase.cos() * phase_derivative * amplitude + phase.sin() * amplitude_derivative);
    (relief, derivative)
}

fn research_bristle_slope_term(
    across_norm: f64,
    stroke_distance_px: f64,
    bundle_count: f64,
    viscosity: f64,
) -> f64 {
    let (phase, amplitude) =
        research_bristle_profile_terms(across_norm, stroke_distance_px, bundle_count, viscosity);
    phase.cos() * bundle_count * std::f64::consts::PI * amplitude
}

fn research_bristle_height(across_norm: f64, relief: f64, viscosity: f64) -> f64 {
    let base_dome = 1.0 - across_norm * across_norm;
    ((base_dome + relief).max(0.0) * 0.65 * (0.80 + 0.20 * viscosity)) as f32 as f64
}

fn run_bundle_threshold_matrix() -> std::io::Result<()> {
    const EPSILON: f64 = 1e-6;
    const VISCOSITY: f64 = 0.75;
    const GROOVES: f64 = 0.55;
    const BRUSH_LANES: [f64; 7] = [-0.75, -0.50, -0.25, 0.0, 0.25, 0.50, 0.75];
    const STROKE_DISTANCES: [f64; 5] = [0.0, 64.0, 144.0, 288.0, 512.0];

    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_bundle_threshold_matrix.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "lower_bundles,threshold_ratio,nominal_brush_size_px,fixed_stroke_bundles,across_norm_at_threshold,stroke_distance_px,radius_below,radius_above,legacy_below,legacy_above,continuous_below,continuous_above,crossfade_below,crossfade_above,fixed_stroke_below,fixed_stroke_above,legacy_step,continuous_step,crossfade_step,fixed_stroke_step"
    )?;

    let mut sample_count = 0usize;
    let mut legacy_step_sum = 0.0;
    let mut continuous_step_sum = 0.0;
    let mut crossfade_step_sum = 0.0;
    let mut fixed_step_sum = 0.0;
    let mut legacy_step_max = 0.0f64;
    let mut continuous_step_max = 0.0f64;
    let mut crossfade_step_max = 0.0f64;
    let mut fixed_step_max = 0.0f64;
    let mut max_threshold = 0;

    for lower_bundles in 3..=13 {
        let threshold_ratio = lower_bundles as f64 + 0.5;
        let ratio_below = threshold_ratio - EPSILON;
        let ratio_above = threshold_ratio + EPSILON;
        let radius_below = ratio_below * 3.0;
        let radius_above = ratio_above * 3.0;
        let nominal_brush_size = (lower_bundles as f64 + 1.0) * 6.0;
        let fixed_stroke_bundles = (nominal_brush_size / 6.0).round().clamp(3.0, 14.0);

        assert_eq!(ratio_below.round() as i32, lower_bundles);
        assert_eq!(ratio_above.round() as i32, lower_bundles + 1);

        for across_at_threshold in BRUSH_LANES {
            let across_below = across_at_threshold * threshold_ratio / ratio_below;
            let across_above = across_at_threshold * threshold_ratio / ratio_above;
            for stroke_distance in STROKE_DISTANCES {
                let legacy_below = research_bristle_height(
                    across_below,
                    research_bristle_relief(
                        across_below,
                        stroke_distance,
                        lower_bundles as f64,
                        VISCOSITY,
                        GROOVES,
                    ),
                    VISCOSITY,
                );
                let legacy_above = research_bristle_height(
                    across_above,
                    research_bristle_relief(
                        across_above,
                        stroke_distance,
                        (lower_bundles + 1) as f64,
                        VISCOSITY,
                        GROOVES,
                    ),
                    VISCOSITY,
                );
                let continuous_below = research_bristle_height(
                    across_below,
                    research_bristle_relief(
                        across_below,
                        stroke_distance,
                        ratio_below,
                        VISCOSITY,
                        GROOVES,
                    ),
                    VISCOSITY,
                );
                let continuous_above = research_bristle_height(
                    across_above,
                    research_bristle_relief(
                        across_above,
                        stroke_distance,
                        ratio_above,
                        VISCOSITY,
                        GROOVES,
                    ),
                    VISCOSITY,
                );

                let lower_relief_below = research_bristle_relief(
                    across_below,
                    stroke_distance,
                    lower_bundles as f64,
                    VISCOSITY,
                    GROOVES,
                );
                let upper_relief_below = research_bristle_relief(
                    across_below,
                    stroke_distance,
                    (lower_bundles + 1) as f64,
                    VISCOSITY,
                    GROOVES,
                );
                let lower_relief_above = research_bristle_relief(
                    across_above,
                    stroke_distance,
                    lower_bundles as f64,
                    VISCOSITY,
                    GROOVES,
                );
                let upper_relief_above = research_bristle_relief(
                    across_above,
                    stroke_distance,
                    (lower_bundles + 1) as f64,
                    VISCOSITY,
                    GROOVES,
                );
                let blend_below = ratio_below - lower_bundles as f64;
                let blend_above = ratio_above - lower_bundles as f64;
                let crossfade_below = research_bristle_height(
                    across_below,
                    research_lerp(lower_relief_below, upper_relief_below, blend_below),
                    VISCOSITY,
                );
                let crossfade_above = research_bristle_height(
                    across_above,
                    research_lerp(lower_relief_above, upper_relief_above, blend_above),
                    VISCOSITY,
                );
                let fixed_stroke_below = research_bristle_height(
                    across_below,
                    research_bristle_relief(
                        across_below,
                        stroke_distance,
                        fixed_stroke_bundles,
                        VISCOSITY,
                        GROOVES,
                    ),
                    VISCOSITY,
                );
                let fixed_stroke_above = research_bristle_height(
                    across_above,
                    research_bristle_relief(
                        across_above,
                        stroke_distance,
                        fixed_stroke_bundles,
                        VISCOSITY,
                        GROOVES,
                    ),
                    VISCOSITY,
                );

                let legacy_step = (legacy_above - legacy_below).abs();
                let continuous_step = (continuous_above - continuous_below).abs();
                let crossfade_step = (crossfade_above - crossfade_below).abs();
                let fixed_step = (fixed_stroke_above - fixed_stroke_below).abs();
                sample_count += 1;
                legacy_step_sum += legacy_step;
                continuous_step_sum += continuous_step;
                crossfade_step_sum += crossfade_step;
                fixed_step_sum += fixed_step;
                if legacy_step > legacy_step_max {
                    legacy_step_max = legacy_step;
                    max_threshold = lower_bundles;
                }
                continuous_step_max = continuous_step_max.max(continuous_step);
                crossfade_step_max = crossfade_step_max.max(crossfade_step);
                fixed_step_max = fixed_step_max.max(fixed_step);

                writeln!(
                    writer,
                    "{lower_bundles},{threshold_ratio:.6},{nominal_brush_size:.4},{fixed_stroke_bundles:.1},{across_at_threshold:.4},{stroke_distance:.3},{radius_below:.8},{radius_above:.8},{legacy_below:.8},{legacy_above:.8},{continuous_below:.8},{continuous_above:.8},{crossfade_below:.8},{crossfade_above:.8},{fixed_stroke_below:.8},{fixed_stroke_above:.8},{legacy_step:.8},{continuous_step:.8},{crossfade_step:.8},{fixed_step:.8}"
                )?;
            }
        }
    }
    writer.flush()?;

    println!(
        "\nBRISTLE BUNDLE THRESHOLD MATRIX: thresholds 3.5..13.5 bundles, lanes=7, distances=5, paired samples={sample_count}"
    );
    println!(
        "  mean absolute adjacent step: legacy={:.9} continuous={:.9} crossfade={:.9} stroke-constant={:.9}",
        legacy_step_sum / sample_count as f64,
        continuous_step_sum / sample_count as f64,
        crossfade_step_sum / sample_count as f64,
        fixed_step_sum / sample_count as f64
    );
    println!(
        "  maximum adjacent step: legacy={legacy_step_max:.9} at {max_threshold}.5 bundles; continuous={continuous_step_max:.9}; crossfade={crossfade_step_max:.9}; stroke-constant={fixed_step_max:.9}"
    );
    println!("  CSV: {}", output_path.display());
    assert!(legacy_step_max > continuous_step_max);
    assert!(legacy_step_max > crossfade_step_max);
    assert!(legacy_step_max > fixed_step_max);
    Ok(())
}

fn run_bundle_count_stroke_input_audit(presets: &BrushPresetEngine) -> std::io::Result<()> {
    let curve = StressCurve::TightCompoundInflections;
    let table = stress_path_table(curve);
    let path_length = table.last().expect("bundle input audit path length").1;
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_stroke_bundle_count_audit.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "brush_size_px,fixed_stroke_bundles,pose_index,pose_count,path_distance_px,path_t,pressure,dab_radius_px,bundle_ratio,current_rounded_bundles,current_count_changed,fixed_count_mismatch"
    )?;

    println!(
        "\nSTROKE INPUT BUNDLE AUDIT: real BrushEngine dab construction; pressure profile is compound/non-monotonic"
    );
    for brush_size in [12.0, 24.0, 36.0, 48.0, 72.0] {
        let mut preset = presets.get_preset("flat-oil-impasto");
        preset.size_px = brush_size;
        preset.spacing_ratio = 0.08;
        preset.texture_id = "none".to_string();
        preset.texture_strength = 0.0;
        preset.wet_mix = 0.0;
        let minimum_size = preset.size_px * (0.30 + 0.70 * 0.28);
        let event_spacing =
            OilSweptStrokeRenderer::recommended_pose_spacing_px(minimum_size, preset.spacing_ratio);
        let intervals = (path_length / event_spacing).ceil().max(1.0) as usize;
        let pose_count = intervals + 1;
        let fixed_stroke_bundles = ((preset.size_px / 6.0).round() as i32).clamp(3, 14);
        let mut current_min = i32::MAX;
        let mut current_max = i32::MIN;
        let mut current_changes = 0usize;
        let mut fixed_mismatches = 0usize;
        let mut previous_count: Option<i32> = None;

        for pose_index in 0..=intervals {
            let distance = if pose_index == intervals {
                path_length
            } else {
                pose_index as f64 * event_spacing
            };
            let t = curved_parameter_at_distance(&table, distance);
            let (x, y) = stress_path_point(t, 0.0, 0.0, curve);
            let pressure = stress_pressure(t);
            let sample = PointerSample {
                x,
                y,
                pressure,
                tilt_x: 48.0 * (std::f64::consts::TAU * 0.80 * t).sin(),
                tilt_y: 35.0 * (std::f64::consts::TAU * 0.60 * t).cos(),
                timestamp_ms: distance,
            };
            let dabs = BrushEngine::build_dabs_for_sample(
                &sample,
                stress_path_tangent(t, curve),
                &preset,
                ColorRGBA::new(212, 112, 42, 255),
                CANVAS as f64,
                CANVAS as f64,
                SymmetryMode::None,
                None,
            );
            assert_eq!(dabs.len(), 1);
            let radius = dabs[0].radius;
            let ratio = radius / 3.0;
            let count = (ratio.round() as i32).clamp(3, 14);
            let changed = previous_count.is_some_and(|previous| previous != count);
            let mismatch = count != fixed_stroke_bundles;
            if changed {
                current_changes += 1;
            }
            if mismatch {
                fixed_mismatches += 1;
            }
            previous_count = Some(count);
            current_min = current_min.min(count);
            current_max = current_max.max(count);
            writeln!(
                writer,
                "{brush_size:.2},{fixed_stroke_bundles},{pose_index},{pose_count},{distance:.8},{t:.9},{pressure:.6},{radius:.8},{ratio:.8},{count},{},{}",
                u8::from(changed),
                u8::from(mismatch)
            )?;
        }

        println!(
            "  brush={brush_size:.0}px poses={pose_count} pressure=.28..95 current_count={current_min}..{current_max} changes={current_changes}; fixed_stroke_count={fixed_stroke_bundles} mismatched_poses={fixed_mismatches}/{pose_count} ({:.1}%)",
            fixed_mismatches as f64 * 100.0 / pose_count as f64
        );
    }
    writer.flush()?;
    println!("  CSV: {}", output_path.display());
    Ok(())
}

#[derive(Clone, Copy)]
enum BundlePressureProfile {
    SteadyLow,
    CompoundPulse,
    SteadyHigh,
    RampUpPlateauRelease,
    TriplePulse,
}

impl BundlePressureProfile {
    fn label(self) -> &'static str {
        match self {
            Self::SteadyLow => "steady_low_030",
            Self::CompoundPulse => "compound_pulse_028_095",
            Self::SteadyHigh => "steady_high_095",
            Self::RampUpPlateauRelease => "ramp_plateau_release_028_095",
            Self::TriplePulse => "triple_pulse_028_095",
        }
    }

    fn pressure(self, t: f64) -> f64 {
        match self {
            Self::SteadyLow => 0.30,
            Self::CompoundPulse => stress_pressure(t),
            Self::SteadyHigh => 0.95,
            Self::RampUpPlateauRelease => {
                let rise_t = (t / 0.30).clamp(0.0, 1.0);
                let rise = rise_t * rise_t * (3.0 - 2.0 * rise_t);
                let release_t = ((t - 0.72) / 0.28).clamp(0.0, 1.0);
                let release = 1.0 - release_t * release_t * (3.0 - 2.0 * release_t);
                0.28 + 0.67 * rise * release
            }
            Self::TriplePulse => 0.28 + 0.67 * (3.0 * std::f64::consts::PI * t).sin().powi(2),
        }
    }

    fn minimum(self) -> f64 {
        match self {
            Self::SteadyLow => 0.30,
            Self::CompoundPulse | Self::RampUpPlateauRelease | Self::TriplePulse => 0.28,
            Self::SteadyHigh => 0.95,
        }
    }
}

#[derive(Clone, Copy)]
enum BundleCandidate {
    RoundedCurrent,
    RoundedFinalField,
    ContinuousFinalField,
    CrossfadeFinalField,
}

impl BundleCandidate {
    const ALL: [Self; 4] = [
        Self::RoundedCurrent,
        Self::RoundedFinalField,
        Self::ContinuousFinalField,
        Self::CrossfadeFinalField,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::RoundedCurrent => "rounded_current",
            Self::RoundedFinalField => "rounded_final_field_normal",
            Self::ContinuousFinalField => "continuous_final_field_normal",
            Self::CrossfadeFinalField => "crossfade_final_field_normal",
        }
    }
}

#[derive(Clone, Copy)]
enum BundleGradientEstimator {
    Central,
    Sobel3,
    Binomial5,
}

impl BundleGradientEstimator {
    const ALL: [Self; 3] = [Self::Central, Self::Sobel3, Self::Binomial5];

    fn label(self) -> &'static str {
        match self {
            Self::Central => "central_2tap",
            Self::Sobel3 => "sobel_3x3",
            Self::Binomial5 => "binomial_5x5",
        }
    }
}

#[derive(Clone)]
struct BundleSurfaceCandidate {
    height: Vec<f32>,
    shade: Vec<f32>,
    normal_x: Vec<f32>,
    normal_y: Vec<f32>,
    normal_z: Vec<f32>,
    opacity: Vec<u8>,
}

impl BundleSurfaceCandidate {
    fn new(pixel_count: usize) -> Self {
        Self {
            height: vec![0.0; pixel_count],
            shade: vec![0.0; pixel_count],
            normal_x: vec![0.0; pixel_count],
            normal_y: vec![0.0; pixel_count],
            normal_z: vec![0.0; pixel_count],
            opacity: vec![0; pixel_count],
        }
    }
}

fn sample_bundle_height_bilinear(height: &[f32], document_x: f64, document_y: f64) -> f64 {
    let grid_x = (document_x - 0.5).clamp(0.0, (CANVAS - 1) as f64);
    let grid_y = (document_y - 0.5).clamp(0.0, (CANVAS - 1) as f64);
    let x0 = grid_x.floor() as usize;
    let y0 = grid_y.floor() as usize;
    let x1 = (x0 + 1).min(CANVAS - 1);
    let y1 = (y0 + 1).min(CANVAS - 1);
    let tx = grid_x - x0 as f64;
    let ty = grid_y - y0 as f64;
    let h00 = height[y0 * CANVAS + x0] as f64;
    let h10 = height[y0 * CANVAS + x1] as f64;
    let h01 = height[y1 * CANVAS + x0] as f64;
    let h11 = height[y1 * CANVAS + x1] as f64;
    let top = research_lerp(h00, h10, tx);
    let bottom = research_lerp(h01, h11, tx);
    research_lerp(top, bottom, ty)
}

fn bundle_heightfield_gradient_at(
    height: &[f32],
    document_x: f64,
    document_y: f64,
    step_px: f64,
) -> (f64, f64) {
    let inverse = 1.0 / (2.0 * step_px);
    let left = sample_bundle_height_bilinear(height, document_x - step_px, document_y);
    let right = sample_bundle_height_bilinear(height, document_x + step_px, document_y);
    let top = sample_bundle_height_bilinear(height, document_x, document_y - step_px);
    let bottom = sample_bundle_height_bilinear(height, document_x, document_y + step_px);
    ((right - left) * inverse, (bottom - top) * inverse)
}

fn bundle_grid_height_sample(height: &[f32], width: usize, rows: usize, x: isize, y: isize) -> f64 {
    let x = x.clamp(0, width as isize - 1) as usize;
    let y = y.clamp(0, rows as isize - 1) as usize;
    height[y * width + x] as f64
}

fn bundle_gradient_fields(
    height: &[f32],
    width: usize,
    rows: usize,
    step_px: f64,
    estimator: BundleGradientEstimator,
) -> (Vec<f32>, Vec<f32>) {
    assert_eq!(height.len(), width * rows);
    assert!(step_px.is_finite() && step_px > 0.0);
    let mut gradient_x = vec![0.0f32; height.len()];
    let mut gradient_y = vec![0.0f32; height.len()];

    match estimator {
        BundleGradientEstimator::Central => {
            for y in 0..rows {
                for x in 0..width {
                    let index = y * width + x;
                    let left =
                        bundle_grid_height_sample(height, width, rows, x as isize - 1, y as isize);
                    let right =
                        bundle_grid_height_sample(height, width, rows, x as isize + 1, y as isize);
                    let top =
                        bundle_grid_height_sample(height, width, rows, x as isize, y as isize - 1);
                    let bottom =
                        bundle_grid_height_sample(height, width, rows, x as isize, y as isize + 1);
                    gradient_x[index] = ((right - left) / (2.0 * step_px)) as f32;
                    gradient_y[index] = ((bottom - top) / (2.0 * step_px)) as f32;
                }
            }
        }
        BundleGradientEstimator::Sobel3 => {
            for y in 0..rows {
                for x in 0..width {
                    let x = x as isize;
                    let y = y as isize;
                    let left = bundle_grid_height_sample(height, width, rows, x - 1, y - 1)
                        + 2.0 * bundle_grid_height_sample(height, width, rows, x - 1, y)
                        + bundle_grid_height_sample(height, width, rows, x - 1, y + 1);
                    let right = bundle_grid_height_sample(height, width, rows, x + 1, y - 1)
                        + 2.0 * bundle_grid_height_sample(height, width, rows, x + 1, y)
                        + bundle_grid_height_sample(height, width, rows, x + 1, y + 1);
                    let top = bundle_grid_height_sample(height, width, rows, x - 1, y - 1)
                        + 2.0 * bundle_grid_height_sample(height, width, rows, x, y - 1)
                        + bundle_grid_height_sample(height, width, rows, x + 1, y - 1);
                    let bottom = bundle_grid_height_sample(height, width, rows, x - 1, y + 1)
                        + 2.0 * bundle_grid_height_sample(height, width, rows, x, y + 1)
                        + bundle_grid_height_sample(height, width, rows, x + 1, y + 1);
                    let index = y as usize * width + x as usize;
                    gradient_x[index] = ((right - left) / (8.0 * step_px)) as f32;
                    gradient_y[index] = ((bottom - top) / (8.0 * step_px)) as f32;
                }
            }
        }
        BundleGradientEstimator::Binomial5 => {
            const DERIVATIVE: [f64; 5] = [-1.0, -2.0, 0.0, 2.0, 1.0];
            const SMOOTH: [f64; 5] = [1.0, 4.0, 6.0, 4.0, 1.0];
            let mut horizontal_dx = vec![0.0f32; height.len()];
            let mut vertical_dy = vec![0.0f32; height.len()];

            for y in 0..rows {
                for x in 0..width {
                    let mut dx = 0.0;
                    let mut dy = 0.0;
                    for tap in 0..5 {
                        let offset = tap as isize - 2;
                        dx += DERIVATIVE[tap]
                            * bundle_grid_height_sample(
                                height,
                                width,
                                rows,
                                x as isize + offset,
                                y as isize,
                            );
                        dy += DERIVATIVE[tap]
                            * bundle_grid_height_sample(
                                height,
                                width,
                                rows,
                                x as isize,
                                y as isize + offset,
                            );
                    }
                    let index = y * width + x;
                    horizontal_dx[index] = (dx / (8.0 * step_px)) as f32;
                    vertical_dy[index] = (dy / (8.0 * step_px)) as f32;
                }
            }

            for y in 0..rows {
                for x in 0..width {
                    let mut dx = 0.0;
                    let mut dy = 0.0;
                    for tap in 0..5 {
                        let offset = tap as isize - 2;
                        let sample_y = (y as isize + offset).clamp(0, rows as isize - 1) as usize;
                        let sample_x = (x as isize + offset).clamp(0, width as isize - 1) as usize;
                        dx += SMOOTH[tap] * horizontal_dx[sample_y * width + x] as f64;
                        dy += SMOOTH[tap] * vertical_dy[y * width + sample_x] as f64;
                    }
                    let index = y * width + x;
                    gradient_x[index] = (dx / 16.0) as f32;
                    gradient_y[index] = (dy / 16.0) as f32;
                }
            }
        }
    }

    (gradient_x, gradient_y)
}

fn bundle_gradient_fields_active(
    height: &[f32],
    width: usize,
    rows: usize,
    step_px: f64,
    estimator: BundleGradientEstimator,
) -> (Vec<f32>, Vec<f32>) {
    assert_eq!(height.len(), width * rows);
    assert!(step_px.is_finite() && step_px > 0.0);
    assert!(matches!(
        estimator,
        BundleGradientEstimator::Central | BundleGradientEstimator::Sobel3
    ));
    let mut gradient_x = vec![0.0f32; height.len()];
    let mut gradient_y = vec![0.0f32; height.len()];
    for y in 0..rows {
        for x in 0..width {
            let index = y * width + x;
            if height[index] <= 0.002 {
                continue;
            }
            let xi = x as isize;
            let yi = y as isize;
            match estimator {
                BundleGradientEstimator::Central => {
                    let left = bundle_grid_height_sample(height, width, rows, xi - 1, yi);
                    let right = bundle_grid_height_sample(height, width, rows, xi + 1, yi);
                    let top = bundle_grid_height_sample(height, width, rows, xi, yi - 1);
                    let bottom = bundle_grid_height_sample(height, width, rows, xi, yi + 1);
                    gradient_x[index] = ((right - left) / (2.0 * step_px)) as f32;
                    gradient_y[index] = ((bottom - top) / (2.0 * step_px)) as f32;
                }
                BundleGradientEstimator::Sobel3 => {
                    let left = bundle_grid_height_sample(height, width, rows, xi - 1, yi - 1)
                        + 2.0 * bundle_grid_height_sample(height, width, rows, xi - 1, yi)
                        + bundle_grid_height_sample(height, width, rows, xi - 1, yi + 1);
                    let right = bundle_grid_height_sample(height, width, rows, xi + 1, yi - 1)
                        + 2.0 * bundle_grid_height_sample(height, width, rows, xi + 1, yi)
                        + bundle_grid_height_sample(height, width, rows, xi + 1, yi + 1);
                    let top = bundle_grid_height_sample(height, width, rows, xi - 1, yi - 1)
                        + 2.0 * bundle_grid_height_sample(height, width, rows, xi, yi - 1)
                        + bundle_grid_height_sample(height, width, rows, xi + 1, yi - 1);
                    let bottom = bundle_grid_height_sample(height, width, rows, xi - 1, yi + 1)
                        + 2.0 * bundle_grid_height_sample(height, width, rows, xi, yi + 1)
                        + bundle_grid_height_sample(height, width, rows, xi + 1, yi + 1);
                    gradient_x[index] = ((right - left) / (8.0 * step_px)) as f32;
                    gradient_y[index] = ((bottom - top) / (8.0 * step_px)) as f32;
                }
                BundleGradientEstimator::Binomial5 => unreachable!(),
            }
        }
    }
    (gradient_x, gradient_y)
}

fn verify_active_gradient_equivalence(source: &BundleSurfaceCandidate) {
    for estimator in [
        BundleGradientEstimator::Central,
        BundleGradientEstimator::Sobel3,
    ] {
        let (dense_x, dense_y) =
            bundle_gradient_fields(&source.height, CANVAS, CANVAS, 1.0, estimator);
        let (active_x, active_y) =
            bundle_gradient_fields_active(&source.height, CANVAS, CANVAS, 1.0, estimator);
        let mut max_error = 0.0f64;
        for index in 0..source.height.len() {
            if source.height[index] <= 0.002 {
                continue;
            }
            max_error = max_error.max((dense_x[index] - active_x[index]).abs() as f64);
            max_error = max_error.max((dense_y[index] - active_y[index]).abs() as f64);
        }
        assert!(
            max_error <= 1e-7,
            "active-support gradient differs from dense reference: {} max={max_error}",
            estimator.label()
        );
    }
}

fn apply_bundle_gradient_fields(
    surface: &mut BundleSurfaceCandidate,
    gradient_x: &[f32],
    gradient_y: &[f32],
    specular: f64,
) {
    assert_eq!(surface.height.len(), gradient_x.len());
    assert_eq!(surface.height.len(), gradient_y.len());
    for index in 0..surface.height.len() {
        if surface.height[index] <= 0.002 {
            surface.normal_x[index] = 0.0;
            surface.normal_y[index] = 0.0;
            surface.normal_z[index] = 1.0;
            surface.shade[index] = 0.0;
            continue;
        }
        let slope_x = gradient_x[index] as f64;
        let slope_y = gradient_y[index] as f64;
        let inverse_length = 1.0 / (slope_x * slope_x + slope_y * slope_y + 1.0).sqrt();
        let nx = slope_x * inverse_length;
        let ny = slope_y * inverse_length;
        let nz = inverse_length;
        surface.normal_x[index] = nx as f32;
        surface.normal_y[index] = ny as f32;
        surface.normal_z[index] = nz as f32;
        surface.shade[index] = bundle_shade_from_normal(nx, ny, nz, specular);
    }
}

fn bundle_percentile(sorted_values: &[f64], percentile: f64) -> f64 {
    if sorted_values.is_empty() {
        return 0.0;
    }
    let index = ((sorted_values.len() - 1) as f64 * percentile)
        .round()
        .clamp(0.0, (sorted_values.len() - 1) as f64) as usize;
    sorted_values[index]
}

fn run_bundle_gradient_disagreement_audit(presets: &BrushPresetEngine) -> std::io::Result<()> {
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_gradient_disagreement_distribution.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "material_case,brush_size_px,curve,pressure_profile,poses,height_variant,active_pixels,mean_angle_deg,p50_angle_deg,p75_angle_deg,p90_angle_deg,p95_angle_deg,p99_angle_deg,max_angle_deg,pixels_over_1deg,pixels_over_2deg,pixels_over_4deg,pixels_over_8deg,pixels_over_12deg,pixels_over_16deg,pixels_over_24deg"
    )?;

    let base = BundleResearchMaterialConfig::baseline();
    let mut scenarios: Vec<(&'static str, BundleResearchMaterialConfig)> = Vec::new();
    scenarios.push(("baseline_round", base));
    let mut rough_bristle = base;
    rough_bristle.tip_shape_id = "rough-bristle";
    scenarios.push(("rough_bristle", rough_bristle));
    let mut high_grooves = base;
    high_grooves.grooves = 1.0;
    scenarios.push(("high_grooves", high_grooves));
    let mut high_viscosity = base;
    high_viscosity.viscosity = 1.0;
    scenarios.push(("high_viscosity", high_viscosity));
    let mut high_impasto = base;
    high_impasto.impasto = 1.0;
    scenarios.push(("high_impasto", high_impasto));
    let mut chisel = base;
    chisel.tip_shape_id = "chisel";
    scenarios.push(("chisel_tip", chisel));
    let mut canvas_texture = base;
    canvas_texture.texture_id = "canvas-weave";
    canvas_texture.texture_strength = 0.65;
    scenarios.push(("canvas_texture", canvas_texture));
    let mut depletion = base;
    depletion.depletion = 0.50;
    scenarios.push(("depletion_050", depletion));

    let strokes = [
        (
            12.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            36.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            36.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::SteadyHigh,
        ),
        (
            72.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::SteadyHigh,
        ),
    ];

    let started = Instant::now();
    let mut stroke_count = 0usize;
    let mut row_count = 0usize;
    println!("FULL-STROKE CENTRAL/SOBEL LOCAL DISAGREEMENT AUDIT");
    println!("  eight material configurations x four complete strokes x two height fields");
    for (material_label, material) in scenarios {
        for (brush_size, curve, curve_label, pressure_profile) in strokes {
            let case = render_bundle_fullstroke_case_with_config(
                presets,
                brush_size,
                curve,
                pressure_profile,
                0.08,
                material,
            );
            let control = bundle_map_metrics(&case.baseline, &case.candidates[0].height);
            assert!(
                control.mae <= 0.00002
                    && control.max_abs <= 0.001
                    && control.support_mismatch == 0,
                "disagreement audit control height failed: material={material_label}, size={brush_size}, curve={curve_label}"
            );
            assert_eq!(
                case.baseline_image,
                case.candidate_images[0],
                "disagreement audit control RGB failed: material={material_label}, size={brush_size}, curve={curve_label}"
            );
            stroke_count += 1;

            for (height_index, height_label) in [(1usize, "rounded"), (3usize, "crossfade")] {
                let height = &case.candidates[height_index].height;
                let (central_x, central_y) = bundle_gradient_fields(
                    height,
                    CANVAS,
                    CANVAS,
                    1.0,
                    BundleGradientEstimator::Central,
                );
                let (sobel_x, sobel_y) = bundle_gradient_fields(
                    height,
                    CANVAS,
                    CANVAS,
                    1.0,
                    BundleGradientEstimator::Sobel3,
                );
                let mut angles = Vec::with_capacity(height.len() / 2);
                for index in 0..height.len() {
                    if height[index] <= 0.002 {
                        continue;
                    }
                    let cx = central_x[index] as f64;
                    let cy = central_y[index] as f64;
                    let sx = sobel_x[index] as f64;
                    let sy = sobel_y[index] as f64;
                    let central_length = (cx * cx + cy * cy + 1.0).sqrt();
                    let sobel_length = (sx * sx + sy * sy + 1.0).sqrt();
                    let cosine = ((cx * sx + cy * sy + 1.0) / (central_length * sobel_length))
                        .clamp(-1.0, 1.0);
                    angles.push(cosine.acos().to_degrees());
                }
                angles.sort_by(f64::total_cmp);
                let active = angles.len();
                let mean = angles.iter().sum::<f64>() / active.max(1) as f64;
                let exceed =
                    |threshold: f64| angles.iter().filter(|angle| **angle > threshold).count();
                writeln!(
                    writer,
                    "{material_label},{brush_size:.2},{curve_label},{},{},{height_label},{active},{mean:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{},{},{},{},{},{},{}",
                    pressure_profile.label(),
                    case.pose_count,
                    bundle_percentile(&angles, 0.50),
                    bundle_percentile(&angles, 0.75),
                    bundle_percentile(&angles, 0.90),
                    bundle_percentile(&angles, 0.95),
                    bundle_percentile(&angles, 0.99),
                    angles.last().copied().unwrap_or(0.0),
                    exceed(1.0),
                    exceed(2.0),
                    exceed(4.0),
                    exceed(8.0),
                    exceed(12.0),
                    exceed(16.0),
                    exceed(24.0)
                )?;
                row_count += 1;
            }
        }
        println!("  {material_label:18} completed; fidelity strokes={stroke_count}");
    }
    writer.flush()?;
    println!(
        "  completed strokes={stroke_count}; distributions={row_count}; elapsed={:.2}s; CSV={}",
        started.elapsed().as_secs_f64(),
        output_path.display()
    );
    Ok(())
}

#[derive(Clone, Copy)]
enum BundleGradientBlendMode {
    Fixed(f64),
    Adaptive {
        low_angle_deg: f64,
        high_angle_deg: f64,
    },
}

impl BundleGradientBlendMode {
    const ALL: [Self; 8] = [
        Self::Fixed(0.0),
        Self::Fixed(0.25),
        Self::Fixed(0.50),
        Self::Fixed(0.75),
        Self::Adaptive {
            low_angle_deg: 1.0,
            high_angle_deg: 4.0,
        },
        Self::Adaptive {
            low_angle_deg: 2.0,
            high_angle_deg: 8.0,
        },
        Self::Adaptive {
            low_angle_deg: 4.0,
            high_angle_deg: 8.0,
        },
        Self::Fixed(1.0),
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Fixed(0.0) => "central",
            Self::Fixed(0.25) => "fixed_025",
            Self::Fixed(0.50) => "fixed_050",
            Self::Fixed(0.75) => "fixed_075",
            Self::Fixed(1.0) => "sobel",
            Self::Adaptive {
                low_angle_deg: 1.0,
                high_angle_deg: 4.0,
            } => "adaptive_1_4deg",
            Self::Adaptive {
                low_angle_deg: 2.0,
                high_angle_deg: 8.0,
            } => "adaptive_2_8deg",
            Self::Adaptive {
                low_angle_deg: 4.0,
                high_angle_deg: 8.0,
            } => "adaptive_4_8deg",
            _ => "unknown_blend",
        }
    }
}

#[derive(Clone, Copy, Default)]
struct BundleGradientBlendStats {
    active_pixels: usize,
    mean_sobel_weight: f64,
    pixels_weighted_over_025: usize,
    pixels_weighted_over_075: usize,
}

fn bundle_smoothstep(low: f64, high: f64, value: f64) -> f64 {
    let t = ((value - low) / (high - low).max(1e-9)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bundle_fast_acos_degrees(cosine: f64) -> f64 {
    let x = ((1.0 - cosine.clamp(-1.0, 1.0)) * 0.5).sqrt();
    let x2 = x * x;
    let asin_x = x
        * (1.0
            + x2 * (1.0 / 6.0
                + x2 * (3.0 / 40.0
                    + x2 * (5.0 / 112.0
                        + x2 * (35.0 / 1152.0
                            + x2 * (63.0 / 2816.0
                                + x2 * (231.0 / 13312.0 + x2 * (143.0 / 10240.0))))))));
    2.0 * asin_x * (180.0 / std::f64::consts::PI)
}

fn bundle_gradient_adaptive_thresholds(mode: BundleGradientBlendMode) -> Option<(f64, f64)> {
    match mode {
        BundleGradientBlendMode::Fixed(_) => None,
        BundleGradientBlendMode::Adaptive {
            low_angle_deg,
            high_angle_deg,
        } => {
            let low_cosine = low_angle_deg.to_radians().cos();
            let high_cosine = high_angle_deg.to_radians().cos();
            Some((low_cosine * low_cosine, high_cosine * high_cosine))
        }
    }
}

fn bundle_gradient_sobel_weight(
    mode: BundleGradientBlendMode,
    central_x: f64,
    central_y: f64,
    sobel_x: f64,
    sobel_y: f64,
    adaptive_thresholds: Option<(f64, f64)>,
) -> f64 {
    match mode {
        BundleGradientBlendMode::Fixed(weight) => weight.clamp(0.0, 1.0),
        BundleGradientBlendMode::Adaptive {
            low_angle_deg,
            high_angle_deg,
        } => {
            let dot = central_x * sobel_x + central_y * sobel_y + 1.0;
            if dot <= 0.0 {
                return 1.0;
            }
            let central_norm_sq = central_x * central_x + central_y * central_y + 1.0;
            let sobel_norm_sq = sobel_x * sobel_x + sobel_y * sobel_y + 1.0;
            let norm_product_sq = central_norm_sq * sobel_norm_sq;
            let dot_sq = dot * dot;
            let (low_cosine_sq, high_cosine_sq) =
                adaptive_thresholds.expect("adaptive gradient blend requires prepared thresholds");

            // For positive dot products, squaring preserves the angular comparison.
            // Most pixels clamp directly to an endpoint without a square root or inverse cosine.
            if dot_sq >= low_cosine_sq * norm_product_sq {
                return 0.0;
            }
            if dot_sq <= high_cosine_sq * norm_product_sq {
                return 1.0;
            }

            let cosine = (dot / norm_product_sq.sqrt()).clamp(-1.0, 1.0);
            let disagreement_deg = bundle_fast_acos_degrees(cosine);
            bundle_smoothstep(low_angle_deg, high_angle_deg, disagreement_deg)
        }
    }
}

fn run_bundle_gradient_blend_weight_equivalence_audit() {
    let thresholds = [(1.0, 4.0), (2.0, 8.0), (4.0, 8.0)];
    let mut comparisons = 0usize;
    let mut max_weight_error = 0.0f64;
    let mut max_angle_error = 0.0f64;
    for (low, high) in thresholds {
        let mode = BundleGradientBlendMode::Adaptive {
            low_angle_deg: low,
            high_angle_deg: high,
        };
        let cosines = bundle_gradient_adaptive_thresholds(mode);
        for step in 0..=4000 {
            let angle_deg = step as f64 * 0.01;
            let slope = angle_deg.to_radians().tan();
            let optimized = bundle_gradient_sobel_weight(mode, 0.0, 0.0, slope, 0.0, cosines);
            let reference = bundle_smoothstep(low, high, angle_deg);
            max_weight_error = max_weight_error.max((optimized - reference).abs());
            let cosine = angle_deg.to_radians().cos();
            max_angle_error =
                max_angle_error.max((bundle_fast_acos_degrees(cosine) - angle_deg).abs());
            comparisons += 1;
        }
    }
    println!(
        "  cosine-gated polynomial acos audit: {comparisons} angular samples; weight MAX={max_weight_error:.12}; angle MAX={max_angle_error:.12}deg"
    );
    assert!(
        max_weight_error < 1e-9 && max_angle_error < 1e-7,
        "fast angular blend approximation exceeded tolerance: weight={max_weight_error}, angle={max_angle_error}"
    );
}

fn apply_bundle_gradient_blend(
    surface: &mut BundleSurfaceCandidate,
    central_x: &[f32],
    central_y: &[f32],
    sobel_x: &[f32],
    sobel_y: &[f32],
    mode: BundleGradientBlendMode,
    specular: f64,
) -> BundleGradientBlendStats {
    let length = surface.height.len();
    assert_eq!(length, central_x.len());
    assert_eq!(length, central_y.len());
    assert_eq!(length, sobel_x.len());
    assert_eq!(length, sobel_y.len());
    let mut stats = BundleGradientBlendStats::default();
    let mut weight_sum = 0.0f64;
    let adaptive_cosines = bundle_gradient_adaptive_thresholds(mode);

    for index in 0..length {
        if surface.height[index] <= 0.002 {
            surface.normal_x[index] = 0.0;
            surface.normal_y[index] = 0.0;
            surface.normal_z[index] = 1.0;
            surface.shade[index] = 0.0;
            continue;
        }
        let cx = central_x[index] as f64;
        let cy = central_y[index] as f64;
        let sx = sobel_x[index] as f64;
        let sy = sobel_y[index] as f64;
        let sobel_weight = bundle_gradient_sobel_weight(mode, cx, cy, sx, sy, adaptive_cosines);
        let slope_x = cx + (sx - cx) * sobel_weight;
        let slope_y = cy + (sy - cy) * sobel_weight;
        let inverse_length = (slope_x * slope_x + slope_y * slope_y + 1.0).sqrt().recip();
        let nx = slope_x * inverse_length;
        let ny = slope_y * inverse_length;
        let nz = inverse_length;
        surface.normal_x[index] = nx as f32;
        surface.normal_y[index] = ny as f32;
        surface.normal_z[index] = nz as f32;
        surface.shade[index] = bundle_shade_from_normal(nx, ny, nz, specular);

        stats.active_pixels += 1;
        weight_sum += sobel_weight;
        stats.pixels_weighted_over_025 += usize::from(sobel_weight > 0.25);
        stats.pixels_weighted_over_075 += usize::from(sobel_weight > 0.75);
    }

    stats.mean_sobel_weight = weight_sum / stats.active_pixels.max(1) as f64;
    stats
}

fn bundle_gradient_blended_fields(
    height: &[f32],
    width: usize,
    rows: usize,
    step_px: f64,
    mode: BundleGradientBlendMode,
) -> (Vec<f32>, Vec<f32>, BundleGradientBlendStats) {
    assert_eq!(height.len(), width * rows);
    assert!(step_px.is_finite() && step_px > 0.0);
    let mut gradient_x = vec![0.0f32; height.len()];
    let mut gradient_y = vec![0.0f32; height.len()];
    let mut stats = BundleGradientBlendStats::default();
    let mut weight_sum = 0.0f64;
    let adaptive_cosines = bundle_gradient_adaptive_thresholds(mode);

    for y in 0..rows {
        for x in 0..width {
            let index = y * width + x;
            if height[index] <= 0.002 {
                continue;
            }
            let xi = x as isize;
            let yi = y as isize;

            // Read one 3x3 stencil and reuse its center row/column for the central estimate.
            let h00 = bundle_grid_height_sample(height, width, rows, xi - 1, yi - 1);
            let h10 = bundle_grid_height_sample(height, width, rows, xi, yi - 1);
            let h20 = bundle_grid_height_sample(height, width, rows, xi + 1, yi - 1);
            let h01 = bundle_grid_height_sample(height, width, rows, xi - 1, yi);
            let h21 = bundle_grid_height_sample(height, width, rows, xi + 1, yi);
            let h02 = bundle_grid_height_sample(height, width, rows, xi - 1, yi + 1);
            let h12 = bundle_grid_height_sample(height, width, rows, xi, yi + 1);
            let h22 = bundle_grid_height_sample(height, width, rows, xi + 1, yi + 1);

            let central_x = ((h21 - h01) / (2.0 * step_px)) as f32 as f64;
            let central_y = ((h12 - h10) / (2.0 * step_px)) as f32 as f64;

            let sobel_left = h00 + 2.0 * h01 + h02;
            let sobel_right = h20 + 2.0 * h21 + h22;
            let sobel_top = h00 + 2.0 * h10 + h20;
            let sobel_bottom = h02 + 2.0 * h12 + h22;
            let sobel_x = ((sobel_right - sobel_left) / (8.0 * step_px)) as f32 as f64;
            let sobel_y = ((sobel_bottom - sobel_top) / (8.0 * step_px)) as f32 as f64;

            let weight = bundle_gradient_sobel_weight(
                mode,
                central_x,
                central_y,
                sobel_x,
                sobel_y,
                adaptive_cosines,
            );
            gradient_x[index] = (central_x + (sobel_x - central_x) * weight) as f32;
            gradient_y[index] = (central_y + (sobel_y - central_y) * weight) as f32;
            stats.active_pixels += 1;
            weight_sum += weight;
            stats.pixels_weighted_over_025 += usize::from(weight > 0.25);
            stats.pixels_weighted_over_075 += usize::from(weight > 0.75);
        }
    }

    stats.mean_sobel_weight = weight_sum / stats.active_pixels.max(1) as f64;
    (gradient_x, gradient_y, stats)
}

fn recompute_bundle_surface_with_estimator(
    surface: &mut BundleSurfaceCandidate,
    estimator: BundleGradientEstimator,
    specular: f64,
) {
    let (gradient_x, gradient_y) =
        bundle_gradient_fields(&surface.height, CANVAS, CANVAS, 1.0, estimator);
    apply_bundle_gradient_fields(surface, &gradient_x, &gradient_y, specular);
}

fn downsample_bundle_height_by_area(height: &[f32], factor: usize) -> Vec<f32> {
    assert!(factor > 0 && CANVAS % factor == 0);
    if factor == 1 {
        return height.to_vec();
    }
    let width = CANVAS / factor;
    let mut reduced = vec![0.0f32; width * width];
    let sample_count = (factor * factor) as f64;
    for y in 0..width {
        for x in 0..width {
            let mut sum = 0.0f64;
            for offset_y in 0..factor {
                for offset_x in 0..factor {
                    let source_x = x * factor + offset_x;
                    let source_y = y * factor + offset_y;
                    sum += height[source_y * CANVAS + source_x] as f64;
                }
            }
            reduced[y * width + x] = (sum / sample_count) as f32;
        }
    }
    reduced
}

fn sample_bundle_grid_bilinear(
    field: &[f32],
    width: usize,
    rows: usize,
    grid_x: f64,
    grid_y: f64,
) -> f64 {
    let grid_x = grid_x.clamp(0.0, (width - 1) as f64);
    let grid_y = grid_y.clamp(0.0, (rows - 1) as f64);
    let x0 = grid_x.floor() as usize;
    let y0 = grid_y.floor() as usize;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(rows - 1);
    let tx = grid_x - x0 as f64;
    let ty = grid_y - y0 as f64;
    let top = research_lerp(
        field[y0 * width + x0] as f64,
        field[y0 * width + x1] as f64,
        tx,
    );
    let bottom = research_lerp(
        field[y1 * width + x0] as f64,
        field[y1 * width + x1] as f64,
        tx,
    );
    research_lerp(top, bottom, ty)
}

fn regrid_bundle_gradient_fields(
    height: &[f32],
    factor: usize,
    estimator: BundleGradientEstimator,
) -> (Vec<f32>, Vec<f32>) {
    assert!(factor > 0 && CANVAS % factor == 0);
    if factor == 1 {
        return bundle_gradient_fields(height, CANVAS, CANVAS, 1.0, estimator);
    }

    let reduced_width = CANVAS / factor;
    let reduced_height = downsample_bundle_height_by_area(height, factor);
    let (reduced_dx, reduced_dy) = bundle_gradient_fields(
        &reduced_height,
        reduced_width,
        reduced_width,
        factor as f64,
        estimator,
    );
    let mut gradient_x = vec![0.0f32; CANVAS * CANVAS];
    let mut gradient_y = vec![0.0f32; CANVAS * CANVAS];
    for y in 0..CANVAS {
        for x in 0..CANVAS {
            let grid_x = (x as f64 + 0.5) / factor as f64 - 0.5;
            let grid_y = (y as f64 + 0.5) / factor as f64 - 0.5;
            let index = y * CANVAS + x;
            gradient_x[index] = sample_bundle_grid_bilinear(
                &reduced_dx,
                reduced_width,
                reduced_width,
                grid_x,
                grid_y,
            ) as f32;
            gradient_y[index] = sample_bundle_grid_bilinear(
                &reduced_dy,
                reduced_width,
                reduced_width,
                grid_x,
                grid_y,
            ) as f32;
        }
    }
    (gradient_x, gradient_y)
}

fn recompute_bundle_surface_from_regridded_height(
    surface: &mut BundleSurfaceCandidate,
    factor: usize,
    estimator: BundleGradientEstimator,
    specular: f64,
) {
    let (gradient_x, gradient_y) =
        regrid_bundle_gradient_fields(&surface.height, factor, estimator);
    apply_bundle_gradient_fields(surface, &gradient_x, &gradient_y, specular);
}

fn bundle_shade_from_normal(nx: f64, ny: f64, nz: f64, specular: f64) -> f32 {
    let light = (-0.577_f64, -0.577_f64, 0.577_f64);
    let half_raw = (-0.577_f64, -0.577_f64, 1.577_f64);
    let half_length =
        (half_raw.0 * half_raw.0 + half_raw.1 * half_raw.1 + half_raw.2 * half_raw.2).sqrt();
    let half = (
        half_raw.0 / half_length,
        half_raw.1 / half_length,
        half_raw.2 / half_length,
    );
    let n_dot_l = (nx * light.0 + ny * light.1 + nz * light.2).max(0.0);
    let diffuse = 0.55 + 0.45 * n_dot_l;
    let n_dot_h = (nx * half.0 + ny * half.1 + nz * half.2).max(0.0);
    let specular_term = n_dot_h.powi(16) * specular * 0.65;
    (diffuse + specular_term) as f32
}

fn recompute_bundle_surface_from_final_height(
    surface: &mut BundleSurfaceCandidate,
    step_px: f64,
    specular: f64,
) {
    assert!(step_px.is_finite() && step_px > 0.0);
    for y in 0..CANVAS {
        for x in 0..CANVAS {
            let index = y * CANVAS + x;
            if surface.height[index] <= 0.002 {
                surface.normal_x[index] = 0.0;
                surface.normal_y[index] = 0.0;
                surface.normal_z[index] = 1.0;
                surface.shade[index] = 0.0;
                continue;
            }
            let (slope_x, slope_y) = bundle_heightfield_gradient_at(
                &surface.height,
                x as f64 + 0.5,
                y as f64 + 0.5,
                step_px,
            );
            let inverse_length = 1.0 / (slope_x * slope_x + slope_y * slope_y + 1.0).sqrt();
            let nx = slope_x * inverse_length;
            let ny = slope_y * inverse_length;
            let nz = inverse_length;
            surface.normal_x[index] = nx as f32;
            surface.normal_y[index] = ny as f32;
            surface.normal_z[index] = nz as f32;
            surface.shade[index] = bundle_shade_from_normal(nx, ny, nz, specular);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct BundleNormalScaleMetrics {
    samples: usize,
    angle_sum_deg: f64,
    max_angle_deg: f64,
}

fn compare_bundle_normal_scales(
    height: &[f32],
    first_step_px: f64,
    second_step_px: f64,
) -> BundleNormalScaleMetrics {
    let mut result = BundleNormalScaleMetrics::default();
    for y in 0..CANVAS {
        for x in 0..CANVAS {
            let index = y * CANVAS + x;
            if height[index] <= 0.002 {
                continue;
            }
            let document_x = x as f64 + 0.5;
            let document_y = y as f64 + 0.5;
            let first =
                bundle_heightfield_gradient_at(height, document_x, document_y, first_step_px);
            let second =
                bundle_heightfield_gradient_at(height, document_x, document_y, second_step_px);
            let first_length = (first.0 * first.0 + first.1 * first.1 + 1.0).sqrt();
            let second_length = (second.0 * second.0 + second.1 * second.1 + 1.0).sqrt();
            let dot = ((first.0 * second.0 + first.1 * second.1 + 1.0)
                / (first_length * second_length))
                .clamp(-1.0, 1.0);
            let angle = dot.acos().to_degrees();
            result.samples += 1;
            result.angle_sum_deg += angle;
            result.max_angle_deg = result.max_angle_deg.max(angle);
        }
    }
    result
}

fn render_bundle_surface_image(
    surface: &BundleSurfaceCandidate,
    base_grid: &SparseTileGrid,
) -> Vec<[u8; 4]> {
    let mut pixels = Vec::with_capacity(CANVAS * CANVAS);
    for y in 0..CANVAS {
        for x in 0..CANVAS {
            let index = y * CANVAS + x;
            let base = base_grid.read_pixel(x as f64, y as f64);
            let base_alpha = base.a as f64 / 255.0;
            let fused_alpha = surface.opacity[index] as f64 / 255.0;
            let shade = surface.shade[index] as f64;
            let lit_r = ((212.0 / 255.0) * shade * 255.0).round().clamp(0.0, 255.0) as u8;
            let lit_g = ((112.0 / 255.0) * shade * 255.0).round().clamp(0.0, 255.0) as u8;
            let lit_b = ((42.0 / 255.0) * shade * 255.0).round().clamp(0.0, 255.0) as u8;
            let pixel = if base_alpha <= 0.001 {
                [
                    lit_r,
                    lit_g,
                    lit_b,
                    (fused_alpha * 255.0).round().clamp(0.0, 255.0) as u8,
                ]
            } else {
                [
                    (base.r as f64 + (lit_r as f64 - base.r as f64) * fused_alpha)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    (base.g as f64 + (lit_g as f64 - base.g as f64) * fused_alpha)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    (base.b as f64 + (lit_b as f64 - base.b as f64) * fused_alpha)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    ((base_alpha + fused_alpha * (1.0 - base_alpha)) * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                ]
            };
            pixels.push(pixel);
        }
    }
    pixels
}

struct BundleRenderMetrics {
    changed_pixels: usize,
    mae_rgb: f64,
    rmse_rgb: f64,
    max_channel_error: u8,
    changed_pixels_vs_rounded_final_field: usize,
    mae_rgb_vs_rounded_final_field: f64,
    max_rgb_vs_rounded_final_field: u8,
    shade_mae: f64,
    shade_max_error: f64,
    normal_mean_angle_deg: f64,
    normal_max_angle_deg: f64,
}

struct BundleNormalRoughness {
    pairs: usize,
    mean_angle_deg: f64,
    p95_angle_deg: f64,
    max_angle_deg: f64,
}

fn bundle_normal_roughness(surface: &BundleSurfaceCandidate) -> BundleNormalRoughness {
    let mut angles = Vec::with_capacity(CANVAS * CANVAS * 2);
    for y in 0..CANVAS {
        for x in 0..CANVAS {
            let index = y * CANVAS + x;
            if surface.height[index] <= 0.002 {
                continue;
            }
            for neighbor in [
                (x + 1 < CANVAS).then_some(index + 1),
                (y + 1 < CANVAS).then_some(index + CANVAS),
            ]
            .into_iter()
            .flatten()
            {
                if surface.height[neighbor] <= 0.002 {
                    continue;
                }
                let equal = surface.normal_x[index] == surface.normal_x[neighbor]
                    && surface.normal_y[index] == surface.normal_y[neighbor]
                    && surface.normal_z[index] == surface.normal_z[neighbor];
                let angle = if equal {
                    0.0
                } else {
                    let dot = (surface.normal_x[index] as f64 * surface.normal_x[neighbor] as f64
                        + surface.normal_y[index] as f64 * surface.normal_y[neighbor] as f64
                        + surface.normal_z[index] as f64 * surface.normal_z[neighbor] as f64)
                        .clamp(-1.0, 1.0);
                    dot.acos().to_degrees()
                };
                angles.push(angle);
            }
        }
    }
    angles.sort_by(f64::total_cmp);
    let pairs = angles.len();
    let mean_angle_deg = angles.iter().sum::<f64>() / pairs.max(1) as f64;
    let p95_index = ((pairs as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(pairs.saturating_sub(1));
    BundleNormalRoughness {
        pairs,
        mean_angle_deg,
        p95_angle_deg: angles.get(p95_index).copied().unwrap_or(0.0),
        max_angle_deg: angles.last().copied().unwrap_or(0.0),
    }
}

fn bundle_render_metrics(
    reference_image: &[[u8; 4]],
    reference_coverage: &[f32],
    candidate_image: &[[u8; 4]],
    analytic_reference_image: &[[u8; 4]],
    candidate: &BundleSurfaceCandidate,
    normal_reference: &BundleSurfaceCandidate,
) -> BundleRenderMetrics {
    let mut changed_pixels = 0usize;
    let mut rgb_abs_sum = 0.0f64;
    let mut rgb_square_sum = 0.0f64;
    let mut max_channel_error = 0u8;
    let mut rgb_samples = 0usize;

    let mut analytic_changed_pixels = 0usize;
    let mut analytic_rgb_abs_sum = 0.0f64;
    let mut analytic_max_channel_error = 0u8;
    let mut analytic_rgb_samples = 0usize;

    let mut shade_abs_sum = 0.0f64;
    let mut shade_max_error = 0.0f64;
    let mut shade_samples = 0usize;
    let mut normal_angle_sum = 0.0f64;
    let mut normal_max_angle = 0.0f64;
    let mut normal_samples = 0usize;

    for index in 0..reference_image.len() {
        let reference = reference_image[index];
        let rendered = candidate_image[index];
        let analytic_reference = analytic_reference_image[index];
        let color_delta = [
            reference[0].abs_diff(rendered[0]),
            reference[1].abs_diff(rendered[1]),
            reference[2].abs_diff(rendered[2]),
        ];
        let analytic_delta = [
            analytic_reference[0].abs_diff(rendered[0]),
            analytic_reference[1].abs_diff(rendered[1]),
            analytic_reference[2].abs_diff(rendered[2]),
        ];
        if color_delta.iter().any(|value| *value != 0) || reference[3] != rendered[3] {
            changed_pixels += 1;
        }
        if analytic_delta.iter().any(|value| *value != 0) || analytic_reference[3] != rendered[3] {
            analytic_changed_pixels += 1;
        }

        let active = reference_coverage[index] > 0.002 || candidate.height[index] > 0.002;
        if active {
            for delta in color_delta {
                let value = delta as f64;
                rgb_abs_sum += value;
                rgb_square_sum += value * value;
                max_channel_error = max_channel_error.max(delta);
                rgb_samples += 1;
            }
        }

        if normal_reference.height[index] > 0.002 || candidate.height[index] > 0.002 {
            for delta in analytic_delta {
                analytic_rgb_abs_sum += delta as f64;
                analytic_max_channel_error = analytic_max_channel_error.max(delta);
                analytic_rgb_samples += 1;
            }
        }

        if normal_reference.height[index] > 0.002 && candidate.height[index] > 0.002 {
            let shade_delta = (normal_reference.shade[index] - candidate.shade[index]).abs() as f64;
            shade_abs_sum += shade_delta;
            shade_max_error = shade_max_error.max(shade_delta);
            shade_samples += 1;

            let normals_identical = normal_reference.normal_x[index] == candidate.normal_x[index]
                && normal_reference.normal_y[index] == candidate.normal_y[index]
                && normal_reference.normal_z[index] == candidate.normal_z[index];
            let angle = if normals_identical {
                0.0
            } else {
                let dot = (normal_reference.normal_x[index] as f64
                    * candidate.normal_x[index] as f64
                    + normal_reference.normal_y[index] as f64 * candidate.normal_y[index] as f64
                    + normal_reference.normal_z[index] as f64 * candidate.normal_z[index] as f64)
                    .clamp(-1.0, 1.0);
                dot.acos().to_degrees()
            };
            normal_angle_sum += angle;
            normal_max_angle = normal_max_angle.max(angle);
            normal_samples += 1;
        }
    }

    BundleRenderMetrics {
        changed_pixels,
        mae_rgb: rgb_abs_sum / rgb_samples.max(1) as f64,
        rmse_rgb: (rgb_square_sum / rgb_samples.max(1) as f64).sqrt(),
        max_channel_error,
        changed_pixels_vs_rounded_final_field: analytic_changed_pixels,
        mae_rgb_vs_rounded_final_field: analytic_rgb_abs_sum / analytic_rgb_samples.max(1) as f64,
        max_rgb_vs_rounded_final_field: analytic_max_channel_error,
        shade_mae: shade_abs_sum / shade_samples.max(1) as f64,
        shade_max_error,
        normal_mean_angle_deg: normal_angle_sum / normal_samples.max(1) as f64,
        normal_max_angle_deg: normal_max_angle,
    }
}

fn write_bundle_bmp(
    path: &PathBuf,
    width: usize,
    height: usize,
    pixels: &[[u8; 4]],
) -> std::io::Result<()> {
    assert_eq!(pixels.len(), width * height);
    let row_bytes = width * 3;
    let row_stride = (row_bytes + 3) & !3;
    let image_bytes = row_stride * height;
    let file_bytes = 54 + image_bytes;
    let mut writer = BufWriter::new(File::create(path)?);
    writer.write_all(b"BM")?;
    writer.write_all(&(file_bytes as u32).to_le_bytes())?;
    writer.write_all(&[0u8; 4])?;
    writer.write_all(&54u32.to_le_bytes())?;
    writer.write_all(&40u32.to_le_bytes())?;
    writer.write_all(&(width as i32).to_le_bytes())?;
    writer.write_all(&(height as i32).to_le_bytes())?;
    writer.write_all(&1u16.to_le_bytes())?;
    writer.write_all(&24u16.to_le_bytes())?;
    writer.write_all(&0u32.to_le_bytes())?;
    writer.write_all(&(image_bytes as u32).to_le_bytes())?;
    writer.write_all(&2835i32.to_le_bytes())?;
    writer.write_all(&2835i32.to_le_bytes())?;
    writer.write_all(&0u32.to_le_bytes())?;
    writer.write_all(&0u32.to_le_bytes())?;
    let padding = [0u8; 3];
    for y in (0..height).rev() {
        for x in 0..width {
            let pixel = pixels[y * width + x];
            writer.write_all(&[pixel[2], pixel[1], pixel[0]])?;
        }
        let pad = row_stride - row_bytes;
        if pad > 0 {
            writer.write_all(&padding[..pad])?;
        }
    }
    writer.flush()
}

fn build_bundle_visual_atlas(
    production: &[[u8; 4]],
    candidates: &[Vec<[u8; 4]>; 4],
) -> Vec<[u8; 4]> {
    let width = CANVAS * 2;
    let mut atlas = vec![[24, 24, 24, 255]; width * width];
    for y in 0..CANVAS {
        for x in 0..CANVAS {
            let source_index = y * CANVAS + x;
            atlas[y * width + x] = production[source_index];
            atlas[y * width + x + CANVAS] = candidates[0][source_index];
            atlas[(y + CANVAS) * width + x] = candidates[2][source_index];
            atlas[(y + CANVAS) * width + x + CANVAS] = candidates[3][source_index];
        }
    }
    atlas
}

#[derive(Clone, Copy)]
struct BundleResearchMaterialConfig {
    viscosity: f64,
    grooves: f64,
    impasto: f64,
    tip_shape_id: &'static str,
    roundness: f64,
    texture_id: &'static str,
    texture_strength: f64,
    depletion: f64,
}

impl BundleResearchMaterialConfig {
    const fn baseline() -> Self {
        Self {
            viscosity: 0.75,
            grooves: 0.55,
            impasto: 0.65,
            tip_shape_id: "round",
            roundness: 0.45,
            texture_id: "none",
            texture_strength: 0.0,
            depletion: 0.0,
        }
    }
}

fn research_paint_load_factor(stroke_distance_px: f64, brush_size_px: f64, depletion: f64) -> f64 {
    if !stroke_distance_px.is_finite() || !brush_size_px.is_finite() {
        return 1.0;
    }
    let strength = if depletion.is_finite() {
        depletion.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if strength <= 0.0 {
        return 1.0;
    }
    let diameter = brush_size_px.max(1.0);
    let progress = ((stroke_distance_px.max(0.0) / diameter) * strength / 8.0).clamp(0.0, 1.0);
    let smooth_fade = progress * progress * (3.0 - 2.0 * progress);
    1.0 - smooth_fade
}

#[derive(Clone)]
struct BundleFullStrokeCase {
    baseline: Vec<f32>,
    baseline_image: Vec<[u8; 4]>,
    candidate_images: [Vec<[u8; 4]>; 4],
    candidates: [BundleSurfaceCandidate; 4],
    pose_count: usize,
    path_length: f64,
    min_pressure: f64,
    max_pressure: f64,
    min_radius: f64,
    max_radius: f64,
}

fn render_bundle_fullstroke_case(
    presets: &BrushPresetEngine,
    brush_size: f64,
    curve: StressCurve,
    pressure_profile: BundlePressureProfile,
) -> BundleFullStrokeCase {
    render_bundle_fullstroke_case_with_spacing(presets, brush_size, curve, pressure_profile, 0.08)
}

fn render_bundle_fullstroke_case_with_spacing(
    presets: &BrushPresetEngine,
    brush_size: f64,
    curve: StressCurve,
    pressure_profile: BundlePressureProfile,
    pose_spacing_ratio: f64,
) -> BundleFullStrokeCase {
    render_bundle_fullstroke_case_with_config(
        presets,
        brush_size,
        curve,
        pressure_profile,
        pose_spacing_ratio,
        BundleResearchMaterialConfig::baseline(),
    )
}

fn render_bundle_fullstroke_case_with_config(
    presets: &BrushPresetEngine,
    brush_size: f64,
    curve: StressCurve,
    pressure_profile: BundlePressureProfile,
    pose_spacing_ratio: f64,
    material: BundleResearchMaterialConfig,
) -> BundleFullStrokeCase {
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = brush_size;
    preset.spacing_ratio = pose_spacing_ratio;
    preset.roundness = material.roundness;
    preset.tip_shape_id = material.tip_shape_id.to_string();
    preset.texture_id = material.texture_id.to_string();
    preset.texture_strength = material.texture_strength.clamp(0.0, 1.0);
    preset.wet_mix = 0.0;
    let oil = preset
        .oil_params
        .as_mut()
        .expect("flat oil preset parameters");
    oil.paint_depletion = material.depletion.clamp(0.0, 1.0);
    oil.viscosity = material.viscosity.clamp(0.0, 1.0);
    oil.bristle_grooves = material.grooves.clamp(0.0, 1.0);
    oil.impasto_depth = material.impasto.clamp(0.0, 1.0);

    let table = stress_path_table(curve);
    let path_length = table.last().expect("bundle path length").1;
    let minimum_size = preset.size_px * (0.30 + 0.70 * pressure_profile.minimum());
    let event_spacing =
        OilSweptStrokeRenderer::recommended_pose_spacing_px(minimum_size, preset.spacing_ratio);
    let intervals = (path_length / event_spacing).ceil().max(1.0) as usize;
    let mut poses = Vec::with_capacity(intervals + 1);
    let mut min_pressure = f64::INFINITY;
    let mut max_pressure = f64::NEG_INFINITY;
    let mut min_radius = f64::INFINITY;
    let mut max_radius = f64::NEG_INFINITY;

    for pose_index in 0..=intervals {
        let distance = if pose_index == intervals {
            path_length
        } else {
            (pose_index as f64 * event_spacing).min(path_length)
        };
        let t = curved_parameter_at_distance(&table, distance);
        let (x, y) = stress_path_point(t, 0.0, 0.0, curve);
        let pressure = pressure_profile.pressure(t);
        let sample = PointerSample {
            x,
            y,
            pressure,
            tilt_x: 48.0 * (std::f64::consts::TAU * 0.80 * t).sin(),
            tilt_y: 35.0 * (std::f64::consts::TAU * 0.60 * t).cos(),
            timestamp_ms: distance,
        };
        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            stress_path_tangent(t, curve),
            &preset,
            ColorRGBA::new(212, 112, 42, 255),
            CANVAS as f64,
            CANVAS as f64,
            SymmetryMode::None,
            None,
        );
        assert_eq!(
            dabs.len(),
            1,
            "flat-oil preset must create one dab per pose"
        );
        let dab = dabs.into_iter().next().expect("one oil dab");
        min_pressure = min_pressure.min(pressure);
        max_pressure = max_pressure.max(pressure);
        min_radius = min_radius.min(dab.radius);
        max_radius = max_radius.max(dab.radius);
        poses.push((dab, distance));
    }

    let base_grid = make_prepainted_base();
    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let mut ledger = StrokeInkLedger::new();
    let mut renderer = OilSweptStrokeRenderer::new();
    for (pose_index, (dab, distance)) in poses.iter().enumerate() {
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: CANVAS as f64,
            canvas_height: CANVAS as f64,
            alpha_lock: false,
            selection: None,
            ledger: Some(&mut ledger),
            scratch_grid: None,
            base_grid: Some(&base_grid),
            paper_color: None,
            stroke_distance_px: *distance,
        };
        if pose_index == 0 {
            let _ = renderer.begin(dab, *distance, &preset, &mut context);
        } else {
            let _ = renderer.extend(dab, *distance, &preset, &mut context);
        }
    }
    let terminal = poses.last().expect("at least one stroke pose");
    let mut finish_context = MaterialRenderContext {
        grid: &mut grid,
        canvas_width: CANVAS as f64,
        canvas_height: CANVAS as f64,
        alpha_lock: false,
        selection: None,
        ledger: Some(&mut ledger),
        scratch_grid: None,
        base_grid: Some(&base_grid),
        paper_color: None,
        stroke_distance_px: terminal.1,
    };
    let _ = renderer.finish_last(&preset, &mut finish_context);

    let baseline = (0..CANVAS * CANVAS)
        .map(|index| coverage_at(&ledger, index % CANVAS, index / CANVAS))
        .collect::<Vec<_>>();
    let baseline_image = (0..CANVAS * CANVAS)
        .map(|index| {
            let x = index % CANVAS;
            let y = index / CANVAS;
            let rendered = grid.read_pixel(x as f64, y as f64);
            let pixel = if rendered.a == 0 {
                base_grid.read_pixel(x as f64, y as f64)
            } else {
                rendered
            };
            [pixel.r, pixel.g, pixel.b, pixel.a]
        })
        .collect::<Vec<_>>();

    let mut candidates: [BundleSurfaceCandidate; 4] =
        std::array::from_fn(|_| BundleSurfaceCandidate::new(CANVAS * CANVAS));
    let first = poses.first().expect("first pose");
    research_render_bundle_surface_segment(
        &first.0,
        &first.0,
        first.1,
        first.1,
        &preset,
        &mut candidates,
    );
    for pair in poses.windows(2) {
        research_render_bundle_surface_segment(
            &pair[0].0,
            &pair[1].0,
            pair[0].1,
            pair[1].1,
            &preset,
            &mut candidates,
        );
    }
    let last = poses.last().expect("last pose");
    research_render_bundle_surface_segment(
        &last.0,
        &last.0,
        last.1,
        last.1,
        &preset,
        &mut candidates,
    );

    let specular = preset
        .oil_params
        .as_ref()
        .map(|parameters| parameters.specular_brilliance)
        .unwrap_or(0.45)
        .clamp(0.0, 1.0);
    for candidate in candidates.iter_mut().skip(1) {
        recompute_bundle_surface_from_final_height(candidate, 1.0, specular);
    }
    let candidate_images =
        std::array::from_fn(|index| render_bundle_surface_image(&candidates[index], &base_grid));

    BundleFullStrokeCase {
        baseline,
        baseline_image,
        candidate_images,
        candidates,
        pose_count: poses.len(),
        path_length,
        min_pressure,
        max_pressure,
        min_radius,
        max_radius,
    }
}

fn research_bundle_segment_heights_at_sample(
    sample: (f64, f64),
    from: &DabInstance,
    to: &DabInstance,
    from_distance: f64,
    to_distance: f64,
    preset: &aladyn_engine::brush::preset::BrushPreset,
    viscosity: f64,
    grooves: f64,
    impasto: f64,
) -> [f64; 3] {
    let sx = to.x - from.x;
    let sy = to.y - from.y;
    let length_sq = sx * sx + sy * sy;
    let length = length_sq.sqrt();
    if length_sq <= 1e-9 {
        return [0.0; 3];
    }

    let p0 = (from.x, from.y);
    let p1 = (to.x, to.y);
    let use_hermite = preset.follow_trajectory;
    let (m0, m1) = if use_hermite {
        let base = preset.angle_deg.to_radians();
        let a0 = from.angle_rad - base;
        let a1 = to.angle_rad - base;
        (
            (a0.cos() * length, a0.sin() * length),
            (a1.cos() * length, a1.sin() * length),
        )
    } else {
        ((sx, sy), (sx, sy))
    };
    let use_projection = use_hermite
        && ((m0.0 * sy - m0.1 * sx)
            .abs()
            .max((m1.0 * sy - m1.1 * sx).abs())
            > length_sq * 1e-5);
    let relative_x = sample.0 - p0.0;
    let relative_y = sample.1 - p0.1;
    let raw_t = (relative_x * sx + relative_y * sy) / length_sq;
    if !use_projection && !(0.0..=1.0).contains(&raw_t) {
        return [0.0; 3];
    }
    let initial_t = raw_t.clamp(0.0, 1.0);
    let t = if use_projection {
        research_hermite_newton(sample, p0, p1, m0, m1, initial_t, 4)
    } else {
        initial_t
    };
    if use_projection {
        let before_start = ((sample.0 - p0.0) * m0.0 + (sample.1 - p0.1) * m0.1) < -1e-7;
        let after_end = ((sample.0 - p1.0) * m1.0 + (sample.1 - p1.1) * m1.1) > 1e-7;
        if (t <= 1e-6 && before_start) || (t >= 1.0 - 1e-6 && after_end) {
            return [0.0; 3];
        }
    } else if raw_t < 0.0 || raw_t > 1.0 {
        return [0.0; 3];
    }

    let center = if use_hermite {
        research_hermite_position(p0, p1, m0, m1, t)
    } else {
        (
            research_lerp(from.x, to.x, t),
            research_lerp(from.y, to.y, t),
        )
    };
    let cx = research_stable_subpixel(center.0);
    let cy = research_stable_subpixel(center.1);
    let radius = research_lerp(from.radius, to.radius, t).max(0.5);
    let roundness = research_lerp(from.roundness, to.roundness, t).clamp(0.15, 1.0);

    let ax0 = from.angle_rad.cos();
    let ay0 = from.angle_rad.sin();
    let ax1 = to.angle_rad.cos();
    let ay1 = to.angle_rad.sin();
    let mut bax = research_stable_subpixel(research_lerp(ax0, ax1, t));
    let mut bay = research_stable_subpixel(research_lerp(ay0, ay1, t));
    let axis_length = bax.hypot(bay);
    if axis_length > 1e-9 {
        bax /= axis_length;
        bay /= axis_length;
    } else {
        bax = ax0;
        bay = ay0;
    }

    let path = if use_hermite {
        research_hermite_derivatives(p0, p1, m0, m1, t).0
    } else {
        (sx, sy)
    };
    let path_length = path.0.hypot(path.1);
    let inverse_length = if path_length > 1e-9 {
        1.0 / path_length
    } else {
        1.0
    };
    let pc = research_stable_subpixel(path.0 * inverse_length);
    let ps = research_stable_subpixel(path.1 * inverse_length);
    let offset_cos = pc * bax + ps * bay;
    let offset_sin = pc * bay - ps * bax;
    let cross_radius = (radius
        * (offset_sin * offset_sin + roundness * roundness * offset_cos * offset_cos).sqrt())
    .max(0.5);
    let dx = sample.0 - cx;
    let dy = sample.1 - cy;
    let across_norm = research_stable_subpixel((-dx * ps + dy * pc) / cross_radius);
    let norm_d2 = across_norm * across_norm;
    if norm_d2 >= 1.0 {
        return [0.0; 3];
    }
    let norm_dist = norm_d2.sqrt();
    let falloff = if norm_dist <= 0.85 {
        1.0
    } else if norm_dist >= 1.0 {
        0.0
    } else {
        let edge = (norm_dist - 0.85) / 0.15;
        1.0 - edge * edge * (3.0 - 2.0 * edge)
    };
    if falloff <= 0.0 {
        return [0.0; 3];
    }

    let distance = research_lerp(from_distance, to_distance, t).max(0.0);
    let ratio = (radius / 3.0).clamp(3.0, 14.0);
    let rounded = (ratio.round() as i32).clamp(3, 14) as f64;
    let lower = ratio.floor().clamp(3.0, 13.0);
    let upper = (lower + 1.0).min(14.0);
    let blend = (ratio - lower).clamp(0.0, 1.0);
    let base_dome = 1.0 - norm_d2;
    let height_from_relief =
        |relief: f64| (base_dome + relief).max(0.0) * impasto * falloff * (0.80 + 0.20 * viscosity);
    let rounded_relief =
        research_bristle_relief(across_norm, distance, rounded, viscosity, grooves);
    let continuous_relief =
        research_bristle_relief(across_norm, distance, ratio, viscosity, grooves);
    let lower_relief = research_bristle_relief(across_norm, distance, lower, viscosity, grooves);
    let upper_relief = research_bristle_relief(across_norm, distance, upper, viscosity, grooves);
    let crossfade_relief = research_lerp(lower_relief, upper_relief, blend);
    [
        height_from_relief(rounded_relief),
        height_from_relief(continuous_relief),
        height_from_relief(crossfade_relief),
    ]
}

fn research_render_bundle_surface_segment(
    from: &DabInstance,
    to: &DabInstance,
    from_distance: f64,
    to_distance: f64,
    preset: &aladyn_engine::brush::preset::BrushPreset,
    candidates: &mut [BundleSurfaceCandidate; 4],
) {
    let x0 = from.x;
    let y0 = from.y;
    let x1 = to.x;
    let y1 = to.y;
    let sx = x1 - x0;
    let sy = y1 - y0;
    let length_sq = sx * sx + sy * sy;
    let length = length_sq.sqrt();
    let use_hermite = preset.follow_trajectory;
    let p0 = (x0, y0);
    let p1 = (x1, y1);
    let (m0, m1) = if use_hermite && length > 1e-9 {
        let base = preset.angle_deg.to_radians();
        let a0 = from.angle_rad - base;
        let a1 = to.angle_rad - base;
        (
            (a0.cos() * length, a0.sin() * length),
            (a1.cos() * length, a1.sin() * length),
        )
    } else {
        ((sx, sy), (sx, sy))
    };
    let use_projection = use_hermite
        && length_sq > 1e-9
        && ((m0.0 * sy - m0.1 * sx)
            .abs()
            .max((m1.0 * sy - m1.1 * sx).abs())
            > length_sq * 1e-5);

    let q0 = from.roundness.clamp(0.15, 1.0);
    let q1 = to.roundness.clamp(0.15, 1.0);
    let ax0 = from.angle_rad.cos();
    let ay0 = from.angle_rad.sin();
    let ax1 = to.angle_rad.cos();
    let ay1 = to.angle_rad.sin();
    let ex0 = from.radius.max(0.5) * (ax0 * ax0 + q0 * q0 * ay0 * ay0).sqrt();
    let ey0 = from.radius.max(0.5) * (ay0 * ay0 + q0 * q0 * ax0 * ax0).sqrt();
    let ex1 = to.radius.max(0.5) * (ax1 * ax1 + q1 * q1 * ay1 * ay1).sqrt();
    let ey1 = to.radius.max(0.5) * (ay1 * ay1 + q1 * q1 * ax1 * ax1).sqrt();
    let expand_x = ex0.max(ex1) + 1.5;
    let expand_y = ey0.max(ey1) + 1.5;
    let c1 = (p0.0 + m0.0 / 3.0, p0.1 + m0.1 / 3.0);
    let c2 = (p1.0 - m1.0 / 3.0, p1.1 - m1.1 / 3.0);
    let min_x = ((p0.0.min(p1.0).min(c1.0).min(c2.0) - expand_x).floor() as i32)
        .clamp(0, CANVAS as i32 - 1);
    let max_x =
        ((p0.0.max(p1.0).max(c1.0).max(c2.0) + expand_x).ceil() as i32).clamp(0, CANVAS as i32 - 1);
    let min_y = ((p0.1.min(p1.1).min(c1.1).min(c2.1) - expand_y).floor() as i32)
        .clamp(0, CANVAS as i32 - 1);
    let max_y =
        ((p0.1.max(p1.1).max(c1.1).max(c2.1) + expand_y).ceil() as i32).clamp(0, CANVAS as i32 - 1);
    if max_x < min_x || max_y < min_y {
        return;
    }

    let parameters = preset.oil_params.as_ref();
    let impasto = parameters
        .map(|v| v.impasto_depth)
        .unwrap_or(0.65)
        .clamp(0.0, 1.0);
    let grooves = parameters
        .map(|v| v.bristle_grooves)
        .unwrap_or(0.55)
        .clamp(0.0, 1.0);
    let viscosity = parameters
        .map(|v| v.viscosity)
        .unwrap_or(0.75)
        .clamp(0.0, 1.0);
    let depletion = parameters.map(|v| v.paint_depletion).unwrap_or(0.0);
    let relief_retention = 0.80 + 0.20 * viscosity;
    let groove_retention = 0.55 + 0.45 * viscosity;

    let light = (-0.577_f64, -0.577_f64, 0.577_f64);
    let half_raw = (-0.577_f64, -0.577_f64, 1.577_f64);
    let half_length =
        (half_raw.0 * half_raw.0 + half_raw.1 * half_raw.1 + half_raw.2 * half_raw.2).sqrt();
    let half = (
        half_raw.0 / half_length,
        half_raw.1 / half_length,
        half_raw.2 / half_length,
    );
    let specular = parameters
        .map(|v| v.specular_brilliance)
        .unwrap_or(0.45)
        .clamp(0.0, 1.0);
    let tip_shape = from
        .tip_shape_id
        .as_deref()
        .and_then(TipShapeId::from_str)
        .or_else(|| to.tip_shape_id.as_deref().and_then(TipShapeId::from_str));

    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let sample = (px as f64 + 0.5, py as f64 + 0.5);
            let rx = sample.0 - x0;
            let ry = sample.1 - y0;
            let raw_t = if length_sq > 1e-9 {
                (rx * sx + ry * sy) / length_sq
            } else {
                0.0
            };
            let cap = length_sq <= 1e-9;
            if !cap && !use_projection && !(0.0..=1.0).contains(&raw_t) {
                continue;
            }
            let initial = raw_t.clamp(0.0, 1.0);
            let t = if use_projection {
                research_hermite_newton(sample, p0, p1, m0, m1, initial, 4)
            } else {
                initial
            };
            if length_sq > 1e-9 {
                if use_projection {
                    let before = ((sample.0 - p0.0) * m0.0 + (sample.1 - p0.1) * m0.1) < -1e-7;
                    let after = ((sample.0 - p1.0) * m1.0 + (sample.1 - p1.1) * m1.1) > 1e-7;
                    if (t <= 1e-6 && before) || (t >= 1.0 - 1e-6 && after) {
                        continue;
                    }
                } else if raw_t < 0.0 || raw_t > 1.0 {
                    continue;
                }
            }

            let center = if use_hermite {
                research_hermite_position(p0, p1, m0, m1, t)
            } else {
                (research_lerp(x0, x1, t), research_lerp(y0, y1, t))
            };
            let cx = research_stable_subpixel(center.0);
            let cy = research_stable_subpixel(center.1);
            let radius = research_lerp(from.radius, to.radius, t).max(0.5);
            let roundness = research_lerp(from.roundness, to.roundness, t).clamp(0.15, 1.0);
            let mut bax = research_stable_subpixel(research_lerp(ax0, ax1, t));
            let mut bay = research_stable_subpixel(research_lerp(ay0, ay1, t));
            let axis_length = bax.hypot(bay);
            if axis_length > 1e-9 {
                bax /= axis_length;
                bay /= axis_length;
            } else {
                bax = ax0;
                bay = ay0;
            }

            let path = if cap {
                let angle = if preset.follow_trajectory {
                    from.angle_rad - preset.angle_deg.to_radians()
                } else {
                    from.angle_rad
                };
                (angle.cos(), angle.sin())
            } else if use_hermite {
                research_hermite_derivatives(p0, p1, m0, m1, t).0
            } else {
                (sx, sy)
            };
            let path_length = path.0.hypot(path.1);
            let inverse_length = if path_length > 1e-9 {
                1.0 / path_length
            } else {
                1.0
            };
            let pc = research_stable_subpixel(path.0 * inverse_length);
            let ps = research_stable_subpixel(path.1 * inverse_length);
            let offset_cos = pc * bax + ps * bay;
            let offset_sin = pc * bay - ps * bax;
            let cross_radius = (radius
                * (offset_sin * offset_sin + roundness * roundness * offset_cos * offset_cos)
                    .sqrt())
            .max(0.5);
            let along_radius = (radius
                * (offset_cos * offset_cos + roundness * roundness * offset_sin * offset_sin)
                    .sqrt())
            .max(0.5);
            let dx = sample.0 - cx;
            let dy = sample.1 - cy;
            let along_norm = research_stable_subpixel((dx * pc + dy * ps) / along_radius);
            let across_norm = research_stable_subpixel((-dx * ps + dy * pc) / cross_radius);
            let brush_along_norm = (dx * bax + dy * bay) / radius;
            let brush_across_norm = (-dx * bay + dy * bax) / (radius * roundness).max(0.5);
            let norm_d2 = if cap {
                along_norm * along_norm + across_norm * across_norm
            } else {
                across_norm * across_norm
            };
            if norm_d2 >= 1.0 {
                continue;
            }
            let norm_dist = norm_d2.sqrt();
            let falloff = if norm_dist <= 0.85 {
                1.0
            } else if norm_dist >= 1.0 {
                0.0
            } else {
                let edge = (norm_dist - 0.85) / 0.15;
                1.0 - edge * edge * (3.0 - 2.0 * edge)
            };
            if falloff <= 0.0 {
                continue;
            }
            let hardness = research_lerp(from.hardness, to.hardness, t);
            let tip_factor = if let Some(ref shape) = tip_shape {
                if *shape != TipShapeId::Round {
                    TipShapeEngine::sample_tip(
                        Some(shape),
                        brush_along_norm,
                        brush_across_norm,
                        hardness,
                    )
                } else {
                    1.0
                }
            } else {
                1.0
            };
            if tip_factor <= 0.0 {
                continue;
            }
            let surface_mask = falloff * tip_factor;

            let distance = research_lerp(from_distance, to_distance, t).max(0.0);
            let paint_load = research_paint_load_factor(distance, preset.size_px, depletion);
            let texture_id = if t < 0.5 {
                from.texture_id.as_str()
            } else {
                to.texture_id.as_str()
            };
            let texture_strength =
                research_lerp(from.texture_strength, to.texture_strength, t).clamp(0.0, 1.0);
            let grain =
                TextureEngine::sample_paper_grain(sample.0, sample.1, texture_id, texture_strength);
            let ratio = (radius / 3.0).clamp(3.0, 14.0);
            let rounded = (ratio.round() as i32).clamp(3, 14) as f64;
            let lower = ratio.floor().clamp(3.0, 13.0);
            let upper = (lower + 1.0).min(14.0);
            let blend = (ratio - lower).clamp(0.0, 1.0);
            let base_dome = 1.0 - norm_d2;
            let height_from_relief = |relief: f64| {
                ((base_dome + relief).max(0.0)
                    * impasto
                    * surface_mask
                    * paint_load
                    * relief_retention
                    * (0.85 + 0.15 * grain)) as f32 as f64
            };

            let (rounded_relief, rounded_derivative) = research_bristle_relief_and_derivative(
                across_norm,
                distance,
                rounded,
                viscosity,
                grooves,
            );
            let (continuous_relief, continuous_derivative) = research_bristle_relief_and_derivative(
                across_norm,
                distance,
                ratio,
                viscosity,
                grooves,
            );
            let (lower_relief, lower_derivative) = research_bristle_relief_and_derivative(
                across_norm,
                distance,
                lower,
                viscosity,
                grooves,
            );
            let (upper_relief, upper_derivative) = research_bristle_relief_and_derivative(
                across_norm,
                distance,
                upper,
                viscosity,
                grooves,
            );
            let crossfade_relief = research_lerp(lower_relief, upper_relief, blend);
            let crossfade_derivative = research_lerp(lower_derivative, upper_derivative, blend);
            let rounded_h = height_from_relief(rounded_relief);
            let continuous_h = height_from_relief(continuous_relief);
            let crossfade_h = height_from_relief(crossfade_relief);

            let rounded_slope =
                research_bristle_slope_term(across_norm, distance, rounded, viscosity);
            let candidate_heights = [rounded_h, rounded_h, continuous_h, crossfade_h];
            let candidate_reliefs = [
                rounded_relief,
                rounded_relief,
                continuous_relief,
                crossfade_relief,
            ];
            let candidate_relief_derivatives = [
                rounded_derivative,
                rounded_derivative,
                continuous_derivative,
                crossfade_derivative,
            ];

            let opacity = research_lerp(from.opacity, to.opacity, t).clamp(0.0, 1.0);
            let stroke_alpha =
                (opacity * falloff * tip_factor * paint_load * grain).clamp(0.0, 1.0);
            let falloff_derivative_norm = if norm_dist > 0.85 && norm_dist < 1.0 {
                let edge = (norm_dist - 0.85) / 0.15;
                -6.0 * edge * (1.0 - edge) / 0.15
            } else {
                0.0
            };
            let inverse_norm_dist = if norm_dist > 1e-9 {
                1.0 / norm_dist
            } else {
                0.0
            };
            let falloff_derivative_across =
                falloff_derivative_norm * across_norm * inverse_norm_dist;
            let falloff_derivative_along = if cap {
                falloff_derivative_norm * along_norm * inverse_norm_dist
            } else {
                0.0
            };
            let pixel_index = py as usize * CANVAS + px as usize;

            for candidate_index in 0..4 {
                let height = candidate_heights[candidate_index];
                if height <= 0.002 {
                    continue;
                }
                let (slope_across, slope_along) = if candidate_index == 0 {
                    let groove_slope =
                        rounded_slope * grooves * groove_retention * 0.25 * surface_mask
                            / cross_radius;
                    (
                        -2.0 * across_norm * impasto * tip_factor / cross_radius + groove_slope,
                        if cap {
                            -2.0 * along_norm * impasto * tip_factor / along_radius
                        } else {
                            0.0
                        },
                    )
                } else {
                    let raw_surface = 1.0 - norm_d2 + candidate_reliefs[candidate_index];
                    let derivative_scale = impasto * relief_retention;
                    let surface_positive = raw_surface > 0.0;
                    let across_derivative = if surface_positive {
                        derivative_scale
                            * ((-2.0 * across_norm + candidate_relief_derivatives[candidate_index])
                                * falloff
                                + raw_surface * falloff_derivative_across)
                            / cross_radius
                    } else {
                        0.0
                    };
                    let along_derivative = if cap && surface_positive {
                        derivative_scale
                            * (-2.0 * along_norm * falloff + raw_surface * falloff_derivative_along)
                            / along_radius
                    } else {
                        0.0
                    };
                    (across_derivative, along_derivative)
                };
                let norm_world_x = slope_along * pc - slope_across * ps;
                let norm_world_y = slope_along * ps + slope_across * pc;
                let inverse_normal_length =
                    1.0 / (norm_world_x * norm_world_x + norm_world_y * norm_world_y + 1.0).sqrt();
                let nx = norm_world_x * inverse_normal_length;
                let ny = norm_world_y * inverse_normal_length;
                let nz = inverse_normal_length;
                let n_dot_l = (nx * light.0 + ny * light.1 + nz * light.2).max(0.0);
                let diffuse = 0.55 + 0.45 * n_dot_l;
                let n_dot_h = (nx * half.0 + ny * half.1 + nz * half.2).max(0.0);
                let specular_term = n_dot_h.powi(16) * specular * 0.65;
                let shade = (diffuse + specular_term) as f32;

                let surface = &mut candidates[candidate_index];
                if height > surface.height[pixel_index] as f64 {
                    surface.height[pixel_index] = height as f32;
                    surface.shade[pixel_index] = shade;
                    surface.normal_x[pixel_index] = nx as f32;
                    surface.normal_y[pixel_index] = ny as f32;
                    surface.normal_z[pixel_index] = nz as f32;
                }
                let fused_alpha = (surface.opacity[pixel_index] as f64 / 255.0).max(stroke_alpha);
                surface.opacity[pixel_index] =
                    (fused_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

struct BundleMapMetrics {
    reference_support: usize,
    candidate_support: usize,
    support_mismatch: usize,
    changed_pixels: usize,
    mae: f64,
    rmse: f64,
    max_abs: f64,
    reference_max_adjacent_step: f64,
    reference_p95_adjacent_step: f64,
    max_adjacent_step: f64,
    p95_adjacent_step: f64,
    reference_edges_over_005: usize,
    reference_edges_over_010: usize,
    edges_over_005: usize,
    edges_over_010: usize,
}

fn bundle_map_metrics(reference: &[f32], candidate: &[f32]) -> BundleMapMetrics {
    let mut reference_support = 0usize;
    let mut candidate_support = 0usize;
    let mut support_mismatch = 0usize;
    let mut changed_pixels = 0usize;
    let mut abs_sum = 0.0f64;
    let mut square_sum = 0.0f64;
    let mut max_abs = 0.0f64;
    let mut active_samples = 0usize;
    for (r, c) in reference.iter().zip(candidate) {
        let r_active = *r > 0.002;
        let c_active = *c > 0.002;
        if r_active {
            reference_support += 1;
        }
        if c_active {
            candidate_support += 1;
        }
        if r_active != c_active {
            support_mismatch += 1;
        }
        let delta = (*r as f64 - *c as f64).abs();
        if delta > 1e-6 {
            changed_pixels += 1;
        }
        if r_active || c_active {
            active_samples += 1;
            abs_sum += delta;
            square_sum += delta * delta;
            max_abs = max_abs.max(delta);
        }
    }

    let mut reference_adjacent = Vec::with_capacity(CANVAS * CANVAS * 2);
    let mut candidate_adjacent = Vec::with_capacity(CANVAS * CANVAS * 2);
    for y in 0..CANVAS {
        for x in 0..CANVAS {
            let index = y * CANVAS + x;
            for neighbor in [
                (x + 1 < CANVAS).then_some(index + 1),
                (y + 1 < CANVAS).then_some(index + CANVAS),
            ]
            .into_iter()
            .flatten()
            {
                let support = reference[index]
                    .max(reference[neighbor])
                    .max(candidate[index])
                    .max(candidate[neighbor]);
                if support > 0.002 {
                    reference_adjacent.push((reference[index] - reference[neighbor]).abs());
                    candidate_adjacent.push((candidate[index] - candidate[neighbor]).abs());
                }
            }
        }
    }
    reference_adjacent.sort_by(f32::total_cmp);
    candidate_adjacent.sort_by(f32::total_cmp);
    let p95 = |values: &[f32]| {
        let index = ((values.len().saturating_sub(1)) as f64 * 0.95).round() as usize;
        values.get(index).copied().unwrap_or(0.0) as f64
    };

    BundleMapMetrics {
        reference_support,
        candidate_support,
        support_mismatch,
        changed_pixels,
        mae: abs_sum / active_samples.max(1) as f64,
        rmse: (square_sum / active_samples.max(1) as f64).sqrt(),
        max_abs,
        reference_max_adjacent_step: reference_adjacent.last().copied().unwrap_or(0.0) as f64,
        reference_p95_adjacent_step: p95(&reference_adjacent),
        max_adjacent_step: candidate_adjacent.last().copied().unwrap_or(0.0) as f64,
        p95_adjacent_step: p95(&candidate_adjacent),
        reference_edges_over_005: reference_adjacent.iter().filter(|v| **v > 0.05).count(),
        reference_edges_over_010: reference_adjacent.iter().filter(|v| **v > 0.10).count(),
        edges_over_005: candidate_adjacent.iter().filter(|v| **v > 0.05).count(),
        edges_over_010: candidate_adjacent.iter().filter(|v| **v > 0.10).count(),
    }
}

fn run_bristle_derivative_audit() {
    let mut comparisons = 0usize;
    let mut absolute_sum = 0.0f64;
    let mut max_error = 0.0f64;
    let epsilon = 1e-5;
    for bundle_count in [3.0, 3.5, 4.0, 5.5, 6.0, 7.5, 9.0, 11.5, 14.0] {
        for across_norm in [-0.95, -0.75, -0.50, -0.25, 0.0, 0.25, 0.50, 0.75, 0.95] {
            for distance in [0.0, 64.0, 256.0, 512.0] {
                for viscosity in [0.35, 0.75, 1.0] {
                    let (_, analytic) = research_bristle_relief_and_derivative(
                        across_norm,
                        distance,
                        bundle_count,
                        viscosity,
                        0.55,
                    );
                    let upper = research_bristle_relief(
                        across_norm + epsilon,
                        distance,
                        bundle_count,
                        viscosity,
                        0.55,
                    );
                    let lower = research_bristle_relief(
                        across_norm - epsilon,
                        distance,
                        bundle_count,
                        viscosity,
                        0.55,
                    );
                    let numerical = (upper - lower) / (2.0 * epsilon);
                    let error = (analytic - numerical).abs();
                    absolute_sum += error;
                    max_error = max_error.max(error);
                    comparisons += 1;
                }
            }
        }
    }
    let mean_error = absolute_sum / comparisons as f64;
    println!(
        "  bristle analytic derivative audit: {comparisons} central-difference comparisons; MAE={mean_error:.10}; MAX={max_error:.10}"
    );
    assert!(
        max_error < 1e-5,
        "analytic bristle derivative failed central-difference audit: max={max_error}"
    );
}

fn research_bundle_height_gradient(
    across_norm: f64,
    along_norm: f64,
    endpoint_cap: bool,
    stroke_distance_px: f64,
    bundle_count: f64,
    viscosity: f64,
    grooves: f64,
    impasto: f64,
) -> (f64, f64, f64, f64) {
    let norm_d2 = if endpoint_cap {
        across_norm * across_norm + along_norm * along_norm
    } else {
        across_norm * across_norm
    };
    let norm_dist = norm_d2.sqrt();
    let (falloff, falloff_derivative_norm) = if norm_dist <= 0.85 {
        (1.0, 0.0)
    } else if norm_dist >= 1.0 {
        (0.0, 0.0)
    } else {
        let edge = (norm_dist - 0.85) / 0.15;
        (
            1.0 - edge * edge * (3.0 - 2.0 * edge),
            -6.0 * edge * (1.0 - edge) / 0.15,
        )
    };
    let (relief, relief_derivative) = research_bristle_relief_and_derivative(
        across_norm,
        stroke_distance_px,
        bundle_count,
        viscosity,
        grooves,
    );
    let raw_surface = 1.0 - norm_d2 + relief;
    if raw_surface <= 0.0 || falloff <= 0.0 {
        return (0.0, 0.0, 0.0, raw_surface);
    }

    let scale = impasto * (0.80 + 0.20 * viscosity);
    let inverse_norm_dist = if norm_dist > 1e-9 {
        1.0 / norm_dist
    } else {
        0.0
    };
    let falloff_dx = falloff_derivative_norm * across_norm * inverse_norm_dist;
    let falloff_dy = if endpoint_cap {
        falloff_derivative_norm * along_norm * inverse_norm_dist
    } else {
        0.0
    };
    let surface_dx =
        scale * ((-2.0 * across_norm + relief_derivative) * falloff + raw_surface * falloff_dx);
    let surface_dy = if endpoint_cap {
        scale * (-2.0 * along_norm * falloff + raw_surface * falloff_dy)
    } else {
        0.0
    };
    (
        raw_surface * scale * falloff,
        surface_dx,
        surface_dy,
        raw_surface,
    )
}

fn run_bundle_height_gradient_audit() {
    let mut comparisons = 0usize;
    let mut absolute_sum = 0.0f64;
    let mut max_error = 0.0f64;
    let epsilon = 1e-5;
    for endpoint_cap in [false, true] {
        for bundle_count in [3.5, 5.5, 6.25, 9.0, 13.5] {
            for across_norm in [-0.90, -0.75, -0.60, -0.30, 0.30, 0.60, 0.75, 0.90] {
                for along_norm in [-0.50, -0.25, 0.25, 0.50] {
                    for distance in [16.0, 120.0, 300.0] {
                        for viscosity in [0.35, 0.75] {
                            let args =
                                (endpoint_cap, distance, bundle_count, viscosity, 0.55, 0.65);
                            let (height, analytic_dx, analytic_dy, raw) =
                                research_bundle_height_gradient(
                                    across_norm,
                                    along_norm,
                                    args.0,
                                    args.1,
                                    args.2,
                                    args.3,
                                    args.4,
                                    args.5,
                                );
                            if raw <= 0.05 || height <= 0.0 {
                                continue;
                            }
                            let norm_dist = if endpoint_cap {
                                (across_norm * across_norm + along_norm * along_norm).sqrt()
                            } else {
                                across_norm.abs()
                            };
                            if (norm_dist - 0.85).abs() < epsilon * 4.0
                                || (norm_dist - 1.0).abs() < epsilon * 4.0
                            {
                                continue;
                            }

                            let x_plus = research_bundle_height_gradient(
                                across_norm + epsilon,
                                along_norm,
                                args.0,
                                args.1,
                                args.2,
                                args.3,
                                args.4,
                                args.5,
                            )
                            .0;
                            let x_minus = research_bundle_height_gradient(
                                across_norm - epsilon,
                                along_norm,
                                args.0,
                                args.1,
                                args.2,
                                args.3,
                                args.4,
                                args.5,
                            )
                            .0;
                            let numerical_dx = (x_plus - x_minus) / (2.0 * epsilon);
                            let error_x = (analytic_dx - numerical_dx).abs();
                            absolute_sum += error_x;
                            max_error = max_error.max(error_x);
                            comparisons += 1;

                            if endpoint_cap {
                                let y_plus = research_bundle_height_gradient(
                                    across_norm,
                                    along_norm + epsilon,
                                    args.0,
                                    args.1,
                                    args.2,
                                    args.3,
                                    args.4,
                                    args.5,
                                )
                                .0;
                                let y_minus = research_bundle_height_gradient(
                                    across_norm,
                                    along_norm - epsilon,
                                    args.0,
                                    args.1,
                                    args.2,
                                    args.3,
                                    args.4,
                                    args.5,
                                )
                                .0;
                                let numerical_dy = (y_plus - y_minus) / (2.0 * epsilon);
                                let error_y = (analytic_dy - numerical_dy).abs();
                                absolute_sum += error_y;
                                max_error = max_error.max(error_y);
                                comparisons += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    let mean_error = absolute_sum / comparisons.max(1) as f64;
    println!(
        "  complete normalized-height gradient audit: {comparisons} central-difference comparisons; MAE={mean_error:.10}; MAX={max_error:.10}"
    );
    assert!(
        max_error < 1e-5,
        "complete height gradient failed central-difference audit: max={max_error}"
    );
}

fn run_swept_axial_gradient_stability_audit(presets: &BrushPresetEngine) {
    let mut comparisons = 0usize;
    let mut adjacent_abs_sum = [[0.0f64; 3]; 5];
    let mut adjacent_max = [[0.0f64; 3]; 5];
    let epsilons = [0.16_f64, 0.08_f64, 0.04_f64, 0.02_f64, 0.01_f64, 0.005_f64];
    let curves = [
        StressCurve::TightCompoundInflections,
        StressCurve::FigureEightCrossing,
    ];
    let profiles = [
        BundlePressureProfile::CompoundPulse,
        BundlePressureProfile::SteadyHigh,
    ];

    for brush_size in [24.0, 36.0, 48.0, 72.0] {
        for curve in curves {
            for pressure_profile in profiles {
                let mut preset = presets.get_preset("flat-oil-impasto");
                preset.size_px = brush_size;
                preset.spacing_ratio = 0.08;
                preset.texture_id = "none".to_string();
                preset.texture_strength = 0.0;
                preset.wet_mix = 0.0;
                let (viscosity, grooves, impasto) = {
                    let oil = preset.oil_params.as_mut().expect("oil preset parameters");
                    oil.paint_depletion = 0.0;
                    oil.viscosity = 0.75;
                    (oil.viscosity, oil.bristle_grooves, oil.impasto_depth)
                };

                let table = stress_path_table(curve);
                let total_length = table.last().expect("axial audit path length").1;
                let minimum_size = preset.size_px * (0.30 + 0.70 * pressure_profile.minimum());
                let spacing = OilSweptStrokeRenderer::recommended_pose_spacing_px(
                    minimum_size,
                    preset.spacing_ratio,
                );
                let intervals = (total_length / spacing).ceil().max(1.0) as usize;
                let mut poses = Vec::with_capacity(intervals + 1);

                for index in 0..=intervals {
                    let distance = if index == intervals {
                        total_length
                    } else {
                        (index as f64 * spacing).min(total_length)
                    };
                    let t = curved_parameter_at_distance(&table, distance);
                    let (x, y) = stress_path_point(t, 0.0, 0.0, curve);
                    let sample = PointerSample {
                        x,
                        y,
                        pressure: pressure_profile.pressure(t),
                        tilt_x: 48.0 * (std::f64::consts::TAU * 0.80 * t).sin(),
                        tilt_y: 35.0 * (std::f64::consts::TAU * 0.60 * t).cos(),
                        timestamp_ms: distance,
                    };
                    let dabs = BrushEngine::build_dabs_for_sample(
                        &sample,
                        stress_path_tangent(t, curve),
                        &preset,
                        ColorRGBA::new(212, 112, 42, 255),
                        CANVAS as f64,
                        CANVAS as f64,
                        SymmetryMode::None,
                        None,
                    );
                    assert_eq!(dabs.len(), 1);
                    poses.push(dabs.into_iter().next().expect("one audit dab"));
                }

                let segment_indices = [
                    (intervals / 5).clamp(1, intervals - 1),
                    (intervals / 2).clamp(1, intervals - 1),
                    ((intervals * 4) / 5).clamp(1, intervals - 1),
                ];
                for segment_index in segment_indices {
                    let from = &poses[segment_index - 1];
                    let to = &poses[segment_index];
                    let sx = to.x - from.x;
                    let sy = to.y - from.y;
                    let segment_length = sx.hypot(sy);
                    if segment_length <= 1e-6 {
                        continue;
                    }
                    let p0 = (from.x, from.y);
                    let p1 = (to.x, to.y);
                    let (m0, m1) = if preset.follow_trajectory {
                        let base = preset.angle_deg.to_radians();
                        let a0 = from.angle_rad - base;
                        let a1 = to.angle_rad - base;
                        (
                            (a0.cos() * segment_length, a0.sin() * segment_length),
                            (a1.cos() * segment_length, a1.sin() * segment_length),
                        )
                    } else {
                        ((sx, sy), (sx, sy))
                    };
                    let t = 0.5;
                    let center = if preset.follow_trajectory {
                        research_hermite_position(p0, p1, m0, m1, t)
                    } else {
                        (
                            research_lerp(from.x, to.x, t),
                            research_lerp(from.y, to.y, t),
                        )
                    };
                    let path = if preset.follow_trajectory {
                        research_hermite_derivatives(p0, p1, m0, m1, t).0
                    } else {
                        (sx, sy)
                    };
                    let inverse_path = 1.0 / path.0.hypot(path.1).max(1e-9);
                    let pc = research_stable_subpixel(path.0 * inverse_path);
                    let ps = research_stable_subpixel(path.1 * inverse_path);
                    let radius = research_lerp(from.radius, to.radius, t).max(0.5);
                    let roundness = research_lerp(from.roundness, to.roundness, t).clamp(0.15, 1.0);
                    let mut bax = research_stable_subpixel(research_lerp(
                        from.angle_rad.cos(),
                        to.angle_rad.cos(),
                        t,
                    ));
                    let mut bay = research_stable_subpixel(research_lerp(
                        from.angle_rad.sin(),
                        to.angle_rad.sin(),
                        t,
                    ));
                    let axis_length = bax.hypot(bay);
                    bax /= axis_length.max(1e-9);
                    bay /= axis_length.max(1e-9);
                    let offset_cos = pc * bax + ps * bay;
                    let offset_sin = pc * bay - ps * bax;
                    let cross_radius = (radius
                        * (offset_sin * offset_sin
                            + roundness * roundness * offset_cos * offset_cos)
                            .sqrt())
                    .max(0.5);
                    let from_distance = (segment_index - 1) as f64 * spacing;
                    let to_distance = (segment_index as f64 * spacing).min(total_length);

                    for across_norm in [-0.80, -0.50, -0.20, 0.20, 0.50, 0.80] {
                        let across_px = across_norm * cross_radius;
                        let sample = (center.0 - ps * across_px, center.1 + pc * across_px);
                        let mut gradients = [[0.0f64; 3]; 6];
                        for (epsilon_index, epsilon) in epsilons.into_iter().enumerate() {
                            let before = (sample.0 - pc * epsilon, sample.1 - ps * epsilon);
                            let after = (sample.0 + pc * epsilon, sample.1 + ps * epsilon);
                            let before_heights = research_bundle_segment_heights_at_sample(
                                before,
                                from,
                                to,
                                from_distance,
                                to_distance,
                                &preset,
                                viscosity,
                                grooves,
                                impasto,
                            );
                            let after_heights = research_bundle_segment_heights_at_sample(
                                after,
                                from,
                                to,
                                from_distance,
                                to_distance,
                                &preset,
                                viscosity,
                                grooves,
                                impasto,
                            );
                            for candidate_index in 0..3 {
                                gradients[epsilon_index][candidate_index] = (after_heights
                                    [candidate_index]
                                    - before_heights[candidate_index])
                                    / (2.0 * epsilon);
                            }
                        }
                        for pair_index in 0..5 {
                            for candidate_index in 0..3 {
                                let delta = (gradients[pair_index][candidate_index]
                                    - gradients[pair_index + 1][candidate_index])
                                    .abs();
                                adjacent_abs_sum[pair_index][candidate_index] += delta;
                                adjacent_max[pair_index][candidate_index] =
                                    adjacent_max[pair_index][candidate_index].max(delta);
                            }
                        }
                        comparisons += 1;
                    }
                }
            }
        }
    }

    println!(
        "  swept axial finite-difference stability: {comparisons} stroke-position/lane samples; adjacent step comparisons in document px"
    );
    for (candidate_index, name) in ["rounded", "continuous", "crossfade"]
        .into_iter()
        .enumerate()
    {
        print!("    {name:10}");
        for pair_index in 0..5 {
            print!(
                " {:.3}->{:.3}:MAE={:.8}/MAX={:.8}",
                epsilons[pair_index],
                epsilons[pair_index + 1],
                adjacent_abs_sum[pair_index][candidate_index] / comparisons.max(1) as f64,
                adjacent_max[pair_index][candidate_index]
            );
        }
        println!();
    }
}

fn bundle_gradient_specular(presets: &BrushPresetEngine) -> f64 {
    let preset = presets.get_preset("flat-oil-impasto");
    preset
        .oil_params
        .as_ref()
        .map(|parameters| parameters.specular_brilliance)
        .unwrap_or(0.45)
        .clamp(0.0, 1.0)
}

fn build_bundle_gradient_estimator_atlas(images: &[Vec<[u8; 4]>]) -> Vec<[u8; 4]> {
    assert_eq!(images.len(), 9);
    let width = CANVAS * 3;
    let mut atlas = vec![[24, 24, 24, 255]; width * width];
    for cell in 0..9 {
        let offset_x = (cell % 3) * CANVAS;
        let offset_y = (cell / 3) * CANVAS;
        for y in 0..CANVAS {
            for x in 0..CANVAS {
                atlas[(offset_y + y) * width + offset_x + x] = images[cell][y * CANVAS + x];
            }
        }
    }
    atlas
}

fn run_bundle_gradient_resolution_study(presets: &BrushPresetEngine) -> std::io::Result<()> {
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_bundle_gradient_resolution.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "curve,pressure_profile,brush_size_px,poses,height_variant,estimator,sample_pitch_doc_px,normal_mean_angle_vs_native_deg,normal_max_angle_vs_native_deg,shade_mae_vs_native,rgb_mae_vs_native,rgb_max_vs_native,rgb_mae_vs_engine,normal_neighbor_pairs,normal_neighbor_mean_angle_deg,normal_neighbor_p95_angle_deg,normal_neighbor_max_angle_deg"
    )?;

    let scenarios = [
        (
            12.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
        ),
        (12.0, StressCurve::FigureEightCrossing, "figure_eight"),
        (
            36.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
        ),
        (36.0, StressCurve::FigureEightCrossing, "figure_eight"),
        (
            72.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
        ),
        (72.0, StressCurve::FigureEightCrossing, "figure_eight"),
    ];
    let pressure_profile = BundlePressureProfile::CompoundPulse;
    let specular = bundle_gradient_specular(presets);
    let base_grid = make_prepainted_base();
    let height_variants = [(1usize, "rounded"), (2, "continuous"), (3, "crossfade")];
    let sample_factors = [1usize, 2, 4];
    let mut angle_sum = [[[0.0f64; 3]; 3]; 3];
    let mut shade_sum = [[[0.0f64; 3]; 3]; 3];
    let mut rgb_sum = [[[0.0f64; 3]; 3]; 3];
    let mut roughness_mean_sum = [[[0.0f64; 3]; 3]; 3];
    let mut roughness_p95_sum = [[[0.0f64; 3]; 3]; 3];
    let mut metric_count = [[[0usize; 3]; 3]; 3];
    let mut case_count = 0usize;

    println!("BUNDLE GRADIENT RESOLUTION SENSITIVITY");
    println!("  1x is the native document grid; 2x and 4x cells are area-averaged then bilinearly reconstructed");
    for (brush_size, curve, curve_label) in scenarios {
        let case = render_bundle_fullstroke_case(presets, brush_size, curve, pressure_profile);
        for (height_variant_index, (height_index, height_label)) in
            height_variants.into_iter().enumerate()
        {
            for (estimator_index, estimator) in BundleGradientEstimator::ALL.into_iter().enumerate()
            {
                let mut native_surface = case.candidates[height_index].clone();
                recompute_bundle_surface_with_estimator(&mut native_surface, estimator, specular);
                let native_image = render_bundle_surface_image(&native_surface, &base_grid);

                for (factor_index, factor) in sample_factors.into_iter().enumerate() {
                    let mut candidate_surface = case.candidates[height_index].clone();
                    recompute_bundle_surface_from_regridded_height(
                        &mut candidate_surface,
                        factor,
                        estimator,
                        specular,
                    );
                    let candidate_image =
                        render_bundle_surface_image(&candidate_surface, &base_grid);
                    let metrics = bundle_render_metrics(
                        &native_image,
                        &native_surface.height,
                        &candidate_image,
                        &native_image,
                        &candidate_surface,
                        &native_surface,
                    );
                    if factor == 1 {
                        assert_eq!(
                            candidate_image, native_image,
                            "native gradient regrid must be an exact identity"
                        );
                    }
                    let roughness = bundle_normal_roughness(&candidate_surface);

                    writeln!(
                        writer,
                        "{curve_label},{},{brush_size:.2},{},{height_label},{},{factor},{:.6},{:.6},{:.9},{:.6},{},{:.6},{},{:.6},{:.6},{:.6}",
                        pressure_profile.label(),
                        case.pose_count,
                        estimator.label(),
                        metrics.normal_mean_angle_deg,
                        metrics.normal_max_angle_deg,
                        metrics.shade_mae,
                        metrics.mae_rgb,
                        metrics.max_channel_error,
                        bundle_render_metrics(
                            &case.baseline_image,
                            &case.baseline,
                            &candidate_image,
                            &case.baseline_image,
                            &candidate_surface,
                            &candidate_surface,
                        )
                        .mae_rgb,
                        roughness.pairs,
                        roughness.mean_angle_deg,
                        roughness.p95_angle_deg,
                        roughness.max_angle_deg
                    )?;

                    angle_sum[height_variant_index][estimator_index][factor_index] +=
                        metrics.normal_mean_angle_deg;
                    shade_sum[height_variant_index][estimator_index][factor_index] +=
                        metrics.shade_mae;
                    rgb_sum[height_variant_index][estimator_index][factor_index] += metrics.mae_rgb;
                    roughness_mean_sum[height_variant_index][estimator_index][factor_index] +=
                        roughness.mean_angle_deg;
                    roughness_p95_sum[height_variant_index][estimator_index][factor_index] +=
                        roughness.p95_angle_deg;
                    metric_count[height_variant_index][estimator_index][factor_index] += 1;
                }
            }
        }
        case_count += 1;
    }
    writer.flush()?;

    println!(
        "  complete cases={case_count}; rows={}; CSV={}",
        case_count * 3 * 3 * 3,
        output_path.display()
    );
    for (height_variant_index, (_, height_label)) in height_variants.into_iter().enumerate() {
        for (estimator_index, estimator) in BundleGradientEstimator::ALL.into_iter().enumerate() {
            print!("  {height_label:10} {:14}", estimator.label());
            for factor_index in 0..sample_factors.len() {
                let count =
                    metric_count[height_variant_index][estimator_index][factor_index].max(1) as f64;
                print!(
                    " {}px angle={:.3}deg shade={:.5} RGB={:.3} rough={:.3}/{:.3}deg",
                    sample_factors[factor_index],
                    angle_sum[height_variant_index][estimator_index][factor_index] / count,
                    shade_sum[height_variant_index][estimator_index][factor_index] / count,
                    rgb_sum[height_variant_index][estimator_index][factor_index] / count,
                    roughness_mean_sum[height_variant_index][estimator_index][factor_index] / count,
                    roughness_p95_sum[height_variant_index][estimator_index][factor_index] / count
                );
            }
            println!();
        }
    }
    Ok(())
}

fn run_bundle_gradient_pose_density_study(presets: &BrushPresetEngine) -> std::io::Result<()> {
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_bundle_gradient_pose_density.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "curve,pressure_profile,brush_size_px,pose_spacing_ratio,poses,mean_pose_spacing_px,height_variant,estimator,coverage_mae_vs_nominal,coverage_rmse_vs_nominal,coverage_max_vs_nominal,coverage_support_mismatch,normal_mean_angle_vs_nominal_deg,normal_max_angle_vs_nominal_deg,shade_mae_vs_nominal,rgb_mae_vs_nominal,rgb_max_vs_nominal,normal_neighbor_pairs,normal_neighbor_mean_angle_deg,normal_neighbor_p95_angle_deg,normal_neighbor_max_angle_deg"
    )?;

    let scenarios = [
        (
            12.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            36.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::SteadyLow,
        ),
        (
            36.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            36.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            72.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            72.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::SteadyHigh,
        ),
    ];
    let spacing_ratios = [0.04f64, 0.08, 0.16];
    let specular = bundle_gradient_specular(presets);
    let base_grid = make_prepainted_base();
    let height_variants = [(1usize, "rounded"), (2, "continuous"), (3, "crossfade")];
    let mut angle_sum = [[0.0f64; 3]; 3];
    let mut coverage_sum = [0.0f64; 3];
    let mut coverage_count = [0usize; 3];
    let mut rgb_sum = [[0.0f64; 3]; 3];
    let mut roughness_mean_sum = [[0.0f64; 3]; 3];
    let mut roughness_p95_sum = [[0.0f64; 3]; 3];
    let mut metric_count = [[0usize; 3]; 3];
    let mut scenario_count = 0usize;

    println!("BUNDLE GRADIENT SENSITIVITY TO REAL STROKE POSE DENSITY");
    println!("  spacing_ratio 0.04 / 0.08 / 0.16 changes actual BrushEngine dab sequences");
    for (brush_size, curve, curve_label, pressure_profile) in scenarios {
        let nominal = render_bundle_fullstroke_case_with_spacing(
            presets,
            brush_size,
            curve,
            pressure_profile,
            0.08,
        );
        let mut reference_surfaces = Vec::with_capacity(9);
        let mut reference_images = Vec::with_capacity(9);
        for (height_index, _) in height_variants {
            for estimator in BundleGradientEstimator::ALL {
                let mut surface = nominal.candidates[height_index].clone();
                recompute_bundle_surface_with_estimator(&mut surface, estimator, specular);
                reference_images.push(render_bundle_surface_image(&surface, &base_grid));
                reference_surfaces.push(surface);
            }
        }

        for (spacing_index, spacing_ratio) in spacing_ratios.into_iter().enumerate() {
            let case = if (spacing_ratio - 0.08).abs() < 1e-9 {
                nominal.clone()
            } else {
                render_bundle_fullstroke_case_with_spacing(
                    presets,
                    brush_size,
                    curve,
                    pressure_profile,
                    spacing_ratio,
                )
            };
            let mean_pose_spacing =
                case.path_length / case.pose_count.saturating_sub(1).max(1) as f64;
            for (height_variant_index, (height_index, height_label)) in
                height_variants.into_iter().enumerate()
            {
                let coverage_metrics = bundle_map_metrics(
                    &nominal.candidates[height_index].height,
                    &case.candidates[height_index].height,
                );
                coverage_sum[spacing_index] += coverage_metrics.mae;
                coverage_count[spacing_index] += 1;
                for (estimator_index, estimator) in
                    BundleGradientEstimator::ALL.into_iter().enumerate()
                {
                    let reference_index =
                        height_variant_index * BundleGradientEstimator::ALL.len() + estimator_index;
                    let mut candidate_surface = case.candidates[height_index].clone();
                    recompute_bundle_surface_with_estimator(
                        &mut candidate_surface,
                        estimator,
                        specular,
                    );
                    let candidate_image =
                        render_bundle_surface_image(&candidate_surface, &base_grid);
                    let metrics = bundle_render_metrics(
                        &reference_images[reference_index],
                        &nominal.candidates[height_index].height,
                        &candidate_image,
                        &reference_images[reference_index],
                        &candidate_surface,
                        &reference_surfaces[reference_index],
                    );

                    if (spacing_ratio - 0.08).abs() < 1e-9 {
                        assert_eq!(
                            candidate_image, reference_images[reference_index],
                            "nominal pose density must reproduce its own reference"
                        );
                    }
                    let roughness = bundle_normal_roughness(&candidate_surface);

                    writeln!(
                        writer,
                        "{curve_label},{},{brush_size:.2},{spacing_ratio:.3},{},{mean_pose_spacing:.6},{height_label},{},{:.9},{:.9},{:.9},{},{:.6},{:.6},{:.9},{:.6},{},{},{:.6},{:.6},{:.6}",
                        pressure_profile.label(),
                        case.pose_count,
                        estimator.label(),
                        coverage_metrics.mae,
                        coverage_metrics.rmse,
                        coverage_metrics.max_abs,
                        coverage_metrics.support_mismatch,
                        metrics.normal_mean_angle_deg,
                        metrics.normal_max_angle_deg,
                        metrics.shade_mae,
                        metrics.mae_rgb,
                        metrics.max_channel_error,
                        roughness.pairs,
                        roughness.mean_angle_deg,
                        roughness.p95_angle_deg,
                        roughness.max_angle_deg
                    )?;

                    angle_sum[spacing_index][estimator_index] += metrics.normal_mean_angle_deg;
                    rgb_sum[spacing_index][estimator_index] += metrics.mae_rgb;
                    roughness_mean_sum[spacing_index][estimator_index] += roughness.mean_angle_deg;
                    roughness_p95_sum[spacing_index][estimator_index] += roughness.p95_angle_deg;
                    metric_count[spacing_index][estimator_index] += 1;
                }
            }
        }
        scenario_count += 1;
    }
    writer.flush()?;

    println!(
        "  complete scenarios={scenario_count}; rows={}; CSV={}",
        scenario_count * 3 * 3 * 3,
        output_path.display()
    );
    for (index, ratio) in spacing_ratios.into_iter().enumerate() {
        let coverage_count = coverage_count[index].max(1) as f64;
        print!(
            "  ratio={ratio:.2} meanCoverageMAE={:.8}",
            coverage_sum[index] / coverage_count
        );
        for (estimator_index, estimator) in BundleGradientEstimator::ALL.into_iter().enumerate() {
            let count = metric_count[index][estimator_index].max(1) as f64;
            print!(
                " {} normalDelta={:.4}deg RGB={:.4} rough={:.3}/{:.3}deg",
                estimator.label(),
                angle_sum[index][estimator_index] / count,
                rgb_sum[index][estimator_index] / count,
                roughness_mean_sum[index][estimator_index] / count,
                roughness_p95_sum[index][estimator_index] / count
            );
        }
        println!();
    }
    Ok(())
}

fn run_bundle_gradient_kernel_analytic_audit() {
    const WIDTH: usize = 19;
    const ROWS: usize = 17;
    const EXPECTED_DX: f64 = 0.013;
    const EXPECTED_DY: f64 = -0.021;
    const TOLERANCE: f64 = 1e-6;
    let plane = (0..ROWS)
        .flat_map(|y| {
            (0..WIDTH).map(move |x| (0.37 + EXPECTED_DX * x as f64 + EXPECTED_DY * y as f64) as f32)
        })
        .collect::<Vec<_>>();
    let constant = vec![0.42f32; WIDTH * ROWS];

    println!("  analytic gradient-kernel audit (known plane + constant field):");
    for estimator in BundleGradientEstimator::ALL {
        let (dx, dy) = bundle_gradient_fields(&plane, WIDTH, ROWS, 1.0, estimator);
        let (constant_dx, constant_dy) =
            bundle_gradient_fields(&constant, WIDTH, ROWS, 1.0, estimator);
        let mut comparisons = 0usize;
        let mut absolute_sum = 0.0f64;
        let mut max_error = 0.0f64;
        let mut constant_max = 0.0f64;
        for y in 3..ROWS - 3 {
            for x in 3..WIDTH - 3 {
                let index = y * WIDTH + x;
                for (actual, expected) in [
                    (dx[index] as f64, EXPECTED_DX),
                    (dy[index] as f64, EXPECTED_DY),
                ] {
                    let error = (actual - expected).abs();
                    absolute_sum += error;
                    max_error = max_error.max(error);
                    comparisons += 1;
                }
            }
        }
        for index in 0..constant.len() {
            constant_max = constant_max
                .max((constant_dx[index] as f64).abs())
                .max((constant_dy[index] as f64).abs());
        }
        let mae = absolute_sum / comparisons.max(1) as f64;
        println!(
            "    {:14} plane comparisons={} MAE={:.10} MAX={:.10}; constant MAX={:.10}",
            estimator.label(),
            comparisons,
            mae,
            max_error,
            constant_max
        );
        assert!(
            max_error < TOLERANCE && constant_max < TOLERANCE,
            "{} gradient kernel failed analytic audit: plane MAX={}, constant MAX={}",
            estimator.label(),
            max_error,
            constant_max
        );
    }
}

fn gradient_cost_summary(samples_ms: &mut [f64]) -> (f64, f64, f64) {
    samples_ms.sort_by(f64::total_cmp);
    let median = samples_ms[samples_ms.len() / 2];
    let p95_index = ((samples_ms.len() as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(samples_ms.len() - 1);
    let p95 = samples_ms[p95_index];
    let mean = samples_ms.iter().sum::<f64>() / samples_ms.len() as f64;
    (median, p95, mean)
}

fn benchmark_bundle_gradient_estimator(
    surface: &mut BundleSurfaceCandidate,
    estimator: BundleGradientEstimator,
    specular: f64,
    repetitions: usize,
) -> (Vec<f64>, usize) {
    let mut timings = Vec::with_capacity(repetitions);
    let mut scratch_bytes = 0usize;
    for iteration in 0..(repetitions + 3) {
        let started = Instant::now();
        let (gradient_x, gradient_y) =
            bundle_gradient_fields(&surface.height, CANVAS, CANVAS, 1.0, estimator);
        scratch_bytes =
            scratch_bytes.max((gradient_x.capacity() + gradient_y.capacity()) * size_of::<f32>());
        apply_bundle_gradient_fields(surface, &gradient_x, &gradient_y, specular);
        // Expose every output plane so Release optimization cannot discard unobserved pixels.
        black_box(surface.normal_x.as_slice());
        black_box(surface.normal_y.as_slice());
        black_box(surface.normal_z.as_slice());
        black_box(surface.shade.as_slice());
        drop(gradient_x);
        drop(gradient_y);
        if iteration >= 3 {
            timings.push(started.elapsed().as_secs_f64() * 1000.0);
        }
    }
    (timings, scratch_bytes)
}

fn run_bundle_gradient_blend_matrix(presets: &BrushPresetEngine) -> std::io::Result<()> {
    run_bundle_gradient_blend_weight_equivalence_audit();
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_gradient_blend_selection.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "material_case,brush_size_px,curve,pressure_profile,poses,height_variant,method,active_pixels,mean_sobel_weight,pixels_weighted_over_025_pct,pixels_weighted_over_075_pct,coverage_mae_vs_engine,coverage_max_vs_engine,coverage_support_mismatch,rgb_mae_vs_engine,rgb_max_channel_error,rgb_mae_vs_central,normal_mean_delta_vs_central_deg,normal_max_delta_vs_central_deg,shade_mae_vs_central,neighbor_mean_angle_deg,neighbor_p95_angle_deg,neighbor_max_angle_deg"
    )?;

    let base = BundleResearchMaterialConfig::baseline();
    let mut scenarios: Vec<(&'static str, BundleResearchMaterialConfig)> = Vec::new();
    scenarios.push(("baseline_round", base));
    let mut rough_bristle = base;
    rough_bristle.tip_shape_id = "rough-bristle";
    scenarios.push(("rough_bristle", rough_bristle));
    let mut high_grooves = base;
    high_grooves.grooves = 1.0;
    scenarios.push(("high_grooves", high_grooves));
    let mut high_viscosity = base;
    high_viscosity.viscosity = 1.0;
    scenarios.push(("high_viscosity", high_viscosity));
    let mut high_impasto = base;
    high_impasto.impasto = 1.0;
    scenarios.push(("high_impasto", high_impasto));
    let mut chisel = base;
    chisel.tip_shape_id = "chisel";
    scenarios.push(("chisel_tip", chisel));
    let mut canvas_texture = base;
    canvas_texture.texture_id = "canvas-weave";
    canvas_texture.texture_strength = 0.65;
    scenarios.push(("canvas_texture", canvas_texture));
    let mut depletion = base;
    depletion.depletion = 0.50;
    scenarios.push(("depletion_050", depletion));

    let strokes = [
        (
            12.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            36.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            36.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::SteadyHigh,
        ),
        (
            72.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::SteadyHigh,
        ),
    ];

    let base_grid = make_prepainted_base();
    let specular = bundle_gradient_specular(presets);
    let started = Instant::now();
    let mut stroke_count = 0usize;
    let mut row_count = 0usize;
    let mut visual_rows: Vec<Vec<Vec<[u8; 4]>>> = Vec::with_capacity(4);
    println!("FULL-STROKE FIXED AND LOCALLY ADAPTIVE CENTRAL/SOBEL BLENDS");
    println!("  eight material configurations x four complete strokes x two final fields x eight blend modes");

    for (material_label, material) in scenarios {
        for (brush_size, curve, curve_label, pressure_profile) in strokes {
            let case = render_bundle_fullstroke_case_with_config(
                presets,
                brush_size,
                curve,
                pressure_profile,
                0.08,
                material,
            );
            let control_height = bundle_map_metrics(&case.baseline, &case.candidates[0].height);
            assert!(
                control_height.mae <= 0.00002
                    && control_height.max_abs <= 0.001
                    && control_height.support_mismatch == 0,
                "blend matrix production height control failed: material={material_label}, size={brush_size}, curve={curve_label}"
            );
            assert_eq!(
                case.baseline_image,
                case.candidate_images[0],
                "blend matrix production RGB control failed: material={material_label}, size={brush_size}, curve={curve_label}"
            );
            stroke_count += 1;

            for (height_index, height_label) in [(1usize, "rounded"), (3usize, "crossfade")] {
                let source = &case.candidates[height_index];
                let (central_x, central_y) = bundle_gradient_fields(
                    &source.height,
                    CANVAS,
                    CANVAS,
                    1.0,
                    BundleGradientEstimator::Central,
                );
                let (sobel_x, sobel_y) = bundle_gradient_fields(
                    &source.height,
                    CANVAS,
                    CANVAS,
                    1.0,
                    BundleGradientEstimator::Sobel3,
                );

                let mut central_surface = source.clone();
                apply_bundle_gradient_blend(
                    &mut central_surface,
                    &central_x,
                    &central_y,
                    &sobel_x,
                    &sobel_y,
                    BundleGradientBlendMode::Fixed(0.0),
                    specular,
                );
                let central_image = render_bundle_surface_image(&central_surface, &base_grid);

                if (brush_size == 12.0 || brush_size == 36.0)
                    && curve_label == "tight_compound"
                    && height_label == "rounded"
                    && matches!(pressure_profile, BundlePressureProfile::CompoundPulse)
                    && (material_label == "baseline_round" || material_label == "rough_bristle")
                {
                    let mut sobel_surface = source.clone();
                    apply_bundle_gradient_fields(&mut sobel_surface, &sobel_x, &sobel_y, specular);
                    let sobel_image = render_bundle_surface_image(&sobel_surface, &base_grid);

                    let mut adaptive_surface = source.clone();
                    let (adaptive_x, adaptive_y, _) = bundle_gradient_blended_fields(
                        &source.height,
                        CANVAS,
                        CANVAS,
                        1.0,
                        BundleGradientBlendMode::Adaptive {
                            low_angle_deg: 2.0,
                            high_angle_deg: 8.0,
                        },
                    );
                    apply_bundle_gradient_fields(
                        &mut adaptive_surface,
                        &adaptive_x,
                        &adaptive_y,
                        specular,
                    );
                    let adaptive_image = render_bundle_surface_image(&adaptive_surface, &base_grid);
                    let hybrid_error = verify_fused_blend_equivalence(
                        source,
                        BundleGradientBlendMode::Adaptive {
                            low_angle_deg: 2.0,
                            high_angle_deg: 8.0,
                        },
                        specular,
                    );
                    assert!(hybrid_error <= 1e-6);

                    visual_rows.push(vec![
                        case.baseline_image.clone(),
                        central_image.clone(),
                        adaptive_image,
                        sobel_image,
                    ]);
                }

                for mode in BundleGradientBlendMode::ALL {
                    let mut candidate = source.clone();
                    let blend_stats = apply_bundle_gradient_blend(
                        &mut candidate,
                        &central_x,
                        &central_y,
                        &sobel_x,
                        &sobel_y,
                        mode,
                        specular,
                    );
                    if matches!(mode, BundleGradientBlendMode::Fixed(0.0)) {
                        assert_eq!(candidate.normal_x, central_surface.normal_x);
                        assert_eq!(candidate.normal_y, central_surface.normal_y);
                        assert_eq!(candidate.shade, central_surface.shade);
                    }
                    let image = render_bundle_surface_image(&candidate, &base_grid);
                    let metrics = bundle_render_metrics(
                        &case.baseline_image,
                        &case.baseline,
                        &image,
                        &central_image,
                        &candidate,
                        &central_surface,
                    );
                    let coverage = bundle_map_metrics(&case.baseline, &candidate.height);
                    let roughness = bundle_normal_roughness(&candidate);
                    let over_025_pct = blend_stats.pixels_weighted_over_025 as f64
                        / blend_stats.active_pixels.max(1) as f64
                        * 100.0;
                    let over_075_pct = blend_stats.pixels_weighted_over_075 as f64
                        / blend_stats.active_pixels.max(1) as f64
                        * 100.0;

                    writeln!(
                        writer,
                        "{material_label},{brush_size:.2},{curve_label},{},{},{height_label},{},{},{:.6},{:.4},{:.4},{:.9},{:.9},{},{:.6},{},{:.6},{:.6},{:.6},{:.9},{:.6},{:.6},{:.6}",
                        pressure_profile.label(),
                        case.pose_count,
                        mode.label(),
                        blend_stats.active_pixels,
                        blend_stats.mean_sobel_weight,
                        over_025_pct,
                        over_075_pct,
                        coverage.mae,
                        coverage.max_abs,
                        coverage.support_mismatch,
                        metrics.mae_rgb,
                        metrics.max_channel_error,
                        metrics.mae_rgb_vs_rounded_final_field,
                        metrics.normal_mean_angle_deg,
                        metrics.normal_max_angle_deg,
                        metrics.shade_mae,
                        roughness.mean_angle_deg,
                        roughness.p95_angle_deg,
                        roughness.max_angle_deg
                    )?;
                    row_count += 1;
                }
            }
        }
        println!("  {material_label:18} completed; fidelity strokes={stroke_count}");
    }
    writer.flush()?;
    if visual_rows.len() == 4 {
        let atlas_width = CANVAS * 4;
        let atlas_height = CANVAS * 4;
        let mut atlas = vec![[24, 24, 24, 255]; atlas_width * atlas_height];
        for row in 0..4 {
            for column in 0..4 {
                let image = &visual_rows[row][column];
                assert_eq!(image.len(), CANVAS * CANVAS);
                for y in 0..CANVAS {
                    for x in 0..CANVAS {
                        atlas[(row * CANVAS + y) * atlas_width + column * CANVAS + x] =
                            image[y * CANVAS + x];
                    }
                }
            }
        }
        let atlas_path = output_dir.join("oil_bristle_gradient_blend_visual_atlas_36px.bmp");
        write_bundle_bmp(&atlas_path, atlas_width, atlas_height, &atlas)?;
        println!(
            "  visual atlas: {} (rows baseline_round 12px / baseline_round 36px / rough_bristle 12px / rough_bristle 36px; columns engine / central / adaptive_2_8 / Sobel)",
            atlas_path.display()
        );
    } else {
        return Err(std::io::Error::other(format!(
            "expected 4 full-stroke visual rows, found {}",
            visual_rows.len()
        )));
    }
    println!(
        "  completed strokes={stroke_count}; rows={row_count}; elapsed={:.2}s; CSV={}",
        started.elapsed().as_secs_f64(),
        output_path.display()
    );
    Ok(())
}

#[derive(Clone, Copy)]
enum BundleGradientPipeline {
    Central,
    Sobel,
    Fixed025,
    Adaptive14,
    Adaptive28,
    TipGatedAdaptive28,
}

impl BundleGradientPipeline {
    const ALL: [Self; 6] = [
        Self::Central,
        Self::Fixed025,
        Self::Adaptive14,
        Self::Adaptive28,
        Self::TipGatedAdaptive28,
        Self::Sobel,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Central => "central",
            Self::Sobel => "sobel",
            Self::Fixed025 => "fixed_025",
            Self::Adaptive14 => "adaptive_1_4deg",
            Self::Adaptive28 => "adaptive_2_8deg",
            Self::TipGatedAdaptive28 => "tip_gated_adaptive_2_8deg",
        }
    }
}

fn bundle_gradient_pipeline_surface(
    surface: &mut BundleSurfaceCandidate,
    pipeline: BundleGradientPipeline,
    tip_shape_id: &str,
    specular: f64,
) -> usize {
    match pipeline {
        BundleGradientPipeline::Central => {
            let (dx, dy) = bundle_gradient_fields_active(
                &surface.height,
                CANVAS,
                CANVAS,
                1.0,
                BundleGradientEstimator::Central,
            );
            let bytes = (dx.capacity() + dy.capacity()) * size_of::<f32>();
            apply_bundle_gradient_fields(surface, &dx, &dy, specular);
            bytes
        }
        BundleGradientPipeline::Sobel => {
            let (dx, dy) = bundle_gradient_fields_active(
                &surface.height,
                CANVAS,
                CANVAS,
                1.0,
                BundleGradientEstimator::Sobel3,
            );
            let bytes = (dx.capacity() + dy.capacity()) * size_of::<f32>();
            apply_bundle_gradient_fields(surface, &dx, &dy, specular);
            bytes
        }
        BundleGradientPipeline::TipGatedAdaptive28 if tip_shape_id != "rough-bristle" => {
            let (dx, dy) = bundle_gradient_fields_active(
                &surface.height,
                CANVAS,
                CANVAS,
                1.0,
                BundleGradientEstimator::Central,
            );
            let bytes = (dx.capacity() + dy.capacity()) * size_of::<f32>();
            apply_bundle_gradient_fields(surface, &dx, &dy, specular);
            bytes
        }
        other => {
            let mode = match other {
                BundleGradientPipeline::Fixed025 => BundleGradientBlendMode::Fixed(0.25),
                BundleGradientPipeline::Adaptive14 => BundleGradientBlendMode::Adaptive {
                    low_angle_deg: 1.0,
                    high_angle_deg: 4.0,
                },
                BundleGradientPipeline::Adaptive28 | BundleGradientPipeline::TipGatedAdaptive28 => {
                    BundleGradientBlendMode::Adaptive {
                        low_angle_deg: 2.0,
                        high_angle_deg: 8.0,
                    }
                }
                _ => unreachable!(),
            };
            let (dx, dy, _) =
                bundle_gradient_blended_fields(&surface.height, CANVAS, CANVAS, 1.0, mode);
            let bytes = (dx.capacity() + dy.capacity()) * size_of::<f32>();
            apply_bundle_gradient_fields(surface, &dx, &dy, specular);
            bytes
        }
    }
}

fn benchmark_bundle_gradient_pipeline(
    surface: &mut BundleSurfaceCandidate,
    pipeline: BundleGradientPipeline,
    tip_shape_id: &str,
    specular: f64,
    repetitions: usize,
) -> (Vec<f64>, usize) {
    let mut timings = Vec::with_capacity(repetitions);
    let mut scratch_bytes = 0usize;
    for iteration in 0..(repetitions + 3) {
        let started = Instant::now();
        let bytes = bundle_gradient_pipeline_surface(surface, pipeline, tip_shape_id, specular);
        scratch_bytes = scratch_bytes.max(bytes);
        // Expose every output plane so Release optimization cannot discard unobserved pixels.
        black_box(surface.normal_x.as_slice());
        black_box(surface.normal_y.as_slice());
        black_box(surface.normal_z.as_slice());
        black_box(surface.shade.as_slice());
        if iteration >= 3 {
            timings.push(started.elapsed().as_secs_f64() * 1000.0);
        }
    }
    (timings, scratch_bytes)
}

fn verify_fused_blend_equivalence(
    source: &BundleSurfaceCandidate,
    mode: BundleGradientBlendMode,
    specular: f64,
) -> f64 {
    let (central_x, central_y) = bundle_gradient_fields(
        &source.height,
        CANVAS,
        CANVAS,
        1.0,
        BundleGradientEstimator::Central,
    );
    let (sobel_x, sobel_y) = bundle_gradient_fields(
        &source.height,
        CANVAS,
        CANVAS,
        1.0,
        BundleGradientEstimator::Sobel3,
    );
    let mut dual = source.clone();
    apply_bundle_gradient_blend(
        &mut dual, &central_x, &central_y, &sobel_x, &sobel_y, mode, specular,
    );
    let (fused_x, fused_y, _) =
        bundle_gradient_blended_fields(&source.height, CANVAS, CANVAS, 1.0, mode);
    let mut fused = source.clone();
    apply_bundle_gradient_fields(&mut fused, &fused_x, &fused_y, specular);

    let mut max_error = 0.0f64;
    for index in 0..source.height.len() {
        max_error = max_error
            .max((dual.normal_x[index] - fused.normal_x[index]).abs() as f64)
            .max((dual.normal_y[index] - fused.normal_y[index]).abs() as f64)
            .max((dual.normal_z[index] - fused.normal_z[index]).abs() as f64)
            .max((dual.shade[index] - fused.shade[index]).abs() as f64);
    }
    assert!(
        max_error <= 1e-6,
        "fused and dual-buffer hybrid output differ: max_error={max_error}"
    );
    max_error
}

fn run_bundle_gradient_blend_cost_matrix(presets: &BrushPresetEngine) -> std::io::Result<()> {
    run_bundle_gradient_blend_weight_equivalence_audit();
    const REPETITIONS: usize = 21;
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_gradient_blend_cost.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "material_case,brush_size_px,curve,pressure_profile,poses,height_variant,method,measured_samples,median_ms,p95_ms,mean_ms,gradient_scratch_bytes,gradient_scratch_mib,fused_vs_dual_max_normal_shade_error"
    )?;

    let base = BundleResearchMaterialConfig::baseline();
    let mut scenarios: Vec<(&'static str, BundleResearchMaterialConfig)> = Vec::new();
    scenarios.push(("baseline_round", base));
    let mut rough_bristle = base;
    rough_bristle.tip_shape_id = "rough-bristle";
    scenarios.push(("rough_bristle", rough_bristle));
    let mut high_grooves = base;
    high_grooves.grooves = 1.0;
    scenarios.push(("high_grooves", high_grooves));
    let mut high_impasto = base;
    high_impasto.impasto = 1.0;
    scenarios.push(("high_impasto", high_impasto));
    let mut canvas_texture = base;
    canvas_texture.texture_id = "canvas-weave";
    canvas_texture.texture_strength = 0.65;
    scenarios.push(("canvas_texture", canvas_texture));
    let mut depletion = base;
    depletion.depletion = 0.50;
    scenarios.push(("depletion_050", depletion));

    let strokes = [
        (
            12.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            36.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            72.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::SteadyHigh,
        ),
    ];

    let specular = bundle_gradient_specular(presets);
    let mut total_ms = [0.0f64; 6];
    let mut case_counts = [0usize; 6];
    let started = Instant::now();

    println!("FUSED GRADIENT PIPELINE COST");
    println!("  same 512x512 final field; 12 warmups + 21 timed samples per method/case; all output planes black-boxed; fused path stores only two f32 gradient planes");
    for (material_label, material) in scenarios {
        for (brush_size, curve, curve_label, pressure_profile) in strokes {
            let case = render_bundle_fullstroke_case_with_config(
                presets,
                brush_size,
                curve,
                pressure_profile,
                0.08,
                material,
            );
            let control = bundle_map_metrics(&case.baseline, &case.candidates[0].height);
            verify_active_gradient_equivalence(&case.candidates[1]);
            verify_active_gradient_equivalence(&case.candidates[3]);
            assert!(
                control.mae <= 0.00002
                    && control.max_abs <= 0.001
                    && control.support_mismatch == 0,
                "blend cost production height control failed: material={material_label}, size={brush_size}"
            );
            assert_eq!(
                case.baseline_image,
                case.candidate_images[0],
                "blend cost production RGB control failed: material={material_label}, size={brush_size}"
            );

            for (height_index, height_label) in [(1usize, "rounded"), (3usize, "crossfade")] {
                let source = &case.candidates[height_index];
                let equivalence_error = verify_fused_blend_equivalence(
                    source,
                    BundleGradientBlendMode::Adaptive {
                        low_angle_deg: 2.0,
                        high_angle_deg: 8.0,
                    },
                    specular,
                );
                let mut samples_by_method: [Vec<f64>; 6] =
                    std::array::from_fn(|_| Vec::with_capacity(REPETITIONS));
                let mut scratch_by_method = [0usize; 6];
                for block in 0..4 {
                    for offset in 0..BundleGradientPipeline::ALL.len() {
                        let method_index = (offset + block) % BundleGradientPipeline::ALL.len();
                        let pipeline = BundleGradientPipeline::ALL[method_index];
                        let repetitions = REPETITIONS / 4 + usize::from(block < REPETITIONS % 4);
                        let mut surface = source.clone();
                        let (mut times, bytes) = benchmark_bundle_gradient_pipeline(
                            &mut surface,
                            pipeline,
                            &material.tip_shape_id,
                            specular,
                            repetitions,
                        );
                        samples_by_method[method_index].append(&mut times);
                        scratch_by_method[method_index] =
                            scratch_by_method[method_index].max(bytes);
                    }
                }
                for (method_index, pipeline) in BundleGradientPipeline::ALL.into_iter().enumerate()
                {
                    let mut all_times = std::mem::take(&mut samples_by_method[method_index]);
                    let scratch_bytes = scratch_by_method[method_index];
                    assert_eq!(all_times.len(), REPETITIONS);
                    let expected_scratch = 2 * CANVAS * CANVAS * size_of::<f32>();
                    assert_eq!(
                        scratch_bytes, expected_scratch,
                        "gradient pipeline scratch accounting changed"
                    );
                    let (median, p95, mean) = gradient_cost_summary(&mut all_times);
                    writeln!(
                        writer,
                        "{material_label},{brush_size:.2},{curve_label},{},{},{height_label},{},{REPETITIONS},{median:.6},{p95:.6},{mean:.6},{scratch_bytes},{:.6},{equivalence_error:.9}",
                        pressure_profile.label(), case.pose_count, pipeline.label(),
                        scratch_bytes as f64 / (1024.0 * 1024.0)
                    )?;
                    total_ms[method_index] += median;
                    case_counts[method_index] += 1;
                }
            }
        }
        println!("  {material_label:18} completed");
    }
    writer.flush()?;
    println!(
        "  cases per method={}; total rows={}",
        case_counts[0],
        case_counts.iter().sum::<usize>()
    );
    for (index, method) in BundleGradientPipeline::ALL.into_iter().enumerate() {
        let count = case_counts[index].max(1) as f64;
        println!(
            "  {:16} mean case median={:.4}ms",
            method.label(),
            total_ms[index] / count
        );
    }
    println!(
        "  scratch per case=2,097,152 bytes for every path; max fused/dual error<=1e-6; elapsed={:.2}s; CSV={}",
        started.elapsed().as_secs_f64(),
        output_path.display()
    );
    Ok(())
}

fn run_bundle_gradient_blend_holdout_matrix(presets: &BrushPresetEngine) -> std::io::Result<()> {
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_gradient_blend_holdout.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "material_case,brush_size_px,curve,pressure_profile,poses,height_variant,method,active_pixels,mean_sobel_weight,candidate_height_mae_vs_engine,candidate_height_max_vs_engine,candidate_height_support_mismatch,control_height_mae_vs_engine,control_height_max_vs_engine,control_height_support_mismatch,production_rgb_changed_pixels,production_rgb_max_channel_error,rgb_mae_vs_engine,rgb_max_channel_error,rgb_mae_vs_central,normal_mean_delta_vs_central_deg,normal_max_delta_vs_central_deg,shade_mae_vs_central,neighbor_mean_angle_deg,neighbor_p95_angle_deg,neighbor_max_angle_deg"
    )?;

    let base = BundleResearchMaterialConfig::baseline();
    let mut scenarios: Vec<(&'static str, BundleResearchMaterialConfig)> = Vec::new();
    scenarios.push(("baseline_round", base));
    let mut rough_bristle = base;
    rough_bristle.tip_shape_id = "rough-bristle";
    scenarios.push(("rough_bristle", rough_bristle));
    let mut high_grooves = base;
    high_grooves.grooves = 1.0;
    scenarios.push(("high_grooves", high_grooves));
    let mut rough_high_grooves = rough_bristle;
    rough_high_grooves.grooves = 1.0;
    scenarios.push(("rough_bristle_high_grooves", rough_high_grooves));
    let mut rough_low_viscosity = rough_bristle;
    rough_low_viscosity.viscosity = 0.35;
    scenarios.push(("rough_bristle_low_viscosity", rough_low_viscosity));
    let mut rough_low_roundness = rough_bristle;
    rough_low_roundness.roundness = 0.20;
    scenarios.push(("rough_bristle_roundness_020", rough_low_roundness));
    let mut rough_high_roundness = rough_bristle;
    rough_high_roundness.roundness = 0.90;
    scenarios.push(("rough_bristle_roundness_090", rough_high_roundness));
    let mut rough_texture = rough_bristle;
    rough_texture.texture_id = "canvas-weave";
    rough_texture.texture_strength = 0.65;
    scenarios.push(("rough_bristle_canvas_texture", rough_texture));
    let mut rough_depletion = rough_bristle;
    rough_depletion.depletion = 0.50;
    scenarios.push(("rough_bristle_depletion_050", rough_depletion));
    let mut high_impasto = base;
    high_impasto.impasto = 1.0;
    scenarios.push(("high_impasto", high_impasto));
    let mut chisel = base;
    chisel.tip_shape_id = "chisel";
    scenarios.push(("chisel_tip", chisel));
    let mut canvas_texture = base;
    canvas_texture.texture_id = "canvas-weave";
    canvas_texture.texture_strength = 0.65;
    scenarios.push(("canvas_texture", canvas_texture));
    let mut depletion = base;
    depletion.depletion = 0.50;
    scenarios.push(("depletion_050", depletion));

    // These size/pressure pairings were held out of the threshold-discovery matrix.
    let strokes = [
        (
            12.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::SteadyLow,
        ),
        (
            24.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::SteadyLow,
        ),
        (
            48.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::SteadyHigh,
        ),
        (
            72.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::CompoundPulse,
        ),
    ];

    let base_grid = make_prepainted_base();
    let specular = bundle_gradient_specular(presets);
    let started = Instant::now();
    let mut stroke_count = 0usize;
    let mut row_count = 0usize;

    println!("HELD-OUT FULL-STROKE CENTRAL / ADAPTIVE 2-8 / SOBEL MATRIX");
    println!("  thirteen material configurations x four held-out stroke pairings x two final fields x four pipelines");
    for (material_label, material) in scenarios {
        let methods = [
            ("central", BundleGradientBlendMode::Fixed(0.0)),
            (
                "adaptive_2_8deg",
                BundleGradientBlendMode::Adaptive {
                    low_angle_deg: 2.0,
                    high_angle_deg: 8.0,
                },
            ),
            ("sobel", BundleGradientBlendMode::Fixed(1.0)),
            (
                "tip_gated_adaptive_2_8deg",
                if material.tip_shape_id == "rough-bristle" {
                    BundleGradientBlendMode::Adaptive {
                        low_angle_deg: 2.0,
                        high_angle_deg: 8.0,
                    }
                } else {
                    BundleGradientBlendMode::Fixed(0.0)
                },
            ),
        ];
        for (brush_size, curve, curve_label, pressure_profile) in strokes {
            let case = render_bundle_fullstroke_case_with_config(
                presets,
                brush_size,
                curve,
                pressure_profile,
                0.08,
                material,
            );
            let control_height = bundle_map_metrics(&case.baseline, &case.candidates[0].height);
            assert!(
                control_height.mae <= 0.00002
                    && control_height.max_abs <= 0.001
                    && control_height.support_mismatch == 0,
                "held-out production height control failed: material={material_label}, size={brush_size}, curve={curve_label}, pressure={}",
                pressure_profile.label()
            );
            let control_rgb_changed_pixels = case
                .baseline_image
                .iter()
                .zip(&case.candidate_images[0])
                .filter(|(left, right)| left != right)
                .count();
            assert_eq!(
                control_rgb_changed_pixels,
                0,
                "held-out production RGB control failed: material={material_label}, size={brush_size}, curve={curve_label}, pressure={}",
                pressure_profile.label()
            );
            stroke_count += 1;

            for (height_index, height_label) in [(1usize, "rounded"), (3usize, "crossfade")] {
                let source = &case.candidates[height_index];
                let (central_x, central_y) = bundle_gradient_fields(
                    &source.height,
                    CANVAS,
                    CANVAS,
                    1.0,
                    BundleGradientEstimator::Central,
                );
                let (sobel_x, sobel_y) = bundle_gradient_fields(
                    &source.height,
                    CANVAS,
                    CANVAS,
                    1.0,
                    BundleGradientEstimator::Sobel3,
                );
                let mut central_surface = source.clone();
                let central_stats = apply_bundle_gradient_blend(
                    &mut central_surface,
                    &central_x,
                    &central_y,
                    &sobel_x,
                    &sobel_y,
                    BundleGradientBlendMode::Fixed(0.0),
                    specular,
                );
                let central_image = render_bundle_surface_image(&central_surface, &base_grid);

                for (method_label, mode) in methods {
                    let mut candidate = source.clone();
                    let blend_stats = apply_bundle_gradient_blend(
                        &mut candidate,
                        &central_x,
                        &central_y,
                        &sobel_x,
                        &sobel_y,
                        mode,
                        specular,
                    );
                    if method_label == "central"
                        || (method_label == "tip_gated_adaptive_2_8deg"
                            && material.tip_shape_id != "rough-bristle")
                    {
                        assert_eq!(candidate.normal_x, central_surface.normal_x);
                        assert_eq!(candidate.normal_y, central_surface.normal_y);
                        assert_eq!(candidate.shade, central_surface.shade);
                    }
                    if method_label == "adaptive_2_8deg"
                        || (method_label == "tip_gated_adaptive_2_8deg"
                            && material.tip_shape_id == "rough-bristle")
                    {
                        let fused_error = verify_fused_blend_equivalence(source, mode, specular);
                        assert!(
                            fused_error <= 1e-6,
                            "held-out fused adaptive mismatch: {fused_error}"
                        );
                    }
                    let image = render_bundle_surface_image(&candidate, &base_grid);
                    let metrics = bundle_render_metrics(
                        &case.baseline_image,
                        &case.baseline,
                        &image,
                        &central_image,
                        &candidate,
                        &central_surface,
                    );
                    let coverage = bundle_map_metrics(&case.baseline, &candidate.height);
                    let roughness = bundle_normal_roughness(&candidate);
                    writeln!(
                        writer,
                        "{material_label},{brush_size:.2},{curve_label},{},{},{height_label},{},{},{:.6},{:.9},{:.9},{},{:.9},{:.9},{},{},{},{:.6},{},{:.6},{:.6},{:.6},{:.9},{:.6},{:.6},{:.6}",
                        pressure_profile.label(),
                        case.pose_count,
                        method_label,
                        blend_stats.active_pixels,
                        blend_stats.mean_sobel_weight,
                        coverage.mae,
                        coverage.max_abs,
                        coverage.support_mismatch,
                        control_height.mae,
                        control_height.max_abs,
                        control_height.support_mismatch,
                        control_rgb_changed_pixels,
                        0,
                        metrics.mae_rgb,
                        metrics.max_channel_error,
                        metrics.mae_rgb_vs_rounded_final_field,
                        metrics.normal_mean_angle_deg,
                        metrics.normal_max_angle_deg,
                        metrics.shade_mae,
                        roughness.mean_angle_deg,
                        roughness.p95_angle_deg,
                        roughness.max_angle_deg
                    )?;
                    row_count += 1;
                }
                let _ = central_stats;
            }
        }
        println!("  {material_label:28} completed; held-out strokes={stroke_count}");
    }
    writer.flush()?;
    println!(
        "  completed held-out strokes={stroke_count}; rows={row_count}; elapsed={:.2}s; CSV={}",
        started.elapsed().as_secs_f64(),
        output_path.display()
    );
    Ok(())
}

fn run_bundle_gradient_motion_cadence_holdout_matrix(
    presets: &BrushPresetEngine,
) -> std::io::Result<()> {
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_gradient_motion_cadence_holdout.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "material_case,brush_size_px,curve,pressure_profile,pose_spacing_ratio,poses,path_length_px,min_pressure,max_pressure,min_radius_px,max_radius_px,height_variant,method,active_pixels,mean_sobel_weight,candidate_height_mae_vs_engine,candidate_height_max_vs_engine,candidate_height_support_mismatch,control_height_mae_vs_engine,control_height_max_vs_engine,control_height_support_mismatch,production_rgb_changed_pixels,production_rgb_max_channel_error,rgb_mae_vs_engine,rgb_max_channel_error,rgb_mae_vs_central,normal_mean_delta_vs_central_deg,normal_max_delta_vs_central_deg,shade_mae_vs_central,neighbor_mean_angle_deg,neighbor_p95_angle_deg,neighbor_max_angle_deg"
    )?;

    let base = BundleResearchMaterialConfig::baseline();
    let mut rough_bristle = base;
    rough_bristle.tip_shape_id = "rough-bristle";
    let scenarios = [("baseline_round", base), ("rough_bristle", rough_bristle)];
    let trajectories = [
        (
            18.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
        ),
        (24.0, StressCurve::FigureEightCrossing, "figure_eight"),
        (36.0, StressCurve::RoundedZigzag, "rounded_zigzag"),
        (48.0, StressCurve::InwardSpiral, "inward_spiral"),
        (72.0, StressCurve::MultiLoopCrossing, "multi_loop_crossing"),
    ];
    let pressures = [
        BundlePressureProfile::SteadyLow,
        BundlePressureProfile::CompoundPulse,
        BundlePressureProfile::RampUpPlateauRelease,
        BundlePressureProfile::TriplePulse,
    ];
    // Native preset spacing ratios: no post-render resampling is involved.
    let spacing_ratios = [0.04, 0.08, 0.14];
    let base_grid = make_prepainted_base();
    let specular = bundle_gradient_specular(presets);
    let started = Instant::now();
    let mut strokes = 0usize;
    let mut rows = 0usize;

    println!("HELD-OUT MOTION / PRESSURE / POSE-CADENCE MATRIX");
    println!("  2 materials x 5 trajectories x 4 pressure profiles x 3 spacing ratios x 2 fields x 4 pipelines");
    for (material_label, material) in scenarios {
        let methods = [
            ("central", BundleGradientBlendMode::Fixed(0.0)),
            (
                "adaptive_2_8deg",
                BundleGradientBlendMode::Adaptive {
                    low_angle_deg: 2.0,
                    high_angle_deg: 8.0,
                },
            ),
            ("sobel", BundleGradientBlendMode::Fixed(1.0)),
            (
                "tip_gated_adaptive_2_8deg",
                if material.tip_shape_id == "rough-bristle" {
                    BundleGradientBlendMode::Adaptive {
                        low_angle_deg: 2.0,
                        high_angle_deg: 8.0,
                    }
                } else {
                    BundleGradientBlendMode::Fixed(0.0)
                },
            ),
        ];
        for (brush_size, curve, curve_label) in trajectories {
            for pressure in pressures {
                for spacing in spacing_ratios {
                    let case = render_bundle_fullstroke_case_with_config(
                        presets, brush_size, curve, pressure, spacing, material,
                    );
                    assert!(
                        case.min_pressure + 1e-6 >= pressure.minimum(),
                        "pressure floor failed: {material_label}/{curve_label}/{}",
                        pressure.label()
                    );
                    assert!(
                        case.max_pressure <= 0.95 + 1e-6,
                        "pressure ceiling failed: {material_label}/{curve_label}/{}",
                        pressure.label()
                    );
                    assert!(case.pose_count > 2, "stroke must contain multiple poses");
                    let control = bundle_map_metrics(&case.baseline, &case.candidates[0].height);
                    assert!(
                        control.mae <= 0.00002
                            && control.max_abs <= 0.001
                            && control.support_mismatch == 0,
                        "height control failed: {material_label}/{curve_label}/{}",
                        pressure.label()
                    );
                    let changed = case
                        .baseline_image
                        .iter()
                        .zip(&case.candidate_images[0])
                        .filter(|(a, b)| a != b)
                        .count();
                    assert_eq!(
                        changed,
                        0,
                        "production RGB control failed: {material_label}/{curve_label}/{}",
                        pressure.label()
                    );
                    strokes += 1;

                    for (height_index, height_label) in [(1usize, "rounded"), (3usize, "crossfade")]
                    {
                        let source = &case.candidates[height_index];
                        let (cx, cy) = bundle_gradient_fields(
                            &source.height,
                            CANVAS,
                            CANVAS,
                            1.0,
                            BundleGradientEstimator::Central,
                        );
                        let (sx, sy) = bundle_gradient_fields(
                            &source.height,
                            CANVAS,
                            CANVAS,
                            1.0,
                            BundleGradientEstimator::Sobel3,
                        );
                        let mut central = source.clone();
                        let _ = apply_bundle_gradient_blend(
                            &mut central,
                            &cx,
                            &cy,
                            &sx,
                            &sy,
                            BundleGradientBlendMode::Fixed(0.0),
                            specular,
                        );
                        let central_image = render_bundle_surface_image(&central, &base_grid);

                        for (method, mode) in methods {
                            let mut candidate = source.clone();
                            let stats = apply_bundle_gradient_blend(
                                &mut candidate,
                                &cx,
                                &cy,
                                &sx,
                                &sy,
                                mode,
                                specular,
                            );
                            if method == "central"
                                || (method == "tip_gated_adaptive_2_8deg"
                                    && material.tip_shape_id != "rough-bristle")
                            {
                                assert_eq!(candidate.normal_x, central.normal_x);
                                assert_eq!(candidate.normal_y, central.normal_y);
                                assert_eq!(candidate.shade, central.shade);
                            }
                            if method == "adaptive_2_8deg"
                                || (method == "tip_gated_adaptive_2_8deg"
                                    && material.tip_shape_id == "rough-bristle")
                            {
                                let error = verify_fused_blend_equivalence(source, mode, specular);
                                assert!(error <= 1e-6, "fused adaptive mismatch: {error}");
                            }
                            let image = render_bundle_surface_image(&candidate, &base_grid);
                            let metrics = bundle_render_metrics(
                                &case.baseline_image,
                                &case.baseline,
                                &image,
                                &central_image,
                                &candidate,
                                &central,
                            );
                            let height = bundle_map_metrics(&case.baseline, &candidate.height);
                            let roughness = bundle_normal_roughness(&candidate);
                            writeln!(
                                writer,
                                "{material_label},{brush_size:.2},{curve_label},{},{spacing:.3},{},{:.6},{:.6},{:.6},{:.6},{:.6},{height_label},{method},{},{:.6},{:.9},{:.9},{},{:.9},{:.9},{},{},{},{:.6},{},{:.6},{:.6},{:.6},{:.9},{:.6},{:.6},{:.6}",
                                pressure.label(),
                                case.pose_count,
                                case.path_length,
                                case.min_pressure,
                                case.max_pressure,
                                case.min_radius,
                                case.max_radius,
                                stats.active_pixels,
                                stats.mean_sobel_weight,
                                height.mae,
                                height.max_abs,
                                height.support_mismatch,
                                control.mae,
                                control.max_abs,
                                control.support_mismatch,
                                changed,
                                0,
                                metrics.mae_rgb,
                                metrics.max_channel_error,
                                metrics.mae_rgb_vs_rounded_final_field,
                                metrics.normal_mean_angle_deg,
                                metrics.normal_max_angle_deg,
                                metrics.shade_mae,
                                roughness.mean_angle_deg,
                                roughness.p95_angle_deg,
                                roughness.max_angle_deg
                            )?;
                            rows += 1;
                        }
                    }
                    if strokes % 12 == 0 {
                        println!(
                            "  progress: strokes={strokes}, rows={rows}; latest={material_label}/{curve_label}/{}/{spacing:.2}",
                            pressure.label()
                        );
                    }
                }
            }
        }
    }
    writer.flush()?;
    println!(
        "  completed strokes={strokes}; rows={rows}; elapsed={:.2}s; CSV={}",
        started.elapsed().as_secs_f64(),
        output_path.display()
    );
    Ok(())
}

fn run_bundle_gradient_cost_matrix(presets: &BrushPresetEngine) -> std::io::Result<()> {
    const REPETITIONS: usize = 21;
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_gradient_estimator_cost.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "material_case,brush_size_px,curve,pressure_profile,poses,height_variant,estimator,measured_samples,median_ms,p95_ms,mean_ms,pixels_per_second,gradient_scratch_bytes,gradient_scratch_mib"
    )?;

    let base = BundleResearchMaterialConfig::baseline();
    let mut scenarios: Vec<(&'static str, BundleResearchMaterialConfig)> = Vec::new();
    scenarios.push(("baseline_round", base));
    let mut rough_bristle = base;
    rough_bristle.tip_shape_id = "rough-bristle";
    scenarios.push(("rough_bristle", rough_bristle));
    let mut high_grooves = base;
    high_grooves.grooves = 1.0;
    scenarios.push(("high_grooves", high_grooves));
    let mut high_impasto = base;
    high_impasto.impasto = 1.0;
    scenarios.push(("high_impasto", high_impasto));
    let mut canvas_texture = base;
    canvas_texture.texture_id = "canvas-weave";
    canvas_texture.texture_strength = 0.65;
    scenarios.push(("canvas_texture", canvas_texture));
    let mut depletion = base;
    depletion.depletion = 0.50;
    scenarios.push(("depletion_050", depletion));

    let strokes = [
        (
            12.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            36.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            72.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::SteadyHigh,
        ),
    ];

    let specular = bundle_gradient_specular(presets);
    let mut totals = [[0.0f64; 3]; 2];
    let mut counts = [0usize; 2];
    let mut cases = 0usize;
    let started = Instant::now();

    println!("FULL-FIELD GRADIENT ESTIMATOR COST");
    println!("  same 512x512 final field; 3 warmups per block x 4 alternating blocks (12 total) + {REPETITIONS} timed samples; field generation + normal/shade application + scratch release");
    for (material_label, material) in scenarios {
        for (brush_size, curve, curve_label, pressure_profile) in strokes {
            let case = render_bundle_fullstroke_case_with_config(
                presets,
                brush_size,
                curve,
                pressure_profile,
                0.08,
                material,
            );
            let control_height = bundle_map_metrics(&case.baseline, &case.candidates[0].height);
            assert!(
                control_height.mae <= 0.00002
                    && control_height.max_abs <= 0.001
                    && control_height.support_mismatch == 0,
                "cost-study production height control failed: material={material_label}, size={brush_size}, curve={curve_label}"
            );
            let changed_production_pixels = case
                .baseline_image
                .iter()
                .zip(&case.candidate_images[0])
                .filter(|(left, right)| left != right)
                .count();
            assert_eq!(
                changed_production_pixels,
                0,
                "cost-study production RGB control failed: material={material_label}, size={brush_size}, curve={curve_label}"
            );
            for (height_index, height_label) in [(1usize, "rounded"), (3usize, "crossfade")] {
                let mut central_surface = case.candidates[height_index].clone();
                let mut sobel_surface = case.candidates[height_index].clone();

                // Alternate measurement order to reduce systematic warm-cache bias.
                let mut central_times = Vec::with_capacity(REPETITIONS);
                let mut sobel_times = Vec::with_capacity(REPETITIONS);
                let mut central_bytes = 0usize;
                let mut sobel_bytes = 0usize;
                for block in 0..4 {
                    if block % 2 == 0 {
                        let (times, bytes) = benchmark_bundle_gradient_estimator(
                            &mut central_surface,
                            BundleGradientEstimator::Central,
                            specular,
                            REPETITIONS / 4 + usize::from(block < REPETITIONS % 4),
                        );
                        central_times.extend(times);
                        central_bytes = central_bytes.max(bytes);
                        let (times, bytes) = benchmark_bundle_gradient_estimator(
                            &mut sobel_surface,
                            BundleGradientEstimator::Sobel3,
                            specular,
                            REPETITIONS / 4 + usize::from(block < REPETITIONS % 4),
                        );
                        sobel_times.extend(times);
                        sobel_bytes = sobel_bytes.max(bytes);
                    } else {
                        let (times, bytes) = benchmark_bundle_gradient_estimator(
                            &mut sobel_surface,
                            BundleGradientEstimator::Sobel3,
                            specular,
                            REPETITIONS / 4 + usize::from(block < REPETITIONS % 4),
                        );
                        sobel_times.extend(times);
                        sobel_bytes = sobel_bytes.max(bytes);
                        let (times, bytes) = benchmark_bundle_gradient_estimator(
                            &mut central_surface,
                            BundleGradientEstimator::Central,
                            specular,
                            REPETITIONS / 4 + usize::from(block < REPETITIONS % 4),
                        );
                        central_times.extend(times);
                        central_bytes = central_bytes.max(bytes);
                    }
                }

                let expected_scratch_bytes = 2 * CANVAS * CANVAS * size_of::<f32>();
                assert_eq!(central_bytes, expected_scratch_bytes);
                assert_eq!(sobel_bytes, expected_scratch_bytes);
                assert_eq!(central_bytes, sobel_bytes);
                for (estimator, mut times, scratch_bytes, index) in [
                    (
                        BundleGradientEstimator::Central,
                        central_times,
                        central_bytes,
                        0usize,
                    ),
                    (
                        BundleGradientEstimator::Sobel3,
                        sobel_times,
                        sobel_bytes,
                        1usize,
                    ),
                ] {
                    assert_eq!(times.len(), REPETITIONS);
                    assert_eq!(scratch_bytes, expected_scratch_bytes);
                    let (median, p95, mean) = gradient_cost_summary(&mut times);
                    let pixels_per_second = (CANVAS * CANVAS) as f64 / (median / 1000.0).max(1e-12);
                    writeln!(
                        writer,
                        "{material_label},{brush_size:.2},{curve_label},{},{},{height_label},{},{REPETITIONS},{median:.6},{p95:.6},{mean:.6},{pixels_per_second:.2},{scratch_bytes},{:.6}",
                        pressure_profile.label(),
                        case.pose_count,
                        estimator.label(),
                        scratch_bytes as f64 / (1024.0 * 1024.0),
                    )?;
                    totals[index][0] += median;
                    totals[index][1] += p95;
                    totals[index][2] += scratch_bytes as f64;
                    counts[index] += 1;
                }
                cases += 1;
            }
        }
        println!("  {material_label:18} completed full-field timings");
    }
    writer.flush()?;

    let central = counts[0].max(1) as f64;
    let sobel = counts[1].max(1) as f64;
    let central_median = totals[0][0] / central;
    let sobel_median = totals[1][0] / sobel;
    println!(
        "  cases={cases}; rows={}; median mean central={central_median:.4}ms Sobel={sobel_median:.4}ms ratio={:.3}x",
        cases * 2,
        sobel_median / central_median.max(1e-12)
    );
    println!(
        "  scratch central={:.0} bytes Sobel={:.0} bytes; both include two f32 gradient planes; CSV={}",
        totals[0][2] / central,
        totals[1][2] / sobel,
        output_path.display()
    );
    println!("  elapsed={:.2}s", started.elapsed().as_secs_f64());
    Ok(())
}

fn run_bundle_material_robustness_matrix(presets: &BrushPresetEngine) -> std::io::Result<()> {
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_gradient_material_robustness.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "group,factor,level,value,brush_size_px,curve,pressure_profile,poses,viscosity,grooves,impasto,roundness,tip_shape,texture_id,texture_strength,depletion,height_variant,estimator,candidate_height_mae_vs_engine,candidate_height_max_vs_engine,candidate_height_support_mismatch,control_height_mae_vs_engine,control_height_max_vs_engine,control_height_support_mismatch,production_rgb_changed_pixels,production_rgb_max_error,normal_angle_vs_engine_deg,shade_mae_vs_engine,rgb_mae_vs_engine,normal_angle_sobel_vs_central_deg,shade_mae_sobel_vs_central,rgb_mae_sobel_vs_central,normal_neighbor_pairs,normal_neighbor_mean_angle_deg,normal_neighbor_p95_angle_deg,normal_neighbor_max_angle_deg"
    )?;

    let base = BundleResearchMaterialConfig::baseline();
    let mut scenarios: Vec<(
        &'static str,
        &'static str,
        &'static str,
        f64,
        BundleResearchMaterialConfig,
    )> = Vec::new();

    for (level, value) in [("low", 0.35), ("baseline", 0.75), ("high", 1.0)] {
        let mut config = base;
        config.viscosity = value;
        scenarios.push(("material_geometry", "viscosity", level, value, config));
    }
    for (level, value) in [("low", 0.0), ("baseline", 0.55), ("high", 1.0)] {
        let mut config = base;
        config.grooves = value;
        scenarios.push(("material_geometry", "bristle_grooves", level, value, config));
    }
    for (level, value) in [("low", 0.25), ("baseline", 0.65), ("high", 1.0)] {
        let mut config = base;
        config.impasto = value;
        scenarios.push(("material_geometry", "impasto_depth", level, value, config));
    }
    for (level, value) in [("flat", 0.20), ("baseline", 0.45), ("round", 0.90)] {
        let mut config = base;
        config.roundness = value;
        scenarios.push(("material_geometry", "tip_roundness", level, value, config));
    }
    for (tip, numeric_value) in [
        ("round", 0.0),
        ("flat", 1.0),
        ("chisel", 2.0),
        ("rough-bristle", 3.0),
    ] {
        let mut config = base;
        config.tip_shape_id = tip;
        scenarios.push(("material_geometry", "tip_shape", tip, numeric_value, config));
    }

    for (level, texture_id, strength) in [
        ("none", "none", 0.0),
        ("canvas_low", "canvas-weave", 0.25),
        ("canvas_baseline", "canvas-weave", 0.65),
        ("canvas_high", "canvas-weave", 1.0),
        ("cold_press", "cold-press", 0.65),
        ("charcoal_tooth", "charcoal-tooth", 0.65),
    ] {
        let mut config = base;
        config.texture_id = texture_id;
        config.texture_strength = strength;
        scenarios.push(("texture", texture_id, level, strength, config));
    }

    for (level, value) in [
        ("zero", 0.0),
        ("preset", 0.15),
        ("medium", 0.50),
        ("maximum", 1.0),
    ] {
        let mut config = base;
        config.depletion = value;
        scenarios.push(("depletion", "paint_depletion", level, value, config));
    }

    let strokes = [
        (
            12.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            36.0,
            StressCurve::TightCompoundInflections,
            "tight_compound",
            BundlePressureProfile::CompoundPulse,
        ),
        (
            36.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::SteadyHigh,
        ),
        (
            72.0,
            StressCurve::FigureEightCrossing,
            "figure_eight",
            BundlePressureProfile::SteadyHigh,
        ),
    ];

    let base_grid = make_prepainted_base();
    let mut fidelity_cases = 0usize;
    let mut total_cases = 0usize;
    let mut total_rows = 0usize;
    let mut metric_sums = [[0.0f64; 4]; 3];
    let mut metric_counts = [[0usize; 4]; 3];
    let started = Instant::now();

    println!("FULL-STROKE MATERIAL / TIP / TEXTURE / DEPLETION ROBUSTNESS");
    println!("  one factor at a time; 26 configurations x 4 real strokes; central vs Sobel on rounded and crossfade final fields");
    for (group, factor, level, value, material) in scenarios {
        for (brush_size, curve, curve_label, pressure_profile) in strokes {
            let case = render_bundle_fullstroke_case_with_config(
                presets,
                brush_size,
                curve,
                pressure_profile,
                0.08,
                material,
            );

            let production_metrics = bundle_render_metrics(
                &case.baseline_image,
                &case.baseline,
                &case.candidate_images[0],
                &case.baseline_image,
                &case.candidates[0],
                &case.candidates[0],
            );
            let production_coverage =
                bundle_map_metrics(&case.baseline, &case.candidates[0].height);
            assert!(
                production_coverage.mae <= 0.00002
                    && production_coverage.max_abs <= 0.001
                    && production_coverage.support_mismatch == 0,
                "research full-stroke height failed production fidelity: group={group}, factor={factor}, level={level}, brush={brush_size}, curve={curve_label}, coverageMAE={}, coverageMAX={}, support={}",
                production_coverage.mae,
                production_coverage.max_abs,
                production_coverage.support_mismatch
            );
            assert!(
                production_metrics.changed_pixels == 0
                    && production_metrics.max_channel_error == 0,
                "research full-stroke RGB failed production fidelity: group={group}, factor={factor}, level={level}, brush={brush_size}, curve={curve_label}, changed={}, max={}",
                production_metrics.changed_pixels,
                production_metrics.max_channel_error
            );
            fidelity_cases += 1;

            for (height_index, height_label) in [(1usize, "rounded"), (3usize, "crossfade")] {
                let mut central_surface = case.candidates[height_index].clone();
                recompute_bundle_surface_with_estimator(
                    &mut central_surface,
                    BundleGradientEstimator::Central,
                    bundle_gradient_specular(presets),
                );
                let central_image = render_bundle_surface_image(&central_surface, &base_grid);
                let central_engine_metrics = bundle_render_metrics(
                    &case.baseline_image,
                    &case.baseline,
                    &central_image,
                    &case.baseline_image,
                    &central_surface,
                    &case.candidates[0],
                );
                let central_coverage = bundle_map_metrics(&case.baseline, &central_surface.height);
                let central_roughness = bundle_normal_roughness(&central_surface);

                let mut sobel_surface = case.candidates[height_index].clone();
                recompute_bundle_surface_with_estimator(
                    &mut sobel_surface,
                    BundleGradientEstimator::Sobel3,
                    bundle_gradient_specular(presets),
                );
                let sobel_image = render_bundle_surface_image(&sobel_surface, &base_grid);
                let sobel_engine_metrics = bundle_render_metrics(
                    &case.baseline_image,
                    &case.baseline,
                    &sobel_image,
                    &case.baseline_image,
                    &sobel_surface,
                    &case.candidates[0],
                );
                let sobel_coverage = bundle_map_metrics(&case.baseline, &sobel_surface.height);
                let sobel_roughness = bundle_normal_roughness(&sobel_surface);
                let pair_metrics = bundle_render_metrics(
                    &central_image,
                    &central_surface.height,
                    &sobel_image,
                    &central_image,
                    &sobel_surface,
                    &central_surface,
                );

                for (estimator, engine_metrics, coverage, roughness) in [
                    (
                        BundleGradientEstimator::Central,
                        central_engine_metrics,
                        central_coverage,
                        central_roughness,
                    ),
                    (
                        BundleGradientEstimator::Sobel3,
                        sobel_engine_metrics,
                        sobel_coverage,
                        sobel_roughness,
                    ),
                ] {
                    writeln!(
                        writer,
                        "{group},{factor},{level},{value:.4},{brush_size:.2},{curve_label},{},{},{:.4},{:.4},{:.4},{:.4},{},{},{:.4},{:.4},{height_label},{},{:.9},{:.9},{},{:.9},{:.9},{},{},{},{:.6},{:.9},{:.6},{:.6},{:.9},{:.6},{},{:.6},{:.6},{:.6}",
                        pressure_profile.label(),
                        case.pose_count,
                        material.viscosity,
                        material.grooves,
                        material.impasto,
                        material.roundness,
                        material.tip_shape_id,
                        material.texture_id,
                        material.texture_strength,
                        material.depletion,
                        estimator.label(),
                        coverage.mae,
                        coverage.max_abs,
                        coverage.support_mismatch,
                        production_coverage.mae,
                        production_coverage.max_abs,
                        production_coverage.support_mismatch,
                        production_metrics.changed_pixels,
                        production_metrics.max_channel_error,
                        engine_metrics.normal_mean_angle_deg,
                        engine_metrics.shade_mae,
                        engine_metrics.mae_rgb,
                        pair_metrics.normal_mean_angle_deg,
                        pair_metrics.shade_mae,
                        pair_metrics.mae_rgb,
                        roughness.pairs,
                        roughness.mean_angle_deg,
                        roughness.p95_angle_deg,
                        roughness.max_angle_deg
                    )?;
                    total_rows += 1;
                    let group_index = match group {
                        "material_geometry" => 0,
                        "texture" => 1,
                        _ => 2,
                    };
                    let estimator_index = if matches!(estimator, BundleGradientEstimator::Central) {
                        0
                    } else {
                        1
                    };
                    metric_sums[group_index][estimator_index] += roughness.mean_angle_deg;
                    metric_sums[group_index][estimator_index + 2] += engine_metrics.mae_rgb;
                    metric_counts[group_index][estimator_index] += 1;
                    metric_counts[group_index][estimator_index + 2] += 1;
                }
            }
            total_cases += 1;
        }
        println!(
            "  {group:18} {factor:16} {level:16} value={value:.3} completed; cumulative fidelity={fidelity_cases}"
        );
    }
    writer.flush()?;

    println!(
        "  complete full-stroke cases={total_cases}; rows={total_rows}; fidelity={fidelity_cases}/{total_cases}; CSV={}",
        output_path.display()
    );
    for (index, name) in ["material_geometry", "texture", "depletion"]
        .into_iter()
        .enumerate()
    {
        let central_count = metric_counts[index][0].max(1) as f64;
        let sobel_count = metric_counts[index][1].max(1) as f64;
        println!(
            "  {name:18} neighbor-angle central={:.4}deg Sobel={:.4}deg; RGB_MAE_vs_engine central={:.4} Sobel={:.4}",
            metric_sums[index][0] / central_count,
            metric_sums[index][1] / sobel_count,
            metric_sums[index][2] / metric_counts[index][2].max(1) as f64,
            metric_sums[index][3] / metric_counts[index][3].max(1) as f64
        );
    }
    println!(
        "  elapsed={:.2}s; all results remain normalized coverage and rendered RGB, not physical height",
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

fn run_bundle_gradient_estimator_matrix(presets: &BrushPresetEngine) -> std::io::Result<()> {
    run_bundle_gradient_kernel_analytic_audit();
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_bundle_gradient_estimators.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "curve,pressure_profile,brush_size_px,poses,pose_spacing_ratio,height_variant,estimator,coverage_mae_vs_engine,coverage_max_vs_engine,coverage_support_mismatch,normal_mean_angle_vs_same_height_central_deg,normal_max_angle_vs_same_height_central_deg,shade_mae_vs_same_height_central,rgb_mae_vs_engine,rgb_mae_vs_same_height_central,rgb_max_vs_same_height_central,normal_neighbor_pairs,normal_neighbor_mean_angle_deg,normal_neighbor_p95_angle_deg,normal_neighbor_max_angle_deg"
    )?;

    let curves = [
        (StressCurve::TightCompoundInflections, "tight_compound"),
        (StressCurve::FigureEightCrossing, "figure_eight"),
    ];
    let pressure_profiles = [
        BundlePressureProfile::SteadyLow,
        BundlePressureProfile::CompoundPulse,
        BundlePressureProfile::SteadyHigh,
    ];
    let brush_sizes = [12.0, 24.0, 36.0, 48.0, 72.0];
    let height_variants = [(1usize, "rounded"), (2, "continuous"), (3, "crossfade")];
    let specular = bundle_gradient_specular(presets);
    let base_grid = make_prepainted_base();
    let mut angle_sum = [[0.0f64; 3]; 3];
    let mut shade_sum = [[0.0f64; 3]; 3];
    let mut rgb_engine_sum = [[0.0f64; 3]; 3];
    let mut rgb_central_sum = [[0.0f64; 3]; 3];
    let mut roughness_mean_sum = [[0.0f64; 3]; 3];
    let mut roughness_p95_sum = [[0.0f64; 3]; 3];
    let mut roughness_max_sum = [[0.0f64; 3]; 3];
    let mut metric_count = [[0usize; 3]; 3];
    let mut case_count = 0usize;
    let mut target_production: Option<Vec<[u8; 4]>> = None;
    let mut target_atlas: Option<Vec<Vec<[u8; 4]>>> = None;

    println!("FULL-STROKE GRADIENT ESTIMATOR MATRIX");
    println!("  same final height field, same 1 document-pixel pitch, three gradient estimators");
    for brush_size in brush_sizes {
        for (curve, curve_label) in curves {
            for pressure_profile in pressure_profiles {
                let case =
                    render_bundle_fullstroke_case(presets, brush_size, curve, pressure_profile);
                for (height_variant_index, (height_index, height_label)) in
                    height_variants.into_iter().enumerate()
                {
                    let mut central_surface = case.candidates[height_index].clone();
                    recompute_bundle_surface_with_estimator(
                        &mut central_surface,
                        BundleGradientEstimator::Central,
                        specular,
                    );
                    let central_image = render_bundle_surface_image(&central_surface, &base_grid);

                    for (estimator_index, estimator) in
                        BundleGradientEstimator::ALL.into_iter().enumerate()
                    {
                        let mut candidate_surface = case.candidates[height_index].clone();
                        recompute_bundle_surface_with_estimator(
                            &mut candidate_surface,
                            estimator,
                            specular,
                        );
                        let candidate_image =
                            render_bundle_surface_image(&candidate_surface, &base_grid);
                        if matches!(estimator, BundleGradientEstimator::Central) {
                            assert_eq!(
                                candidate_image,
                                case.candidate_images[height_index],
                                "central estimator must reproduce the prior 1px final-field renderer"
                            );
                        }
                        let coverage_metrics =
                            bundle_map_metrics(&case.baseline, &candidate_surface.height);
                        let render_metrics = bundle_render_metrics(
                            &case.baseline_image,
                            &case.baseline,
                            &candidate_image,
                            &central_image,
                            &candidate_surface,
                            &central_surface,
                        );
                        let roughness = bundle_normal_roughness(&candidate_surface);

                        writeln!(
                            writer,
                            "{curve_label},{},{brush_size:.2},{},0.08,{height_label},{},{:.9},{:.9},{},{:.6},{:.6},{:.9},{:.6},{:.6},{},{},{:.6},{:.6},{:.6}",
                            pressure_profile.label(),
                            case.pose_count,
                            estimator.label(),
                            coverage_metrics.mae,
                            coverage_metrics.max_abs,
                            coverage_metrics.support_mismatch,
                            render_metrics.normal_mean_angle_deg,
                            render_metrics.normal_max_angle_deg,
                            render_metrics.shade_mae,
                            render_metrics.mae_rgb,
                            render_metrics.mae_rgb_vs_rounded_final_field,
                            render_metrics.max_rgb_vs_rounded_final_field,
                            roughness.pairs,
                            roughness.mean_angle_deg,
                            roughness.p95_angle_deg,
                            roughness.max_angle_deg
                        )?;

                        angle_sum[height_variant_index][estimator_index] +=
                            render_metrics.normal_mean_angle_deg;
                        shade_sum[height_variant_index][estimator_index] +=
                            render_metrics.shade_mae;
                        rgb_engine_sum[height_variant_index][estimator_index] +=
                            render_metrics.mae_rgb;
                        rgb_central_sum[height_variant_index][estimator_index] +=
                            render_metrics.mae_rgb_vs_rounded_final_field;
                        roughness_mean_sum[height_variant_index][estimator_index] +=
                            roughness.mean_angle_deg;
                        roughness_p95_sum[height_variant_index][estimator_index] +=
                            roughness.p95_angle_deg;
                        roughness_max_sum[height_variant_index][estimator_index] +=
                            roughness.max_angle_deg;
                        metric_count[height_variant_index][estimator_index] += 1;

                        if brush_size == 36.0
                            && curve_label == "tight_compound"
                            && matches!(pressure_profile, BundlePressureProfile::CompoundPulse)
                        {
                            if target_atlas.is_none() {
                                target_atlas = Some(Vec::with_capacity(9));
                            }
                            target_atlas
                                .as_mut()
                                .expect("target atlas")
                                .push(candidate_image);
                        }
                    }
                    if brush_size == 36.0
                        && curve_label == "tight_compound"
                        && matches!(pressure_profile, BundlePressureProfile::CompoundPulse)
                    {
                        target_production = Some(case.baseline_image.clone());
                    }
                }
                case_count += 1;
            }
        }
    }
    writer.flush()?;

    if let (Some(production), Some(images)) = (target_production, target_atlas) {
        assert_eq!(images.len(), 9);
        let atlas = build_bundle_gradient_estimator_atlas(&images);
        let atlas_path =
            output_dir.join("oil_bristle_gradient_estimators_36px_tight_compound_pulse_3x3.bmp");
        write_bundle_bmp(&atlas_path, CANVAS * 3, CANVAS * 3, &atlas)?;
        let production_path = output_dir
            .join("oil_bristle_gradient_estimators_36px_tight_compound_pulse_production.bmp");
        write_bundle_bmp(&production_path, CANVAS, CANVAS, &production)?;
        println!("  3x3 estimator atlas: {}", atlas_path.display());
        println!("  production reference: {}", production_path.display());
    }

    println!(
        "  complete cases={case_count}; rows={}; current engine/height control remains untouched; CSV={}",
        case_count * 3 * BundleGradientEstimator::ALL.len(),
        output_path.display()
    );
    for (height_index, (_, height_label)) in height_variants.into_iter().enumerate() {
        print!("  {height_label:12}");
        for (estimator_index, estimator) in BundleGradientEstimator::ALL.into_iter().enumerate() {
            let count = metric_count[height_index][estimator_index].max(1) as f64;
            print!(
                " {} angle={:.4}deg shadeMAE={:.6} RGB(engine)={:.4} RGB(central)={:.4} neighborMean/P95/Max={:.4}/{:.4}/{:.4}deg",
                estimator.label(),
                angle_sum[height_index][estimator_index] / count,
                shade_sum[height_index][estimator_index] / count,
                rgb_engine_sum[height_index][estimator_index] / count,
                rgb_central_sum[height_index][estimator_index] / count,
                roughness_mean_sum[height_index][estimator_index] / count,
                roughness_p95_sum[height_index][estimator_index] / count,
                roughness_max_sum[height_index][estimator_index] / count
            );
        }
        println!();
    }

    run_bundle_gradient_resolution_study(presets)?;
    run_bundle_gradient_pose_density_study(presets)?;
    Ok(())
}

fn run_bundle_fullstroke_shading_candidates(presets: &BrushPresetEngine) -> std::io::Result<()> {
    run_swept_axial_gradient_stability_audit(presets);
    run_bristle_derivative_audit();
    run_bundle_height_gradient_audit();
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_bundle_fullstroke_shading_candidates.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "curve,pressure_profile,brush_size_px,poses,path_length_px,min_pressure,max_pressure,min_radius_px,max_radius_px,candidate,coverage_mae,coverage_rmse,coverage_max,coverage_support_mismatch,render_changed_pixels,render_mae_rgb,render_rmse_rgb,render_max_channel_error,render_changed_pixels_vs_rounded_final_field,render_mae_rgb_vs_rounded_final_field,render_max_rgb_vs_rounded_final_field,shade_mae_vs_rounded_final_field,shade_max_vs_rounded_final_field,normal_mean_angle_deg,normal_max_angle_deg"
    )?;

    println!("FULL-STROKE HEIGHT + NORMAL + FINAL RGB CANDIDATE MATRIX");
    println!("  actual swept renderer is the image reference; all variants use identical real dab sequences");
    println!("  rounded_current preserves production normals; analytic variants derive normals from the complete final max-unioned height map at 1 document pixel");
    let curves = [
        (StressCurve::TightCompoundInflections, "tight_compound"),
        (StressCurve::FigureEightCrossing, "figure_eight"),
    ];
    let pressure_profiles = [
        BundlePressureProfile::SteadyLow,
        BundlePressureProfile::CompoundPulse,
        BundlePressureProfile::SteadyHigh,
    ];
    let mut target_production: Option<Vec<[u8; 4]>> = None;
    let mut target_images: Option<[Vec<[u8; 4]>; 4]> = None;
    let mut fidelity_cases = 0usize;
    let mut normal_scale_angle_sum = [[0.0f64; 3]; 3];
    let mut normal_scale_angle_max = [[0.0f64; 3]; 3];
    let mut normal_scale_samples = [[0usize; 3]; 3];
    let normal_scale_pairs = [(0.5, 1.0), (1.0, 2.0), (2.0, 4.0)];
    let mut case_count = 0usize;
    let started = Instant::now();

    for brush_size in [12.0, 24.0, 36.0, 48.0, 72.0] {
        for (curve, curve_label) in curves {
            for pressure_profile in pressure_profiles {
                let case_started = Instant::now();
                let case =
                    render_bundle_fullstroke_case(presets, brush_size, curve, pressure_profile);
                for candidate_index in 1..4 {
                    for (pair_index, (first_step, second_step)) in
                        normal_scale_pairs.into_iter().enumerate()
                    {
                        let scale_metrics = compare_bundle_normal_scales(
                            &case.candidates[candidate_index].height,
                            first_step,
                            second_step,
                        );
                        let variant_index = candidate_index - 1;
                        normal_scale_angle_sum[variant_index][pair_index] +=
                            scale_metrics.angle_sum_deg;
                        normal_scale_angle_max[variant_index][pair_index] = normal_scale_angle_max
                            [variant_index][pair_index]
                            .max(scale_metrics.max_angle_deg);
                        normal_scale_samples[variant_index][pair_index] += scale_metrics.samples;
                    }
                }
                let normal_reference = &case.candidates[1];
                let mut case_rows = Vec::with_capacity(4);

                for (index, label) in BundleCandidate::ALL.into_iter().enumerate() {
                    let coverage_metrics =
                        bundle_map_metrics(&case.baseline, &case.candidates[index].height);
                    let render_metrics = bundle_render_metrics(
                        &case.baseline_image,
                        &case.baseline,
                        &case.candidate_images[index],
                        &case.candidate_images[1],
                        &case.candidates[index],
                        normal_reference,
                    );

                    if matches!(label, BundleCandidate::RoundedCurrent) {
                        assert!(
                            coverage_metrics.mae <= 1e-9
                                && coverage_metrics.max_abs <= 1e-9
                                && coverage_metrics.support_mismatch == 0,
                            "current coverage reproduction failed: size={brush_size}, curve={curve_label}, pressure={}, mae={}, max={}, support={}",
                            pressure_profile.label(),
                            coverage_metrics.mae,
                            coverage_metrics.max_abs,
                            coverage_metrics.support_mismatch
                        );
                        assert!(
                            render_metrics.changed_pixels == 0
                                && render_metrics.max_channel_error == 0,
                            "current final RGB reproduction failed: size={brush_size}, curve={curve_label}, pressure={}, changed={}, max_channel_error={}",
                            pressure_profile.label(),
                            render_metrics.changed_pixels,
                            render_metrics.max_channel_error
                        );

                        fidelity_cases += 1;
                    }

                    writeln!(
                        writer,
                        "{curve_label},{},{brush_size:.2},{},{:.6},{:.6},{:.6},{:.6},{:.6},{},{:.9},{:.9},{:.9},{},{},{:.6},{:.6},{},{},{:.6},{},{:.9},{:.9},{:.6},{:.6}",
                        pressure_profile.label(),
                        case.pose_count,
                        case.path_length,
                        case.min_pressure,
                        case.max_pressure,
                        case.min_radius,
                        case.max_radius,
                        label.label(),
                        coverage_metrics.mae,
                        coverage_metrics.rmse,
                        coverage_metrics.max_abs,
                        coverage_metrics.support_mismatch,
                        render_metrics.changed_pixels,
                        render_metrics.mae_rgb,
                        render_metrics.rmse_rgb,
                        render_metrics.max_channel_error,
                        render_metrics.changed_pixels_vs_rounded_final_field,
                        render_metrics.mae_rgb_vs_rounded_final_field,
                        render_metrics.max_rgb_vs_rounded_final_field,
                        render_metrics.shade_mae,
                        render_metrics.shade_max_error,
                        render_metrics.normal_mean_angle_deg,
                        render_metrics.normal_max_angle_deg
                    )?;

                    println!(
                        "  {curve_label:16} pressure={:24} brush={brush_size:>5.0}px poses={:>4} {:26} coverageMAE={:.6} RGB_MAE={:.3} RGB_MAX={} normalMean={:.3}deg normalMax={:.3}deg rgbVsRoundAnalytic={:.3} rgbDeltaPixels={} changed={}",
                        pressure_profile.label(),
                        case.pose_count,
                        label.label(),
                        coverage_metrics.mae,
                        render_metrics.mae_rgb,
                        render_metrics.max_channel_error,
                        render_metrics.normal_mean_angle_deg,
                        render_metrics.normal_max_angle_deg,
                        render_metrics.mae_rgb_vs_rounded_final_field,
                        render_metrics.changed_pixels_vs_rounded_final_field,
                        render_metrics.changed_pixels
                    );
                    case_rows.push(render_metrics);
                }

                if brush_size == 36.0
                    && curve_label == "tight_compound"
                    && matches!(pressure_profile, BundlePressureProfile::CompoundPulse)
                {
                    target_production = Some(case.baseline_image.clone());
                    target_images = Some(std::array::from_fn(|i| case.candidate_images[i].clone()));
                }
                case_count += 1;
                println!(
                    "    production RGB fidelity: exact; rounded analytic vs production RGB MAE={:.4}; crossfade analytic vs production RGB MAE={:.4}; case {:.1}ms",
                    case_rows[1].mae_rgb,
                    case_rows[3].mae_rgb,
                    case_started.elapsed().as_secs_f64() * 1000.0
                );
            }
        }
    }
    writer.flush()?;

    if let (Some(production), Some(images)) = (target_production, target_images) {
        let file_stem = "oil_bristle_36px_tight_compound_pressure_pulse_final_field_normal";
        let names = [
            "rounded_current",
            "rounded_final_field_normal",
            "continuous_final_field_normal",
            "crossfade_final_field_normal",
        ];
        for (index, name) in names.into_iter().enumerate() {
            let path = output_dir.join(format!("{file_stem}_{name}.bmp"));
            write_bundle_bmp(&path, CANVAS, CANVAS, &images[index])?;
        }
        let atlas = build_bundle_visual_atlas(&production, &images);
        let atlas_path = output_dir.join(format!("{file_stem}_visual_atlas.bmp"));
        write_bundle_bmp(&atlas_path, CANVAS * 2, CANVAS * 2, &atlas)?;
        println!("  visual atlas: {}", atlas_path.display());
        println!("  individual BMPs: {file_stem}_*.bmp");
    }

    println!(
        "  completed cases={case_count}; rows={}; current renderer fidelity gates={fidelity_cases}/30; elapsed={:.2}s",
        case_count * 4,
        started.elapsed().as_secs_f64()
    );
    println!("  metrics CSV: {}", output_path.display());
    println!("  final-height normal scale sensitivity (mean/max angle across painted support):");
    for (variant_index, variant_name) in [
        "rounded_final_field",
        "continuous_final_field",
        "crossfade_final_field",
    ]
    .into_iter()
    .enumerate()
    {
        print!("    {variant_name:22}");
        for (pair_index, (first_step, second_step)) in normal_scale_pairs.iter().enumerate() {
            let count = normal_scale_samples[variant_index][pair_index].max(1) as f64;
            print!(
                " {:.1}->{:.1}px mean={:.4}deg max={:.4}deg",
                first_step,
                second_step,
                normal_scale_angle_sum[variant_index][pair_index] / count,
                normal_scale_angle_max[variant_index][pair_index]
            );
        }
        println!();
    }
    println!("  analytic normals are derived from the final max-unioned document height map; local segment FD stability is reported separately");
    println!("  all values remain normalized coverage, normal vectors and rendered RGB; no physical height units are implied");
    Ok(())
}

fn run_bundle_fullstroke_candidates(presets: &BrushPresetEngine) -> std::io::Result<()> {
    let output_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("heightfield-diagnostics");
    fs::create_dir_all(&output_dir)?;
    let output_path = output_dir.join("oil_bristle_bundle_fullstroke_candidates.csv");
    let map_path = output_dir.join("oil_bristle_bundle_fullstroke_36px_compound_map.csv");
    let mut writer = BufWriter::new(File::create(&output_path)?);
    writeln!(
        writer,
        "curve,pressure_profile,brush_size_px,poses,path_length_px,min_pressure,max_pressure,min_radius_px,max_radius_px,candidate,reference_support,candidate_support,support_mismatch_pixels,changed_pixels,mae,rmse,max_abs,reference_max_adjacent_step,reference_p95_adjacent_step,candidate_max_adjacent_step,candidate_p95_adjacent_step,reference_edges_over_005,reference_edges_over_010,candidate_edges_over_005,candidate_edges_over_010"
    )?;

    println!("FULL-STROKE BRISTLE CANDIDATE MATRIX");
    println!("  real BrushEngine dabs; actual OilSweptStrokeRenderer baseline; begin/extend/finish lifecycle preserved");
    println!("  research raster copies swept geometry and per-pixel max ledger update; production source unchanged");
    let curves = [
        (StressCurve::TightCompoundInflections, "tight_compound"),
        (StressCurve::FigureEightCrossing, "figure_eight"),
    ];
    let pressure_profiles = [
        BundlePressureProfile::SteadyLow,
        BundlePressureProfile::CompoundPulse,
        BundlePressureProfile::SteadyHigh,
    ];
    let mut target_map: Option<[Vec<f32>; 4]> = None;
    let mut target_baseline = Vec::new();
    let mut case_count = 0usize;
    let started = Instant::now();

    for brush_size in [12.0, 24.0, 36.0, 48.0, 72.0] {
        for (curve, curve_label) in curves {
            for pressure_profile in pressure_profiles {
                let case_started = Instant::now();
                let case =
                    render_bundle_fullstroke_case(presets, brush_size, curve, pressure_profile);
                let mut case_metrics = Vec::with_capacity(4);
                for (index, label) in BundleCandidate::ALL.into_iter().enumerate() {
                    let metrics =
                        bundle_map_metrics(&case.baseline, &case.candidates[index].height);
                    if matches!(label, BundleCandidate::RoundedCurrent) {
                        assert!(
                            metrics.max_abs <= 0.001,
                            "rounded research renderer diverged: size={brush_size}, curve={curve_label}, pressure={}, max={}",
                            pressure_profile.label(), metrics.max_abs
                        );
                        assert!(
                            metrics.mae <= 0.00002,
                            "rounded research MAE too high: size={brush_size}, curve={curve_label}, pressure={}, mae={}",
                            pressure_profile.label(), metrics.mae
                        );
                    }
                    writeln!(
                        writer,
                        "{curve_label},{},{brush_size:.2},{},{:.6},{:.6},{:.6},{:.6},{:.6},{},{},{},{},{},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{},{},{},{}",
                        pressure_profile.label(),
                        case.pose_count,
                        case.path_length,
                        case.min_pressure,
                        case.max_pressure,
                        case.min_radius,
                        case.max_radius,
                        label.label(),
                        metrics.reference_support,
                        metrics.candidate_support,
                        metrics.support_mismatch,
                        metrics.changed_pixels,
                        metrics.mae,
                        metrics.rmse,
                        metrics.max_abs,
                        metrics.reference_max_adjacent_step,
                        metrics.reference_p95_adjacent_step,
                        metrics.max_adjacent_step,
                        metrics.p95_adjacent_step,
                        metrics.reference_edges_over_005,
                        metrics.reference_edges_over_010,
                        metrics.edges_over_005,
                        metrics.edges_over_010
                    )?;
                    println!(
                        "  {curve_label:16} pressure={:24} brush={brush_size:>5.0}px poses={:>4} radius={:>6.2}..{:>6.2} {:17} MAE={:.7} MAX={:.7} support_delta={} refMax={:.5} candMax={:.5} refP95={:.5} candP95={:.5}",
                        pressure_profile.label(),
                        case.pose_count,
                        case.min_radius,
                        case.max_radius,
                        label.label(),
                        metrics.mae,
                        metrics.max_abs,
                        metrics.support_mismatch,
                        metrics.reference_max_adjacent_step,
                        metrics.max_adjacent_step,
                        metrics.reference_p95_adjacent_step,
                        metrics.p95_adjacent_step
                    );
                    case_metrics.push(metrics);
                }

                if brush_size == 36.0
                    && curve_label == "tight_compound"
                    && matches!(pressure_profile, BundlePressureProfile::CompoundPulse)
                {
                    target_baseline = case.baseline.clone();
                    target_map = Some(std::array::from_fn(|i| case.candidates[i].height.clone()));
                }
                case_count += 1;
                let fidelity = &case_metrics[0];
                println!(
                    "    fidelity gate: rounded MAE={:.9} MAX={:.9}; case {:.1}ms",
                    fidelity.mae,
                    fidelity.max_abs,
                    case_started.elapsed().as_secs_f64() * 1000.0
                );
            }
        }
    }
    writer.flush()?;

    if let Some(maps) = target_map {
        let mut map_writer = BufWriter::new(File::create(&map_path)?);
        writeln!(
            map_writer,
            "x,y,production_ledger,rounded_current,rounded_final_field_normal,continuous_final_field_normal,crossfade_final_field_normal"
        )?;
        for y in 128..384 {
            for x in 128..384 {
                let i = y * CANVAS + x;
                writeln!(
                    map_writer,
                    "{x},{y},{:.8},{:.8},{:.8},{:.8},{:.8}",
                    target_baseline[i], maps[0][i], maps[1][i], maps[2][i], maps[3][i]
                )?;
            }
        }
        map_writer.flush()?;
    }
    println!(
        "  completed cases={case_count}; candidate rows={}; elapsed={:.2}s",
        case_count * 4,
        started.elapsed().as_secs_f64()
    );
    println!("  metrics CSV: {}", output_path.display());
    println!("  36px compound ROI map: {}", map_path.display());
    println!("  support threshold=0.002; MAE/RMSE over union support; gradient percentiles include edges touching stroke support only");
    Ok(())
}
