use aladyn_engine::brush::materials::{
    EraserMaterial, IBrushMaterialEngine, MaterialRenderContext,
};
use aladyn_engine::brush::{BrushEngine, BrushPreset, BrushPresetEngine, EngineType};
#[path = "eraser_support/eraser_uncached_control.rs"]
mod eraser_uncached_control;
use aladyn_engine::canvas::SparseTileGrid;
use aladyn_engine::utils::{ColorRGBA, DabInstance, PixelFormat, PointerSample, SymmetryMode};
use eraser_uncached_control::UncachedEraserMaterial;
use serde::Serialize;
use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

const WIDTH: usize = 256;
const HEIGHT: usize = 192;
const PATH_TABLE_SIZE: usize = 8192;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 5;

#[derive(Clone, Copy)]
enum SceneKind {
    FineLine,
    TwoColor,
    FlatField,
    TransparentEdge,
    AlphaRamp,
    SparseIsland,
}
#[derive(Clone, Copy)]
struct Scene {
    id: &'static str,
    kind: SceneKind,
    reverse: bool,
}
const SCENES: [Scene; 7] = [
    Scene {
        id: "fine-line",
        kind: SceneKind::FineLine,
        reverse: false,
    },
    Scene {
        id: "two-color-ltr",
        kind: SceneKind::TwoColor,
        reverse: false,
    },
    Scene {
        id: "two-color-rtl",
        kind: SceneKind::TwoColor,
        reverse: true,
    },
    Scene {
        id: "flat-field",
        kind: SceneKind::FlatField,
        reverse: false,
    },
    Scene {
        id: "transparent-edge",
        kind: SceneKind::TransparentEdge,
        reverse: false,
    },
    Scene {
        id: "partial-alpha-ramp",
        kind: SceneKind::AlphaRamp,
        reverse: false,
    },
    Scene {
        id: "sparse-island",
        kind: SceneKind::SparseIsland,
        reverse: false,
    },
];

#[derive(Clone, Copy)]
struct Variant {
    id: &'static str,
    size: f64,
    spacing: f64,
    pressure: f64,
    hardness: f64,
    opacity: f64,
    roundness: f64,
    angle_deg: f64,
    follow: bool,
    pressure_size: bool,
    pressure_opacity: bool,
    tip: &'static str,
    texture: &'static str,
    texture_strength: f64,
}
const fn v(
    id: &'static str,
    pressure: f64,
    hardness: f64,
    opacity: f64,
    roundness: f64,
    angle_deg: f64,
    follow: bool,
    pressure_size: bool,
    pressure_opacity: bool,
    size: f64,
    spacing: f64,
    texture: &'static str,
    texture_strength: f64,
) -> Variant {
    Variant {
        id,
        size,
        spacing,
        pressure,
        hardness,
        opacity,
        roundness,
        angle_deg,
        follow,
        pressure_size,
        pressure_opacity,
        tip: "round",
        texture,
        texture_strength,
    }
}
const VARIANTS: [Variant; 11] = [
    v(
        "baseline", 1.0, 0.90, 1.0, 1.0, 0.0, false, true, true, 24.0, 0.08, "none", 0.0,
    ),
    v(
        "pressure-light",
        0.25,
        0.90,
        1.0,
        1.0,
        0.0,
        false,
        true,
        true,
        24.0,
        0.08,
        "none",
        0.0,
    ),
    v(
        "pressure-size-fixed",
        0.25,
        0.90,
        1.0,
        1.0,
        0.0,
        false,
        false,
        true,
        24.0,
        0.08,
        "none",
        0.0,
    ),
    v(
        "pressure-opacity-fixed",
        0.25,
        0.90,
        1.0,
        1.0,
        0.0,
        false,
        true,
        false,
        24.0,
        0.08,
        "none",
        0.0,
    ),
    v(
        "hardness-soft",
        1.0,
        0.25,
        1.0,
        1.0,
        0.0,
        false,
        true,
        true,
        24.0,
        0.08,
        "none",
        0.0,
    ),
    v(
        "hardness-hard",
        1.0,
        0.98,
        1.0,
        1.0,
        0.0,
        false,
        true,
        true,
        24.0,
        0.08,
        "none",
        0.0,
    ),
    v(
        "opacity-light",
        1.0,
        0.90,
        0.35,
        1.0,
        0.0,
        false,
        true,
        true,
        24.0,
        0.08,
        "none",
        0.0,
    ),
    v(
        "rotated-oval",
        1.0,
        0.90,
        1.0,
        0.62,
        27.0,
        true,
        true,
        true,
        24.0,
        0.08,
        "none",
        0.0,
    ),
    v(
        "cold-press-texture",
        1.0,
        0.90,
        1.0,
        1.0,
        0.0,
        false,
        true,
        true,
        24.0,
        0.08,
        "cold-press",
        0.65,
    ),
    v(
        "spacing-dense",
        1.0,
        0.90,
        1.0,
        1.0,
        0.0,
        false,
        true,
        true,
        24.0,
        0.04,
        "none",
        0.0,
    ),
    v(
        "diameter-large",
        1.0,
        0.90,
        1.0,
        1.0,
        0.0,
        false,
        true,
        true,
        72.0,
        0.08,
        "none",
        0.0,
    ),
];

struct DabStep {
    dab: DabInstance,
    distance: f64,
}
#[derive(Serialize)]
struct Metrics {
    changed_pixels: usize,
    alpha_reduced_pixels: usize,
    alpha_removed_pixels: usize,
    alpha_added_pixels: usize,
    total_alpha_removed: u64,
    rgb_modified_pixels: usize,
    erased_pixels_with_rgb_preserved: usize,
    output_transparent_rgb_nonzero_pixels: usize,
}
#[derive(Serialize)]
struct ResultRow {
    scene: String,
    variant: String,
    buffer_access_mode: String,
    size_px: f64,
    spacing_ratio: f64,
    pressure: f64,
    hardness: f64,
    opacity: f64,
    roundness: f64,
    angle_deg: f64,
    follow_trajectory: bool,
    pressure_size: bool,
    pressure_opacity: bool,
    tip_shape_id: String,
    texture_id: String,
    texture_strength: f64,
    dab_count: usize,
    dab_generation_ms: f64,
    render_samples_ms: Vec<f64>,
    render_ms_median: f64,
    render_ms_per_dab_median: f64,
    material_end_stroke_ms_median: f64,
    boundary_prune_ms_median: f64,
    pruned_tiles_median: usize,
    active_tiles_before_prune: usize,
    active_tiles_after_prune: usize,
    allocated_bytes_after_prune: usize,
    prune_alpha_mismatch_pixels: usize,
    prune_visible_rgb_mismatch_pixels: usize,
    transparent_rgb_canonicalized_by_prune_pixels: usize,
    source_hash: String,
    pre_prune_hash: String,
    output_hash: String,
    rgba_file: String,
    metrics: Metrics,
    alpha_only_contract: bool,
    determinism_verified: bool,
    exact_reference_match: Option<bool>,
}
#[derive(Serialize)]
struct ReferenceComparison {
    reference_directory: String,
    compared_rows: usize,
    exact_rgba_matches: usize,
}
#[derive(Serialize)]
struct Report {
    benchmark: &'static str,
    version: &'static str,
    git_head: String,
    buffer_access_mode: String,
    canvas: (usize, usize),
    warmup_runs: usize,
    measured_runs: usize,
    timing_scope: &'static str,
    reference_comparison: Option<ReferenceComparison>,
    results: Vec<ResultRow>,
}
struct Run {
    pre_prune_rgba: Vec<u8>,
    rgba: Vec<u8>,
    render_ms: f64,
    end_ms: f64,
    prune_ms: f64,
    pruned: usize,
    tiles_before: usize,
    tiles_after: usize,
    bytes_after: usize,
}

fn build_preset(v: Variant, presets: &BrushPresetEngine) -> BrushPreset {
    let mut p = presets.get_preset("precision-eraser");
    assert_eq!(
        p.id, "precision-eraser",
        "must use native Precision Eraser preset"
    );
    assert_eq!(p.engine_type, EngineType::Eraser);
    p.size_px = v.size;
    p.spacing_ratio = v.spacing;
    p.hardness = v.hardness;
    p.opacity = v.opacity;
    p.roundness = v.roundness;
    p.angle_deg = v.angle_deg;
    p.follow_trajectory = v.follow;
    p.pressure_size = v.pressure_size;
    p.pressure_opacity = v.pressure_opacity;
    p.tip_shape_id = v.tip.to_string();
    p.texture_id = v.texture.to_string();
    p.texture_strength = v.texture_strength;
    p.validate_material_parameters()
        .expect("valid native Eraser variant");
    p
}

fn point(t: f64) -> (f64, f64) {
    (
        38.0 + 180.0 * t,
        HEIGHT as f64 * 0.5 + 8.0 * (std::f64::consts::TAU * t).sin(),
    )
}
fn tangent(t: f64) -> f64 {
    (8.0 * std::f64::consts::TAU * (std::f64::consts::TAU * t).cos()).atan2(180.0)
}
fn path_table() -> Vec<(f64, f64)> {
    let mut table = Vec::with_capacity(PATH_TABLE_SIZE + 1);
    let (mut px, mut py) = point(0.0);
    let mut distance = 0.0;
    table.push((0.0, 0.0));
    for i in 1..=PATH_TABLE_SIZE {
        let t = i as f64 / PATH_TABLE_SIZE as f64;
        let (x, y) = point(t);
        distance += (x - px).hypot(y - py);
        table.push((t, distance));
        px = x;
        py = y;
    }
    table
}
fn t_at_distance(table: &[(f64, f64)], target: f64) -> f64 {
    let (mut low, mut high) = (0usize, table.len() - 1);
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
    let f = if d1 > d0 {
        (target - d0) / (d1 - d0)
    } else {
        0.0
    };
    t0 + (t1 - t0) * f.clamp(0.0, 1.0)
}
fn build_dabs(
    p: &BrushPreset,
    scene: Scene,
    table: &[(f64, f64)],
    pressure: f64,
) -> (Vec<DabStep>, f64, f64) {
    let started = Instant::now();
    let length = table.last().unwrap().1;
    let step = (p.size_px * p.spacing_ratio).max(0.5);
    let mut distances = Vec::new();
    let mut d = 0.0;
    while d < length {
        distances.push(d);
        d += step;
    }
    if distances
        .last()
        .map(|last| (length - last).abs() > 1e-6)
        .unwrap_or(true)
    {
        distances.push(length);
    }
    let mut result = Vec::new();
    for d in distances {
        let path_d = if scene.reverse { length - d } else { d };
        let t = t_at_distance(table, path_d);
        let (x, y) = point(t);
        let angle = tangent(t)
            + if scene.reverse {
                std::f64::consts::PI
            } else {
                0.0
            };
        let sample = PointerSample {
            x,
            y,
            pressure,
            tilt_x: 0.0,
            tilt_y: 0.0,
            timestamp_ms: d,
        };
        for dab in BrushEngine::build_dabs_for_sample(
            &sample,
            angle,
            p,
            ColorRGBA::new(0, 0, 0, 255),
            WIDTH as f64,
            HEIGHT as f64,
            SymmetryMode::None,
            None,
        ) {
            result.push(DabStep { dab, distance: d });
        }
    }
    (result, started.elapsed().as_secs_f64() * 1000.0, length)
}

fn seed_scene(kind: SceneKind) -> SparseTileGrid {
    let mut grid = SparseTileGrid::new(PixelFormat::RGBA8);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let pixel = match kind {
                SceneKind::FineLine => {
                    if (126..=129).contains(&x) && (36..=156).contains(&y) {
                        ColorRGBA::new(24, 28, 36, 255)
                    } else {
                        ColorRGBA::new(238, 234, 222, 255)
                    }
                }
                SceneKind::TwoColor => {
                    if x < WIDTH / 2 {
                        ColorRGBA::new(220, 72, 43, 255)
                    } else {
                        ColorRGBA::new(40, 102, 220, 255)
                    }
                }
                SceneKind::FlatField => ColorRGBA::new(116, 132, 148, 255),
                SceneKind::TransparentEdge => {
                    if x < WIDTH / 2 {
                        ColorRGBA::new(218, 112, 42, 255)
                    } else {
                        ColorRGBA::new(0, 0, 0, 0)
                    }
                }
                SceneKind::AlphaRamp => {
                    ColorRGBA::new(72, 156, 214, ((x * 255) / (WIDTH - 1)) as u8)
                }
                SceneKind::SparseIsland => {
                    if (58..=69).contains(&x) && (97..=108).contains(&y) {
                        ColorRGBA::new(196, 76, 44, 255)
                    } else {
                        ColorRGBA::new(0, 0, 0, 0)
                    }
                }
            };
            if pixel.a > 0 {
                grid.write_pixel(x as f64, y as f64, pixel);
            }
        }
    }
    grid.take_damage_rect();
    grid
}

fn run_once(
    base: &SparseTileGrid,
    p: &BrushPreset,
    dabs: &[DabStep],
    length: f64,
    use_tile_cache: bool,
) -> Run {
    let mut grid = base.clone_cow();
    let mut material: Box<dyn IBrushMaterialEngine> = if use_tile_cache {
        Box::new(EraserMaterial::new())
    } else {
        Box::new(UncachedEraserMaterial::new())
    };

    // Match BrushMaterialSession and BrushEngine's production wrapper for both controls.
    let mut started = false;
    let start = Instant::now();
    for step in dabs {
        if step.dab.opacity <= 0.0 {
            continue;
        }
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: WIDTH as f64,
            canvas_height: HEIGHT as f64,
            alpha_lock: false,
            selection: None,
            ledger: None,
            scratch_grid: None,
            base_grid: None,
            paper_color: None,
            stroke_distance_px: step.distance,
        };
        if !started {
            material.on_begin_stroke(p, &mut context);
            started = true;
        }
        let _ = material.render_dab(&step.dab, p, &mut context);
    }
    let render_ms = start.elapsed().as_secs_f64() * 1000.0;

    let end_start = Instant::now();
    if started {
        let mut context = MaterialRenderContext {
            grid: &mut grid,
            canvas_width: WIDTH as f64,
            canvas_height: HEIGHT as f64,
            alpha_lock: false,
            selection: None,
            ledger: None,
            scratch_grid: None,
            base_grid: None,
            paper_color: None,
            stroke_distance_px: length,
        };
        material.on_end_stroke(p, &mut context);
    }
    let end_ms = end_start.elapsed().as_secs_f64() * 1000.0;

    // Capture material output before sparse-tile cleanup: Eraser itself only changes alpha.
    let pre_prune_rgba = read_rgba(&grid);
    // Mirror the direct-clone commit lifecycle used by boundary::end_stroke for Eraser.
    let tiles_before = grid.active_tile_count();
    let prune_start = Instant::now();
    let pruned = grid.prune_empty_tiles();
    let prune_ms = prune_start.elapsed().as_secs_f64() * 1000.0;
    let tiles_after = grid.active_tile_count();
    let bytes_after = grid.allocated_bytes();
    let rgba = read_rgba(&grid);
    Run {
        pre_prune_rgba,
        rgba,
        render_ms,
        end_ms,
        prune_ms,
        pruned,
        tiles_before,
        tiles_after,
        bytes_after,
    }
}
fn read_rgba(grid: &SparseTileGrid) -> Vec<u8> {
    let mut out = Vec::with_capacity(WIDTH * HEIGHT * 4);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let c = grid.read_pixel(x as f64, y as f64);
            out.extend_from_slice(&[c.r, c.g, c.b, c.a]);
        }
    }
    out
}
fn hash(bytes: &[u8]) -> String {
    let mut h = 0xcbf29ce484222325u64;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}
fn median(values: &[f64]) -> f64 {
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    if v.len() % 2 == 0 {
        (v[m - 1] + v[m]) * 0.5
    } else {
        v[m]
    }
}
fn analyze(src: &[u8], out: &[u8]) -> Metrics {
    let (
        mut changed,
        mut reduced,
        mut removed,
        mut added,
        mut rgb_changed,
        mut retained,
        mut transparent_rgb,
    ) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut total = 0u64;
    for i in 0..(WIDTH * HEIGHT) {
        let k = i * 4;
        let a = &src[k..k + 4];
        let b = &out[k..k + 4];
        if a != b {
            changed += 1;
        }
        if b[3] > a[3] {
            added += 1;
        }
        if b[3] < a[3] {
            reduced += 1;
            total += (a[3] - b[3]) as u64;
        }
        if a[3] > 0 && b[3] == 0 {
            removed += 1;
            if a[..3] == b[..3] {
                retained += 1;
            }
        }
        if a[..3] != b[..3] {
            rgb_changed += 1;
        }
        if b[3] == 0 && (b[0] != 0 || b[1] != 0 || b[2] != 0) {
            transparent_rgb += 1;
        }
    }
    Metrics {
        changed_pixels: changed,
        alpha_reduced_pixels: reduced,
        alpha_removed_pixels: removed,
        alpha_added_pixels: added,
        total_alpha_removed: total,
        rgb_modified_pixels: rgb_changed,
        erased_pixels_with_rgb_preserved: retained,
        output_transparent_rgb_nonzero_pixels: transparent_rgb,
    }
}

fn analyze_prune(before: &[u8], after: &[u8]) -> (usize, usize, usize) {
    let mut alpha_mismatch = 0usize;
    let mut visible_rgb_mismatch = 0usize;
    let mut transparent_rgb_canonicalized = 0usize;

    for pixel in 0..(WIDTH * HEIGHT) {
        let index = pixel * 4;
        let before_pixel = &before[index..index + 4];
        let after_pixel = &after[index..index + 4];

        if before_pixel[3] != after_pixel[3] {
            alpha_mismatch += 1;
        }
        if before_pixel[..3] != after_pixel[..3] {
            if before_pixel[3] == 0 && after_pixel[3] == 0 {
                transparent_rgb_canonicalized += 1;
            } else {
                visible_rgb_mismatch += 1;
            }
        }
    }

    (
        alpha_mismatch,
        visible_rgb_mismatch,
        transparent_rgb_canonicalized,
    )
}

fn compare_reference(
    rows: &mut [ResultRow],
    dir: &Path,
) -> Result<ReferenceComparison, Box<dyn Error>> {
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("eraser-benchmark-report.json"))?)?;
    let source_rows = report["results"]
        .as_array()
        .ok_or("reference report missing results")?;
    let mut expected = HashMap::new();
    for row in source_rows {
        let key = format!(
            "{}|{}",
            row["scene"].as_str().ok_or("scene missing")?,
            row["variant"].as_str().ok_or("variant missing")?
        );
        expected.insert(
            key,
            (
                row["source_hash"]
                    .as_str()
                    .ok_or("source hash missing")?
                    .to_string(),
                row["pre_prune_hash"]
                    .as_str()
                    .ok_or("pre-prune hash missing")?
                    .to_string(),
                row["output_hash"]
                    .as_str()
                    .ok_or("output hash missing")?
                    .to_string(),
            ),
        );
    }
    let mut matched = 0usize;
    for row in rows {
        let key = format!("{}|{}", row.scene, row.variant);
        let (src, pre_prune, out) = expected
            .get(&key)
            .ok_or_else(|| format!("reference row missing: {key}"))?;
        let ok =
            &row.source_hash == src && &row.pre_prune_hash == pre_prune && &row.output_hash == out;
        row.exact_reference_match = Some(ok);
        if !ok {
            return Err(format!("RGBA mismatch against reference: {key}").into());
        }
        matched += 1;
    }
    if matched != expected.len() {
        return Err(format!(
            "reference row count mismatch: compared {matched}, expected {}",
            expected.len()
        )
        .into());
    }
    Ok(ReferenceComparison {
        reference_directory: dir.display().to_string(),
        compared_rows: expected.len(),
        exact_rgba_matches: matched,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out_dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("artifacts/eraser-characterization-baseline"));
    let reference_arg = args.next().unwrap_or_default();
    let reference_dir = if reference_arg.is_empty() || reference_arg == "-" {
        None
    } else {
        Some(PathBuf::from(reference_arg))
    };
    let buffer_access_arg = args.next().unwrap_or_else(|| "cached".to_string());
    let use_tile_cache = match buffer_access_arg.as_str() {
        "cached" => true,
        "uncached" => false,
        other => return Err(format!("unknown buffer access mode: {other}").into()),
    };
    let buffer_access_mode = if use_tile_cache { "cached" } else { "uncached" };
    if out_dir.exists() && fs::read_dir(&out_dir)?.next().is_some() {
        return Err(format!(
            "refusing to overwrite non-empty directory: {}",
            out_dir.display()
        )
        .into());
    }
    fs::create_dir_all(&out_dir)?;
    let presets = BrushPresetEngine::new();
    let table = path_table();
    let mut rows = Vec::new();
    let mut csv = String::from(
        "scene,variant,buffer_access_mode,size_px,spacing_ratio,pressure,hardness,opacity,roundness,angle_deg,follow_trajectory,pressure_size,pressure_opacity,tip_shape,texture,texture_strength,dab_count,dab_generation_ms,render_ms_median,render_ms_per_dab_median,material_end_ms,boundary_prune_ms,pruned_tiles,tiles_before_prune,tiles_after_prune,bytes_after_prune,changed_pixels,alpha_reduced_pixels,alpha_removed_pixels,alpha_added_pixels,total_alpha_removed,rgb_modified_pixels,erased_rgb_retained_pixels,transparent_rgb_nonzero_pixels,source_hash,output_hash,rgba_file\n",
    );
    for scene in SCENES {
        let base = seed_scene(scene.kind);
        let source = read_rgba(&base);
        let source_hash = hash(&source);
        fs::write(out_dir.join(format!("source__{}.rgba", scene.id)), &source)?;
        for v in VARIANTS {
            let p = build_preset(v, &presets);
            let (dabs, dab_generation_ms, length) = build_dabs(&p, scene, &table, v.pressure);
            assert!(!dabs.is_empty(), "Eraser must produce dabs");
            let warmup = run_once(&base, &p, &dabs, length, use_tile_cache);
            let mut samples = Vec::with_capacity(MEASURED_RUNS);
            let mut ends = Vec::with_capacity(MEASURED_RUNS);
            let mut prunes = Vec::with_capacity(MEASURED_RUNS);
            let mut prune_counts = Vec::with_capacity(MEASURED_RUNS);
            let mut final_run = None;
            for _ in 0..MEASURED_RUNS {
                let run = run_once(&base, &p, &dabs, length, use_tile_cache);
                assert_eq!(
                    warmup.pre_prune_rgba, run.pre_prune_rgba,
                    "non-deterministic pre-prune pixels: {} / {}",
                    scene.id, v.id
                );
                assert_eq!(
                    warmup.rgba, run.rgba,
                    "non-deterministic output: {} / {}",
                    scene.id, v.id
                );
                samples.push(run.render_ms);
                ends.push(run.end_ms);
                prunes.push(run.prune_ms);
                prune_counts.push(run.pruned as f64);
                final_run = Some(run);
            }
            let final_run = final_run.unwrap();
            let metrics = analyze(&source, &final_run.pre_prune_rgba);
            let (
                prune_alpha_mismatch_pixels,
                prune_visible_rgb_mismatch_pixels,
                transparent_rgb_canonicalized_by_prune_pixels,
            ) = analyze_prune(&final_run.pre_prune_rgba, &final_run.rgba);
            let prune_integrity =
                prune_alpha_mismatch_pixels == 0 && prune_visible_rgb_mismatch_pixels == 0;
            if !prune_integrity {
                return Err(format!(
                    "tile pruning changed alpha or visible RGB: {} / {}",
                    scene.id, v.id
                )
                .into());
            }
            let alpha_only = metrics.rgb_modified_pixels == 0 && metrics.alpha_added_pixels == 0;
            if !alpha_only {
                return Err(format!("alpha-only invariant failed: {} / {}", scene.id, v.id).into());
            }
            if metrics.alpha_reduced_pixels == 0 {
                return Err(format!("no alpha reduction: {} / {}", scene.id, v.id).into());
            }
            let render_median = median(&samples);
            let end_median = median(&ends);
            let prune_median = median(&prunes);
            let pruned_median = median(&prune_counts).round() as usize;
            let pre_prune_hash = hash(&final_run.pre_prune_rgba);
            let output_hash = hash(&final_run.rgba);
            let rgba_file = format!("eraser__{}__{}.rgba", scene.id, v.id);
            fs::write(out_dir.join(&rgba_file), &final_run.rgba)?;
            csv.push_str(&format!(
                "{},{},{},{:.3},{:.4},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{},{},{},{:.3},{},{:.5},{:.5},{:.7},{:.5},{:.5},{},{},{},{},{},{},{},{},{},{},{},{},{},{}{}\n",
                scene.id, v.id, buffer_access_mode, v.size, v.spacing, v.pressure, v.hardness, v.opacity,
                v.roundness, v.angle_deg, v.follow, v.pressure_size, v.pressure_opacity,
                v.tip, v.texture, v.texture_strength, dabs.len(), dab_generation_ms,
                render_median, render_median / dabs.len() as f64, end_median, prune_median,
                pruned_median, final_run.tiles_before, final_run.tiles_after, final_run.bytes_after,
                metrics.changed_pixels, metrics.alpha_reduced_pixels, metrics.alpha_removed_pixels,
                metrics.alpha_added_pixels, metrics.total_alpha_removed, metrics.rgb_modified_pixels,
                metrics.erased_pixels_with_rgb_preserved, metrics.output_transparent_rgb_nonzero_pixels,
                source_hash, output_hash, rgba_file
            ));
            rows.push(ResultRow {
                scene: scene.id.to_string(),
                variant: v.id.to_string(),
                buffer_access_mode: buffer_access_mode.to_string(),
                size_px: v.size,
                spacing_ratio: v.spacing,
                pressure: v.pressure,
                hardness: v.hardness,
                opacity: v.opacity,
                roundness: v.roundness,
                angle_deg: v.angle_deg,
                follow_trajectory: v.follow,
                pressure_size: v.pressure_size,
                pressure_opacity: v.pressure_opacity,
                tip_shape_id: v.tip.to_string(),
                texture_id: v.texture.to_string(),
                texture_strength: v.texture_strength,
                dab_count: dabs.len(),
                dab_generation_ms,
                render_samples_ms: samples,
                render_ms_median: render_median,
                render_ms_per_dab_median: render_median / dabs.len() as f64,
                material_end_stroke_ms_median: end_median,
                boundary_prune_ms_median: prune_median,
                pruned_tiles_median: pruned_median,
                active_tiles_before_prune: final_run.tiles_before,
                active_tiles_after_prune: final_run.tiles_after,
                allocated_bytes_after_prune: final_run.bytes_after,
                prune_alpha_mismatch_pixels,
                prune_visible_rgb_mismatch_pixels,
                transparent_rgb_canonicalized_by_prune_pixels,
                source_hash: source_hash.clone(),
                pre_prune_hash,
                output_hash,
                rgba_file,
                metrics,
                alpha_only_contract: alpha_only,
                determinism_verified: true,
                exact_reference_match: None,
            });
        }
    }
    let reference_comparison = if let Some(dir) = reference_dir.as_deref() {
        Some(compare_reference(&mut rows, dir)?)
    } else {
        None
    };
    fs::write(out_dir.join("eraser-benchmark-results.csv"), csv)?;
    let report = Report {
        benchmark: "aladyn-eraser-alpha-deterministic-raster-benchmark",
        version: "1.0.0",
        git_head: std::env::var("ALADYN_BENCHMARK_GIT_HEAD").unwrap_or_else(|_| "not-provided".into()),
        buffer_access_mode: buffer_access_mode.to_string(),
        canvas: (WIDTH, HEIGHT), warmup_runs: WARMUP_RUNS, measured_runs: MEASURED_RUNS,
        timing_scope: "identical IBrushMaterialEngine lifecycle and MaterialRenderContext construction for cached/uncached controls; raster, material end_stroke, and boundary tile pruning timed separately; seeding, dab generation, readback, hashing and disk I/O excluded",
        reference_comparison, results: rows,
    };
    fs::write(
        out_dir.join("eraser-benchmark-report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("Eraser benchmark complete: {} rows", report.results.len());
    println!("Alpha-only integrity: PASS | deterministic runs: PASS");
    if let Some(c) = report.reference_comparison {
        println!(
            "Exact RGBA reference match: {}/{}",
            c.exact_rgba_matches, c.compared_rows
        );
    }
    println!("Output: {}", out_dir.display());
    Ok(())
}
