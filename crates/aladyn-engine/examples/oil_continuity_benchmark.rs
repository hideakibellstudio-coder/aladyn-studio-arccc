use aladyn_engine::brush::{BrushEngine, BrushPresetEngine, StrokeInkLedger};
use aladyn_engine::canvas::{SparseTileGrid, TILE_SIZE};
use aladyn_engine::utils::{ColorRGBA, PixelFormat, PointerSample, SymmetryMode};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::Instant;

const WIDTH: usize = 760;
const HEIGHT: usize = 200;
const TABLE_SIZE: usize = 8192;

#[derive(Clone, Copy)]
struct Variant {
    id: &'static str,
    spacing: f64,
    grooves: f64,
    texture: f64,
}

#[derive(Clone, Copy)]
struct PathShape {
    id: &'static str,
    amplitude: f64,
    cycles: f64,
}

const VARIANTS: [Variant; 6] = [
    Variant {
        id: "baseline_8pct",
        spacing: 0.08,
        grooves: 0.55,
        texture: 0.65,
    },
    Variant {
        id: "spacing_4pct",
        spacing: 0.04,
        grooves: 0.55,
        texture: 0.65,
    },
    Variant {
        id: "spacing_2pct",
        spacing: 0.02,
        grooves: 0.55,
        texture: 0.65,
    },
    Variant {
        id: "grooves_0pct",
        spacing: 0.08,
        grooves: 0.00,
        texture: 0.65,
    },
    Variant {
        id: "texture_0pct",
        spacing: 0.08,
        grooves: 0.55,
        texture: 0.00,
    },
    Variant {
        id: "clean_2pct",
        spacing: 0.02,
        grooves: 0.00,
        texture: 0.00,
    },
];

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
    let (mut px, mut py) = path_point(0.0, shape);
    let mut distance = 0.0;
    table.push((0.0, 0.0));
    for index in 1..=TABLE_SIZE {
        let t = index as f64 / TABLE_SIZE as f64;
        let (x, y) = path_point(t, shape);
        distance += (x - px).hypot(y - py);
        table.push((t, distance));
        px = x;
        py = y;
    }
    table
}

fn t_at_distance(table: &[(f64, f64)], target: f64) -> f64 {
    let mut low = 0usize;
    let mut high = table.len() - 1;
    while low + 1 < high {
        let mid = (low + high) / 2;
        if table[mid].1 < target {
            low = mid;
        } else {
            high = mid;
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
    let tx = x / TILE_SIZE as i32;
    let ty = y / TILE_SIZE as i32;
    let lx = (x % TILE_SIZE as i32) as usize;
    let ly = (y % TILE_SIZE as i32) as usize;
    ledger
        .get_plane(tx, ty)
        .map(|plane| plane.coverage[ly * TILE_SIZE + lx] as f64)
        .unwrap_or(0.0)
}

fn mean_std(values: &[f64]) -> (f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0);
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64;
    (mean, variance.sqrt())
}

fn render(
    variant: Variant,
    shape: PathShape,
    presets: &BrushPresetEngine,
    table: &[(f64, f64)],
    length: f64,
) -> (Vec<u8>, String) {
    let mut preset = presets.get_preset("flat-oil-impasto");
    preset.size_px = 36.0;
    preset.spacing_ratio = variant.spacing;
    preset.texture_strength = variant.texture;
    preset.wet_mix = 0.35;
    let oil = preset.oil_params.as_mut().expect("oil parameters");
    oil.bristle_grooves = variant.grooves;
    oil.paint_depletion = 0.0;

    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    let mut ledger = StrokeInkLedger::new();
    let step = preset.size_px * variant.spacing;
    let started = Instant::now();
    let mut dabs = 0usize;
    let mut distance = 0.0;
    while distance <= length {
        let t = t_at_distance(table, distance);
        let (x, y) = path_point(t, shape);
        let sample = PointerSample {
            x,
            y,
            pressure: 1.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms: distance,
        };
        let samples = BrushEngine::build_dabs_for_sample(
            &sample,
            tangent(t, shape),
            &preset,
            ColorRGBA::new(212, 112, 42, 255),
            WIDTH as f64,
            HEIGHT as f64,
            SymmetryMode::None,
            None,
        );
        for dab in &samples {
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
            dabs += 1;
        }
        distance += step;
    }
    let render_ms = started.elapsed().as_secs_f64() * 1000.0;

    let mut profile = Vec::with_capacity(length.ceil() as usize);
    let mut at = 0.0;
    while at <= length {
        let t = t_at_distance(table, at);
        let (x, y) = path_point(t, shape);
        profile.push(height_at(&ledger, x.round() as i32, y.round() as i32));
        at += 1.0;
    }
    let (height_mean, height_std) = mean_std(&profile);
    let rms_delta = if profile.len() > 1 {
        (profile
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).powi(2))
            .sum::<f64>()
            / (profile.len() - 1) as f64)
            .sqrt()
    } else {
        0.0
    };
    let low_relief_pct = if profile.is_empty() {
        0.0
    } else {
        100.0 * profile.iter().filter(|v| **v < 0.05).count() as f64 / profile.len() as f64
    };

    let mut widths = Vec::with_capacity(120);
    let mut section = 12.0;
    while section < length - 12.0 {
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
        section += length / 120.0;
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
        "{},{},{:.3},{:.3},{:.3},{},{:.3},{:.6},{:.6},{:.6},{:.3},{:.3},{:.3},{:016x}\n",
        shape.id,
        variant.id,
        variant.spacing,
        variant.grooves,
        variant.texture,
        dabs,
        render_ms,
        height_mean,
        height_std,
        rms_delta,
        low_relief_pct,
        width_mean,
        width_cv,
        hash
    );
    (rgb, row)
}

fn write_bmp(path: &Path, width: usize, height: usize, rgb: &[u8]) -> io::Result<()> {
    let stride = (width * 3 + 3) & !3;
    let image_size = stride * height;
    let mut file = File::create(path)?;
    file.write_all(b"BM")?;
    file.write_all(&((54 + image_size) as u32).to_le_bytes())?;
    file.write_all(&[0; 4])?;
    file.write_all(&(54u32).to_le_bytes())?;
    file.write_all(&(40u32).to_le_bytes())?;
    file.write_all(&(width as i32).to_le_bytes())?;
    file.write_all(&(height as i32).to_le_bytes())?;
    file.write_all(&(1u16).to_le_bytes())?;
    file.write_all(&(24u16).to_le_bytes())?;
    file.write_all(&(0u32).to_le_bytes())?;
    file.write_all(&(image_size as u32).to_le_bytes())?;
    file.write_all(&(2835i32).to_le_bytes())?;
    file.write_all(&(2835i32).to_le_bytes())?;
    file.write_all(&(0u32).to_le_bytes())?;
    file.write_all(&(0u32).to_le_bytes())?;
    let padding = vec![0u8; stride - width * 3];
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
    values.sort_by(|a, b| a.total_cmp(b));
    values[values.len() / 2]
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "artifacts/oil-continuity-benchmark".to_string());
    fs::create_dir_all(&output)?;
    let presets = BrushPresetEngine::new();
    let mut csv = String::from(
        "path,variant,spacing_ratio,bristle_grooves,texture_strength,dabs,engine_processing_median_ms,center_height_mean,center_height_std,rms_center_height_delta,low_relief_pct,section_width_mean_px,section_width_cv_pct,rgb_fnv1a64\n",
    );
    let mut lengths = String::new();

    for shape in SHAPES {
        let table = path_table(shape);
        let length = table.last().expect("path length").1;
        lengths.push_str(&format!("{}={:.4}px; ", shape.id, length));
        let mut montage = vec![255u8; WIDTH * HEIGHT * VARIANTS.len() * 3];

        for (index, variant) in VARIANTS.iter().copied().enumerate() {
            let mut timings = Vec::with_capacity(5);
            let mut stable_hash: Option<String> = None;
            let mut rgb = Vec::new();
            let mut row = String::new();

            // One unmeasured warm-up followed by five measured native engine runs.
            for iteration in 0..6 {
                let (candidate_rgb, candidate_row) =
                    render(variant, shape, &presets, &table, length);
                let hash = candidate_row
                    .trim_end()
                    .rsplit(',')
                    .next()
                    .expect("benchmark row hash")
                    .to_string();
                if let Some(expected) = &stable_hash {
                    assert_eq!(expected, &hash, "benchmark output must be deterministic");
                } else {
                    stable_hash = Some(hash);
                }

                if iteration > 0 {
                    let elapsed_ms = candidate_row
                        .trim_end()
                        .split(',')
                        .nth(6)
                        .and_then(|value| value.parse::<f64>().ok())
                        .expect("benchmark processing time");
                    timings.push(elapsed_ms);
                }
                rgb = candidate_rgb;
                row = candidate_row;
            }

            let median_ms = median(&mut timings);
            let mut fields: Vec<String> = row.trim_end().split(',').map(str::to_string).collect();
            fields[6] = format!("{median_ms:.3}");
            row = format!("{}\n", fields.join(","));

            let start = index * rgb.len();
            montage[start..start + rgb.len()].copy_from_slice(&rgb);
            csv.push_str(&row);
        }

        let bmp_name = format!("oil-continuity-{}-matrix.bmp", shape.id);
        write_bmp(
            Path::new(&output).join(&bmp_name).as_path(),
            WIDTH,
            HEIGHT * VARIANTS.len(),
            &montage,
        )?;
    }

    fs::write(Path::new(&output).join("oil-continuity-results.csv"), csv)?;
    let report = format!(
        concat!(
            "{{\n",
            "  \"benchmark\": \"oil-continuity-microbenchmark-v2\",\n",
            "  \"engine\": \"native Rust BrushEngine / OilImpastoMaterial\",\n",
            "  \"canvas\": {{\"width\": {}, \"height\": {}}},\n",
            "  \"brush\": {{\"preset\": \"flat-oil-impasto\", \"diameter_px\": 36, \"opacity\": 0.95, \"flow\": 0.85, \"roundness\": 0.45, \"wet_mix\": 0.35, \"paint_depletion\": 0}},\n",
            "  \"path_lengths\": \"{}\",\n",
            "  \"method\": \"Three deterministic paths (straight, gentle curve, tight turns), arc-length sampled. Every path is rendered with the same six controlled variants through the production dab/rasterizer path. Only spacing, groove strength and texture strength vary. Each variant runs one unmeasured warm-up plus five measured runs; engine_processing_median_ms is the median time for dab generation and native oil rendering (not UI or bridge latency). Output hashes must match across repeats. Relief metrics are read from StrokeInkLedger. Images are composited over white.\",\n",
            "  \"variant_order\": [\"baseline_8pct\",\"spacing_4pct\",\"spacing_2pct\",\"grooves_0pct\",\"texture_0pct\",\"clean_2pct\"],\n",
            "  \"metrics\": [\"dab_count\", \"native_engine_processing_median_ms\", \"centerline_relief_mean_and_std\", \"centerline_relief_rms_delta\", \"low_relief_percentage\", \"cross_section_width_mean_and_cv\", \"rgb_fnv1a64\"],\n",
            "  \"outputs\": [\"oil-continuity-straight-matrix.bmp\", \"oil-continuity-gentle_curve-matrix.bmp\", \"oil-continuity-tight_turns-matrix.bmp\", \"oil-continuity-results.csv\"]\n",
            "}}\n"
        ),
        WIDTH,
        HEIGHT,
        lengths
    );
    fs::write(
        Path::new(&output).join("oil-continuity-report.json"),
        report,
    )?;
    println!("Oil continuity benchmark v2 complete");
    println!("{}", lengths);
    println!("Variants per path: {}", VARIANTS.len());
    println!("Output: {}", output);
    Ok(())
}
