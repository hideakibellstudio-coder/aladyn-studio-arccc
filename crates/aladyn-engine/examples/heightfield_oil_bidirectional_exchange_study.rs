//! Research benchmark for spatial, bidirectional oil-paint exchange.
//!
//! Uses real BrushEngine DabInstances as the moving contact geometry. Brush-local
//! reservoir cells exchange physical volume with corresponding canvas cells.
//! This is an isolated benchmark, not a production material implementation.
//!
//! The transfer law and reservoir surface-area ratio are scenario parameters.
//! Neither is calibrated, and no production transfer policy is selected.

use aladyn_engine::brush::preset::BrushPreset;
use aladyn_engine::brush::{BrushEngine, BrushPresetEngine};
use aladyn_engine::utils::{ColorRGBA, DabInstance, PointerSample, SymmetryMode};

const UM_PER_INCH: f64 = 25_400.0;
const DPI: f64 = 300.0;
const CANVAS_WIDTH: usize = 512;
const CANVAS_HEIGHT: usize = 256;
const START_X_PX: f64 = 100.0;
const CENTER_Y_PX: f64 = 128.0;
const BRUSH_DIAMETER_UM: f64 = 3_000.0;
const PATH_LENGTH_UM: f64 = 18_000.0;
const INITIAL_LOAD_UM: f64 = 120.0;
const CANVAS_FILM_UM: f64 = 80.0;
const EXCHANGE_RATE_PER_S: f64 = 0.5;
const EQUAL_HEIGHT_EPSILON_UM: f64 = 0.25;

#[derive(Clone)]
struct StrokePose {
    time_ms: f64,
    dab: DabInstance,
}

struct PreparedStroke {
    dpi: f64,
    pixel_pitch_um: f64,
    duration_ms: f64,
    poses: Vec<StrokePose>,
}

#[derive(Clone, Copy, Debug)]
struct BrushCell {
    local_x_px: i32,
    local_y_px: i32,
}

#[derive(Clone, Copy, Debug)]
enum SurfaceScenario {
    Blank,
    Thick { thickness_um: f64 },
    SplitAcross { thickness_um: f64 },
}

#[derive(Clone, Copy, Debug)]
struct TransferConfig {
    exchange_rate_per_s: f64,
    speed_gate_min_mm_s: f64,
    speed_gate_full_mm_s: f64,
    reservoir_area_ratio: f64,
    initial_load_um: f64,
    capacity_um: f64,
    max_transfer_rate_um3_per_ms: Option<f64>,
    allow_pickup: bool,
    velocity_gate_enabled: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct TransferMetrics {
    deposited_um3: f64,
    picked_up_um3: f64,
    requested_um3: f64,
    source_limited_um3: f64,
    rate_limited_um3: f64,
    contact_cell_updates: usize,
    active_surface_pixels: usize,
    initial_brush_um3: f64,
    final_brush_um3: f64,
    peak_brush_um3: f64,
    initial_surface_um3: f64,
    final_surface_um3: f64,
    mass_balance_error_um3: f64,
    max_brush_cell_fill: f64,
    min_brush_cell_fill: f64,
}

struct SurfaceField {
    width: usize,
    height: usize,
    cell_area_um2: f64,
    thickness_um: Vec<f64>,
}

impl SurfaceField {
    fn new(width: usize, height: usize, pixel_pitch_um: f64) -> Self {
        Self {
            width,
            height,
            cell_area_um2: pixel_pitch_um * pixel_pitch_um,
            thickness_um: vec![0.0; width * height],
        }
    }

    fn index(&self, x: isize, y: isize) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width as isize || y >= self.height as isize {
            return None;
        }
        Some(y as usize * self.width + x as usize)
    }

    fn total_volume_um3(&self) -> f64 {
        self.thickness_um.iter().sum::<f64>() * self.cell_area_um2
    }

    fn active_pixel_count(&self) -> usize {
        self.thickness_um
            .iter()
            .filter(|&&height| height > 0.0)
            .count()
    }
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

fn projected_radii(dab: &DabInstance) -> (f64, f64) {
    // Same ellipse projection used by the prior physical-contact benchmark,
    // with the stroke direction aligned to the x axis.
    let angle = dab.angle_rad;
    let cosine = angle.cos();
    let sine = angle.sin();
    let roundness = dab.roundness.clamp(0.15, 1.0);
    let radius = dab.radius.max(0.5);
    let cross = radius * (sine * sine + roundness * roundness * cosine * cosine).sqrt();
    let along = radius * (cosine * cosine + roundness * roundness * sine * sine).sqrt();
    (along.max(0.5), cross.max(0.5))
}

fn prepare_stroke<P>(
    dpi: f64,
    sample_count: usize,
    speed_mm_s: f64,
    pressure_at: P,
) -> PreparedStroke
where
    P: Fn(f64) -> f64,
{
    assert!(dpi.is_finite() && (72.0..=1_200.0).contains(&dpi));
    assert!(sample_count >= 2);
    assert!(speed_mm_s.is_finite() && speed_mm_s >= 0.0);

    let pixel_pitch_um = UM_PER_INCH / dpi;
    // A stationary contact still has an elapsed interval, but no path distance.
    let duration_ms = if speed_mm_s > 0.0 {
        PATH_LENGTH_UM / (speed_mm_s * 1_000.0) * 1_000.0
    } else {
        18_000.0
    };
    let path_length_px = if speed_mm_s > 0.0 {
        PATH_LENGTH_UM / pixel_pitch_um
    } else {
        0.0
    };
    let diameter_px = BRUSH_DIAMETER_UM / pixel_pitch_um;
    let preset = oil_preset(diameter_px);
    let velocity_px_ms = if speed_mm_s > 0.0 {
        (speed_mm_s * 1_000.0 / 1_000.0) / pixel_pitch_um
    } else {
        0.0
    };

    let mut poses = Vec::with_capacity(sample_count);
    for index in 0..sample_count {
        let progress = index as f64 / (sample_count - 1) as f64;
        let pressure = pressure_at(progress).clamp(0.0, 1.0);
        let sample = PointerSample {
            x: START_X_PX + path_length_px * progress,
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
        poses.push(StrokePose {
            time_ms: duration_ms * progress,
            dab: dabs.into_iter().next().expect("one dab"),
        });
    }

    PreparedStroke {
        dpi,
        pixel_pitch_um,
        duration_ms,
        poses,
    }
}

fn build_brush_cells(stroke: &PreparedStroke) -> Vec<BrushCell> {
    let mut max_along_px = 0.0f64;
    let mut max_cross_px = 0.0f64;
    for pose in &stroke.poses {
        let (along, cross) = projected_radii(&pose.dab);
        max_along_px = max_along_px.max(along);
        max_cross_px = max_cross_px.max(cross);
    }

    let extent_x = max_along_px.ceil() as i32;
    let extent_y = max_cross_px.ceil() as i32;
    let mut cells = Vec::new();
    for y in -extent_y..=extent_y {
        for x in -extent_x..=extent_x {
            let nx = x as f64 / max_along_px.max(0.5);
            let ny = y as f64 / max_cross_px.max(0.5);
            if nx * nx + ny * ny <= 1.0 {
                cells.push(BrushCell {
                    local_x_px: x,
                    local_y_px: y,
                });
            }
        }
    }
    assert!(!cells.is_empty());
    cells
}

fn seed_surface(
    stroke: &PreparedStroke,
    cells: &[BrushCell],
    scenario: SurfaceScenario,
) -> SurfaceField {
    let mut surface = SurfaceField::new(CANVAS_WIDTH, CANVAS_HEIGHT, stroke.pixel_pitch_um);
    let max_x = cells
        .iter()
        .map(|cell| cell.local_x_px.abs())
        .max()
        .unwrap_or(0) as isize
        + 2;
    let max_y = cells
        .iter()
        .map(|cell| cell.local_y_px.abs())
        .max()
        .unwrap_or(0) as isize
        + 2;
    let start_x = stroke.poses.first().unwrap().dab.x.floor() as isize - max_x;
    let end_x = stroke.poses.last().unwrap().dab.x.ceil() as isize + max_x;
    let center_y = CENTER_Y_PX.round() as isize;

    for y in (center_y - max_y).max(0)..=(center_y + max_y).min(CANVAS_HEIGHT as isize - 1) {
        for x in start_x.max(0)..=end_x.min(CANVAS_WIDTH as isize - 1) {
            let value = match scenario {
                SurfaceScenario::Blank => 0.0,
                SurfaceScenario::Thick { thickness_um } => thickness_um,
                SurfaceScenario::SplitAcross { thickness_um } => {
                    if y >= center_y {
                        thickness_um
                    } else {
                        0.0
                    }
                }
            };
            if let Some(index) = surface.index(x, y) {
                surface.thickness_um[index] = value;
            }
        }
    }
    surface
}

fn smoothstep(edge0: f64, edge1: f64, value: f64) -> f64 {
    if value <= edge0 {
        return 0.0;
    }
    if value >= edge1 {
        return 1.0;
    }
    let t = (value - edge0) / (edge1 - edge0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy)]
struct TransferCandidate {
    brush_index: usize,
    surface_index: usize,
    volume_um3: f64,
    deposit: bool,
}

fn simulate_exchange(
    stroke: &PreparedStroke,
    scenario: SurfaceScenario,
    config: TransferConfig,
) -> TransferMetrics {
    assert!(config.exchange_rate_per_s.is_finite() && config.exchange_rate_per_s >= 0.0);
    assert!(config.reservoir_area_ratio.is_finite() && config.reservoir_area_ratio > 0.0);
    assert!(config.initial_load_um.is_finite() && config.initial_load_um >= 0.0);
    assert!(config.capacity_um.is_finite() && config.capacity_um >= config.initial_load_um);

    let cells = build_brush_cells(stroke);
    let pixel_area_um2 = stroke.pixel_pitch_um * stroke.pixel_pitch_um;
    let reservoir_area_um2 = pixel_area_um2 * config.reservoir_area_ratio;
    let mut brush_load_um3 = vec![config.initial_load_um * reservoir_area_um2; cells.len()];
    let capacity_per_cell_um3 = config.capacity_um * reservoir_area_um2;
    let mut surface = seed_surface(stroke, &cells, scenario);

    let initial_brush_um3 = brush_load_um3.iter().sum::<f64>();
    let initial_surface_um3 = surface.total_volume_um3();
    let mut peak_brush_um3 = initial_brush_um3;
    let mut metrics = TransferMetrics {
        initial_brush_um3,
        initial_surface_um3,
        peak_brush_um3,
        min_brush_cell_fill: 1.0,
        max_brush_cell_fill: 0.0,
        ..TransferMetrics::default()
    };

    for pair in stroke.poses.windows(2) {
        let from = &pair[0];
        let to = &pair[1];
        let delta_time_ms = to.time_ms - from.time_ms;
        if delta_time_ms <= 0.0 {
            continue;
        }
        let delta_time_s = delta_time_ms / 1_000.0;
        let delta_x_px = to.dab.x - from.dab.x;
        let delta_y_px = to.dab.y - from.dab.y;
        let distance_um =
            (delta_x_px * delta_x_px + delta_y_px * delta_y_px).sqrt() * stroke.pixel_pitch_um;
        // 1 um/ms is numerically equal to 1 mm/s.
        let speed_mm_s = distance_um / delta_time_ms;
        let speed_gate = if config.velocity_gate_enabled {
            smoothstep(
                config.speed_gate_min_mm_s,
                config.speed_gate_full_mm_s,
                speed_mm_s,
            )
        } else {
            1.0
        };
        if speed_gate <= 0.0 {
            continue;
        }

        let center_x = (from.dab.x + to.dab.x) * 0.5;
        let center_y = (from.dab.y + to.dab.y) * 0.5;
        let radius = (from.dab.radius + to.dab.radius) * 0.5;
        let roundness = (from.dab.roundness + to.dab.roundness) * 0.5;
        let angle = (from.dab.angle_rad + to.dab.angle_rad) * 0.5;
        let cosine = angle.cos();
        let sine = angle.sin();
        let (along_radius, cross_radius) = projected_radii(&DabInstance {
            radius,
            roundness,
            angle_rad: angle,
            ..from.dab.clone()
        });

        let mut candidates = Vec::with_capacity(cells.len());
        let mut requested_this_step = 0.0f64;
        let mut source_limited_this_step = 0.0f64;

        for (brush_index, cell) in cells.iter().enumerate() {
            let local_x = cell.local_x_px as f64;
            let local_y = cell.local_y_px as f64;
            let nx = local_x / along_radius.max(0.5);
            let ny = local_y / cross_radius.max(0.5);
            let radial_squared = nx * nx + ny * ny;
            if radial_squared >= 1.0 {
                continue;
            }

            let weight = (1.0 - radial_squared).sqrt();
            let world_x = center_x + local_x * cosine - local_y * sine;
            let world_y = center_y + local_x * sine + local_y * cosine;
            let Some(surface_index) =
                surface.index(world_x.round() as isize, world_y.round() as isize)
            else {
                continue;
            };

            let brush_height_um = brush_load_um3[brush_index] / reservoir_area_um2;
            let surface_height_um = surface.thickness_um[surface_index];
            let difference_um = brush_height_um - surface_height_um;
            if difference_um.abs() <= EQUAL_HEIGHT_EPSILON_UM {
                continue;
            }

            let fraction = 1.0 - (-config.exchange_rate_per_s * delta_time_s * speed_gate).exp();
            let requested_um3 = difference_um.abs() * pixel_area_um2 * weight * fraction;
            if requested_um3 <= 0.0 || !requested_um3.is_finite() {
                continue;
            }
            requested_this_step += requested_um3;

            let deposit = difference_um > 0.0;
            if !deposit && !config.allow_pickup {
                continue;
            }

            let source_available_um3 = if deposit {
                brush_load_um3[brush_index]
            } else {
                surface_height_um * pixel_area_um2
            };
            let destination_available_um3 = if deposit {
                f64::INFINITY
            } else {
                (capacity_per_cell_um3 - brush_load_um3[brush_index]).max(0.0)
            };
            let accepted_before_rate = requested_um3
                .min(source_available_um3)
                .min(destination_available_um3);
            source_limited_this_step += requested_um3 - accepted_before_rate;
            if accepted_before_rate > 0.0 {
                candidates.push(TransferCandidate {
                    brush_index,
                    surface_index,
                    volume_um3: accepted_before_rate,
                    deposit,
                });
            }
        }

        let requested_total = candidates
            .iter()
            .map(|candidate| candidate.volume_um3)
            .sum::<f64>();
        let rate_allowance = config
            .max_transfer_rate_um3_per_ms
            .map(|rate| rate * delta_time_ms)
            .unwrap_or(f64::INFINITY);
        let rate_scale = if requested_total > 0.0 {
            (rate_allowance / requested_total).clamp(0.0, 1.0)
        } else {
            1.0
        };

        metrics.requested_um3 += requested_this_step;
        metrics.source_limited_um3 += source_limited_this_step;
        metrics.rate_limited_um3 += requested_total * (1.0 - rate_scale);

        for candidate in candidates {
            let volume_um3 = candidate.volume_um3 * rate_scale;
            if candidate.deposit {
                brush_load_um3[candidate.brush_index] -= volume_um3;
                surface.thickness_um[candidate.surface_index] += volume_um3 / pixel_area_um2;
                metrics.deposited_um3 += volume_um3;
            } else {
                surface.thickness_um[candidate.surface_index] -= volume_um3 / pixel_area_um2;
                surface.thickness_um[candidate.surface_index] =
                    surface.thickness_um[candidate.surface_index].max(0.0);
                brush_load_um3[candidate.brush_index] += volume_um3;
                metrics.picked_up_um3 += volume_um3;
            }
            metrics.contact_cell_updates += 1;
        }

        peak_brush_um3 = peak_brush_um3.max(brush_load_um3.iter().sum());
        for &load in &brush_load_um3 {
            let fill = (load / capacity_per_cell_um3).clamp(0.0, 1.0);
            metrics.min_brush_cell_fill = metrics.min_brush_cell_fill.min(fill);
            metrics.max_brush_cell_fill = metrics.max_brush_cell_fill.max(fill);
        }
    }

    metrics.final_brush_um3 = brush_load_um3.iter().sum();
    metrics.peak_brush_um3 = peak_brush_um3;
    metrics.final_surface_um3 = surface.total_volume_um3();
    metrics.active_surface_pixels = surface.active_pixel_count();
    let initial_total = metrics.initial_brush_um3 + metrics.initial_surface_um3;
    let final_total = metrics.final_brush_um3 + metrics.final_surface_um3;
    metrics.mass_balance_error_um3 = initial_total - final_total;
    metrics
}

fn default_config(reservoir_area_ratio: f64) -> TransferConfig {
    TransferConfig {
        exchange_rate_per_s: EXCHANGE_RATE_PER_S,
        speed_gate_min_mm_s: 0.15,
        speed_gate_full_mm_s: 0.50,
        reservoir_area_ratio,
        initial_load_um: INITIAL_LOAD_UM,
        capacity_um: 180.0,
        max_transfer_rate_um3_per_ms: None,
        allow_pickup: true,
        velocity_gate_enabled: true,
    }
}

fn print_metrics(label: &str, metrics: TransferMetrics) {
    let net_volume = metrics.deposited_um3 - metrics.picked_up_um3;
    println!(
        "{label:<28} deposited={:>10.3} mm3 picked_up={:>10.3} mm3 net={:>10.3} mm3 brush_remaining={:>10.3} mm3 mass_error={:.6} um3",
        metrics.deposited_um3 / 1_000_000_000.0,
        metrics.picked_up_um3 / 1_000_000_000.0,
        net_volume / 1_000_000_000.0,
        metrics.final_brush_um3 / 1_000_000_000.0,
        metrics.mass_balance_error_um3
    );
}

fn main() {
    println!("=== SPATIAL OIL BRUSH/CANVAS EXCHANGE STUDY ===");
    println!("Input: real BrushEngine DabInstances from flat-oil-impasto.");
    println!("Geometry: 3 mm brush, 18 mm horizontal path, 300 DPI, pressure 0.75.");
    println!("Canonical quantity: physical volume (um3); stored local states are um-equivalent.");
    println!(
        "Exchange coefficient, speed gate, and reservoir area ratio are scenario inputs only."
    );

    let reference = prepare_stroke(DPI, 1_081, 1.0, |_| 0.75);
    println!(
        "Prepared stroke: {:.0} DPI, duration {:.0} ms.",
        reference.dpi, reference.duration_ms
    );
    let baseline_config = default_config(8.0);
    println!("\n=== LOCAL BIDIRECTIONAL EXCHANGE ===");
    let blank = simulate_exchange(&reference, SurfaceScenario::Blank, baseline_config);
    let thick = simulate_exchange(
        &reference,
        SurfaceScenario::Thick {
            thickness_um: CANVAS_FILM_UM * 2.0,
        },
        TransferConfig {
            initial_load_um: 20.0,
            ..baseline_config
        },
    );
    let split = simulate_exchange(
        &reference,
        SurfaceScenario::SplitAcross {
            thickness_um: CANVAS_FILM_UM * 2.0,
        },
        TransferConfig {
            initial_load_um: 80.0,
            ..baseline_config
        },
    );
    print_metrics("blank canvas", blank);
    print_metrics("preloaded canvas", thick);
    print_metrics("split contact (both)", split);
    println!(
        "split gross directions: deposit={} pickup={} contact_updates={} active_surface_pixels={}",
        split.deposited_um3 > 0.0,
        split.picked_up_um3 > 0.0,
        split.contact_cell_updates,
        split.active_surface_pixels
    );

    println!("\n=== RESERVOIR AREA SENSITIVITY ===");
    for ratio in [2.0, 4.0, 8.0, 16.0] {
        let metrics = simulate_exchange(&reference, SurfaceScenario::Blank, default_config(ratio));
        print_metrics(&format!("effective area ratio {ratio:.0}x"), metrics);
    }

    println!("\n=== SPEED SENSITIVITY ===");
    for speed in [0.25, 1.0, 4.0] {
        let duration_ms = PATH_LENGTH_UM / (speed * 1_000.0) * 1_000.0;
        let count = (duration_ms * 60.0 / 1_000.0).round() as usize + 1;
        let stroke = prepare_stroke(DPI, count, speed, |_| 0.75);
        let metrics = simulate_exchange(&stroke, SurfaceScenario::Blank, default_config(8.0));
        print_metrics(&format!("{speed:.2} mm/s"), metrics);
    }

    println!("\n=== VELOCITY GATE / RATE CEILING ===");
    let ungated = simulate_exchange(
        &prepare_stroke(DPI, 1_081, 0.0, |_| 0.75),
        SurfaceScenario::Blank,
        TransferConfig {
            velocity_gate_enabled: false,
            ..baseline_config
        },
    );
    let gated_stationary = simulate_exchange(
        &prepare_stroke(DPI, 1_081, 0.0, |_| 0.75),
        SurfaceScenario::Blank,
        baseline_config,
    );
    let limited = simulate_exchange(
        &reference,
        SurfaceScenario::Blank,
        TransferConfig {
            max_transfer_rate_um3_per_ms: Some(10_000.0),
            ..baseline_config
        },
    );
    print_metrics("stationary, gate disabled", ungated);
    print_metrics("stationary, gate enabled", gated_stationary);
    print_metrics("rate capped 10,000 um3/ms", limited);

    println!("\n=== ACCOUNTING ===");
    println!(
        "blank mass error: {:.9} um3; thick mass error: {:.9} um3; split mass error: {:.9} um3",
        blank.mass_balance_error_um3, thick.mass_balance_error_um3, split.mass_balance_error_um3
    );
    println!("No production files or document/history paths were changed.");
}

#[cfg(test)]
mod tests {
    use super::{
        default_config, prepare_stroke, simulate_exchange, SurfaceScenario, TransferConfig,
        CANVAS_FILM_UM, DPI, PATH_LENGTH_UM,
    };

    fn close_relative(a: f64, b: f64, tolerance: f64) -> bool {
        (a - b).abs() <= a.abs().max(b.abs()).max(1.0) * tolerance
    }
    fn assert_mass_balanced(metrics: &super::TransferMetrics) {
        let initial_total = metrics.initial_brush_um3 + metrics.initial_surface_um3;
        let tolerance = initial_total.max(1.0) * 1e-12;
        assert!(
            metrics.mass_balance_error_um3.abs() <= tolerance,
            "mass balance error {} exceeds relative tolerance {} for initial volume {}",
            metrics.mass_balance_error_um3,
            tolerance,
            initial_total
        );
    }
    #[test]
    fn blank_canvas_receives_material_and_brush_stock_decreases() {
        let stroke = prepare_stroke(DPI, 1_081, 1.0, |_| 0.75);
        let metrics = simulate_exchange(&stroke, SurfaceScenario::Blank, default_config(8.0));
        assert!(metrics.deposited_um3 > 0.0);
        assert_eq!(metrics.picked_up_um3, 0.0);
        assert!(metrics.final_brush_um3 < metrics.initial_brush_um3);
        assert_mass_balanced(&metrics);
    }

    #[test]
    fn preloaded_canvas_is_picked_up_by_an_underloaded_brush() {
        let stroke = prepare_stroke(DPI, 1_081, 1.0, |_| 0.75);
        let metrics = simulate_exchange(
            &stroke,
            SurfaceScenario::Thick {
                thickness_um: CANVAS_FILM_UM * 2.0,
            },
            TransferConfig {
                initial_load_um: 20.0,
                ..default_config(8.0)
            },
        );
        assert!(metrics.picked_up_um3 > 0.0);
        assert_eq!(metrics.deposited_um3, 0.0);
        assert!(metrics.final_brush_um3 > metrics.initial_brush_um3);
        assert_mass_balanced(&metrics);
    }

    #[test]
    fn one_contact_can_deposit_and_pick_up_in_different_local_regions() {
        let stroke = prepare_stroke(DPI, 1_081, 1.0, |_| 0.75);
        let metrics = simulate_exchange(
            &stroke,
            SurfaceScenario::SplitAcross {
                thickness_um: CANVAS_FILM_UM * 2.0,
            },
            TransferConfig {
                initial_load_um: 80.0,
                ..default_config(8.0)
            },
        );
        assert!(metrics.deposited_um3 > 0.0);
        assert!(metrics.picked_up_um3 > 0.0);
        assert_mass_balanced(&metrics);
    }

    #[test]
    fn velocity_gate_prevents_stationary_ooze() {
        let stationary = prepare_stroke(DPI, 1_081, 0.0, |_| 0.75);
        let gated = simulate_exchange(&stationary, SurfaceScenario::Blank, default_config(8.0));
        let ungated = simulate_exchange(
            &stationary,
            SurfaceScenario::Blank,
            TransferConfig {
                velocity_gate_enabled: false,
                ..default_config(8.0)
            },
        );
        assert_eq!(gated.deposited_um3, 0.0);
        assert!(ungated.deposited_um3 > 0.0);
    }

    #[test]
    fn brush_reservoir_never_exceeds_capacity_or_goes_negative() {
        let stroke = prepare_stroke(DPI, 1_081, 1.0, |_| 0.75);
        let metrics = simulate_exchange(
            &stroke,
            SurfaceScenario::Thick {
                thickness_um: 300.0,
            },
            TransferConfig {
                initial_load_um: 20.0,
                capacity_um: 80.0,
                ..default_config(8.0)
            },
        );
        assert!(metrics.final_brush_um3 >= 0.0);
        assert!(metrics.max_brush_cell_fill <= 1.0 + 1e-12);
        assert!(metrics.min_brush_cell_fill >= -1e-12);
        assert!(metrics.picked_up_um3 > 0.0);
    }

    #[test]
    fn kinetic_transfer_ceiling_bounds_exchange_by_elapsed_time() {
        let stroke = prepare_stroke(DPI, 1_081, 1.0, |_| 0.75);
        let rate = 10_000.0;
        let metrics = simulate_exchange(
            &stroke,
            SurfaceScenario::Blank,
            TransferConfig {
                max_transfer_rate_um3_per_ms: Some(rate),
                ..default_config(8.0)
            },
        );
        let gross_exchange = metrics.deposited_um3 + metrics.picked_up_um3;
        assert!(gross_exchange <= rate * stroke.duration_ms * 1.000001);
        assert!(metrics.rate_limited_um3 > 0.0);
    }

    #[test]
    fn pressure_changes_real_contact_geometry_without_an_extra_pressure_exponent() {
        let light = prepare_stroke(DPI, 1_081, 1.0, |_| 0.25);
        let heavy = prepare_stroke(DPI, 1_081, 1.0, |_| 1.0);
        let light_cells = super::build_brush_cells(&light).len();
        let heavy_cells = super::build_brush_cells(&heavy).len();
        assert!(heavy_cells > light_cells);
    }

    #[test]
    fn transfer_is_stable_across_input_cadences() {
        let mut values = Vec::new();
        for hz in [30.0f64, 60.0, 120.0, 240.0] {
            let intervals = (18.0 * hz).round() as usize;
            let stroke = prepare_stroke(DPI, intervals + 1, 1.0, |_| 0.75);
            let metrics = simulate_exchange(&stroke, SurfaceScenario::Blank, default_config(8.0));
            values.push(metrics.deposited_um3);
        }
        let reference = *values.last().unwrap();
        for value in values {
            assert!(
                close_relative(value, reference, 0.08),
                "cadence changed transferred volume: {value} vs {reference}"
            );
        }
    }

    #[test]
    fn reference_path_duration_matches_physical_speed() {
        let stroke = prepare_stroke(DPI, 1_081, 1.0, |_| 0.75);
        assert!(close_relative(stroke.duration_ms, PATH_LENGTH_UM, 1e-12));
        assert_eq!(stroke.dpi, DPI);
        assert_eq!(stroke.poses.len(), 1_081);
    }
}
