//! Persistent-height operator study driven by real Aladyn oil renderer outputs.
//! This is an isolated numerical benchmark: it does not alter production layers,
//! history, compositor, document format, or material renderer semantics.

use aladyn_engine::brush::materials::{
    MaterialRenderContext, OilSweptStrokeRenderer, StrokeInkLedger,
};
use aladyn_engine::brush::{BrushEngine, BrushPresetEngine};
use aladyn_engine::canvas::{SparseTileGrid, TILE_SIZE};
use aladyn_engine::utils::{ColorRGBA, PixelFormat, PointerSample, SymmetryMode};
use std::hint::black_box;
use std::time::Instant;

const WIDTH: usize = 1024;
const HEIGHT: usize = 768;
const PATH_TABLE_SIZE: usize = 8192;
const HISTORY_PASSES: [usize; 6] = [1, 2, 5, 10, 25, 50];
const STRENGTHS: [f32; 3] = [0.25, 0.50, 1.0];
const OP_WARMUPS: usize = 2;
const OP_SAMPLES: usize = 5;
const BINS: usize = 2048;
const ACTIVE_EPSILON: f32 = 0.002;

#[derive(Clone, Copy)]
enum Orientation {
    Horizontal,
    Vertical,
    TopEdge,
}

#[derive(Clone, Copy)]
struct PathShape {
    id: &'static str,
    amplitude: f64,
    cycles: f64,
    orientation: Orientation,
}

const PATHS: [PathShape; 5] = [
    PathShape {
        id: "horizontal",
        amplitude: 0.0,
        cycles: 1.0,
        orientation: Orientation::Horizontal,
    },
    PathShape {
        id: "vertical",
        amplitude: 0.0,
        cycles: 1.0,
        orientation: Orientation::Vertical,
    },
    PathShape {
        id: "broad_curve",
        amplitude: 230.0,
        cycles: 1.5,
        orientation: Orientation::Horizontal,
    },
    PathShape {
        id: "tight_turns",
        amplitude: 250.0,
        cycles: 4.0,
        orientation: Orientation::Horizontal,
    },
    PathShape {
        id: "top_edge",
        amplitude: 0.0,
        cycles: 1.0,
        orientation: Orientation::TopEdge,
    },
];

const BRUSH_SIZES: [f64; 2] = [42.0, 84.0];

#[derive(Clone)]
struct RealStroke {
    id: String,
    pose_count: usize,
    render_median_ms: f64,
    field: Vec<f32>,
    hash: u64,
}

#[derive(Clone, Copy, Debug)]
enum Deposition {
    MaxUnion,
    Additive,
    AdditiveCapOne,
    ProbabilisticUnion,
    OpticalDepthEncoded,
}

const DEPOSITIONS: [Deposition; 5] = [
    Deposition::MaxUnion,
    Deposition::Additive,
    Deposition::AdditiveCapOne,
    Deposition::ProbabilisticUnion,
    Deposition::OpticalDepthEncoded,
];

impl Deposition {
    fn label(self) -> &'static str {
        match self {
            Self::MaxUnion => "max_union",
            Self::Additive => "additive_unbounded",
            Self::AdditiveCapOne => "additive_cap_1",
            Self::ProbabilisticUnion => "probabilistic_union",
            Self::OpticalDepthEncoded => "optical_depth_encoded",
        }
    }

    fn is_bounded(self) -> bool {
        !matches!(self, Self::Additive)
    }
}

#[derive(Clone, Copy)]
enum BoundaryPolicy {
    Clip,
    Clamp,
}

impl BoundaryPolicy {
    fn label(self) -> &'static str {
        match self {
            Self::Clip => "clip_outside_canvas",
            Self::Clamp => "clamp_to_edge",
        }
    }
}

#[derive(Clone, Copy)]
enum BlurBoundary {
    Zero,
    Reflect,
}

impl BlurBoundary {
    fn label(self) -> &'static str {
        match self {
            Self::Zero => "zero_extension",
            Self::Reflect => "reflect_no_flux",
        }
    }
}

#[derive(Clone, Copy)]
struct FieldStats {
    mass: f64,
    active_pixels: usize,
    active_percent: f64,
    mean_active: f64,
    p50_active: f32,
    p95_active: f32,
    p99_active: f32,
    max: f32,
    saturated_pixels: usize,
    saturated_percent_active: f64,
    rms_gradient: f64,
}

fn path_point(t: f64, shape: PathShape) -> (f64, f64) {
    match shape.orientation {
        Orientation::Horizontal => (
            80.0 + 864.0 * t,
            HEIGHT as f64 * 0.5
                + shape.amplitude * (std::f64::consts::TAU * shape.cycles * t).sin(),
        ),
        Orientation::Vertical => (
            WIDTH as f64 * 0.5 + shape.amplitude * (std::f64::consts::TAU * shape.cycles * t).sin(),
            80.0 + 608.0 * t,
        ),
        Orientation::TopEdge => (80.0 + 864.0 * t, 18.0),
    }
}

fn tangent(t: f64, shape: PathShape) -> f64 {
    let wave = shape.amplitude
        * std::f64::consts::TAU
        * shape.cycles
        * (std::f64::consts::TAU * shape.cycles * t).cos();
    match shape.orientation {
        Orientation::Horizontal | Orientation::TopEdge => wave.atan2(864.0),
        Orientation::Vertical => 608.0f64.atan2(wave),
    }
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
) -> (Vec<f32>, usize, f64) {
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

    let intervals = (path_length / 1000.0 * input_rate_hz).round().max(1.0) as usize;
    let pose_target = intervals + 1;
    let pose_spacing = path_length / intervals as f64;
    let started = Instant::now();

    let mut final_dab = None;
    let mut final_distance = 0.0;

    for pose_index in 0..pose_target {
        let distance = if pose_index + 1 == pose_target {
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
            WIDTH as f64,
            HEIGHT as f64,
            SymmetryMode::None,
            None,
        );
        assert_eq!(dabs.len(), 1, "oil preset must produce one pose");

        let dab = &dabs[0];
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: WIDTH as f64,
            canvas_height: HEIGHT as f64,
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
            canvas_width: WIDTH as f64,
            canvas_height: HEIGHT as f64,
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
    let mut field = vec![0.0f32; WIDTH * HEIGHT];

    for ty in 0..HEIGHT.div_ceil(TILE_SIZE) as i32 {
        for tx in 0..WIDTH.div_ceil(TILE_SIZE) as i32 {
            let Some(plane) = ledger.get_plane(tx, ty) else {
                continue;
            };
            for local_y in 0..TILE_SIZE {
                let y = ty as usize * TILE_SIZE + local_y;
                if y >= HEIGHT {
                    continue;
                }
                for local_x in 0..TILE_SIZE {
                    let x = tx as usize * TILE_SIZE + local_x;
                    if x >= WIDTH {
                        continue;
                    }
                    let local_index = local_y * TILE_SIZE + local_x;
                    field[y * WIDTH + x] = plane.coverage[local_index];
                }
            }
        }
    }

    let pose_count = pose_target;
    assert!(field.iter().any(|value| *value > ACTIVE_EPSILON));
    (field, pose_count, render_ms)
}

fn hash_field(field: &[f32]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for value in field {
        for byte in value.to_bits().to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    hash
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn render_real_stroke(
    shape: PathShape,
    brush_size: f64,
    input_rate_hz: f64,
    presets: &BrushPresetEngine,
) -> RealStroke {
    let (reference, pose_count, _) =
        render_real_stroke_once(shape, brush_size, input_rate_hz, presets);
    let expected_hash = hash_field(&reference);
    let mut timings = Vec::with_capacity(3);
    let mut final_field = reference;

    // Three measured native renders; every f32 height bit must match.
    for _ in 0..3 {
        let (candidate, candidate_poses, render_ms) =
            render_real_stroke_once(shape, brush_size, input_rate_hz, presets);
        assert_eq!(pose_count, candidate_poses);
        assert_eq!(
            expected_hash,
            hash_field(&candidate),
            "same renderer workload must produce identical height bits"
        );
        timings.push(render_ms);
        final_field = candidate;
    }

    RealStroke {
        id: format!(
            "{}_{}px_{}hz",
            shape.id, brush_size as usize, input_rate_hz as usize
        ),
        pose_count,
        render_median_ms: median(timings),
        field: final_field,
        hash: expected_hash,
    }
}

fn field_mass(field: &[f32]) -> f64 {
    field.iter().map(|value| *value as f64).sum()
}

fn field_max(field: &[f32]) -> f32 {
    field.iter().copied().fold(0.0f32, f32::max)
}

fn field_stats(field: &[f32]) -> FieldStats {
    let mut mass = 0.0f64;
    let mut active_sum = 0.0f64;
    let mut active_pixels = 0usize;
    let mut saturated_pixels = 0usize;
    let mut max = 0.0f32;

    for &value in field {
        assert!(
            value.is_finite() && value >= -1e-6,
            "field must be finite and nonnegative"
        );
        mass += value as f64;
        max = max.max(value);
        if value > ACTIVE_EPSILON {
            active_pixels += 1;
            active_sum += value as f64;
        }
        if value >= 0.99 {
            saturated_pixels += 1;
        }
    }

    let mut histogram = [0usize; BINS];
    if active_pixels > 0 && max > 0.0 {
        for &value in field {
            if value > ACTIVE_EPSILON {
                let normalized = (value / max).clamp(0.0, 1.0);
                let index = (normalized * (BINS - 1) as f32).round() as usize;
                histogram[index.min(BINS - 1)] += 1;
            }
        }
    }

    let percentile = |percent: usize| -> f32 {
        if active_pixels == 0 || max == 0.0 {
            return 0.0;
        }
        let target = (active_pixels - 1) * percent / 100;
        let mut cumulative = 0usize;
        for (index, count) in histogram.iter().enumerate() {
            cumulative += *count;
            if cumulative > target {
                return index as f32 / (BINS - 1) as f32 * max;
            }
        }
        max
    };

    let mut gradient_sum_sq = 0.0f64;
    let mut gradient_samples = 0usize;
    for y in 1..HEIGHT - 1 {
        for x in 1..WIDTH - 1 {
            let index = y * WIDTH + x;
            let dx = (field[index + 1] - field[index - 1]) as f64 * 0.5;
            let dy = (field[index + WIDTH] - field[index - WIDTH]) as f64 * 0.5;
            gradient_sum_sq += dx * dx + dy * dy;
            gradient_samples += 1;
        }
    }

    FieldStats {
        mass,
        active_pixels,
        active_percent: active_pixels as f64 / field.len() as f64 * 100.0,
        mean_active: active_sum / active_pixels.max(1) as f64,
        p50_active: percentile(50),
        p95_active: percentile(95),
        p99_active: percentile(99),
        max,
        saturated_pixels,
        saturated_percent_active: saturated_pixels as f64 / active_pixels.max(1) as f64 * 100.0,
        rms_gradient: (gradient_sum_sq / gradient_samples.max(1) as f64).sqrt(),
    }
}

fn apply_deposition(dst: &mut [f32], src: &[f32], operation: Deposition, strength: f32) {
    assert_eq!(dst.len(), src.len());
    for (height, &incoming) in dst.iter_mut().zip(src.iter()) {
        let deposit = incoming * strength;
        *height = match operation {
            Deposition::MaxUnion => height.max(deposit),
            Deposition::Additive => *height + deposit,
            Deposition::AdditiveCapOne => (*height + deposit).min(1.0),
            Deposition::ProbabilisticUnion => *height + deposit - *height * deposit,
            Deposition::OpticalDepthEncoded => {
                let optical_depth = if deposit >= 1.0 {
                    f32::INFINITY
                } else {
                    -(-deposit).ln_1p()
                };
                1.0 - (1.0 - *height) * (-optical_depth).exp()
            }
        };
    }
}

fn repeated_deposition(
    source: &[f32],
    operation: Deposition,
    strength: f32,
    passes: usize,
) -> Vec<f32> {
    if matches!(operation, Deposition::OpticalDepthEncoded) {
        // Store optical depth tau, add tau per independent stroke, then expose
        // normalized height H=1-exp(-tau). Input renderer coverage is converted
        // once per deposit, not mixed directly with tau.
        let mut optical_depth = vec![0.0f32; source.len()];
        for _ in 0..passes {
            for (depth, &coverage) in optical_depth.iter_mut().zip(source.iter()) {
                let deposit = (coverage * strength).clamp(0.0, 1.0);
                *depth += if deposit >= 1.0 {
                    f32::INFINITY
                } else {
                    -(-deposit).ln_1p()
                };
            }
        }
        return optical_depth
            .into_iter()
            .map(|depth| 1.0 - (-depth).exp())
            .collect();
    }

    let mut result = vec![0.0f32; source.len()];
    for _ in 0..passes {
        apply_deposition(&mut result, source, operation, strength);
    }
    result
}

fn measure_deposition_time(
    source: &[f32],
    operation: Deposition,
    strength: f32,
    passes: usize,
) -> f64 {
    let mut times = Vec::with_capacity(OP_SAMPLES);

    for _ in 0..OP_WARMUPS {
        black_box(repeated_deposition(source, operation, strength, passes));
    }
    for _ in 0..OP_SAMPLES {
        let started = Instant::now();
        let result = repeated_deposition(source, operation, strength, passes);
        black_box(&result);
        times.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    median(times)
}

fn max_field_delta(left: &[f32], right: &[f32]) -> f32 {
    left.iter()
        .zip(right.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max)
}

fn combine_two(left: &[f32], right: &[f32], operation: Deposition) -> Vec<f32> {
    let mut output = left.to_vec();
    apply_deposition(&mut output, right, operation, 1.0);
    output
}

fn combine_order(fields: [&[f32]; 3], operation: Deposition, order: [usize; 3]) -> Vec<f32> {
    let mut output = vec![0.0f32; fields[0].len()];
    for index in order {
        apply_deposition(&mut output, fields[index], operation, 1.0);
    }
    output
}

fn overlap_pixels(left: &[f32], right: &[f32]) -> usize {
    left.iter()
        .zip(right.iter())
        .filter(|(a, b)| **a > ACTIVE_EPSILON && **b > ACTIVE_EPSILON)
        .count()
}

fn forward_splat(source: &[f32], dx: f64, dy: f64, boundary: BoundaryPolicy) -> Vec<f32> {
    let mut output = vec![0.0f32; source.len()];

    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let value = source[y * WIDTH + x];
            if value <= 0.0 {
                continue;
            }

            let target_x = x as f64 + dx;
            let target_y = y as f64 + dy;
            let floor_x = target_x.floor() as i32;
            let floor_y = target_y.floor() as i32;
            let fraction_x = (target_x - floor_x as f64) as f32;
            let fraction_y = (target_y - floor_y as f64) as f32;

            for (offset_x, weight_x) in [(0, 1.0 - fraction_x), (1, fraction_x)] {
                for (offset_y, weight_y) in [(0, 1.0 - fraction_y), (1, fraction_y)] {
                    let mut destination_x = floor_x + offset_x;
                    let mut destination_y = floor_y + offset_y;
                    if matches!(boundary, BoundaryPolicy::Clamp) {
                        destination_x = destination_x.clamp(0, WIDTH as i32 - 1);
                        destination_y = destination_y.clamp(0, HEIGHT as i32 - 1);
                    } else if destination_x < 0
                        || destination_y < 0
                        || destination_x >= WIDTH as i32
                        || destination_y >= HEIGHT as i32
                    {
                        continue;
                    }

                    let weight = weight_x * weight_y;
                    let index = destination_y as usize * WIDTH + destination_x as usize;
                    output[index] += value * weight;
                }
            }
        }
    }

    output
}

fn blur_axis(source: &[f32], horizontal: bool, boundary: BlurBoundary) -> Vec<f32> {
    let mut output = vec![0.0f32; source.len()];

    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let index = y * WIDTH + x;
            let (negative, positive) = if horizontal {
                (x as i32 - 1, x as i32 + 1)
            } else {
                (y as i32 - 1, y as i32 + 1)
            };
            let limit = if horizontal {
                WIDTH as i32
            } else {
                HEIGHT as i32
            };
            let center = source[index];

            let sample = |coordinate: i32, current: f32| -> f32 {
                if (0..limit).contains(&coordinate) {
                    if horizontal {
                        source[y * WIDTH + coordinate as usize]
                    } else {
                        source[coordinate as usize * WIDTH + x]
                    }
                } else {
                    match boundary {
                        BlurBoundary::Zero => 0.0,
                        BlurBoundary::Reflect => current,
                    }
                }
            };

            let left = sample(negative, center);
            let right = sample(positive, center);
            output[index] = 0.25 * left + 0.50 * center + 0.25 * right;
        }
    }

    output
}

fn diffuse(source: &[f32], iterations: usize, boundary: BlurBoundary) -> Vec<f32> {
    let mut current = source.to_vec();
    for _ in 0..iterations {
        let horizontal = blur_axis(&current, true, boundary);
        current = blur_axis(&horizontal, false, boundary);
    }
    current
}

fn erase_vertical_band(source: &[f32], center_x: usize, half_width: usize) -> Vec<f32> {
    let mut output = source.to_vec();
    let min_x = center_x.saturating_sub(half_width);
    let max_x = (center_x + half_width).min(WIDTH - 1);
    for y in 0..HEIGHT {
        for x in min_x..=max_x {
            output[y * WIDTH + x] = 0.0;
        }
    }
    output
}

fn time_operation(mut operation: impl FnMut() -> Vec<f32>) -> f64 {
    let mut samples = Vec::with_capacity(OP_SAMPLES);
    for _ in 0..OP_WARMUPS {
        black_box(operation());
    }
    for _ in 0..OP_SAMPLES {
        let started = Instant::now();
        let result = operation();
        black_box(&result);
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    median(samples)
}

fn report_stats(label: &str, stats: FieldStats) {
    println!(
        "  {label}: mass={:.3} active={} ({:.3}%) mean_active={:.5} p50={:.5} p95={:.5} p99={:.5} max={:.5} saturated={} ({:.2}% active) rms_gradient={:.6}",
        stats.mass,
        stats.active_pixels,
        stats.active_percent,
        stats.mean_active,
        stats.p50_active,
        stats.p95_active,
        stats.p99_active,
        stats.max,
        stats.saturated_pixels,
        stats.saturated_percent_active,
        stats.rms_gradient
    );
}

fn report_deposition(source: &[f32]) {
    println!("\n=== REPEATED DEPOSITION: same physical stroke applied as independent strokes ===");
    println!(
        "source_mass={:.3}; source_max={:.6}",
        field_mass(source),
        field_max(source)
    );
    println!("operation,strength,passes,mass,active_pixels,max,saturated_pct_active");

    for operation in DEPOSITIONS {
        for strength in STRENGTHS {
            for passes in HISTORY_PASSES {
                let result = repeated_deposition(source, operation, strength, passes);
                let stats = field_stats(&result);
                println!(
                    "{},{:.2},{},{:.3},{},{:.6},{:.2}",
                    operation.label(),
                    strength,
                    passes,
                    stats.mass,
                    stats.active_pixels,
                    stats.max,
                    stats.saturated_percent_active
                );
                if operation.is_bounded() {
                    assert!(
                        stats.max <= 1.00001,
                        "bounded operator exceeded unit interval"
                    );
                }
                assert!(result
                    .iter()
                    .all(|value| value.is_finite() && *value >= -1e-6));
            }
        }

        let timing = measure_deposition_time(source, operation, 1.0, 50);
        println!(
            "timing: op={} passes=50 strength=1.0 median={:.3}ms",
            operation.label(),
            timing
        );
    }
}

fn report_fusion_order(horizontal: &[f32], vertical: &[f32], curved: &[f32]) {
    println!("\n=== MULTI-STROKE FUSION / ORDER INVARIANTS ===");
    println!(
        "overlap_pixels horizontal-vertical={} horizontal-curve={} vertical-curve={}",
        overlap_pixels(horizontal, vertical),
        overlap_pixels(horizontal, curved),
        overlap_pixels(vertical, curved)
    );

    let fields = [horizontal, vertical, curved];
    for operation in DEPOSITIONS {
        let abc = combine_order(fields, operation, [0, 1, 2]);
        let bca = combine_order(fields, operation, [1, 2, 0]);
        let cab = combine_order(fields, operation, [2, 0, 1]);
        let ab_then_c = combine_two(
            &combine_two(horizontal, vertical, operation),
            curved,
            operation,
        );
        let a_then_bc = combine_two(
            horizontal,
            &combine_two(vertical, curved, operation),
            operation,
        );

        let order_delta = max_field_delta(&abc, &bca).max(max_field_delta(&abc, &cab));
        let associativity_delta = max_field_delta(&ab_then_c, &a_then_bc);
        let same_stroke = combine_two(horizontal, horizontal, operation);
        let idempotence_delta = max_field_delta(horizontal, &same_stroke);
        let stats = field_stats(&abc);
        let optical_equivalence = if matches!(operation, Deposition::OpticalDepthEncoded) {
            let probabilistic = combine_order(fields, Deposition::ProbabilisticUnion, [0, 1, 2]);
            max_field_delta(&abc, &probabilistic)
        } else {
            0.0
        };

        println!(
            "op={} mass={:.3} max={:.5} active={} order_max_delta={:.9} assoc_max_delta={:.9} duplicate_stroke_delta={:.9} optical_equivalence_delta={:.9}",
            operation.label(),
            stats.mass,
            stats.max,
            stats.active_pixels,
            order_delta,
            associativity_delta,
            idempotence_delta,
            optical_equivalence
        );

        assert!(
            order_delta < 2e-5,
            "operation must be commutative within float tolerance"
        );
        if matches!(operation, Deposition::OpticalDepthEncoded) {
            assert!(
                optical_equivalence < 2e-6,
                "optical-depth encoding must match probabilistic union"
            );
        }
        assert!(
            associativity_delta < 2e-5,
            "operation must be associative within float tolerance"
        );
        if matches!(operation, Deposition::MaxUnion) {
            assert!(idempotence_delta == 0.0, "max must be idempotent");
        }
    }
}

fn report_redistribution(field: &[f32]) {
    println!("\n=== REDISTRIBUTION OPERATORS ===");
    let source_stats = field_stats(field);
    report_stats("source", source_stats);

    for boundary in [BoundaryPolicy::Clip, BoundaryPolicy::Clamp] {
        let moved = forward_splat(field, -100.25, 0.375, boundary);
        let stats = field_stats(&moved);
        let relative_mass_delta =
            (stats.mass - source_stats.mass) / source_stats.mass.max(f64::MIN_POSITIVE);
        let elapsed = time_operation(|| forward_splat(field, -100.25, 0.375, boundary));
        println!(
            "forward_splat boundary={} dx=-100.25 dy=0.375 mass_delta={:.6}% peak={:.6} active={} rms_gradient={:.6} median={:.3}ms",
            boundary.label(),
            relative_mass_delta * 100.0,
            stats.max,
            stats.active_pixels,
            stats.rms_gradient,
            elapsed
        );
        match boundary {
            BoundaryPolicy::Clamp => {
                assert!(
                    relative_mass_delta.abs() < 0.0001,
                    "clamped splat should conserve mass"
                );
            }
            BoundaryPolicy::Clip => {
                assert!(
                    relative_mass_delta <= 0.0001,
                    "clipped splat cannot create mass"
                );
            }
        }
    }

    for boundary in [BlurBoundary::Zero, BlurBoundary::Reflect] {
        for iterations in [1usize, 5, 20] {
            let blurred = diffuse(field, iterations, boundary);
            let stats = field_stats(&blurred);
            let relative_mass_delta =
                (stats.mass - source_stats.mass) / source_stats.mass.max(f64::MIN_POSITIVE);
            let elapsed = time_operation(|| diffuse(field, iterations, boundary));
            println!(
                "diffusion boundary={} iterations={} mass_delta={:.6}% peak={:.6} active={} p95={:.6} rms_gradient={:.6} median={:.3}ms",
                boundary.label(),
                iterations,
                relative_mass_delta * 100.0,
                stats.max,
                stats.active_pixels,
                stats.p95_active,
                stats.rms_gradient,
                elapsed
            );
            match boundary {
                BlurBoundary::Reflect => {
                    assert!(
                        relative_mass_delta.abs() < 0.0001,
                        "reflective diffusion should conserve mass"
                    );
                }
                BlurBoundary::Zero => {
                    assert!(
                        relative_mass_delta <= 0.0001,
                        "zero extension cannot create mass"
                    );
                }
            }
        }
    }

    let erased = erase_vertical_band(field, WIDTH / 2, 20);
    let erased_stats = field_stats(&erased);
    let removed =
        (source_stats.mass - erased_stats.mass) / source_stats.mass.max(f64::MIN_POSITIVE);
    println!(
        "eraser_band width=41px mass_removed={:.6}% peak={:.6} active={} (subtractive by design)",
        removed * 100.0,
        erased_stats.max,
        erased_stats.active_pixels
    );
    assert!(erased_stats.mass <= source_stats.mass);
}

fn run() {
    println!("Persistent Heightfield operator study (isolated, real oil strokes)");
    println!(
        "canvas={}x{} tile={}x{}; path kinds={}; brush sizes={:?}; input=60Hz",
        WIDTH,
        HEIGHT,
        TILE_SIZE,
        TILE_SIZE,
        PATHS.len(),
        BRUSH_SIZES
    );

    let presets = BrushPresetEngine::new();
    let mut workloads = Vec::new();

    for shape in PATHS {
        for brush_size in BRUSH_SIZES {
            let stroke = render_real_stroke(shape, brush_size, 60.0, &presets);
            let stats = field_stats(&stroke.field);
            println!(
                "render id={} poses={} median={:.3}ms hash={:016x} active={} max={:.6} mass={:.3}",
                stroke.id,
                stroke.pose_count,
                stroke.render_median_ms,
                stroke.hash,
                stats.active_pixels,
                stats.max,
                stats.mass
            );
            workloads.push(stroke);
        }
    }

    let horizontal = workloads
        .iter()
        .find(|stroke| stroke.id == "horizontal_42px_60hz")
        .expect("horizontal reference stroke");
    let vertical = workloads
        .iter()
        .find(|stroke| stroke.id == "vertical_42px_60hz")
        .expect("vertical reference stroke");
    let curved = workloads
        .iter()
        .find(|stroke| stroke.id == "broad_curve_42px_60hz")
        .expect("curved reference stroke");
    let edge = workloads
        .iter()
        .find(|stroke| stroke.id == "top_edge_84px_60hz")
        .expect("edge reference stroke");

    println!("\n=== REPEATED STROKE BASELINE ===");
    report_stats("horizontal_42px", field_stats(&horizontal.field));
    report_deposition(&horizontal.field);
    report_fusion_order(&horizontal.field, &vertical.field, &curved.field);
    report_redistribution(&edge.field);

    println!("\nAll operator invariants passed. Production architecture remains unchanged.");
}

fn main() {
    std::thread::Builder::new()
        .name("heightfield-operator-study".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(run)
        .expect("failed to start operator study")
        .join()
        .expect("operator study panicked");
}
