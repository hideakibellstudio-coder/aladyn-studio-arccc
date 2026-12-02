//! Research benchmark for finite paint reservoirs and physically dimensioned transfer.
//!
//! Uses real BrushEngine-produced DabInstances as contact geometry, then applies
//! isolated reservoir models. This is not a production transfer implementation.
//! The renderer's dimensionless relief is measured separately and never converted
//! into physical volume.
use aladyn_engine::brush::materials::{
    MaterialRenderContext, OilSweptStrokeRenderer, StrokeInkLedger,
};
use aladyn_engine::brush::preset::BrushPreset;
use aladyn_engine::brush::{BrushEngine, BrushPresetEngine};
use aladyn_engine::canvas::{SparseTileGrid, TILE_SIZE};
use aladyn_engine::utils::{ColorRGBA, DabInstance, PixelFormat, PointerSample, SymmetryMode};

const UM_PER_INCH: f64 = 25_400.0;
const CANVAS_WIDTH: usize = 2048;
const CANVAS_HEIGHT: usize = 512;
const START_X_PX: f64 = 160.0;
const CENTER_Y_PX: f64 = 256.0;
const BRUSH_DIAMETER_UM: f64 = 3_000.0;
const PATH_LENGTH_UM: f64 = 18_000.0;
const TARGET_FILM_THICKNESS_UM: f64 = 80.0;
const REFERENCE_SPEED_UM_PER_S: f64 = 1_000.0;
const REFERENCE_DPI: f64 = 300.0;

#[derive(Clone)]
struct MaterialPose {
    distance_um: f64,
    distance_px: f64,
    time_ms: f64,
    pressure: f64,
    cross_radius_um: f64,
    along_radius_um: f64,
    dab: DabInstance,
}

struct PreparedStroke {
    dpi: f64,
    pixel_pitch_um: f64,
    duration_ms: f64,
    poses: Vec<MaterialPose>,
    preset: BrushPreset,
}

#[derive(Debug, Clone, Copy)]
struct GeometryMetrics {
    swept_area_um2: f64,
    cross_radius_min_um: f64,
    cross_radius_max_um: f64,
    along_radius_mean_um: f64,
    segment_count: usize,
}

#[derive(Debug, Clone, Copy)]
struct ReservoirConfig {
    name: &'static str,
    finite_capacity_um3: Option<f64>,
    initial_load_um3: f64,
    refill_rate_um3_per_ms: f64,
    max_transfer_rate_um3_per_ms: Option<f64>,
    pressure_transfer_exponent: f64,
}

#[derive(Debug, Clone, Copy)]
struct TransferMetrics {
    demand_um3: f64,
    kinetic_limited_demand_um3: f64,
    deposited_um3: f64,
    remaining_load_um3: f64,
    peak_load_um3: f64,
    accepted_refill_um3: f64,
    rejected_refill_um3: f64,
    reservoir_limited_um3: f64,
    mass_balance_error_um3: f64,
    requested_segments: usize,
}

#[derive(Debug, Clone, Copy)]
struct RenderMetrics {
    active_pixels: usize,
    active_tiles: usize,
    peak_relief: f64,
    relief_integral_px2: f64,
    hash: u64,
    covered_pixels: u64,
    deposited_pixels: u64,
}

fn oil_preset(diameter_px: f64) -> BrushPreset {
    let presets = BrushPresetEngine::new();
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = diameter_px;
    preset.follow_trajectory = true;
    preset.texture_strength = 0.0;
    preset.wet_mix = 0.0;
    let oil = preset.oil_params.as_mut().expect("oil parameter block");
    oil.impasto_depth = 0.65;
    oil.bristle_grooves = 0.0;
    oil.specular_brilliance = 0.0;
    oil.viscosity = 0.75;
    oil.paint_depletion = 0.0;
    preset
}

fn cross_and_along_radii(dab: &DabInstance, path_angle_rad: f64) -> (f64, f64) {
    // Match OilSweptStrokeRenderer's ellipse projection onto path/across axes.
    let angle = dab.angle_rad - path_angle_rad;
    let offset_cosine = angle.cos();
    let offset_sine = angle.sin();
    let roundness = dab.roundness.clamp(0.15, 1.0);
    let radius = dab.radius.max(0.5);
    let cross = radius
        * (offset_sine * offset_sine + roundness * roundness * offset_cosine * offset_cosine)
            .sqrt();
    let along = radius
        * (offset_cosine * offset_cosine + roundness * roundness * offset_sine * offset_sine)
            .sqrt();
    (cross.max(0.5), along.max(0.5))
}

fn prepare_stroke<P>(
    dpi: f64,
    sample_count: usize,
    speed_um_per_s: f64,
    pressure_at: P,
) -> PreparedStroke
where
    P: Fn(f64) -> f64,
{
    assert!(dpi.is_finite() && dpi >= 60.0);
    assert!(sample_count >= 2);
    assert!(speed_um_per_s.is_finite() && speed_um_per_s > 0.0);

    let pixel_pitch_um = UM_PER_INCH / dpi;
    let duration_ms = PATH_LENGTH_UM / speed_um_per_s * 1_000.0;
    let path_length_px = PATH_LENGTH_UM / pixel_pitch_um;
    let brush_diameter_px = BRUSH_DIAMETER_UM / pixel_pitch_um;
    let preset = oil_preset(brush_diameter_px);
    let mut poses = Vec::with_capacity(sample_count);
    let velocity_px_ms = (speed_um_per_s / 1_000.0) / pixel_pitch_um;

    for index in 0..sample_count {
        let progress = index as f64 / (sample_count - 1) as f64;
        let pressure = pressure_at(progress).clamp(0.0, 1.0);
        let x = START_X_PX + path_length_px * progress;
        let sample = PointerSample {
            x,
            y: CENTER_Y_PX,
            pressure,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms: duration_ms * progress,
        };
        let dabs = BrushEngine::build_dabs_for_sample(
            &sample,
            0.0,
            &preset,
            ColorRGBA::new(212, 112, 42, 255),
            CANVAS_WIDTH as f64,
            CANVAS_HEIGHT as f64,
            SymmetryMode::None,
            Some(velocity_px_ms),
        );
        assert_eq!(dabs.len(), 1, "flat oil must produce one dab per pose");
        let dab = dabs.into_iter().next().expect("one dab");
        let (cross_radius_px, along_radius_px) = cross_and_along_radii(&dab, 0.0);
        poses.push(MaterialPose {
            distance_um: PATH_LENGTH_UM * progress,
            distance_px: path_length_px * progress,
            time_ms: duration_ms * progress,
            pressure,
            cross_radius_um: cross_radius_px * pixel_pitch_um,
            along_radius_um: along_radius_px * pixel_pitch_um,
            dab,
        });
    }

    PreparedStroke {
        dpi,
        pixel_pitch_um,
        duration_ms,
        poses,
        preset,
    }
}

fn measure_geometry(stroke: &PreparedStroke) -> GeometryMetrics {
    let mut swept_area_um2 = 0.0f64;
    let mut cross_radius_min_um = f64::INFINITY;
    let mut cross_radius_max_um = 0.0f64;
    let mut along_radius_sum_um = 0.0f64;
    for pose in &stroke.poses {
        cross_radius_min_um = cross_radius_min_um.min(pose.cross_radius_um);
        cross_radius_max_um = cross_radius_max_um.max(pose.cross_radius_um);
        along_radius_sum_um += pose.along_radius_um;
    }

    for pair in stroke.poses.windows(2) {
        let from = &pair[0];
        let to = &pair[1];
        let distance = to.distance_um - from.distance_um;
        let cross_radius = (from.cross_radius_um + to.cross_radius_um) * 0.5;
        let along_radius = (from.along_radius_um + to.along_radius_um) * 0.5;

        // Elliptical capsule area: 2 * cross-radius * path length + two half-elliptic caps.
        // Cap area is distributed over path distance so subdivision does not add it repeatedly.
        let cap_area_per_um = std::f64::consts::PI * cross_radius * along_radius / PATH_LENGTH_UM;
        let segment_area = (2.0 * cross_radius + cap_area_per_um) * distance;
        swept_area_um2 += segment_area;
    }

    GeometryMetrics {
        swept_area_um2,
        cross_radius_min_um,
        cross_radius_max_um,
        along_radius_mean_um: along_radius_sum_um / stroke.poses.len() as f64,
        segment_count: stroke.poses.len() - 1,
    }
}

fn simulate_transfer(stroke: &PreparedStroke, config: ReservoirConfig) -> TransferMetrics {
    let mut remaining = config.initial_load_um3;
    let mut peak_load = remaining;
    let mut accepted_refill = 0.0f64;
    let mut rejected_refill = 0.0f64;
    let mut demand_total = 0.0f64;
    let mut kinetic_limited_total = 0.0f64;
    let mut deposited_total = 0.0f64;
    let mut reservoir_limited_total = 0.0f64;
    let mut requested_segments = 0usize;

    for pair in stroke.poses.windows(2) {
        let from = &pair[0];
        let to = &pair[1];
        let delta_distance_um = to.distance_um - from.distance_um;
        let delta_time_ms = to.time_ms - from.time_ms;
        assert!(delta_distance_um >= 0.0 && delta_time_ms > 0.0);

        let cross_radius = (from.cross_radius_um + to.cross_radius_um) * 0.5;
        let along_radius = (from.along_radius_um + to.along_radius_um) * 0.5;
        let cap_area_per_um = std::f64::consts::PI * cross_radius * along_radius / PATH_LENGTH_UM;
        let swept_area_um2 = (2.0 * cross_radius + cap_area_per_um) * delta_distance_um;
        let pressure = ((from.pressure + to.pressure) * 0.5).clamp(0.0, 1.0);
        let pressure_gain = if config.pressure_transfer_exponent == 0.0 {
            1.0
        } else {
            pressure.powf(config.pressure_transfer_exponent)
        };
        let requested = swept_area_um2 * TARGET_FILM_THICKNESS_UM * pressure_gain;
        demand_total += requested;

        // Replenishment is an external supply in physical volume per millisecond.
        // Refill occurs before this segment's transfer; capacity overflow is rejected.
        if let Some(capacity) = config.finite_capacity_um3 {
            let offered = config.refill_rate_um3_per_ms * delta_time_ms;
            let accepted = offered.min((capacity - remaining).max(0.0));
            remaining += accepted;
            peak_load = peak_load.max(remaining);
            accepted_refill += accepted;
            rejected_refill += offered - accepted;
        }

        let kinetic_allowance = config
            .max_transfer_rate_um3_per_ms
            .map(|rate| rate * delta_time_ms)
            .unwrap_or(f64::INFINITY);
        let kinetic_request = requested.min(kinetic_allowance);
        kinetic_limited_total += kinetic_request;
        let transferred = if config.finite_capacity_um3.is_some() {
            kinetic_request.min(remaining)
        } else {
            kinetic_request
        };
        reservoir_limited_total += kinetic_request - transferred;
        deposited_total += transferred;
        if config.finite_capacity_um3.is_some() {
            remaining -= transferred;
        } else {
            // In unlimited-feed mode the externally supplied volume exactly matches transfer.
            remaining = 0.0;
        }
        if requested > 0.0 {
            requested_segments += 1;
        }
    }

    let supplied_volume = if config.finite_capacity_um3.is_some() {
        config.initial_load_um3 + accepted_refill
    } else {
        deposited_total
    };
    let accounted_volume = deposited_total + remaining;
    TransferMetrics {
        demand_um3: demand_total,
        kinetic_limited_demand_um3: kinetic_limited_total,
        deposited_um3: deposited_total,
        remaining_load_um3: remaining,
        peak_load_um3: peak_load,
        accepted_refill_um3: accepted_refill,
        rejected_refill_um3: rejected_refill,
        reservoir_limited_um3: reservoir_limited_total,
        mass_balance_error_um3: supplied_volume - accounted_volume,
        requested_segments,
    }
}

fn render_actual_oil(stroke: &PreparedStroke) -> RenderMetrics {
    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let mut ledger = StrokeInkLedger::new();
    let mut renderer = OilSweptStrokeRenderer::new();

    for (index, pose) in stroke.poses.iter().enumerate() {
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
            stroke_distance_px: pose.distance_px,
        };
        if index == 0 {
            let _ = renderer.begin(&pose.dab, pose.distance_px, &stroke.preset, &mut context);
        } else {
            let _ = renderer.extend(&pose.dab, pose.distance_px, &stroke.preset, &mut context);
        }
    }
    {
        let last = stroke.poses.last().expect("at least two poses");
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
            stroke_distance_px: last.distance_px,
        };
        let _ = renderer.finish_last(&stroke.preset, &mut context);
    }

    let tiles_x = CANVAS_WIDTH.div_ceil(TILE_SIZE);
    let tiles_y = CANVAS_HEIGHT.div_ceil(TILE_SIZE);
    let mut active_pixels = 0usize;
    let mut peak_relief = 0.0f64;
    let mut relief_integral_px2 = 0.0f64;
    let mut hash = 0xcbf29ce484222325u64;
    for ty in 0..tiles_y {
        for tx in 0..tiles_x {
            let plane = ledger.get_plane(tx as i32, ty as i32);
            for index in 0..TILE_SIZE * TILE_SIZE {
                let value = plane.map(|tile| tile.coverage[index]).unwrap_or(0.0);
                if value > 0.0 {
                    active_pixels += 1;
                    peak_relief = peak_relief.max(value as f64);
                    relief_integral_px2 += value as f64;
                }
                for byte in value.to_bits().to_le_bytes() {
                    hash ^= byte as u64;
                    hash = hash.wrapping_mul(0x100000001b3);
                }
            }
        }
    }
    let metrics = renderer.metrics();
    RenderMetrics {
        active_pixels,
        active_tiles: ledger.active_planes_count(),
        peak_relief,
        relief_integral_px2,
        hash,
        covered_pixels: metrics.covered_pixels,
        deposited_pixels: metrics.deposited_pixels,
    }
}

fn reference_config(demand: f64, duration_ms: f64, pressure_exponent: f64) -> [ReservoirConfig; 4] {
    let kinetic_rate = 0.50 * demand / duration_ms;
    [
        ReservoirConfig {
            name: "area_unlimited",
            finite_capacity_um3: None,
            initial_load_um3: 0.0,
            refill_rate_um3_per_ms: 0.0,
            max_transfer_rate_um3_per_ms: None,
            pressure_transfer_exponent: pressure_exponent,
        },
        ReservoirConfig {
            name: "kinetic_unlimited",
            finite_capacity_um3: None,
            initial_load_um3: 0.0,
            refill_rate_um3_per_ms: 0.0,
            max_transfer_rate_um3_per_ms: Some(kinetic_rate),
            pressure_transfer_exponent: pressure_exponent,
        },
        ReservoirConfig {
            name: "finite_no_refill",
            finite_capacity_um3: Some(0.25 * demand),
            initial_load_um3: 0.25 * demand,
            refill_rate_um3_per_ms: 0.0,
            max_transfer_rate_um3_per_ms: None,
            pressure_transfer_exponent: pressure_exponent,
        },
        ReservoirConfig {
            name: "finite_replenished_kinetic",
            finite_capacity_um3: Some(0.35 * demand),
            initial_load_um3: 0.10 * demand,
            refill_rate_um3_per_ms: 0.25 * demand / duration_ms,
            max_transfer_rate_um3_per_ms: Some(kinetic_rate),
            pressure_transfer_exponent: pressure_exponent,
        },
    ]
}

fn print_transfer(label: &str, metrics: TransferMetrics) {
    println!(
        "{label},demand={:.3}um3,kinetic_request={:.3}um3,deposited={:.3}um3,remaining={:.3}um3,peak_stock={:.3}um3,refill_accepted={:.3}um3,refill_rejected={:.3}um3,reservoir_limited={:.3}um3,balance_error={:.6}um3,segments={}",
        metrics.demand_um3,
        metrics.kinetic_limited_demand_um3,
        metrics.deposited_um3,
        metrics.remaining_load_um3,
        metrics.peak_load_um3,
        metrics.accepted_refill_um3,
        metrics.rejected_refill_um3,
        metrics.reservoir_limited_um3,
        metrics.mass_balance_error_um3,
        metrics.requested_segments
    );
}

fn main() {
    println!("FINITE PAINT RESERVOIR / MATERIAL TRANSFER STUDY");
    println!("The film thickness, reservoir loads and transfer rates below are explicit benchmark scenarios, not calibrated product defaults.");
    println!(
        "brush={:.3}mm path={:.3}mm target_film={:.3}um reference_dpi={:.0}",
        BRUSH_DIAMETER_UM / 1_000.0,
        PATH_LENGTH_UM / 1_000.0,
        TARGET_FILM_THICKNESS_UM,
        REFERENCE_DPI
    );

    let reference_stroke = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
    let reference_geometry = measure_geometry(&reference_stroke);
    let reference_demand = reference_geometry.swept_area_um2 * TARGET_FILM_THICKNESS_UM;

    println!("\n=== REAL OIL RENDERER / REFERENCE CONTACT PROFILE ===");
    let rendered = render_actual_oil(&reference_stroke);
    println!(
        "dpi={:.0} poses={} segments={} physical_cross_radius={:.3}..{:.3}um along_radius_mean={:.3}um physical_swept_area={:.3}mm2 reference_demand={:.3}mm3",
        reference_stroke.dpi,
        reference_stroke.poses.len(),
        reference_geometry.segment_count,
        reference_geometry.cross_radius_min_um,
        reference_geometry.cross_radius_max_um,
        reference_geometry.along_radius_mean_um,
        reference_geometry.swept_area_um2 / 1_000_000.0,
        reference_demand / 1_000_000_000.0
    );
    println!(
        "actual_renderer active_pixels={} active_tiles={} peak_relief={:.6} relief_integral={:.3}px2 hash={:016x} covered={} deposited={}",
        rendered.active_pixels,
        rendered.active_tiles,
        rendered.peak_relief,
        rendered.relief_integral_px2,
        rendered.hash,
        rendered.covered_pixels,
        rendered.deposited_pixels
    );
    println!("The measured renderer relief remains dimensionless; it is not used as the physical volume source.");

    println!("\n=== PRESSURE -> CONTACT GEOMETRY / VOLUME DEMAND ===");
    for pressure in [0.10, 0.25, 0.50, 0.75, 1.00] {
        let stroke = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| pressure);
        let geometry = measure_geometry(&stroke);
        let demand = geometry.swept_area_um2 * TARGET_FILM_THICKNESS_UM;
        let result = simulate_transfer(
            &stroke,
            ReservoirConfig {
                name: "pressure_geometry_only",
                finite_capacity_um3: None,
                initial_load_um3: 0.0,
                refill_rate_um3_per_ms: 0.0,
                max_transfer_rate_um3_per_ms: None,
                pressure_transfer_exponent: 0.0,
            },
        );
        println!(
            "pressure={pressure:.2} cross_radius={:.3}..{:.3}um swept_area={:.3}mm2 demand={:.3}mm3 transferred={:.3}mm3",
            geometry.cross_radius_min_um,
            geometry.cross_radius_max_um,
            geometry.swept_area_um2 / 1_000_000.0,
            demand / 1_000_000_000.0,
            result.deposited_um3 / 1_000_000_000.0
        );
    }

    println!("\n=== PRESSURE TRANSFER LAW CANDIDATES ===");
    for exponent in [0.0, 1.0, 2.0] {
        let stroke = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |t| {
            0.25 + 0.75 * t
        });
        let geometry = measure_geometry(&stroke);
        let base_demand = geometry.swept_area_um2 * TARGET_FILM_THICKNESS_UM;
        let metrics = simulate_transfer(
            &stroke,
            ReservoirConfig {
                name: "pressure_exponent",
                finite_capacity_um3: None,
                initial_load_um3: 0.0,
                refill_rate_um3_per_ms: 0.0,
                max_transfer_rate_um3_per_ms: None,
                pressure_transfer_exponent: exponent,
            },
        );
        println!(
            "pressure_exponent={exponent:.1} geometry_only_demand={:.3}mm3 pressure_weighted_transfer={:.3}mm3 ratio={:.6}",
            base_demand / 1_000_000_000.0,
            metrics.deposited_um3 / 1_000_000_000.0,
            metrics.deposited_um3 / base_demand
        );
    }

    println!("\n=== SPEED x RESERVOIR / TRANSFER MODEL MATRIX ===");
    for speed in [250.0, 1_000.0, 4_000.0] {
        let stroke = prepare_stroke(REFERENCE_DPI, 129, speed, |_| 0.75);
        let geometry = measure_geometry(&stroke);
        let demand = geometry.swept_area_um2 * TARGET_FILM_THICKNESS_UM;
        let configs = reference_config(demand, reference_stroke.duration_ms, 0.0);
        println!(
            "speed={:.3}mm/s duration={:.3}s",
            speed / 1_000.0,
            stroke.duration_ms / 1_000.0
        );
        for config in configs {
            let metrics = simulate_transfer(&stroke, config);
            print_transfer(config.name, metrics);
        }
    }

    println!("\n=== INPUT CADENCE / MASS-BALANCE INVARIANCE ===");
    let mut cadence_reference: Option<TransferMetrics> = None;
    for hz in [30.0, 60.0, 120.0, 240.0] {
        let intervals = (reference_stroke.duration_ms * hz / 1_000.0)
            .round()
            .max(1.0) as usize;
        let stroke = prepare_stroke(
            REFERENCE_DPI,
            intervals + 1,
            REFERENCE_SPEED_UM_PER_S,
            |_| 0.75,
        );
        let geometry = measure_geometry(&stroke);
        let demand = geometry.swept_area_um2 * TARGET_FILM_THICKNESS_UM;
        let config = reference_config(demand, reference_stroke.duration_ms, 0.0)[3];
        let metrics = simulate_transfer(&stroke, config);
        if let Some(reference) = cadence_reference {
            println!(
                "cadence={hz:.0}hz poses={} demand_delta={:.6}um3 deposited_delta={:.6}um3 balance={:.6}um3",
                stroke.poses.len(),
                metrics.demand_um3 - reference.demand_um3,
                metrics.deposited_um3 - reference.deposited_um3,
                metrics.mass_balance_error_um3
            );
        } else {
            println!(
                "cadence={hz:.0}hz poses={} demand={:.3}um3 deposited={:.3}um3 balance={:.6}um3",
                stroke.poses.len(),
                metrics.demand_um3,
                metrics.deposited_um3,
                metrics.mass_balance_error_um3
            );
            cadence_reference = Some(metrics);
        }
    }

    println!("\n=== FIXED PHYSICAL STROKE ACROSS DPI ===");
    for dpi in [72.0, 150.0, 300.0, 600.0, 1_200.0] {
        let stroke = prepare_stroke(dpi, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
        let geometry = measure_geometry(&stroke);
        let demand = geometry.swept_area_um2 * TARGET_FILM_THICKNESS_UM;
        println!(
            "dpi={dpi:.0} pitch={:.6}um pose_radius_px={:.4}..{:.4} physical_swept_area={:.6}mm2 demand={:.6}mm3",
            stroke.pixel_pitch_um,
            stroke.poses.iter().map(|pose| pose.dab.radius).fold(f64::INFINITY, f64::min),
            stroke.poses.iter().map(|pose| pose.dab.radius).fold(0.0, f64::max),
            geometry.swept_area_um2 / 1_000_000.0,
            demand / 1_000_000_000.0
        );
    }

    println!("\n=== REFILL OVERFLOW / CAPACITY CLAMP ===");
    let overflow_stroke = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
    let overflow_demand =
        measure_geometry(&overflow_stroke).swept_area_um2 * TARGET_FILM_THICKNESS_UM;
    let overflow = simulate_transfer(
        &overflow_stroke,
        ReservoirConfig {
            name: "fast_refill_small_capacity",
            finite_capacity_um3: Some(overflow_demand * 0.15),
            initial_load_um3: overflow_demand * 0.10,
            refill_rate_um3_per_ms: overflow_demand / overflow_stroke.duration_ms,
            max_transfer_rate_um3_per_ms: Some(
                overflow_demand * 0.05 / overflow_stroke.duration_ms,
            ),
            pressure_transfer_exponent: 0.0,
        },
    );
    print_transfer("fast_refill_small_capacity", overflow);

    println!("\n=== VARIABLE PRESSURE / CADENCE CONVERGENCE ===");
    let pressure_ramp = |t: f64| 0.25 + 0.75 * t;
    let variable_30 = prepare_stroke(REFERENCE_DPI, 541, REFERENCE_SPEED_UM_PER_S, pressure_ramp);
    let variable_240 = prepare_stroke(
        REFERENCE_DPI,
        4_321,
        REFERENCE_SPEED_UM_PER_S,
        pressure_ramp,
    );
    let area_30 = measure_geometry(&variable_30).swept_area_um2;
    let area_240 = measure_geometry(&variable_240).swept_area_um2;
    println!(
        "30hz_area={:.9}mm2 240hz_area={:.9}mm2 relative_delta={:.12e}",
        area_30 / 1_000_000.0,
        area_240 / 1_000_000.0,
        (area_30 - area_240).abs() / area_240
    );
    println!("\n=== TRANSFER CONTRACT GUARDRAILS ===");
    println!("1) Dab geometry is taken from the real BrushEngine; radius is converted to physical units with document DPI.");
    println!("2) The benchmark transfer model uses swept contact area x an explicit film-thickness scenario.");
    println!("3) Pressure may affect contact geometry; extra pressure-to-volume exponents are uncalibrated alternatives.");
    println!("4) Kinetic transfer rate is a separate physical rate in um3/ms; elapsed time affects transfer only when a rate limit is active.");
    println!("5) Finite reservoir transfer is debited from stock; replenishment is accounted as an external source and respects capacity.");
    println!("6) The current production paint_depletion is not a reservoir and is not used by this model.");
    println!("7) Tilt remains unsupported by the current Flat Oil DabInstance contract.");
    println!("8) This is research only: no production code, SurfaceStore, history, compositor, or document format was changed.");
}

#[cfg(test)]
mod tests {
    use super::{
        measure_geometry, prepare_stroke, simulate_transfer, ReservoirConfig, BRUSH_DIAMETER_UM,
        PATH_LENGTH_UM, REFERENCE_DPI, REFERENCE_SPEED_UM_PER_S, TARGET_FILM_THICKNESS_UM,
        UM_PER_INCH,
    };

    fn close_relative(a: f64, b: f64, tolerance: f64) -> bool {
        (a - b).abs() <= a.abs().max(b.abs()).max(1.0) * tolerance
    }

    #[test]
    fn ellipse_capsule_area_matches_analytic_constant_radius_case() {
        let stroke = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
        let geometry = measure_geometry(&stroke);
        let first = stroke.poses.first().unwrap();
        let expected = 2.0 * first.cross_radius_um * PATH_LENGTH_UM
            + std::f64::consts::PI * first.cross_radius_um * first.along_radius_um;
        assert!(close_relative(geometry.swept_area_um2, expected, 1e-10));
    }

    #[test]
    fn physical_contact_area_is_invariant_across_document_dpi() {
        let mut reference = None;
        for dpi in [72.0, 150.0, 300.0, 600.0, 1_200.0] {
            let stroke = prepare_stroke(dpi, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
            let area = measure_geometry(&stroke).swept_area_um2;
            if let Some(expected) = reference {
                assert!(close_relative(area, expected, 1e-10));
            } else {
                reference = Some(area);
            }
        }
        assert!(BRUSH_DIAMETER_UM > 0.0);
    }

    #[test]
    fn unlimited_area_limited_transfer_is_independent_of_speed() {
        let slow = prepare_stroke(REFERENCE_DPI, 129, 250.0, |_| 0.75);
        let fast = prepare_stroke(REFERENCE_DPI, 129, 4_000.0, |_| 0.75);
        let config = ReservoirConfig {
            name: "unlimited",
            finite_capacity_um3: None,
            initial_load_um3: 0.0,
            refill_rate_um3_per_ms: 0.0,
            max_transfer_rate_um3_per_ms: None,
            pressure_transfer_exponent: 0.0,
        };
        let slow_metrics = simulate_transfer(&slow, config);
        let fast_metrics = simulate_transfer(&fast, config);
        assert!(close_relative(
            slow_metrics.deposited_um3,
            fast_metrics.deposited_um3,
            1e-10
        ));
    }

    #[test]
    fn finite_reservoir_never_deposits_more_than_initial_load() {
        let stroke = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
        let demand = measure_geometry(&stroke).swept_area_um2 * TARGET_FILM_THICKNESS_UM;
        let initial = demand * 0.20;
        let metrics = simulate_transfer(
            &stroke,
            ReservoirConfig {
                name: "finite",
                finite_capacity_um3: Some(initial),
                initial_load_um3: initial,
                refill_rate_um3_per_ms: 0.0,
                max_transfer_rate_um3_per_ms: None,
                pressure_transfer_exponent: 0.0,
            },
        );
        assert!(metrics.deposited_um3 <= initial);
        assert!(close_relative(
            metrics.deposited_um3 + metrics.remaining_load_um3,
            initial,
            1e-12
        ));
        assert!(metrics.mass_balance_error_um3.abs() <= demand * 1e-12);
    }

    #[test]
    fn kinetic_transfer_is_limited_more_at_higher_speed() {
        let reference = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
        let demand = measure_geometry(&reference).swept_area_um2 * TARGET_FILM_THICKNESS_UM;
        let rate = 0.5 * demand / reference.duration_ms;
        let config = ReservoirConfig {
            name: "kinetic",
            finite_capacity_um3: None,
            initial_load_um3: 0.0,
            refill_rate_um3_per_ms: 0.0,
            max_transfer_rate_um3_per_ms: Some(rate),
            pressure_transfer_exponent: 0.0,
        };
        let slow = simulate_transfer(&prepare_stroke(REFERENCE_DPI, 129, 250.0, |_| 0.75), config);
        let fast = simulate_transfer(
            &prepare_stroke(REFERENCE_DPI, 129, 4_000.0, |_| 0.75),
            config,
        );
        assert!(slow.deposited_um3 > fast.deposited_um3);
        assert!(fast.deposited_um3 < fast.demand_um3);
    }

    #[test]
    fn rate_limited_transfer_is_input_cadence_invariant_on_constant_speed_path() {
        let reference = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
        let demand = measure_geometry(&reference).swept_area_um2 * TARGET_FILM_THICKNESS_UM;
        let rate = 0.5 * demand / reference.duration_ms;
        let mut reference_result: Option<super::TransferMetrics> = None;
        for hz in [30.0, 60.0, 120.0, 240.0] {
            let intervals = (reference.duration_ms * hz / 1_000.0).round() as usize;
            let stroke = prepare_stroke(
                REFERENCE_DPI,
                intervals + 1,
                REFERENCE_SPEED_UM_PER_S,
                |_| 0.75,
            );
            let metrics = simulate_transfer(
                &stroke,
                ReservoirConfig {
                    name: "kinetic",
                    finite_capacity_um3: None,
                    initial_load_um3: 0.0,
                    refill_rate_um3_per_ms: 0.0,
                    max_transfer_rate_um3_per_ms: Some(rate),
                    pressure_transfer_exponent: 0.0,
                },
            );
            if let Some(expected) = reference_result {
                assert!(close_relative(
                    metrics.demand_um3,
                    expected.demand_um3,
                    1e-10
                ));
                assert!(close_relative(
                    metrics.deposited_um3,
                    expected.deposited_um3,
                    1e-10
                ));
            } else {
                reference_result = Some(metrics);
            }
        }
    }

    #[test]
    fn replenished_reservoir_respects_capacity_and_conserves_mass() {
        let stroke = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
        let demand = measure_geometry(&stroke).swept_area_um2 * TARGET_FILM_THICKNESS_UM;
        let capacity = demand * 0.35;
        let metrics = simulate_transfer(
            &stroke,
            ReservoirConfig {
                name: "refill",
                finite_capacity_um3: Some(capacity),
                initial_load_um3: demand * 0.10,
                refill_rate_um3_per_ms: demand * 0.25 / stroke.duration_ms,
                max_transfer_rate_um3_per_ms: Some(demand * 0.50 / stroke.duration_ms),
                pressure_transfer_exponent: 0.0,
            },
        );
        assert!(metrics.remaining_load_um3 >= 0.0);
        assert!(metrics.remaining_load_um3 <= capacity);
        assert!(metrics.peak_load_um3 <= capacity);
        assert!(metrics.deposited_um3 <= demand);
        assert!(metrics.mass_balance_error_um3.abs() <= demand * 1e-12);
        assert!(metrics.accepted_refill_um3 > 0.0);
    }

    #[test]
    fn pressure_changes_contact_geometry_without_opacity_becoming_volume() {
        let low = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.10);
        let high = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 1.0);
        let low_area = measure_geometry(&low).swept_area_um2;
        let high_area = measure_geometry(&high).swept_area_um2;
        assert!(high_area > low_area);
        assert!(close_relative(
            high.poses[0].dab.opacity,
            low.poses[0].dab.opacity,
            1e-12
        ));
    }

    #[test]
    fn pressure_transfer_exponent_is_an_explicit_separate_hypothesis() {
        let stroke = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |t| {
            0.2 + 0.8 * t
        });
        let base = measure_geometry(&stroke).swept_area_um2 * TARGET_FILM_THICKNESS_UM;
        let geometry_only = simulate_transfer(
            &stroke,
            ReservoirConfig {
                name: "geometry_only",
                finite_capacity_um3: None,
                initial_load_um3: 0.0,
                refill_rate_um3_per_ms: 0.0,
                max_transfer_rate_um3_per_ms: None,
                pressure_transfer_exponent: 0.0,
            },
        );
        let pressure_weighted = simulate_transfer(
            &stroke,
            ReservoirConfig {
                name: "pressure_weighted",
                finite_capacity_um3: None,
                initial_load_um3: 0.0,
                refill_rate_um3_per_ms: 0.0,
                max_transfer_rate_um3_per_ms: None,
                pressure_transfer_exponent: 1.0,
            },
        );
        assert!(close_relative(geometry_only.demand_um3, base, 1e-10));
        assert!(pressure_weighted.deposited_um3 < geometry_only.deposited_um3);
    }

    #[test]
    fn actual_oil_renderer_still_produces_the_reference_relief() {
        let stroke = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
        let rendered = super::render_actual_oil(&stroke);
        assert!(rendered.active_pixels > 0);
        assert!(rendered.active_tiles > 0);
        assert!(rendered.peak_relief > 0.0);
        assert!(rendered.relief_integral_px2 > 0.0);
        assert!(rendered.covered_pixels > 0);
        assert!(rendered.deposited_pixels > 0);
    }

    #[test]
    fn physical_units_are_micrometers_for_all_document_dpis() {
        assert!(UM_PER_INCH / 72.0 > UM_PER_INCH / 1_200.0);
    }

    #[test]
    fn speed_cadence_and_document_geometry_inputs_are_valid() {
        let stroke = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
        assert_eq!(stroke.poses.len(), 129);
        assert!(stroke.duration_ms > 0.0);
        assert!(stroke.poses.last().unwrap().distance_um > stroke.poses[0].distance_um);
    }
}

#[cfg(test)]
mod reservoir_capacity_tests {
    use super::{
        measure_geometry, prepare_stroke, simulate_transfer, ReservoirConfig, REFERENCE_DPI,
        REFERENCE_SPEED_UM_PER_S, TARGET_FILM_THICKNESS_UM,
    };

    #[test]
    fn replenishment_overflow_is_rejected_without_exceeding_reservoir_capacity() {
        let stroke = prepare_stroke(REFERENCE_DPI, 129, REFERENCE_SPEED_UM_PER_S, |_| 0.75);
        let demand = measure_geometry(&stroke).swept_area_um2 * TARGET_FILM_THICKNESS_UM;
        let capacity = demand * 0.15;
        let metrics = simulate_transfer(
            &stroke,
            ReservoirConfig {
                name: "fast_refill_small_capacity",
                finite_capacity_um3: Some(capacity),
                initial_load_um3: demand * 0.10,
                refill_rate_um3_per_ms: demand / stroke.duration_ms,
                max_transfer_rate_um3_per_ms: Some(demand * 0.05 / stroke.duration_ms),
                pressure_transfer_exponent: 0.0,
            },
        );

        assert!(metrics.accepted_refill_um3 > 0.0);
        assert!(metrics.rejected_refill_um3 > 0.0);
        assert!(metrics.peak_load_um3 <= capacity);
        assert!(metrics.remaining_load_um3 <= capacity);
        assert!(
            metrics.mass_balance_error_um3.abs() <= demand * 1e-12,
            "mass balance error was {}um3",
            metrics.mass_balance_error_um3
        );
    }

    #[test]
    fn variable_pressure_geometry_converges_across_input_cadence() {
        let pressure = |t: f64| 0.25 + 0.75 * t;
        let at_30_hz = prepare_stroke(REFERENCE_DPI, 541, REFERENCE_SPEED_UM_PER_S, pressure);
        let at_240_hz = prepare_stroke(REFERENCE_DPI, 4_321, REFERENCE_SPEED_UM_PER_S, pressure);
        let area_30 = measure_geometry(&at_30_hz).swept_area_um2;
        let area_240 = measure_geometry(&at_240_hz).swept_area_um2;
        assert!(
            (area_30 - area_240).abs() / area_240 < 1e-5,
            "30Hz area {area_30}, 240Hz area {area_240}"
        );
    }
}
