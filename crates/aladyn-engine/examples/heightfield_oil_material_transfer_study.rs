//! Evidence study connecting the real BrushEngine input path to OilSweptStrokeRenderer.
//!
//! This example measures the renderer's actual per-stroke relief ledger. It does NOT
//! convert that dimensionless signal into physical volume: the production renderer
//! currently has no thickness scale, DPI, or material reservoir contract.
use aladyn_engine::brush::materials::{
    MaterialRenderContext, OilSweptStrokeRenderer, StrokeInkLedger,
};
use aladyn_engine::brush::preset::BrushPreset;
use aladyn_engine::brush::{BrushEngine, BrushPresetEngine};
use aladyn_engine::canvas::{SparseTileGrid, TILE_SIZE};
use aladyn_engine::utils::{ColorRGBA, PixelFormat, PointerSample, SymmetryMode};
use std::time::Instant;

const WIDTH: usize = 768;
const HEIGHT: usize = 256;
const START_X: f64 = 128.0;
const START_Y: f64 = 128.0;
const PATH_LENGTH: f64 = 512.0;
const PIXELS_PER_TILE: usize = TILE_SIZE * TILE_SIZE;

#[derive(Debug, Clone, Copy)]
struct LedgerMetrics {
    active_pixels: usize,
    active_tiles: usize,
    peak_relief: f64,
    mean_active_relief: f64,
    p95_active_relief: f64,
    relief_integral_px2: f64,
    hash: u64,
}

#[derive(Debug, Clone, Copy)]
struct StrokeMetrics {
    ledger: LedgerMetrics,
    pose_count: usize,
    min_radius_px: f64,
    max_radius_px: f64,
    min_dab_opacity: f64,
    max_dab_opacity: f64,
    processing_ms: f64,
    renderer_covered_pixels: u64,
    renderer_deposited_pixels: u64,
}

fn oil_preset(size_px: f64) -> BrushPreset {
    let presets = BrushPresetEngine::new();
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = size_px;
    preset.texture_strength = 0.0;
    preset.wet_mix = 0.0;
    preset
}

fn pressure_wave(progress: f64) -> f64 {
    0.30 + 0.65 * (0.5 - 0.5 * (progress * std::f64::consts::TAU * 1.5).cos())
}

fn percentile(sorted_values: &[f64], fraction: f64) -> f64 {
    if sorted_values.is_empty() {
        return 0.0;
    }
    let index = ((sorted_values.len() - 1) as f64 * fraction)
        .round()
        .clamp(0.0, (sorted_values.len() - 1) as f64) as usize;
    sorted_values[index]
}

fn measure_ledger(ledger: &StrokeInkLedger) -> LedgerMetrics {
    let tiles_x = WIDTH.div_ceil(TILE_SIZE);
    let tiles_y = HEIGHT.div_ceil(TILE_SIZE);
    let mut active_values = Vec::new();
    let mut relief_integral_px2 = 0.0f64;
    let mut peak_relief = 0.0f64;
    let mut active_pixels = 0usize;
    let mut hash = 0xcbf29ce484222325u64;

    // Fixed tile traversal makes the fingerprint independent of HashMap iteration order.
    for ty in 0..tiles_y {
        for tx in 0..tiles_x {
            let plane = ledger.get_plane(tx as i32, ty as i32);
            for index in 0..PIXELS_PER_TILE {
                let value = plane.map(|tile| tile.coverage[index]).unwrap_or(0.0);
                let value_f64 = value as f64;
                if value > 0.0 {
                    active_pixels += 1;
                    active_values.push(value_f64);
                    relief_integral_px2 += value_f64;
                    peak_relief = peak_relief.max(value_f64);
                }
                for byte in value.to_bits().to_le_bytes() {
                    hash ^= byte as u64;
                    hash = hash.wrapping_mul(0x100000001b3);
                }
            }
        }
    }

    active_values.sort_by(f64::total_cmp);
    let mean_active_relief = if active_values.is_empty() {
        0.0
    } else {
        active_values.iter().sum::<f64>() / active_values.len() as f64
    };

    LedgerMetrics {
        active_pixels,
        active_tiles: ledger.active_planes_count(),
        peak_relief,
        mean_active_relief,
        p95_active_relief: percentile(&active_values, 0.95),
        relief_integral_px2,
        hash,
    }
}

fn render_stroke<P, T>(
    mut preset: BrushPreset,
    sample_count: usize,
    duration_ms: f64,
    pressure_at: P,
    tilt_at: T,
) -> StrokeMetrics
where
    P: Fn(f64) -> f64,
    T: Fn(f64) -> (f64, f64),
{
    assert!(sample_count >= 2);
    assert!(duration_ms.is_finite() && duration_ms > 0.0);

    // Keep the actual Oil brush preset contract. No synthetic material field is injected.
    preset.follow_trajectory = true;
    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let mut ledger = StrokeInkLedger::new();
    let mut renderer = OilSweptStrokeRenderer::new();

    let started = Instant::now();
    let mut min_radius_px = f64::INFINITY;
    let mut max_radius_px = 0.0f64;
    let mut min_dab_opacity = f64::INFINITY;
    let mut max_dab_opacity = 0.0f64;
    let mut previous_position: Option<(f64, f64)> = None;
    let mut previous_timestamp_ms: Option<f64> = None;

    for index in 0..sample_count {
        let progress = index as f64 / (sample_count - 1) as f64;
        let x = START_X + PATH_LENGTH * progress;
        let y = START_Y;
        let timestamp_ms = duration_ms * progress;
        let pressure = pressure_at(progress).clamp(0.0, 1.0);
        let (tilt_x, tilt_y) = tilt_at(progress);
        let velocity_px_ms = match (previous_position, previous_timestamp_ms) {
            (Some((previous_x, _)), Some(previous_time)) => {
                let delta_time = timestamp_ms - previous_time;
                (delta_time > 0.0).then_some((x - previous_x).abs() / delta_time)
            }
            _ => None,
        };

        let sample = PointerSample {
            x,
            y,
            pressure,
            tilt_x,
            tilt_y,
            timestamp_ms,
        };
        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            0.0,
            &preset,
            ColorRGBA::new(212, 112, 42, 255),
            WIDTH as f64,
            HEIGHT as f64,
            SymmetryMode::None,
            velocity_px_ms,
        );
        assert_eq!(dabs.len(), 1, "the study requires one dab per pointer pose");
        let dab = &dabs[0];
        min_radius_px = min_radius_px.min(dab.radius);
        max_radius_px = max_radius_px.max(dab.radius);
        min_dab_opacity = min_dab_opacity.min(dab.opacity);
        max_dab_opacity = max_dab_opacity.max(dab.opacity);

        let stroke_distance_px = PATH_LENGTH * progress;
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
            stroke_distance_px,
        };

        if index == 0 {
            let _ = renderer.begin(dab, stroke_distance_px, &preset, &mut context);
        } else {
            let _ = renderer.extend(dab, stroke_distance_px, &preset, &mut context);
        }

        previous_position = Some((x, y));
        previous_timestamp_ms = Some(timestamp_ms);
    }

    {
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
            stroke_distance_px: PATH_LENGTH,
        };
        let _ = renderer.finish_last(&preset, &mut context);
    }

    let processing_ms = started.elapsed().as_secs_f64() * 1000.0;
    let renderer_metrics = renderer.metrics();
    StrokeMetrics {
        ledger: measure_ledger(&ledger),
        pose_count: sample_count,
        min_radius_px,
        max_radius_px,
        min_dab_opacity,
        max_dab_opacity,
        processing_ms,
        renderer_covered_pixels: renderer_metrics.covered_pixels,
        renderer_deposited_pixels: renderer_metrics.deposited_pixels,
    }
}

fn print_case(name: &str, result: StrokeMetrics) {
    println!(
        "{name},poses={},radius={:.3}..{:.3}px,dab_opacity={:.4}..{:.4},active={},tiles={},peak={:.6},mean={:.6},p95={:.6},relief_integral={:.3}px2,hash={:016x},covered={},deposited={},time={:.3}ms",
        result.pose_count,
        result.min_radius_px,
        result.max_radius_px,
        result.min_dab_opacity,
        result.max_dab_opacity,
        result.ledger.active_pixels,
        result.ledger.active_tiles,
        result.ledger.peak_relief,
        result.ledger.mean_active_relief,
        result.ledger.p95_active_relief,
        result.ledger.relief_integral_px2,
        result.ledger.hash,
        result.renderer_covered_pixels,
        result.renderer_deposited_pixels,
        result.processing_ms
    );
}

fn main() {
    println!("OIL MATERIAL TRANSFER STUDY");
    println!(
        "canvas={}x{} tile={} path={:.1}px renderer=OilSweptStrokeRenderer input=BrushEngine::build_dabs_for_sample",
        WIDTH, HEIGHT, TILE_SIZE, PATH_LENGTH
    );
    println!("Relief integral is dimensionless coverage summed over pixels (normalized px^2), NOT physical volume.");

    println!("\n=== PRESSURE -> EFFECTIVE DAB GEOMETRY ===");
    for pressure in [0.10, 0.25, 0.50, 0.75, 1.00] {
        let result = render_stroke(oil_preset(36.0), 129, 1024.0, |_| pressure, |_| (0.0, 0.0));
        print_case(&format!("pressure_{pressure:.2}"), result);
    }

    println!("\n=== IMPASTO DEPTH -> RELIEF AMPLITUDE ===");
    for depth in [0.0, 0.25, 0.65, 1.0] {
        let mut preset = oil_preset(36.0);
        preset.oil_params.as_mut().unwrap().impasto_depth = depth;
        let result = render_stroke(preset, 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        print_case(&format!("impasto_{depth:.2}"), result);
    }

    println!("\n=== PAINT DEPLETION -> DISTANCE-BASED RELIEF FADE ===");
    for depletion in [0.0, 0.15, 0.50, 1.0] {
        let mut preset = oil_preset(36.0);
        preset.oil_params.as_mut().unwrap().paint_depletion = depletion;
        let result = render_stroke(preset, 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        print_case(&format!("depletion_{depletion:.2}"), result);
    }

    println!("\n=== VISCOSITY / BRISTLE GROOVES ===");
    for viscosity in [0.0, 0.5, 1.0] {
        let mut preset = oil_preset(36.0);
        preset.oil_params.as_mut().unwrap().viscosity = viscosity;
        let result = render_stroke(preset, 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        print_case(&format!("viscosity_{viscosity:.2}"), result);
    }
    for grooves in [0.0, 0.55, 1.0] {
        let mut preset = oil_preset(36.0);
        preset.oil_params.as_mut().unwrap().bristle_grooves = grooves;
        let result = render_stroke(preset, 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        print_case(&format!("grooves_{grooves:.2}"), result);
    }

    println!("\n=== BRUSH DIAMETER ===");
    for diameter in [18.0, 36.0, 72.0] {
        let result = render_stroke(oil_preset(diameter), 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        print_case(&format!("diameter_{diameter:.0}"), result);
    }

    println!("\n=== TILT INPUT PATH ===");
    let upright = render_stroke(oil_preset(36.0), 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
    let tilted = render_stroke(oil_preset(36.0), 129, 1024.0, |_| 1.0, |_| (72.0, -48.0));
    print_case("tilt_upright", upright);
    print_case("tilt_oblique", tilted);
    println!(
        "tilt_coverage_hash_equal={}",
        upright.ledger.hash == tilted.ledger.hash
    );

    println!("\n=== PRESSURE OPACITY IS NOT RELIEF VOLUME ===");
    let mut pressure_opacity_off = oil_preset(36.0);
    pressure_opacity_off.pressure_opacity = false;
    let mut pressure_opacity_on = oil_preset(36.0);
    pressure_opacity_on.pressure_opacity = true;
    let pressure_off = render_stroke(pressure_opacity_off, 129, 1024.0, pressure_wave, |_| {
        (0.0, 0.0)
    });
    let pressure_on = render_stroke(pressure_opacity_on, 129, 1024.0, pressure_wave, |_| {
        (0.0, 0.0)
    });
    print_case("pressure_opacity_off", pressure_off);
    print_case("pressure_opacity_on", pressure_on);
    println!(
        "opacity_changes_dab_alpha={} relief_hash_equal={}",
        (pressure_off.min_dab_opacity - pressure_off.max_dab_opacity).abs()
            < (pressure_on.min_dab_opacity - pressure_on.max_dab_opacity).abs(),
        pressure_off.ledger.hash == pressure_on.ledger.hash
    );

    println!("\n=== VELOCITY INPUT (IDENTICAL SPATIAL SAMPLES) ===");
    for speed_px_ms in [0.05, 0.50, 2.0] {
        let duration_ms = PATH_LENGTH / speed_px_ms;
        let result = render_stroke(oil_preset(36.0), 129, duration_ms, |_| 1.0, |_| (0.0, 0.0));
        print_case(&format!("speed_{speed_px_ms:.2}px_per_ms"), result);
    }

    println!("\n=== INPUT CADENCE (SAME STRAIGHT TRAJECTORY) ===");
    let duration_ms = PATH_LENGTH / 0.50;
    for hz in [30.0, 60.0, 120.0, 240.0] {
        let intervals = (duration_ms * hz / 1000.0).round().max(1.0) as usize;
        let result = render_stroke(
            oil_preset(36.0),
            intervals + 1,
            duration_ms,
            |_| 1.0,
            |_| (0.0, 0.0),
        );
        print_case(&format!("cadence_{hz:.0}hz"), result);
    }

    println!("\n=== INDEPENDENT STROKE REPLAY ===");
    let first = render_stroke(oil_preset(36.0), 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
    let second = render_stroke(oil_preset(36.0), 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
    print_case("independent_stroke_1", first);
    print_case("independent_stroke_2", second);
    println!(
        "independent_strokes_equal={}",
        first.ledger.hash == second.ledger.hash
    );

    println!("\n=== INTERPRETATION GUARDRAILS ===");
    println!(
        "1) DabInstance contains effective radius/opacity/shape but not raw pressure or tilt."
    );
    println!("2) Oil preset pressure_size changes radius; pressure_opacity defaults off.");
    println!(
        "3) Oil preset has no PencilParams tilt-shading contract; tilt is not applied to oil dabs."
    );
    println!("4) OilSwept relief height is a normalized signal; dab opacity is not multiplied into relief height.");
    println!("5) paint_depletion is a distance-based scalar fade, not a finite-volume reservoir.");
    println!("6) StrokeInkLedger fuses same-stroke height with max(previous, current), not additive volume.");
    println!("No production files changed; no SurfaceStore integration or physical-volume conversion was attempted.");
}

#[cfg(test)]
mod tests {
    use super::{oil_preset, pressure_wave, render_stroke};

    #[test]
    fn oil_pressure_changes_effective_radius_and_relief_footprint() {
        let low = render_stroke(oil_preset(36.0), 129, 1024.0, |_| 0.10, |_| (0.0, 0.0));
        let high = render_stroke(oil_preset(36.0), 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        assert!(low.max_radius_px < high.max_radius_px);
        assert!(low.ledger.relief_integral_px2 < high.ledger.relief_integral_px2);
    }

    #[test]
    fn oil_tilt_is_not_forwarded_into_the_oil_dab_contract() {
        let upright = render_stroke(oil_preset(36.0), 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        let tilted = render_stroke(oil_preset(36.0), 129, 1024.0, |_| 1.0, |_| (72.0, -48.0));
        assert_eq!(upright.ledger.hash, tilted.ledger.hash);
    }

    #[test]
    fn pressure_opacity_mapping_does_not_change_relief_height() {
        let mut opacity_off = oil_preset(36.0);
        opacity_off.pressure_opacity = false;
        let mut opacity_on = oil_preset(36.0);
        opacity_on.pressure_opacity = true;
        let off = render_stroke(opacity_off, 129, 1024.0, pressure_wave, |_| (0.0, 0.0));
        let on = render_stroke(opacity_on, 129, 1024.0, pressure_wave, |_| (0.0, 0.0));
        assert_eq!(off.ledger.hash, on.ledger.hash);
        assert!(off.max_dab_opacity - off.min_dab_opacity < 1e-9);
        assert!(on.max_dab_opacity - on.min_dab_opacity > 0.01);
    }

    #[test]
    fn greater_paint_depletion_reduces_integrated_relief() {
        let mut none = oil_preset(36.0);
        none.oil_params.as_mut().unwrap().paint_depletion = 0.0;
        let mut full = oil_preset(36.0);
        full.oil_params.as_mut().unwrap().paint_depletion = 1.0;
        let no_depletion = render_stroke(none, 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        let depleted = render_stroke(full, 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        assert!(depleted.ledger.relief_integral_px2 < no_depletion.ledger.relief_integral_px2);
    }

    #[test]
    fn impasto_depth_scales_the_relief_peak() {
        let mut quarter = oil_preset(36.0);
        quarter.oil_params.as_mut().unwrap().impasto_depth = 0.25;
        let mut full = oil_preset(36.0);
        full.oil_params.as_mut().unwrap().impasto_depth = 1.0;
        let low = render_stroke(quarter, 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        let high = render_stroke(full, 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        assert!((low.ledger.peak_relief / high.ledger.peak_relief - 0.25).abs() < 1e-4);
    }

    #[test]
    fn repeated_independent_stroke_replays_are_deterministic() {
        let first = render_stroke(oil_preset(36.0), 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        let second = render_stroke(oil_preset(36.0), 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        assert_eq!(first.ledger.hash, second.ledger.hash);
        assert_eq!(
            first.ledger.relief_integral_px2,
            second.ledger.relief_integral_px2
        );
    }
}

#[cfg(test)]
mod invariance_tests {
    use super::{oil_preset, render_stroke, PATH_LENGTH};

    #[test]
    fn oil_relief_is_invariant_to_timestamp_speed_without_velocity_modifiers() {
        let slow = render_stroke(
            oil_preset(36.0),
            129,
            PATH_LENGTH / 0.05,
            |_| 1.0,
            |_| (0.0, 0.0),
        );
        let fast = render_stroke(
            oil_preset(36.0),
            129,
            PATH_LENGTH / 2.0,
            |_| 1.0,
            |_| (0.0, 0.0),
        );
        assert_eq!(slow.ledger.hash, fast.ledger.hash);
    }

    #[test]
    fn oil_swept_relief_is_bitwise_invariant_to_straight_path_input_cadence() {
        let duration_ms = PATH_LENGTH / 0.50;
        let at_30_hz = render_stroke(oil_preset(36.0), 32, duration_ms, |_| 1.0, |_| (0.0, 0.0));
        let at_240_hz = render_stroke(oil_preset(36.0), 247, duration_ms, |_| 1.0, |_| (0.0, 0.0));
        assert_eq!(at_30_hz.ledger.hash, at_240_hz.ledger.hash);
    }

    #[test]
    fn high_impasto_can_exceed_one_and_is_not_a_unit_interval_coverage() {
        let mut preset = oil_preset(36.0);
        preset.oil_params.as_mut().unwrap().impasto_depth = 1.0;
        let result = render_stroke(preset, 129, 1024.0, |_| 1.0, |_| (0.0, 0.0));
        assert!(result.ledger.peak_relief > 1.0);
    }
}
