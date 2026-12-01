use aladyn_engine::brush::materials::{
    MaterialRenderContext, OilSweptStrokeRenderer, StrokeInkLedger,
};
use aladyn_engine::brush::{BrushEngine, BrushPresetEngine};
use aladyn_engine::canvas::{SparseTileGrid, TILE_SIZE};
use aladyn_engine::utils::{ColorRGBA, DabInstance, PixelFormat, PointerSample, SymmetryMode};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::Instant;

const WIDTH: usize = 760;
const HEIGHT: usize = 200;
const TABLE_SIZE: usize = 8192;

#[derive(Clone, Copy)]
struct PathShape {
    id: &'static str,
    amplitude: f64,
    cycles: f64,
}

#[derive(Clone, Copy)]
enum RenderMode {
    DabStamp,
    Swept,
}

#[derive(Clone, Copy)]
struct Variant {
    id: &'static str,
    mode: RenderMode,
    pose_spacing_px: f64,
    texture_strength: f64,
    viscosity: f64,
    size_px: f64,
    input_rate_hz: f64,
    vary_pressure_tilt: bool,
}

const SHAPES: [PathShape; 3] = [
    PathShape {
        id: "straight",
        amplitude: 0.0,
        cycles: 1.0,
    },
    PathShape {
        id: "gentle_curve",
        amplitude: 28.0,
        cycles: 1.0,
    },
    PathShape {
        id: "tight_turns",
        amplitude: 54.0,
        cycles: 2.0,
    },
];

const VARIANTS: [Variant; 15] = [
    Variant {
        id: "dab_stamp_8pct",
        mode: RenderMode::DabStamp,
        pose_spacing_px: 36.0 * 0.08,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 36.0,
        input_rate_hz: 0.0,
        vary_pressure_tilt: false,
    },
    Variant {
        id: "swept_pose_8px",
        mode: RenderMode::Swept,
        pose_spacing_px: 8.0,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 36.0,
        input_rate_hz: 0.0,
        vary_pressure_tilt: false,
    },
    Variant {
        id: "swept_pose_8px_no_texture",
        mode: RenderMode::Swept,
        pose_spacing_px: 8.0,
        texture_strength: 0.0,
        viscosity: 0.75,
        size_px: 36.0,
        input_rate_hz: 0.0,
        vary_pressure_tilt: false,
    },
    Variant {
        id: "swept_pose_8px_low_viscosity",
        mode: RenderMode::Swept,
        pose_spacing_px: 8.0,
        texture_strength: 0.65,
        viscosity: 0.0,
        size_px: 36.0,
        input_rate_hz: 0.0,
        vary_pressure_tilt: false,
    },
    Variant {
        id: "swept_pose_8px_high_viscosity",
        mode: RenderMode::Swept,
        pose_spacing_px: 8.0,
        texture_strength: 0.65,
        viscosity: 1.0,
        size_px: 36.0,
        input_rate_hz: 0.0,
        vary_pressure_tilt: false,
    },
    Variant {
        id: "swept_pose_4px",
        mode: RenderMode::Swept,
        pose_spacing_px: 4.0,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 36.0,
        input_rate_hz: 0.0,
        vary_pressure_tilt: false,
    },
    Variant {
        id: "swept_pose_2p88px",
        mode: RenderMode::Swept,
        pose_spacing_px: 36.0 * 0.08,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 36.0,
        input_rate_hz: 0.0,
        vary_pressure_tilt: false,
    },
    Variant {
        id: "swept_input_30hz_pressure_tilt",
        mode: RenderMode::Swept,
        pose_spacing_px: 0.0,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 36.0,
        input_rate_hz: 30.0,
        vary_pressure_tilt: true,
    },
    Variant {
        id: "swept_input_60hz_pressure_tilt",
        mode: RenderMode::Swept,
        pose_spacing_px: 0.0,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 36.0,
        input_rate_hz: 60.0,
        vary_pressure_tilt: true,
    },
    Variant {
        id: "swept_input_120hz_pressure_tilt",
        mode: RenderMode::Swept,
        pose_spacing_px: 0.0,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 36.0,
        input_rate_hz: 120.0,
        vary_pressure_tilt: true,
    },
    Variant {
        id: "swept_size_12px_60hz",
        mode: RenderMode::Swept,
        pose_spacing_px: 0.0,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 12.0,
        input_rate_hz: 60.0,
        vary_pressure_tilt: true,
    },
    Variant {
        id: "swept_size_72px_60hz",
        mode: RenderMode::Swept,
        pose_spacing_px: 0.0,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 72.0,
        input_rate_hz: 60.0,
        vary_pressure_tilt: true,
    },
    Variant {
        id: "swept_input_30hz_fixed_pose",
        mode: RenderMode::Swept,
        pose_spacing_px: 0.0,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 36.0,
        input_rate_hz: 30.0,
        vary_pressure_tilt: false,
    },
    Variant {
        id: "swept_input_60hz_fixed_pose",
        mode: RenderMode::Swept,
        pose_spacing_px: 0.0,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 36.0,
        input_rate_hz: 60.0,
        vary_pressure_tilt: false,
    },
    Variant {
        id: "swept_input_120hz_fixed_pose",
        mode: RenderMode::Swept,
        pose_spacing_px: 0.0,
        texture_strength: 0.65,
        viscosity: 0.75,
        size_px: 36.0,
        input_rate_hz: 120.0,
        vary_pressure_tilt: false,
    },
];

fn path_point(t: f64, shape: PathShape) -> (f64, f64) {
    (
        44.0 + 672.0 * t,
        HEIGHT as f64 * 0.5 + shape.amplitude * (std::f64::consts::TAU * shape.cycles * t).sin(),
    )
}

fn tangent(t: f64, shape: PathShape) -> f64 {
    (shape.amplitude
        * std::f64::consts::TAU
        * shape.cycles
        * (std::f64::consts::TAU * shape.cycles * t).cos())
    .atan2(672.0)
}

fn path_table(shape: PathShape) -> Vec<(f64, f64)> {
    let mut table = Vec::with_capacity(TABLE_SIZE + 1);
    let (mut previous_x, mut previous_y) = path_point(0.0, shape);
    let mut distance = 0.0;
    table.push((0.0, 0.0));
    for index in 1..=TABLE_SIZE {
        let t = index as f64 / TABLE_SIZE as f64;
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

fn height_at(ledger: &StrokeInkLedger, x: i32, y: i32) -> f64 {
    if x < 0 || y < 0 || x >= WIDTH as i32 || y >= HEIGHT as i32 {
        return 0.0;
    }
    let tile_x = x / TILE_SIZE as i32;
    let tile_y = y / TILE_SIZE as i32;
    let local_x = (x % TILE_SIZE as i32) as usize;
    let local_y = (y % TILE_SIZE as i32) as usize;
    ledger
        .get_plane(tile_x, tile_y)
        .map(|plane| plane.coverage[local_y * TILE_SIZE + local_x] as f64)
        .unwrap_or(0.0)
}

fn mean_std(values: &[f64]) -> (f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0);
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let variance = values
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / values.len() as f64;
    (mean, variance.sqrt())
}

fn render(
    variant: Variant,
    shape: PathShape,
    presets: &BrushPresetEngine,
    table: &[(f64, f64)],
    path_length: f64,
) -> (Vec<u8>, String) {
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = variant.size_px;
    preset.spacing_ratio = 0.08;
    preset.texture_strength = variant.texture_strength;
    preset.wet_mix = 0.35;
    let oil = preset.oil_params.as_mut().expect("oil material parameters");
    oil.bristle_grooves = 0.55;
    oil.viscosity = variant.viscosity;
    oil.paint_depletion = 0.0;

    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let base_grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let mut ledger = StrokeInkLedger::new();
    let mut swept_renderer = OilSweptStrokeRenderer::new();
    let started = Instant::now();
    let mut pose_count = 0usize;
    let target_intervals = if variant.input_rate_hz > 0.0 {
        (path_length / 1000.0 * variant.input_rate_hz)
            .round()
            .max(1.0) as usize
    } else {
        (path_length / variant.pose_spacing_px).ceil().max(1.0) as usize
    };
    let pose_count_target = target_intervals + 1;
    let pose_spacing_px = path_length / target_intervals as f64;
    let mut final_dab: Option<DabInstance> = None;
    let mut final_distance = 0.0;

    for pose_index in 0..pose_count_target {
        let distance = if pose_index + 1 == pose_count_target {
            path_length
        } else {
            pose_index as f64 * pose_spacing_px
        };
        let t = t_at_distance(table, distance);
        let (x, y) = path_point(t, shape);
        let progress = if path_length > 0.0 {
            distance / path_length
        } else {
            0.0
        };
        let phase = std::f64::consts::TAU * progress;
        let pressure = if variant.vary_pressure_tilt {
            0.30 + 0.65 * (0.5 - 0.5 * (phase * 1.5).cos())
        } else {
            1.0
        };
        let tilt_x = if variant.vary_pressure_tilt {
            24.0 * phase.sin()
        } else {
            0.0
        };
        let tilt_y = if variant.vary_pressure_tilt {
            18.0 * (phase * 0.7).cos()
        } else {
            0.0
        };
        let sample = PointerSample {
            x,
            y,
            pressure,
            tilt_x,
            tilt_y,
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

        match variant.mode {
            RenderMode::DabStamp => {
                for dab in &dabs {
                    let _ = BrushEngine::rasterize_dab_at_stroke_distance(
                        &mut grid,
                        dab,
                        &preset,
                        WIDTH as f64,
                        HEIGHT as f64,
                        false,
                        None,
                        Some(&mut ledger),
                        None,
                        None,
                        None,
                        distance,
                    );
                }
            }
            RenderMode::Swept => {
                assert_eq!(
                    dabs.len(),
                    1,
                    "benchmark preset must produce one brush pose"
                );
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
                if pose_count == 0 {
                    let _ = swept_renderer.begin(dab, distance, &preset, &mut context);
                } else {
                    let _ = swept_renderer.extend(dab, distance, &preset, &mut context);
                }
                final_dab = Some(dab.clone());
                final_distance = distance;
            }
        }

        pose_count += 1;
    }
    if matches!(variant.mode, RenderMode::Swept) {
        if let Some(dab) = final_dab.as_ref() {
            let mut final_context = MaterialRenderContext {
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
            let _ = swept_renderer.finish(dab, final_distance, &preset, &mut final_context);
        }
    }
    let render_metrics = swept_renderer.metrics();
    let processing_ms = started.elapsed().as_secs_f64() * 1000.0;

    let mut centerline = Vec::with_capacity(path_length.ceil() as usize);
    let mut at = 0.0;
    while at <= path_length {
        let t = t_at_distance(table, at);
        let (x, y) = path_point(t, shape);
        centerline.push(height_at(&ledger, x.round() as i32, y.round() as i32));
        at += 1.0;
    }
    let (height_mean, height_std) = mean_std(&centerline);
    let rms_delta = if centerline.len() > 1 {
        (centerline
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).powi(2))
            .sum::<f64>()
            / (centerline.len() - 1) as f64)
            .sqrt()
    } else {
        0.0
    };
    let low_relief_pct = if centerline.is_empty() {
        0.0
    } else {
        100.0 * centerline.iter().filter(|value| **value < 0.05).count() as f64
            / centerline.len() as f64
    };

    let mut widths = Vec::with_capacity(120);
    let mut section = 12.0;
    while section < path_length - 12.0 {
        let t = t_at_distance(table, section);
        let (x, y) = path_point(t, shape);
        let angle = tangent(t, shape);
        let normal_x = -angle.sin();
        let normal_y = angle.cos();
        let mut occupied = 0usize;
        for offset in -24..=24 {
            if height_at(
                &ledger,
                (x + normal_x * offset as f64).round() as i32,
                (y + normal_y * offset as f64).round() as i32,
            ) >= 0.05
            {
                occupied += 1;
            }
        }
        widths.push(occupied as f64);
        section += path_length / 120.0;
    }
    let (width_mean, width_std) = mean_std(&widths);
    let width_cv = if width_mean > 0.0 {
        100.0 * width_std / width_mean
    } else {
        0.0
    };

    let mut rgb = vec![255u8; WIDTH * HEIGHT * 3];
    let mut hash = 0xcbf29ce484222325u64;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let pixel = grid.read_pixel(x as f64, y as f64);
            let alpha = pixel.a as u32;
            let inverse = 255 - alpha;
            let index = (y * WIDTH + x) * 3;
            rgb[index] = ((pixel.r as u32 * alpha + 255 * inverse) / 255) as u8;
            rgb[index + 1] = ((pixel.g as u32 * alpha + 255 * inverse) / 255) as u8;
            rgb[index + 2] = ((pixel.b as u32 * alpha + 255 * inverse) / 255) as u8;
            for byte in &rgb[index..index + 3] {
                hash ^= *byte as u64;
                hash = hash.wrapping_mul(0x100000001b3);
            }
        }
    }

    let row = format!(
        "{},{},{:.2},{:.4},{:.1},{},{},{:.3},{:.6},{:.6},{:.6},{:.3},{:.3},{:.3},{:016x},{},{},{},{}\n",
        shape.id,
        variant.id,
        variant.size_px,
        pose_spacing_px,
        variant.input_rate_hz,
        variant.vary_pressure_tilt,
        pose_count,
        processing_ms,
        height_mean,
        height_std,
        rms_delta,
        low_relief_pct,
        width_mean,
        width_cv,
        hash,
        render_metrics.tiles_visited,
        render_metrics.candidate_pixels,
        render_metrics.covered_pixels,
        render_metrics.deposited_pixels
    );
    (rgb, row)
}

fn write_bmp(path: &Path, width: usize, height: usize, rgb: &[u8]) -> io::Result<()> {
    let row_stride = (width * 3 + 3) & !3;
    let image_bytes = row_stride * height;
    let mut file = File::create(path)?;
    file.write_all(b"BM")?;
    file.write_all(&((54 + image_bytes) as u32).to_le_bytes())?;
    file.write_all(&[0; 4])?;
    file.write_all(&(54u32).to_le_bytes())?;
    file.write_all(&(40u32).to_le_bytes())?;
    file.write_all(&(width as i32).to_le_bytes())?;
    file.write_all(&(height as i32).to_le_bytes())?;
    file.write_all(&(1u16).to_le_bytes())?;
    file.write_all(&(24u16).to_le_bytes())?;
    file.write_all(&(0u32).to_le_bytes())?;
    file.write_all(&(image_bytes as u32).to_le_bytes())?;
    file.write_all(&(2835i32).to_le_bytes())?;
    file.write_all(&(2835i32).to_le_bytes())?;
    file.write_all(&(0u32).to_le_bytes())?;
    file.write_all(&(0u32).to_le_bytes())?;
    let padding = vec![0u8; row_stride - width * 3];
    for y in (0..height).rev() {
        for x in 0..width {
            let index = (y * width + x) * 3;
            file.write_all(&[rgb[index + 2], rgb[index + 1], rgb[index]])?;
        }
        file.write_all(&padding)?;
    }
    Ok(())
}

fn median(values: &mut [f64]) -> f64 {
    assert!(!values.is_empty(), "median requires at least one sample");
    values.sort_by(|left, right| left.total_cmp(right));
    values[values.len() / 2]
}

#[derive(Debug)]
struct DetailedImageDelta {
    mean_abs_channel_delta: f64,
    p95_channel_delta: u8,
    p99_channel_delta: u8,
    max_channel_delta: u8,
    channels_over_1: usize,
    channels_over_4: usize,
    channels_over_16: usize,
    channels_over_64: usize,
    changed_pixels: usize,
    roi_channel_count: usize,
    changed_bounds: Option<(usize, usize, usize, usize)>,
    top_pixel_locations: Vec<(usize, usize, u8)>,
    delta_map_rgb: Vec<u8>,
}

fn detailed_image_delta(left: &[u8], right: &[u8], shape: PathShape) -> DetailedImageDelta {
    assert_eq!(left.len(), right.len());
    let min_y = (HEIGHT as f64 * 0.5 - shape.amplitude - 45.0)
        .floor()
        .max(0.0) as usize;
    let max_y = (HEIGHT as f64 * 0.5 + shape.amplitude + 45.0)
        .ceil()
        .min((HEIGHT - 1) as f64) as usize;

    let mut channel_deltas = Vec::with_capacity((max_y - min_y + 1) * (WIDTH - 48) * 3);
    let mut delta_map_rgb = vec![0u8; WIDTH * HEIGHT * 3];
    let mut changed_pixels = 0usize;
    let mut channels_over_1 = 0usize;
    let mut channels_over_4 = 0usize;
    let mut channels_over_16 = 0usize;
    let mut channels_over_64 = 0usize;
    let mut changed_bounds: Option<(usize, usize, usize, usize)> = None;
    let mut top_pixel_locations: Vec<(usize, usize, u8)> = Vec::new();
    let mut max_channel_delta = 0u8;

    for y in min_y..=max_y {
        for x in 24..(WIDTH - 24) {
            let index = (y * WIDTH + x) * 3;
            let dr = left[index].abs_diff(right[index]);
            let dg = left[index + 1].abs_diff(right[index + 1]);
            let db = left[index + 2].abs_diff(right[index + 2]);
            let pixel_delta = dr.max(dg).max(db);

            for delta in [dr, dg, db] {
                channel_deltas.push(delta);
                channels_over_1 += usize::from(delta > 1);
                channels_over_4 += usize::from(delta > 4);
                channels_over_16 += usize::from(delta > 16);
                channels_over_64 += usize::from(delta > 64);
                max_channel_delta = max_channel_delta.max(delta);
            }

            if pixel_delta > 0 {
                changed_pixels += 1;
                top_pixel_locations.push((x, y, pixel_delta));
                changed_bounds = Some(match changed_bounds {
                    Some((left_x, top_y, right_x, bottom_y)) => {
                        (left_x.min(x), top_y.min(y), right_x.max(x), bottom_y.max(y))
                    }
                    None => (x, y, x, y),
                });
                let intensity = pixel_delta.saturating_mul(2);
                delta_map_rgb[index] = intensity;
                delta_map_rgb[index + 1] = intensity;
                delta_map_rgb[index + 2] = intensity;
            }
        }
    }

    let roi_channel_count = channel_deltas.len();
    channel_deltas.sort_unstable();
    let count = channel_deltas.len();
    let percentile =
        |percent: usize| -> u8 { channel_deltas[((count - 1) * percent / 100).min(count - 1)] };
    let mean = channel_deltas
        .iter()
        .map(|value| *value as u64)
        .sum::<u64>() as f64
        / count as f64;

    top_pixel_locations.sort_by(|left, right| right.2.cmp(&left.2));
    top_pixel_locations.truncate(12);

    DetailedImageDelta {
        mean_abs_channel_delta: mean,
        p95_channel_delta: percentile(95),
        p99_channel_delta: percentile(99),
        max_channel_delta,
        channels_over_1,
        channels_over_4,
        channels_over_16,
        channels_over_64,
        changed_pixels,
        roi_channel_count,
        changed_bounds,
        top_pixel_locations,
        delta_map_rgb,
    }
}

fn format_bounds(bounds: Option<(usize, usize, usize, usize)>) -> String {
    match bounds {
        Some((left, top, right, bottom)) => format!("{left}:{top}:{right}:{bottom}"),
        None => String::from("none"),
    }
}

fn format_top_pixels(locations: &[(usize, usize, u8)]) -> String {
    locations
        .iter()
        .map(|(x, y, delta)| format!("{x}:{y}:{delta}"))
        .collect::<Vec<_>>()
        .join("|")
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "artifacts/oil-swept-renderer-benchmark".to_string());
    fs::create_dir_all(&output)?;

    let presets = BrushPresetEngine::new();
    let mut csv = String::from(
        "path,variant,diameter_px,pose_spacing_px,input_rate_hz,pressure_tilt_profile,poses,engine_processing_median_ms,center_height_mean,center_height_std,rms_center_height_delta,low_relief_pct,section_width_mean_px,section_width_cv_pct,rgb_fnv1a64,tiles_visited,candidate_pixels,covered_pixels,deposited_pixels\n",
    );
    let mut path_lengths = String::new();

    for shape in SHAPES {
        let table = path_table(shape);
        let path_length = table.last().expect("path length").1;
        path_lengths.push_str(&format!("{}={:.4}px; ", shape.id, path_length));
        let mut montage = vec![255u8; WIDTH * HEIGHT * VARIANTS.len() * 3];
        let mut variant_images: Vec<Vec<u8>> = Vec::with_capacity(VARIANTS.len());

        for (variant_index, variant) in VARIANTS.iter().copied().enumerate() {
            let mut timings = Vec::with_capacity(5);
            let mut expected_hash: Option<String> = None;
            let mut rgb = Vec::new();
            let mut csv_row = String::new();

            // One warm-up, then five measured runs. Require bitwise-identical images.
            for iteration in 0..6 {
                let (candidate_rgb, candidate_row) =
                    render(variant, shape, &presets, &table, path_length);
                let hash = candidate_row
                    .trim_end()
                    .split(',')
                    .nth(14)
                    .expect("RGB hash")
                    .to_string();
                if let Some(expected) = &expected_hash {
                    assert_eq!(expected, &hash, "swept benchmark must be deterministic");
                } else {
                    expected_hash = Some(hash);
                }
                if iteration > 0 {
                    timings.push(
                        candidate_row
                            .trim_end()
                            .split(',')
                            .nth(7)
                            .expect("processing time")
                            .parse::<f64>()?,
                    );
                }
                rgb = candidate_rgb;
                csv_row = candidate_row;
            }

            let median_ms = median(&mut timings);
            let mut fields: Vec<String> =
                csv_row.trim_end().split(',').map(str::to_string).collect();
            fields[7] = format!("{median_ms:.3}");
            csv_row = format!("{}\n", fields.join(","));

            let start = variant_index * rgb.len();
            montage[start..start + rgb.len()].copy_from_slice(&rgb);
            variant_images.push(rgb.clone());
            csv.push_str(&csv_row);
        }

        let bmp = format!("oil-swept-{}-matrix.bmp", shape.id);
        for (variant_index, rate_label) in [(7usize, "30hz"), (8usize, "60hz"), (9usize, "120hz")] {
            write_bmp(
                Path::new(&output)
                    .join(format!("oil-swept-{}-input-{}.bmp", shape.id, rate_label))
                    .as_path(),
                WIDTH,
                HEIGHT,
                &variant_images[variant_index],
            )?;
        }

        let mut rate_parity = String::from(
            "path,comparison,mean_abs_channel_delta,p95_channel_delta,p99_channel_delta,max_channel_delta,channels_over_1,channels_over_4,channels_over_16,channels_over_64,changed_pixels,changed_bounds,top_pixel_locations,roi_channel_count\n",
        );
        for (left_index, right_index, label) in [
            (7usize, 8usize, "30hz_vs_60hz"),
            (8usize, 9usize, "60hz_vs_120hz"),
            (7usize, 9usize, "30hz_vs_120hz"),
        ] {
            let details = detailed_image_delta(
                &variant_images[left_index],
                &variant_images[right_index],
                shape,
            );
            rate_parity.push_str(&format!(
                "{},{},{:.6},{},{},{},{},{},{},{},{},{},{},{}\n",
                shape.id,
                label,
                details.mean_abs_channel_delta,
                details.p95_channel_delta,
                details.p99_channel_delta,
                details.max_channel_delta,
                details.channels_over_1,
                details.channels_over_4,
                details.channels_over_16,
                details.channels_over_64,
                details.changed_pixels,
                format_bounds(details.changed_bounds),
                format_top_pixels(&details.top_pixel_locations),
                details.roi_channel_count,
            ));
            write_bmp(
                Path::new(&output)
                    .join(format!(
                        "oil-swept-{}-input-rate-delta-{}.bmp",
                        shape.id, label
                    ))
                    .as_path(),
                WIDTH,
                HEIGHT,
                &details.delta_map_rgb,
            )?;
        }
        fs::write(
            Path::new(&output).join(format!("oil-swept-{}-input-rate-parity.csv", shape.id)),
            rate_parity,
        )?;

        // Control matrix: same 30/60/120Hz event rates, but fixed pressure/tilt.
        // This isolates pose/geometry sampling from sensor interpolation.
        for (variant_index, rate_label) in
            [(12usize, "30hz"), (13usize, "60hz"), (14usize, "120hz")]
        {
            write_bmp(
                Path::new(&output)
                    .join(format!(
                        "oil-swept-{}-fixed-input-{}.bmp",
                        shape.id, rate_label
                    ))
                    .as_path(),
                WIDTH,
                HEIGHT,
                &variant_images[variant_index],
            )?;
        }

        let mut fixed_rate_parity = String::from(
            "path,comparison,mean_abs_channel_delta,p95_channel_delta,p99_channel_delta,max_channel_delta,channels_over_1,channels_over_4,channels_over_16,channels_over_64,changed_pixels,changed_bounds,top_pixel_locations,roi_channel_count\n",
        );
        for (left_index, right_index, label) in [
            (12usize, 13usize, "30hz_vs_60hz"),
            (13usize, 14usize, "60hz_vs_120hz"),
            (12usize, 14usize, "30hz_vs_120hz"),
        ] {
            let details = detailed_image_delta(
                &variant_images[left_index],
                &variant_images[right_index],
                shape,
            );
            fixed_rate_parity.push_str(&format!(
                "{},{},{:.6},{},{},{},{},{},{},{},{},{},{},{}\n",
                shape.id,
                label,
                details.mean_abs_channel_delta,
                details.p95_channel_delta,
                details.p99_channel_delta,
                details.max_channel_delta,
                details.channels_over_1,
                details.channels_over_4,
                details.channels_over_16,
                details.channels_over_64,
                details.changed_pixels,
                format_bounds(details.changed_bounds),
                format_top_pixels(&details.top_pixel_locations),
                details.roi_channel_count,
            ));
            write_bmp(
                Path::new(&output)
                    .join(format!(
                        "oil-swept-{}-fixed-rate-delta-{}.bmp",
                        shape.id, label
                    ))
                    .as_path(),
                WIDTH,
                HEIGHT,
                &details.delta_map_rgb,
            )?;
        }
        fs::write(
            Path::new(&output).join(format!(
                "oil-swept-{}-fixed-input-rate-parity.csv",
                shape.id
            )),
            fixed_rate_parity,
        )?;
        write_bmp(
            Path::new(&output).join(bmp).as_path(),
            WIDTH,
            HEIGHT * VARIANTS.len(),
            &montage,
        )?;
    }

    fs::write(Path::new(&output).join("oil-swept-results.csv"), csv)?;
    let report = format!(
        concat!(
            "{{\n",
            "  \"benchmark\": \"oil-swept-renderer-prototype-v1\",\n",
            "  \"engine\": \"native Rust BrushEngine + experimental OilSweptStrokeRenderer\",\n",
            "  \"canvas\": {{\"width\": {}, \"height\": {}}},\n",
            "  \"brush\": {{\"preset\": \"flat-oil-impasto\", \"diameter_px\": 36, \"opacity\": 0.95, \"flow\": 0.85, \"roundness\": 0.45, \"wet_mix\": 0.35, \"bristle_grooves\": 0.55, \"paint_depletion\": 0}},\n",
            "  \"path_lengths\": \"{}\",\n",
            "  \"variants\": [\"dab_stamp_8pct\", \"swept_pose_8px\", \"swept_pose_8px_no_texture\", \"swept_pose_8px_low_viscosity\", \"swept_pose_8px_high_viscosity\", \"swept_pose_4px\", \"swept_pose_2p88px\", \"swept_input_30hz_pressure_tilt\", \"swept_input_60hz_pressure_tilt\", \"swept_input_120hz_pressure_tilt\", \"swept_size_12px_60hz\", \"swept_size_72px_60hz\", \"swept_input_30hz_fixed_pose\", \"swept_input_60hz_fixed_pose\", \"swept_input_120hz_fixed_pose\"],\n",
            "  \"method\": \"Same three arc-length paths for all variants. Seven material/spacing controls at size 36px, then five swept input-shape variants: 30/60/120Hz and sizes 12/36/72px at 60Hz. Dynamic scenarios apply deterministic pressure (0.30-0.95) and tilt (±24°/±18°) profiles over arc distance. Rate targets use 1000 document px/s and every generated sequence includes the exact final endpoint. One warm-up and five measured repetitions per combination; median includes pose construction and native rasterization, excludes UI/bridge/presentation. Output hashes must match between repetitions. CSV includes size, requested event rate, pressure/tilt profile and per-tile pixel work counters.\",\n",
            "  \"outputs\": [\"oil-swept-straight-matrix.bmp\", \"oil-swept-gentle_curve-matrix.bmp\", \"oil-swept-tight_turns-matrix.bmp\", \"oil-swept-results.csv\", \"oil-swept-straight-input-rate-parity.csv\", \"oil-swept-gentle_curve-input-rate-parity.csv\", \"oil-swept-tight_turns-input-rate-parity.csv\", \"oil-swept-*-fixed-input-rate-parity.csv\", \"oil-swept-*-fixed-input-*.bmp\", \"oil-swept-*-fixed-rate-delta-*.bmp\"]\n",
            "}}\n"
        ),
        WIDTH,
        HEIGHT,
        path_lengths
    );
    fs::write(Path::new(&output).join("oil-swept-report.json"), report)?;
    println!("Oil swept renderer benchmark complete");
    println!("{}", path_lengths);
    println!("Variants per path: {}", VARIANTS.len());
    println!("Output: {}", output);
    Ok(())
}
