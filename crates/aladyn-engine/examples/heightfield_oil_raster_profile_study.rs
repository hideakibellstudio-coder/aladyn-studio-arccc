//! Measures the actual pixel-grid output of the native swept-oil renderer.
//!
//! Eight subpixel-shifted render passes are pooled to inspect the renderer's
//! continuous profile at 1/8 px phase increments. This is still a software
//! renderer study, not a physical paint or profilometer measurement.

use aladyn_engine::brush::materials::{
    MaterialRenderContext, OilSweptStrokeRenderer, StrokeInkLedger,
};
use aladyn_engine::brush::{BrushEngine, BrushPresetEngine};
use aladyn_engine::canvas::{SparseTileGrid, TILE_SIZE};
use aladyn_engine::utils::{ColorRGBA, PixelFormat, PointerSample, SymmetryMode};

const CANVAS: usize = 512;
const PATH_START_X: f64 = 64.0;
const PATH_END_X: f64 = 448.0;
const PROFILE_X: usize = 256;
const PROFILE_CENTER_Y: f64 = 320.0;
const PROFILE_OFFSETS: [f64; 8] = [0.0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875];
const PROFILE_ROW_START: usize = 284;
const PROFILE_ROW_END: usize = 356;
const BRUSH_SIZES_PX: [f64; 3] = [12.0, 36.0, 72.0];
const PRESSURES: [f64; 2] = [0.30, 0.95];

#[derive(Clone, Copy)]
struct ProfileSample {
    across_px: f64,
    height: f64,
}

fn render_shifted_profile(
    brush_size_px: f64,
    pressure: f64,
    center_y: f64,
    presets: &BrushPresetEngine,
) -> Vec<ProfileSample> {
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = brush_size_px;
    preset.texture_id = "none".to_string();
    preset.texture_strength = 0.0;
    preset.wet_mix = 0.0;
    preset.spacing_ratio = 0.08;

    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let mut ledger = StrokeInkLedger::new();
    let mut renderer = OilSweptStrokeRenderer::new();

    let pose_spacing =
        OilSweptStrokeRenderer::recommended_pose_spacing_px(brush_size_px, preset.spacing_ratio);
    let mut distance = 0.0;
    let mut x = PATH_START_X;
    let mut previous_dab = None;

    loop {
        let sample = PointerSample {
            x,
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
        let dab = dabs[0].clone();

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

        if previous_dab.is_none() {
            let _ = renderer.begin(&dab, distance, &preset, &mut context);
        } else {
            let _ = renderer.extend(&dab, distance, &preset, &mut context);
        }
        previous_dab = Some(dab);

        if x >= PATH_END_X {
            break;
        }
        let step = pose_spacing.min(PATH_END_X - x);
        x += step;
        distance += step;
    }

    {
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
        let _ = renderer.finish_last(&preset, &mut context);
    }

    let tile_x = (PROFILE_X / TILE_SIZE) as i32;
    let tile_y = (PROFILE_CENTER_Y.floor() as usize / TILE_SIZE) as i32;
    let plane = ledger
        .get_plane(tile_x, tile_y)
        .expect("center stroke profile must allocate its ledger tile");
    let local_x = PROFILE_X % TILE_SIZE;
    let mut profile = Vec::new();

    for row in PROFILE_ROW_START..PROFILE_ROW_END {
        let local_y = row % TILE_SIZE;
        let height = plane.coverage[local_y * TILE_SIZE + local_x] as f64;
        let across_px = row as f64 + 0.5 - center_y;
        profile.push(ProfileSample { across_px, height });
    }
    profile
}

fn solve_linear(mut matrix: [[f64; 6]; 5]) -> Option<[f64; 5]> {
    for column in 0..5 {
        let pivot = (column..5)
            .max_by(|&a, &b| matrix[a][column].abs().total_cmp(&matrix[b][column].abs()))?;
        if matrix[pivot][column].abs() < 1e-12 {
            return None;
        }
        matrix.swap(column, pivot);
        let divisor = matrix[column][column];
        for entry in column..6 {
            matrix[column][entry] /= divisor;
        }
        for row in 0..5 {
            if row == column {
                continue;
            }
            let factor = matrix[row][column];
            for entry in column..6 {
                matrix[row][entry] -= factor * matrix[column][entry];
            }
        }
    }
    Some(std::array::from_fn(|row| matrix[row][5]))
}

fn fit_profile(
    samples: &[ProfileSample],
    cross_radius_px: f64,
    bundle_count: i32,
) -> (f64, f64, f64) {
    let limit = cross_radius_px * 0.78;
    let bundle_phase = bundle_count as f64 * std::f64::consts::PI;
    let selected: Vec<_> = samples
        .iter()
        .filter(|sample| sample.across_px.abs() <= limit && sample.height > 0.002)
        .collect();

    let mut matrix = [[0.0f64; 6]; 5];
    for sample in &selected {
        let x = sample.across_px / cross_radius_px;
        let basis = [
            1.0,
            x,
            x * x,
            (bundle_phase * x).sin(),
            (bundle_phase * x).cos(),
        ];
        for row in 0..5 {
            for column in 0..5 {
                matrix[row][column] += basis[row] * basis[column];
            }
            matrix[row][5] += basis[row] * sample.height;
        }
    }

    let Some(coefficients) = solve_linear(matrix) else {
        return (f64::NAN, f64::NAN, selected.len() as f64);
    };

    let mean =
        selected.iter().map(|sample| sample.height).sum::<f64>() / selected.len().max(1) as f64;
    let mut residual = 0.0;
    let mut total = 0.0;
    for sample in &selected {
        let x = sample.across_px / cross_radius_px;
        let basis = [
            1.0,
            x,
            x * x,
            (bundle_phase * x).sin(),
            (bundle_phase * x).cos(),
        ];
        let predicted = basis
            .iter()
            .zip(coefficients.iter())
            .map(|(a, b)| a * b)
            .sum::<f64>();
        residual += (sample.height - predicted).powi(2);
        total += (sample.height - mean).powi(2);
    }

    let r_squared = if total > 0.0 {
        1.0 - residual / total
    } else {
        0.0
    };
    let amplitude = coefficients[3].hypot(coefficients[4]);
    (r_squared, amplitude, selected.len() as f64)
}

fn main() {
    let presets = BrushPresetEngine::new();
    println!("Native swept-oil raster profile study");
    println!(
        "pixel-grid output only; subpixel phase pooling is diagnostic, not physical metrology"
    );
    println!("brush_px,pressure,radius_px,bundles,cross_radius_px,theoretical_period_px,native_rows,native_samples_per_cycle,pooled_samples,fit_R2,fit_amplitude");

    for brush_size_px in BRUSH_SIZES_PX {
        for pressure in PRESSURES {
            let mut preset = presets.get_preset("flat-oil-impasto");
            preset.size_px = brush_size_px;
            let size_factor = BrushEngine::calculate_size_factor(pressure, None, &preset);
            let radius = (brush_size_px * size_factor * 0.5).max(0.5);
            let bundles = ((radius / 3.0).round() as i32).clamp(3, 14);
            let angle = preset.angle_deg.to_radians();
            let along_cos = angle.cos();
            let across_sin = angle.sin();
            let cross_radius = (radius
                * (across_sin * across_sin
                    + preset.roundness * preset.roundness * along_cos * along_cos)
                    .sqrt())
            .max(0.5);
            let period_px = 2.0 * cross_radius / bundles as f64;

            let mut pooled = Vec::new();
            let mut native_rows = 0usize;
            for offset in PROFILE_OFFSETS {
                let profile = render_shifted_profile(
                    brush_size_px,
                    pressure,
                    PROFILE_CENTER_Y + offset,
                    &presets,
                );
                if offset == 0.0 {
                    native_rows = profile
                        .iter()
                        .filter(|sample| {
                            sample.height > 0.002 && sample.across_px.abs() <= cross_radius * 0.78
                        })
                        .count();
                    println!(
                        "NATIVE brush={brush_size_px:.0}px pressure={pressure:.2} active_profile_rows={native_rows} one_pixel_sample_spacing=1.0px"
                    );
                }
                pooled.extend(profile.into_iter().filter(|sample| {
                    sample.height > 0.002 && sample.across_px.abs() <= cross_radius * 0.78
                }));
            }
            pooled.sort_by(|a, b| a.across_px.total_cmp(&b.across_px));
            let (r_squared, amplitude, sample_count) = fit_profile(&pooled, cross_radius, bundles);
            let native_samples_per_cycle = native_rows as f64 / (0.78 * bundles as f64);

            assert!(r_squared.is_finite() && r_squared > 0.95);
            assert!(amplitude > 0.02);
            if brush_size_px == 12.0 && pressure == 0.30 {
                assert!(native_samples_per_cycle < 2.0, "small low-pressure brush should expose the predicted native-grid undersampling");
            } else {
                assert!(
                    native_samples_per_cycle >= 2.0,
                    "other benchmark cases should meet the two-samples-per-cycle screen"
                );
            }

            println!(
                "{brush_size_px:.0},{pressure:.2},{radius:.6},{bundles},{cross_radius:.6},{period_px:.6},{native_rows},{native_samples_per_cycle:.6},{sample_count:.0},{r_squared:.6},{amplitude:.6}"
            );
        }
    }
    println!("Assertions: render completed; inspect R2 and sample counts against native one-pixel profiles.");
}
