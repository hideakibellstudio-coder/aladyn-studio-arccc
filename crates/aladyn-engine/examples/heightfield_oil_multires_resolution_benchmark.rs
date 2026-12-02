//! Multi-resolution Heightfield benchmark using direct subpixel phases of the real oil renderer.
//! 1x, 2x and 4x candidates are independently rendered; no upsampling creates the reference.
//! The sampled signal is StrokeInkLedger.coverage, not persistent surface height or micrometers.
//! This measures software sampling and storage behavior, not physical paint topography.

use aladyn_engine::brush::materials::{
    MaterialRenderContext, OilSweptStrokeRenderer, StrokeInkLedger,
};
use aladyn_engine::brush::{BrushEngine, BrushPresetEngine};
use aladyn_engine::canvas::{SparseTileGrid, TILE_SIZE};
use aladyn_engine::utils::{ColorRGBA, PixelFormat, PointerSample, SymmetryMode};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::hint::black_box;
use std::mem::size_of;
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
    println!("\nCompleted six resolution scenes plus three convergence scenes; no physical units or calibration are implied.");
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
