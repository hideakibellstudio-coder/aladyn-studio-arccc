//! Offline areal-scan evolution analyzer for measured oil-film recovery series.
//!
//! Original instrument exports remain immutable source artifacts. Each scan also
//! references a normalized Aladyn height-grid CSV for deterministic comparison.
//! No registration, interpolation, leveling, filtering, or model fitting occurs.
//!
//! Run:
//! cargo run --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_profile_evolution_analyzer -- path/to/session.json

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

const GRID_FORMAT: &str = "ALADYN_HEIGHT_GRID_CSV_V1";
const METADATA_TOLERANCE_MM: f64 = 1.0e-9;
const MAX_GRID_SAMPLES: usize = 4_194_304;
const MAX_GRID_FILE_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone)]
struct Grid {
    width: usize,
    height: usize,
    values_um: Vec<f64>,
}

#[derive(Debug, Clone)]
struct ScanMetadata {
    profile_window_id: String,
    delay_after_pen_up_ms: f64,
    coordinate_frame_id: String,
    reference_plane_id: String,
    width_samples: usize,
    height_samples: usize,
    origin_x_mm: f64,
    origin_y_mm: f64,
    spacing_x_mm: f64,
    spacing_y_mm: f64,
}

#[derive(Debug, Clone)]
struct LoadedScan {
    metadata: ScanMetadata,
    grid: Grid,
}

#[derive(Debug, Clone)]
struct PairMetrics {
    from_delay_ms: f64,
    to_delay_ms: f64,
    valid_cells: usize,
    total_cells: usize,
    valid_area_mm2: f64,
    total_area_mm2: f64,
    coverage_pct: f64,
    mean_signed_delta_um: f64,
    mean_absolute_delta_um: f64,
    rms_delta_um: f64,
    max_deposit_delta_um: f64,
    max_pickup_delta_um: f64,
    net_volume_delta_mm3: f64,
    gross_deposit_volume_mm3: f64,
    gross_pickup_volume_mm3: f64,
    comparison_label: &'static str,
}

fn number(object: &Value, key: &str) -> Option<f64> {
    object.get(key)?.as_f64().filter(|v| v.is_finite())
}

fn positive_usize(object: &Value, key: &str) -> Result<usize, String> {
    match object.get(key).and_then(Value::as_u64) {
        Some(v) if v >= 2 && v <= usize::MAX as u64 => Ok(v as usize),
        _ => Err(format!("{key} must be an integer >= 2")),
    }
}

fn required_string(object: &Value, key: &str) -> Result<String, String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("{key} must be a nonempty string"))
}

fn required_number(object: &Value, key: &str, minimum: f64) -> Result<f64, String> {
    match number(object, key) {
        Some(v) if v >= minimum => Ok(v),
        _ => Err(format!("{key} must be a finite number >= {minimum}")),
    }
}

fn resolve_session_artifact(base: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!(
            "artifact path must be relative to the session directory and cannot traverse parents: {relative}"
        ));
    }

    let canonical_base = base
        .canonicalize()
        .map_err(|e| format!("could not resolve session directory: {e}"))?;
    let candidate = canonical_base.join(relative_path);
    let canonical_candidate = candidate
        .canonicalize()
        .map_err(|e| format!("could not resolve artifact '{relative}': {e}"))?;
    if !canonical_candidate.starts_with(&canonical_base) {
        return Err(format!(
            "artifact resolves outside the session directory: {relative}"
        ));
    }
    if !canonical_candidate.is_file() {
        return Err(format!("artifact is not a file: {relative}"));
    }
    Ok(canonical_candidate)
}

fn load_grid(
    path: &Path,
    width: usize,
    height: usize,
    expected_sha256: &str,
) -> Result<Grid, String> {
    let sample_count = width
        .checked_mul(height)
        .ok_or_else(|| "grid dimensions overflow addressable sample count".to_string())?;
    if sample_count > MAX_GRID_SAMPLES {
        return Err(format!(
            "grid has {sample_count} samples; this first analyzer version is limited to {MAX_GRID_SAMPLES} (2048x2048) to bound memory use"
        ));
    }

    let file =
        File::open(path).map_err(|e| format!("could not open grid {}: {e}", path.display()))?;
    let declared_bytes = file
        .metadata()
        .map_err(|e| format!("could not inspect grid {}: {e}", path.display()))?
        .len();
    if declared_bytes > MAX_GRID_FILE_BYTES {
        return Err(format!(
            "grid file has {declared_bytes} bytes; this analyzer version is limited to {MAX_GRID_FILE_BYTES} bytes (128 MiB)"
        ));
    }

    // Read at most one byte beyond the declared cap in case the file grows
    // after metadata inspection; reject before allocating an unbounded buffer.
    let mut raw = Vec::with_capacity(declared_bytes.min(MAX_GRID_FILE_BYTES) as usize);
    file.take(MAX_GRID_FILE_BYTES + 1)
        .read_to_end(&mut raw)
        .map_err(|e| format!("could not read grid {}: {e}", path.display()))?;
    if raw.len() as u64 > MAX_GRID_FILE_BYTES {
        return Err(format!(
            "grid grew beyond the {}-byte analyzer limit while being read",
            MAX_GRID_FILE_BYTES
        ));
    }

    let actual_sha256 = sha256_bytes(&raw);
    if actual_sha256 != expected_sha256 {
        return Err(format!(
            "grid SHA-256 mismatch for {}; normalized grid changed after session capture",
            path.display()
        ));
    }
    let text = std::str::from_utf8(&raw)
        .map_err(|e| format!("grid {} is not UTF-8: {e}", path.display()))?;
    let mut lines = text.lines();
    let header = lines
        .next()
        .ok_or_else(|| format!("grid {} is empty", path.display()))?
        .trim_start_matches('\u{feff}')
        .trim();
    if header != GRID_FORMAT {
        return Err(format!(
            "grid {} must start with exact header {GRID_FORMAT}",
            path.display()
        ));
    }
    let mut values_um = Vec::with_capacity(sample_count);
    let mut row_count = 0usize;
    for (line_index, line) in lines.enumerate() {
        if line.trim().is_empty() {
            return Err(format!(
                "grid {} contains an empty row at data row {}",
                path.display(),
                line_index + 1
            ));
        }
        let columns: Vec<&str> = line.split(',').collect();
        if columns.len() != width {
            return Err(format!(
                "grid {} row {} has {} columns; expected {}",
                path.display(),
                line_index + 1,
                columns.len(),
                width
            ));
        }
        for (column_index, token) in columns.iter().enumerate() {
            let token = token.trim();
            if token.eq_ignore_ascii_case("NA") {
                values_um.push(f64::NAN);
                continue;
            }
            let value = token.parse::<f64>().map_err(|_| {
                format!(
                    "grid {} has invalid height at row {}, column {}",
                    path.display(),
                    line_index + 1,
                    column_index + 1
                )
            })?;
            if !value.is_finite() {
                return Err(format!(
                    "grid {} has nonfinite height at row {}, column {}",
                    path.display(),
                    line_index + 1,
                    column_index + 1
                ));
            }
            values_um.push(value);
        }
        row_count += 1;
    }
    if row_count != height {
        return Err(format!(
            "grid {} has {} rows; expected {}",
            path.display(),
            row_count,
            height
        ));
    }
    Ok(Grid {
        width,
        height,
        values_um,
    })
}

fn sha256_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|e| format!("could not open file for SHA-256 {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|e| format!("could not hash file {}: {e}", path.display()))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn required_sha256(object: &Value, key: &str) -> Result<String, String> {
    let value = required_string(object, key)?;
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(format!(
            "{key} must be a lowercase 64-character SHA-256 hex digest"
        ));
    }
    Ok(value)
}

fn read_scan(base: &Path, trial_id: &str, sample: &Value) -> Result<LoadedScan, String> {
    let context = format!(
        "trial {trial_id}, scan {}",
        number(sample, "delay_after_pen_up_ms").unwrap_or(-1.0)
    );
    let source_path = required_string(sample, "scan_path")
        .map_err(|e| format!("{context}: source scan_path: {e}"))?;
    let expected_source_sha256 = required_sha256(sample, "source_sha256")
        .map_err(|e| format!("{context}: source artifact: {e}"))?;
    let scan = sample
        .get("areal_scan")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{context}: areal_scan metadata is required"))?;
    let scan_value = Value::Object(scan.clone());

    let grid_path =
        required_string(&scan_value, "grid_path").map_err(|e| format!("{context}: {e}"))?;
    let expected_grid_sha256 = required_sha256(&scan_value, "grid_sha256")
        .map_err(|e| format!("{context}: normalized grid: {e}"))?;
    let format =
        required_string(&scan_value, "grid_format").map_err(|e| format!("{context}: {e}"))?;
    if format != "aladyn-height-grid-csv-v1" {
        return Err(format!("{context}: unsupported grid_format '{format}'"));
    }
    let coordinate_frame_id = required_string(&scan_value, "coordinate_frame_id")
        .map_err(|e| format!("{context}: {e}"))?;
    let reference_plane_id = required_string(&scan_value, "reference_plane_id")
        .map_err(|e| format!("{context}: {e}"))?;
    let registration_method = required_string(&scan_value, "registration_method")
        .map_err(|e| format!("{context}: {e}"))?;
    if registration_method != "fixture_locked" {
        return Err(format!(
            "{context}: only fixture_locked registration is supported; no automatic registration is performed"
        ));
    }
    if required_string(&scan_value, "height_unit")? != "um" {
        return Err(format!("{context}: height_unit must be 'um'"));
    }
    if required_string(&scan_value, "sample_order")? != "row-major-y-increasing-x-fastest" {
        return Err(format!("{context}: unsupported sample_order"));
    }

    let width =
        positive_usize(&scan_value, "width_samples").map_err(|e| format!("{context}: {e}"))?;
    let height =
        positive_usize(&scan_value, "height_samples").map_err(|e| format!("{context}: {e}"))?;
    let origin_x_mm = number(&scan_value, "origin_x_mm")
        .ok_or_else(|| format!("{context}: origin_x_mm must be finite"))?;
    let origin_y_mm = number(&scan_value, "origin_y_mm")
        .ok_or_else(|| format!("{context}: origin_y_mm must be finite"))?;
    let spacing_x_mm = required_number(&scan_value, "spacing_x_mm", f64::MIN_POSITIVE)
        .map_err(|e| format!("{context}: {e}"))?;
    let spacing_y_mm = required_number(&scan_value, "spacing_y_mm", f64::MIN_POSITIVE)
        .map_err(|e| format!("{context}: {e}"))?;
    let _registration_uncertainty_xy_um =
        required_number(&scan_value, "registration_uncertainty_xy_um", 0.0)
            .map_err(|e| format!("{context}: {e}"))?;

    let delay_after_pen_up_ms = required_number(sample, "delay_after_pen_up_ms", 0.0)
        .map_err(|e| format!("{context}: {e}"))?;
    let profile_window_id =
        required_string(sample, "profile_window_id").map_err(|e| format!("{context}: {e}"))?;

    // The native instrument export is preserved beside its normalized grid.
    let resolved_source = resolve_session_artifact(base, &source_path)
        .map_err(|e| format!("{context}: source artifact: {e}"))?;
    let actual_source_sha256 =
        sha256_file(&resolved_source).map_err(|e| format!("{context}: {e}"))?;
    if actual_source_sha256 != expected_source_sha256 {
        return Err(format!(
            "{context}: source SHA-256 mismatch for {source_path}; native artifact changed after session capture"
        ));
    }

    let resolved_grid = resolve_session_artifact(base, &grid_path)
        .map_err(|e| format!("{context}: normalized grid: {e}"))?;
    let grid = load_grid(&resolved_grid, width, height, &expected_grid_sha256)
        .map_err(|e| format!("{context}: {e}"))?;

    Ok(LoadedScan {
        metadata: ScanMetadata {
            profile_window_id,
            delay_after_pen_up_ms,
            coordinate_frame_id,
            reference_plane_id,
            width_samples: width,
            height_samples: height,
            origin_x_mm,
            origin_y_mm,
            spacing_x_mm,
            spacing_y_mm,
        },
        grid,
    })
}

fn close_metadata(a: f64, b: f64) -> bool {
    (a - b).abs() <= METADATA_TOLERANCE_MM
}

fn ensure_same_grid_reference(first: &ScanMetadata, next: &ScanMetadata) -> Result<(), String> {
    if first.profile_window_id != next.profile_window_id {
        return Err("profile_window_id changes within one scan series".to_string());
    }
    if first.coordinate_frame_id != next.coordinate_frame_id {
        return Err("coordinate_frame_id changes within one scan series".to_string());
    }
    if first.reference_plane_id != next.reference_plane_id {
        return Err("reference_plane_id changes within one scan series".to_string());
    }
    if first.width_samples != next.width_samples || first.height_samples != next.height_samples {
        return Err(
            "grid dimensions change within one scan series; resampling is not performed"
                .to_string(),
        );
    }
    for (label, a, b) in [
        ("origin_x_mm", first.origin_x_mm, next.origin_x_mm),
        ("origin_y_mm", first.origin_y_mm, next.origin_y_mm),
        ("spacing_x_mm", first.spacing_x_mm, next.spacing_x_mm),
        ("spacing_y_mm", first.spacing_y_mm, next.spacing_y_mm),
    ] {
        if !close_metadata(a, b) {
            return Err(format!(
                "{label} changes within one scan series; geometric alignment/interpolation is not performed"
            ));
        }
    }
    Ok(())
}

fn corner_mean(corners: [f64; 4]) -> f64 {
    corners[0] * 0.25 + corners[1] * 0.25 + corners[2] * 0.25 + corners[3] * 0.25
}

fn linear_at(start: f64, end: f64, x: f64) -> f64 {
    start + (end - start) * x
}

// Integrate P(t)^2 / D(t) over t in [0, 1], where P and D are linear,
// 0 <= P(t) <= D(t), and D(t) is nonnegative. This is the closed-form
// integral needed when a bilinear cell crosses zero between its corners.
fn integrate_linear_square_over_linear(
    mut p0: f64,
    mut p1: f64,
    mut d0: f64,
    mut d1: f64,
) -> Result<f64, String> {
    if ![p0, p1, d0, d1].iter().all(|v| v.is_finite())
        || p0 < 0.0
        || p1 < 0.0
        || d0 < 0.0
        || d1 < 0.0
        || p0 > d0
        || p1 > d1
    {
        return Err("bilinear clipping produced invalid integration endpoints".to_string());
    }

    let scale = d0.max(d1);
    if scale == 0.0 {
        if p0 == 0.0 && p1 == 0.0 {
            return Ok(0.0);
        }
        return Err("zero denominator with nonzero positive component".to_string());
    }

    p0 /= scale;
    p1 /= scale;
    d0 /= scale;
    d1 /= scale;

    // If both linear endpoints vanish at one end, P and D share that
    // endpoint zero and the quotient reduces to a linear function.
    if d0 == 0.0 {
        if p0 != 0.0 || d1 == 0.0 {
            return Err("degenerate positive-area integration interval".to_string());
        }
        let result = scale * (p1 * p1) / (2.0 * d1);
        return if result.is_finite() {
            Ok(result)
        } else {
            Err("bilinear clipped integral overflowed".to_string())
        };
    }
    if d1 == 0.0 {
        if p1 != 0.0 {
            return Err("degenerate positive-area integration interval".to_string());
        }
        let result = scale * (p0 * p0) / (2.0 * d0);
        return if result.is_finite() {
            Ok(result)
        } else {
            Err("bilinear clipped integral overflowed".to_string())
        };
    }

    // Reverse the parameter when necessary so q is always in (-1, 0].
    // This avoids large ratios and improves the logarithmic form.
    if d1 > d0 {
        std::mem::swap(&mut p0, &mut p1);
        std::mem::swap(&mut d0, &mut d1);
    }

    let q = (d1 - d0) / d0;
    let (j0, j1, j2) = if q.abs() < 1.0e-3 {
        // Stable series for integral(t^k / (1 + q*t), t=0..1).
        let mut j0 = 0.0;
        let mut j1 = 0.0;
        let mut j2 = 0.0;
        let mut power = 1.0;
        for k in 0..12 {
            let kf = k as f64;
            j0 += power / (kf + 1.0);
            j1 += power / (kf + 2.0);
            j2 += power / (kf + 3.0);
            power *= -q;
        }
        (j0, j1, j2)
    } else {
        let logarithm = q.ln_1p();
        (
            logarithm / q,
            (q - logarithm) / (q * q),
            (q * q * 0.5 - q + logarithm) / (q * q * q),
        )
    };

    let delta_p = p1 - p0;
    let normalized = (p0 * p0 * j0 + 2.0 * p0 * delta_p * j1 + delta_p * delta_p * j2) / d0;
    let result = scale * normalized;
    if result.is_finite() && result >= 0.0 {
        Ok(result)
    } else {
        Err("bilinear clipped integral overflowed or became negative".to_string())
    }
}

// For a cell with corners [z00, z10, z01, z11], assume the height change
// is the bilinear interpolant. Integrate max(z, 0) and max(-z, 0) over
// the unit cell. The y integral is analytic; x is split at both edge-zero
// crossings and each remaining rational integral is evaluated in closed form.
fn integrate_bilinear_positive_negative(corners: [f64; 4]) -> Result<(f64, f64), String> {
    if !corners.iter().all(|v| v.is_finite()) {
        return Err("bilinear integration requires finite corner values".to_string());
    }

    if corners.iter().all(|v| *v >= 0.0) {
        return Ok((corner_mean(corners), 0.0));
    }
    if corners.iter().all(|v| *v <= 0.0) {
        return Ok((0.0, -corner_mean(corners)));
    }

    let top_start = corners[0];
    let top_end = corners[1];
    let bottom_start = corners[2];
    let bottom_end = corners[3];

    let mut breaks = vec![0.0, 1.0];
    for (start, end) in [(top_start, top_end), (bottom_start, bottom_end)] {
        let slope = end - start;
        if !slope.is_finite() {
            return Err("bilinear interpolation slope overflowed".to_string());
        }
        if slope != 0.0 {
            let root = -start / slope;
            if root > 0.0 && root < 1.0 {
                breaks.push(root);
            }
        }
    }
    breaks.sort_by(f64::total_cmp);

    let mut positive = 0.0;
    let mut negative = 0.0;
    for interval in breaks.windows(2) {
        let x0 = interval[0];
        let x1 = interval[1];
        let width = x1 - x0;
        if width <= 0.0 {
            continue;
        }

        let top0 = linear_at(top_start, top_end, x0);
        let top1 = linear_at(top_start, top_end, x1);
        let bottom0 = linear_at(bottom_start, bottom_end, x0);
        let bottom1 = linear_at(bottom_start, bottom_end, x1);
        let midpoint = (x0 + x1) * 0.5;
        let top_mid = linear_at(top_start, top_end, midpoint);
        let bottom_mid = linear_at(bottom_start, bottom_end, midpoint);

        if top_mid >= 0.0 && bottom_mid >= 0.0 {
            positive += width * (top0 + bottom0 + top1 + bottom1) * 0.25;
        } else if top_mid <= 0.0 && bottom_mid <= 0.0 {
            negative += width * -(top0 + bottom0 + top1 + bottom1) * 0.25;
        } else {
            let (positive0, negative0, positive1, negative1) = if top_mid > 0.0 && bottom_mid < 0.0
            {
                (
                    top0.max(0.0),
                    (-bottom0).max(0.0),
                    top1.max(0.0),
                    (-bottom1).max(0.0),
                )
            } else if top_mid < 0.0 && bottom_mid > 0.0 {
                (
                    bottom0.max(0.0),
                    (-top0).max(0.0),
                    bottom1.max(0.0),
                    (-top1).max(0.0),
                )
            } else {
                return Err("could not classify bilinear zero-crossing interval".to_string());
            };

            let denominator0 = positive0 + negative0;
            let denominator1 = positive1 + negative1;
            positive += width
                * 0.5
                * integrate_linear_square_over_linear(
                    positive0,
                    positive1,
                    denominator0,
                    denominator1,
                )?;
            negative += width
                * 0.5
                * integrate_linear_square_over_linear(
                    negative0,
                    negative1,
                    denominator0,
                    denominator1,
                )?;
        }
    }

    if positive.is_finite() && negative.is_finite() && positive >= 0.0 && negative >= 0.0 {
        Ok((positive, negative))
    } else {
        Err("bilinear positive/negative integrals are non-finite".to_string())
    }
}

// A bilinear interpolant squared is biquadratic. Tensor-product 2x2
// Gauss-Legendre quadrature therefore integrates its cell mean exactly.
fn bilinear_mean_square(corners: [f64; 4]) -> Result<f64, String> {
    let offset = 0.5 / 3.0_f64.sqrt();
    let nodes = [0.5 - offset, 0.5 + offset];
    let mut sum = 0.0;
    for x in nodes {
        for y in nodes {
            let top = linear_at(corners[0], corners[1], x);
            let bottom = linear_at(corners[2], corners[3], x);
            let value = linear_at(top, bottom, y);
            sum += value * value;
        }
    }
    let mean_square = sum * 0.25;
    if mean_square.is_finite() && mean_square >= 0.0 {
        Ok(mean_square)
    } else {
        Err("bilinear RMS integration overflowed".to_string())
    }
}

fn compare_grids(earlier: &LoadedScan, later: &LoadedScan) -> Result<PairMetrics, String> {
    ensure_same_grid_reference(&earlier.metadata, &later.metadata)?;
    let width = earlier.grid.width;
    let height = earlier.grid.height;
    if width < 2
        || height < 2
        || later.grid.values_um.len() != earlier.grid.values_um.len()
        || earlier.grid.width != earlier.metadata.width_samples
        || earlier.grid.height != earlier.metadata.height_samples
        || later.grid.width != later.metadata.width_samples
        || later.grid.height != later.metadata.height_samples
        || earlier.grid.values_um.len() != width * height
        || later.grid.values_um.len() != width * height
    {
        return Err(
            "loaded grid dimensions must match their declared metadata and contain width*height samples"
                .to_string(),
        );
    }

    let total_cells = (width - 1) * (height - 1);
    let mut valid_cells = 0usize;
    let mut signed_integral_um_mm2 = 0.0;
    let mut absolute_integral_um_mm2 = 0.0;
    let mut squared_integral_um2_mm2 = 0.0;
    let mut deposit_integral_um_mm2 = 0.0;
    let mut pickup_integral_um_mm2 = 0.0;
    let mut min_delta = f64::INFINITY;
    let mut max_delta = f64::NEG_INFINITY;
    let cell_area_mm2 = earlier.metadata.spacing_x_mm * earlier.metadata.spacing_y_mm;
    if !cell_area_mm2.is_finite() || cell_area_mm2 <= 0.0 {
        return Err("cell area must be finite and positive".to_string());
    }

    for y in 0..(height - 1) {
        for x in 0..(width - 1) {
            let indices = [
                y * width + x,
                y * width + x + 1,
                (y + 1) * width + x,
                (y + 1) * width + x + 1,
            ];
            let mut corners = [0.0; 4];
            let mut complete = true;
            for (corner, index) in indices.iter().enumerate() {
                let a = earlier.grid.values_um[*index];
                let b = later.grid.values_um[*index];
                if !a.is_finite() || !b.is_finite() {
                    complete = false;
                    break;
                }
                let delta = b - a;
                if !delta.is_finite() {
                    return Err(
                        "height difference overflowed while comparing finite scan samples"
                            .to_string(),
                    );
                }
                corners[corner] = delta;
            }
            if !complete {
                continue;
            }

            valid_cells += 1;
            let mean = corner_mean(corners);
            let mean_squared = bilinear_mean_square(corners)?;
            let (mean_deposit, mean_pickup) = integrate_bilinear_positive_negative(corners)?;
            let mean_absolute = mean_deposit + mean_pickup;

            signed_integral_um_mm2 += mean * cell_area_mm2;
            absolute_integral_um_mm2 += mean_absolute * cell_area_mm2;
            squared_integral_um2_mm2 += mean_squared * cell_area_mm2;
            deposit_integral_um_mm2 += mean_deposit * cell_area_mm2;
            pickup_integral_um_mm2 += mean_pickup * cell_area_mm2;
            for value in corners {
                min_delta = min_delta.min(value);
                max_delta = max_delta.max(value);
            }
        }
    }

    if valid_cells == 0 {
        return Err(
            "no complete four-corner cells overlap with valid data in both scans".to_string(),
        );
    }

    let valid_area_mm2 = valid_cells as f64 * cell_area_mm2;
    let total_area_mm2 = total_cells as f64 * cell_area_mm2;
    if ![
        signed_integral_um_mm2,
        absolute_integral_um_mm2,
        squared_integral_um2_mm2,
        deposit_integral_um_mm2,
        pickup_integral_um_mm2,
        valid_area_mm2,
        total_area_mm2,
    ]
    .iter()
    .all(|value| value.is_finite())
    {
        return Err("integrated area or volume overflowed".to_string());
    }
    Ok(PairMetrics {
        from_delay_ms: earlier.metadata.delay_after_pen_up_ms,
        to_delay_ms: later.metadata.delay_after_pen_up_ms,
        valid_cells,
        total_cells,
        valid_area_mm2,
        total_area_mm2,
        coverage_pct: valid_cells as f64 / total_cells as f64 * 100.0,
        mean_signed_delta_um: signed_integral_um_mm2 / valid_area_mm2,
        mean_absolute_delta_um: absolute_integral_um_mm2 / valid_area_mm2,
        rms_delta_um: (squared_integral_um2_mm2 / valid_area_mm2).sqrt(),
        max_deposit_delta_um: max_delta.max(0.0),
        max_pickup_delta_um: min_delta.min(0.0),
        net_volume_delta_mm3: signed_integral_um_mm2 / 1_000.0,
        gross_deposit_volume_mm3: deposit_integral_um_mm2 / 1_000.0,
        gross_pickup_volume_mm3: pickup_integral_um_mm2 / 1_000.0,
        comparison_label: "consecutive scan change",
    })
}

fn analyze_recovery_trial(base: &Path, trial: &Value) -> Result<Option<Vec<PairMetrics>>, String> {
    let trial_id = required_string(trial, "trial_id")?;
    let samples = match trial.get("profile_measurements") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Array(items)) => items,
        Some(_) => {
            return Err(format!(
                "trial {trial_id}: profile_measurements must be an array"
            ))
        }
    };
    if samples.is_empty() {
        return Ok(None);
    }
    let map_flags: Vec<bool> = samples
        .iter()
        .map(|sample| sample.get("areal_scan").is_some())
        .collect();
    if !map_flags.iter().any(|v| *v) {
        return Ok(None);
    }
    if map_flags.iter().any(|v| !*v) {
        return Err(format!(
            "trial {trial_id}: all scans in a profile series must provide areal_scan metadata or none may provide it"
        ));
    }
    if samples.len() < 2 {
        return Err(format!(
            "trial {trial_id}: at least two areal scans are required"
        ));
    }

    // Keep only the first scan, previous scan and current scan in memory.
    // This bounds the working set independently of the number of time points.
    let mut baseline: Option<LoadedScan> = None;
    let mut previous: Option<LoadedScan> = None;
    let mut previous_delay: Option<f64> = None;
    let mut pair_metrics = Vec::with_capacity((samples.len() - 1) * 2);

    for sample in samples {
        let current = read_scan(base, &trial_id, sample)?;
        if let Some(last_delay) = previous_delay {
            if current.metadata.delay_after_pen_up_ms <= last_delay {
                return Err(format!(
                    "trial {trial_id}: delay_after_pen_up_ms must be strictly increasing and unique"
                ));
            }
        }

        if let Some(first) = baseline.as_ref() {
            ensure_same_grid_reference(&first.metadata, &current.metadata)
                .map_err(|e| format!("trial {trial_id}: {e}"))?;
        }

        if let Some(last) = previous.as_ref() {
            ensure_same_grid_reference(&last.metadata, &current.metadata)
                .map_err(|e| format!("trial {trial_id}: {e}"))?;
            pair_metrics.push(compare_grids(last, &current)?);

            if let Some(first) = baseline.as_ref() {
                if first.metadata.delay_after_pen_up_ms != last.metadata.delay_after_pen_up_ms {
                    let mut cumulative = compare_grids(first, &current)?;
                    cumulative.comparison_label = "change from first scan";
                    pair_metrics.push(cumulative);
                }
            }
        } else {
            baseline = Some(current.clone());
        }

        previous_delay = Some(current.metadata.delay_after_pen_up_ms);
        previous = Some(current);
    }

    Ok(Some(pair_metrics))
}

fn print_pair(label: &str, metrics: &PairMetrics) {
    println!(
        "  {label}: {:.3} ms -> {:.3} ms",
        metrics.from_delay_ms, metrics.to_delay_ms
    );
    println!(
        "    Valid area cells: {}/{} ({:.3}%); area {:.6}/{:.6} mm2",
        metrics.valid_cells,
        metrics.total_cells,
        metrics.coverage_pct,
        metrics.valid_area_mm2,
        metrics.total_area_mm2
    );
    println!(
        "    Mean signed delta: {:+.6} um; mean absolute delta: {:.6} um; RMS delta: {:.6} um",
        metrics.mean_signed_delta_um, metrics.mean_absolute_delta_um, metrics.rms_delta_um
    );
    println!(
        "    Peak node delta: +{:.6} um deposit / {:.6} um pickup",
        metrics.max_deposit_delta_um, metrics.max_pickup_delta_um
    );
    println!(
        "    Net volume delta: {:+.9} mm3; gross deposit: {:.9} mm3; gross pickup: {:.9} mm3",
        metrics.net_volume_delta_mm3,
        metrics.gross_deposit_volume_mm3,
        metrics.gross_pickup_volume_mm3
    );
    if metrics.coverage_pct < 100.0 {
        println!(
            "    WARNING: partial overlap only; no-data cells were excluded without interpolation."
        );
    }
}

fn run(session_path: &str) -> Result<(), String> {
    let started = Instant::now();
    let session_file = Path::new(session_path)
        .canonicalize()
        .map_err(|e| format!("could not resolve session file: {e}"))?;
    let base = session_file
        .parent()
        .ok_or_else(|| "session file has no parent directory".to_string())?;
    let source = fs::read_to_string(&session_file)
        .map_err(|e| format!("could not read session file: {e}"))?;
    let root: Value =
        serde_json::from_str(&source).map_err(|e| format!("invalid session JSON: {e}"))?;
    if root.get("schema_version").and_then(Value::as_u64) != Some(1) {
        return Err("schema_version must equal 1".to_string());
    }
    let trials = root
        .get("trials")
        .and_then(Value::as_array)
        .ok_or_else(|| "session.trials must be an array".to_string())?;

    println!("=== ALADYN AREAL OIL-FILM EVOLUTION ANALYSIS ===");
    println!("Session: {}", required_string(&root, "session_id")?);
    println!("Grid format: {GRID_FORMAT}");
    println!("No registration, interpolation, leveling, filtering or model fitting is performed.");
    let mut found_series = 0usize;
    let mut total_grid_bytes = 0u64;

    for trial in trials {
        match analyze_recovery_trial(base, trial)? {
            None => {}
            Some(pairs) => {
                found_series += 1;
                let trial_id = required_string(trial, "trial_id")?;
                let samples = trial
                    .get("profile_measurements")
                    .and_then(Value::as_array)
                    .unwrap();
                println!("\n--- trial {trial_id}: {} scans ---", samples.len());
                for sample in samples {
                    let scan = sample.get("areal_scan").unwrap();
                    let width = positive_usize(scan, "width_samples")?;
                    let height = positive_usize(scan, "height_samples")?;
                    let grid_path = required_string(scan, "grid_path")?;
                    let source_path = required_string(sample, "scan_path")?;
                    let delay = required_number(sample, "delay_after_pen_up_ms", 0.0)?;
                    let reg_u = required_number(scan, "registration_uncertainty_xy_um", 0.0)?;
                    let resolved = resolve_session_artifact(base, &grid_path)?;
                    let bytes = fs::metadata(resolved)
                        .map_err(|e| format!("could not stat grid '{grid_path}': {e}"))?
                        .len();
                    total_grid_bytes += bytes;
                    println!(
                        "  Scan at {:.3} ms: {}x{}; grid {}; source {}; XY registration uncertainty {:.6} um",
                        delay, width, height, grid_path, source_path, reg_u
                    );
                }
                for pair in &pairs {
                    print_pair(pair.comparison_label, pair);
                }
            }
        }
    }

    if found_series == 0 {
        println!("\nNo areal profile series found. Legacy scalar-only profile measurements are not spatially analyzed.");
    }
    println!(
        "\nGrid bytes referenced: {total_grid_bytes}; elapsed analyzer time: {:.3} ms",
        started.elapsed().as_secs_f64() * 1_000.0
    );
    println!("Cell model: bilinear interpolation between the four measured corner heights.");
    println!("Integration: signed mean exact for bilinear cells; RMS by exact tensor-product 2x2 Gauss-Legendre; absolute and clipped deposit/pickup by split, closed-form bilinear integration.");
    println!("RMS delta is an unfiltered raw-grid difference metric; it is not ISO Sq or another scale-limited texture parameter.");
    Ok(())
}

fn main() {
    let mut args = env::args().skip(1);
    let Some(session_path) = args.next() else {
        eprintln!(
            "Usage: cargo run --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_profile_evolution_analyzer -- <session.json>"
        );
        std::process::exit(2);
    };
    if args.next().is_some() {
        eprintln!("Expected exactly one session JSON path");
        std::process::exit(2);
    }
    if let Err(error) = run(&session_path) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        analyze_recovery_trial, compare_grids, ensure_same_grid_reference,
        integrate_linear_square_over_linear, load_grid, resolve_session_artifact, sha256_bytes,
        Grid, LoadedScan, ScanMetadata,
    };
    use serde_json::{json, Value};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scan(grid: Vec<f64>) -> LoadedScan {
        let metadata = ScanMetadata {
            profile_window_id: "roi-a".to_string(),
            delay_after_pen_up_ms: 0.0,
            coordinate_frame_id: "fixture-1".to_string(),
            reference_plane_id: "plane-1".to_string(),
            width_samples: 2,
            height_samples: 2,
            origin_x_mm: 0.0,
            origin_y_mm: 0.0,
            spacing_x_mm: 1.0,
            spacing_y_mm: 1.0,
        };
        LoadedScan {
            metadata,
            grid: Grid {
                width: 2,
                height: 2,
                values_um: grid,
            },
        }
    }

    fn load_test_grid(path: &PathBuf, width: usize, height: usize) -> Result<Grid, String> {
        let bytes = fs::read(path).unwrap();
        let expected_sha256 = sha256_bytes(&bytes);
        load_grid(path, width, height, &expected_sha256)
    }

    fn temp_dir(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aladyn-profile-evolution-{label}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn sha256_helper_matches_known_test_vector() {
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn differential_map_integrates_signed_and_clipped_bilinear_volume() {
        let before = scan(vec![0.0, 0.0, 0.0, 0.0]);
        let after = scan(vec![10.0, -10.0, 10.0, -10.0]);
        let metrics = compare_grids(&before, &after).unwrap();
        assert_eq!(metrics.coverage_pct, 100.0);
        assert!((metrics.mean_signed_delta_um).abs() < 1e-12);
        assert!((metrics.mean_absolute_delta_um - 5.0).abs() < 1e-12);
        assert!((metrics.rms_delta_um - (100.0_f64 / 3.0).sqrt()).abs() < 1e-12);
        assert!((metrics.net_volume_delta_mm3).abs() < 1e-12);
        assert!((metrics.gross_deposit_volume_mm3 - 0.0025).abs() < 1e-12);
        assert!((metrics.gross_pickup_volume_mm3 - 0.0025).abs() < 1e-12);
    }

    #[test]
    fn bilinear_clipping_handles_one_axis_zero_crossing_analytically() {
        let before = scan(vec![0.0; 4]);
        let after = scan(vec![10.0, 10.0, -1.0, -1.0]);
        let metrics = compare_grids(&before, &after).unwrap();
        assert!((metrics.mean_signed_delta_um - 4.5).abs() < 1e-12);
        assert!((metrics.mean_absolute_delta_um - 101.0 / 22.0).abs() < 1e-12);
        assert!((metrics.rms_delta_um - (91.0_f64 / 3.0).sqrt()).abs() < 1e-12);
        assert!((metrics.net_volume_delta_mm3 - 0.0045).abs() < 1e-12);
        assert!((metrics.gross_deposit_volume_mm3 - (50.0 / 11_000.0)).abs() < 1e-12);
        assert!((metrics.gross_pickup_volume_mm3 - (1.0 / 22_000.0)).abs() < 1e-12);
    }

    fn independent_simpson_bilinear_clipping_reference(corners: [f64; 4]) -> (f64, f64) {
        // Independently integrate the positive/negative vertical cross-section
        // with composite Simpson quadrature in x. This reference deliberately
        // does not call the closed-form rational integrator under test.
        const INTERVALS: usize = 4096;
        let h = 1.0 / INTERVALS as f64;
        let mut positive_sum = 0.0;
        let mut negative_sum = 0.0;
        for index in 0..=INTERVALS {
            let x = index as f64 * h;
            let top = super::linear_at(corners[0], corners[1], x);
            let bottom = super::linear_at(corners[2], corners[3], x);
            let (positive, negative) = if top >= 0.0 && bottom >= 0.0 {
                ((top + bottom) * 0.5, 0.0)
            } else if top <= 0.0 && bottom <= 0.0 {
                (0.0, -(top + bottom) * 0.5)
            } else if top > 0.0 && bottom < 0.0 {
                let span = top - bottom;
                (top * top / (2.0 * span), bottom * bottom / (2.0 * span))
            } else if top < 0.0 && bottom > 0.0 {
                let span = bottom - top;
                (bottom * bottom / (2.0 * span), top * top / (2.0 * span))
            } else {
                unreachable!("zero endpoint belongs to one of the full-sign branches");
            };
            let weight = if index == 0 || index == INTERVALS {
                1.0
            } else if index % 2 == 0 {
                2.0
            } else {
                4.0
            };
            positive_sum += weight * positive;
            negative_sum += weight * negative;
        }
        let scale = h / 3.0;
        (positive_sum * scale, negative_sum * scale)
    }

    #[test]
    fn closed_form_bilinear_clipping_matches_independent_simpson_reference() {
        for index in 0..40 {
            let mut state = index as i64 + 17;
            let mut corners = [0.0; 4];
            for corner in &mut corners {
                state = (state * 109 + 89) % 997;
                *corner = (state as f64 - 498.0) * 0.25;
            }
            let actual = super::integrate_bilinear_positive_negative(corners).unwrap();
            let reference = independent_simpson_bilinear_clipping_reference(corners);
            assert!(
                (actual.0 - reference.0).abs() < 2.0e-7,
                "positive integral mismatch for {corners:?}: actual={}, reference={}",
                actual.0,
                reference.0
            );
            assert!(
                (actual.1 - reference.1).abs() < 2.0e-7,
                "negative integral mismatch for {corners:?}: actual={}, reference={}",
                actual.1,
                reference.1
            );
        }
    }

    #[test]
    fn bilinear_integrator_preserves_signed_volume_across_deterministic_corner_cases() {
        for index in 0..256 {
            let mut value = index as i64 + 1;
            let mut corners = [0.0; 4];
            for corner in &mut corners {
                value = (value * 73 + 19) % 211;
                *corner = value as f64 - 105.0;
            }
            let (deposit, pickup) = super::integrate_bilinear_positive_negative(corners).unwrap();
            let signed_mean = super::corner_mean(corners);
            let absolute_mean = deposit + pickup;
            assert!((deposit - pickup - signed_mean).abs() < 1e-9);
            assert!(absolute_mean + 1e-12 >= signed_mean.abs());
            assert!(deposit >= 0.0 && pickup >= 0.0);
        }
    }

    #[test]
    fn bilinear_ratio_integrator_handles_small_slopes_and_shared_zero_endpoints() {
        let d0 = 4.0;
        let d1 = 4.0 + 1.0e-12;
        let actual = integrate_linear_square_over_linear(2.0, 2.0, d0, d1).unwrap();
        let expected = 4.0 * (d1 / d0).ln() / (d1 - d0);
        assert!((actual - expected).abs() < 1e-12);

        let starts_at_zero = integrate_linear_square_over_linear(0.0, 2.0, 0.0, 4.0).unwrap();
        assert!((starts_at_zero - 0.5).abs() < 1e-12);

        let ends_at_zero = integrate_linear_square_over_linear(2.0, 0.0, 4.0, 0.0).unwrap();
        assert!((ends_at_zero - 0.5).abs() < 1e-12);
    }

    #[test]
    fn bilinear_saddle_integrals_are_not_corner_averages() {
        let before = scan(vec![0.0; 4]);
        let after = scan(vec![1.0, -1.0, -1.0, 1.0]);
        let metrics = compare_grids(&before, &after).unwrap();
        assert!(metrics.mean_signed_delta_um.abs() < 1e-12);
        assert!((metrics.mean_absolute_delta_um - 0.25).abs() < 1e-12);
        assert!((metrics.rms_delta_um - (1.0_f64 / 9.0).sqrt()).abs() < 1e-12);
        assert!((metrics.gross_deposit_volume_mm3 - 0.000125).abs() < 1e-12);
        assert!((metrics.gross_pickup_volume_mm3 - 0.000125).abs() < 1e-12);
    }

    #[test]
    fn no_data_excludes_only_incomplete_cells_and_reports_coverage() {
        let mut before = scan(vec![0.0, 0.0, 0.0, 0.0]);
        let mut after = scan(vec![2.0, 2.0, 2.0, 2.0]);
        before.grid.width = 3;
        after.grid.width = 3;
        before.grid.values_um = vec![0.0, 0.0, f64::NAN, 0.0, 0.0, f64::NAN];
        after.grid.values_um = vec![2.0, 2.0, f64::NAN, 2.0, 2.0, f64::NAN];
        before.metadata.width_samples = 3;
        after.metadata.width_samples = 3;
        let metrics = compare_grids(&before, &after).unwrap();
        assert_eq!(metrics.valid_cells, 1);
        assert_eq!(metrics.total_cells, 2);
        assert_eq!(metrics.coverage_pct, 50.0);
        assert!((metrics.mean_signed_delta_um - 2.0).abs() < 1e-12);
    }

    #[test]
    fn oversized_grid_is_rejected_before_file_open_or_allocation() {
        let error = load_grid(
            Path::new("this-grid-does-not-exist.csv"),
            2049,
            2049,
            &"0".repeat(64),
        )
        .unwrap_err();
        assert!(error.contains("limited to 4194304"));
    }

    #[test]
    fn oversized_grid_file_is_rejected_from_metadata_before_read() {
        let base = temp_dir("oversized-file");
        let path = base.join("oversized-grid.csv");
        let file = fs::File::create(&path).unwrap();
        file.set_len(super::MAX_GRID_FILE_BYTES + 1).unwrap();
        drop(file);

        let error = load_grid(&path, 2, 2, &"0".repeat(64)).unwrap_err();
        assert!(error.contains("128 MiB"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn grid_parser_requires_exact_dimensions_and_finite_values() {
        let base = temp_dir("parser");
        let path = base.join("grid.csv");
        fs::write(&path, "ALADYN_HEIGHT_GRID_CSV_V1\n1,2\n3,4\n").unwrap();
        let grid = load_test_grid(&path, 2, 2).unwrap();
        assert_eq!(grid.values_um, vec![1.0, 2.0, 3.0, 4.0]);
        fs::write(&path, "ALADYN_HEIGHT_GRID_CSV_V1\n1,2\n3\n").unwrap();
        assert!(load_test_grid(&path, 2, 2).unwrap_err().contains("columns"));
        fs::write(&path, "ALADYN_HEIGHT_GRID_CSV_V1\n1,NaN\n3,4\n").unwrap();
        assert!(load_test_grid(&path, 2, 2)
            .unwrap_err()
            .contains("nonfinite"));
        fs::write(&path, "ALADYN_HEIGHT_GRID_CSV_V1\n1,NA\n3,4\n").unwrap();
        let grid = load_test_grid(&path, 2, 2).unwrap();
        assert!(grid.values_um[1].is_nan());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn spatial_reference_mismatch_is_rejected_instead_of_registered_implicitly() {
        let before = scan(vec![0.0; 4]);
        let mut after = scan(vec![1.0; 4]);
        after.metadata.origin_x_mm = 0.01;
        assert!(
            ensure_same_grid_reference(&before.metadata, &after.metadata)
                .unwrap_err()
                .contains("geometric alignment")
        );
        after.metadata.origin_x_mm = 0.0;
        after.metadata.reference_plane_id = "other-plane".to_string();
        assert!(
            ensure_same_grid_reference(&before.metadata, &after.metadata)
                .unwrap_err()
                .contains("reference_plane_id")
        );
    }

    #[test]
    fn artifact_paths_cannot_escape_the_session_directory() {
        let base = temp_dir("paths");
        assert!(resolve_session_artifact(&base, "../outside.csv")
            .unwrap_err()
            .contains("cannot traverse parents"));
        fs::write(base.join("inside.csv"), "data").unwrap();
        assert!(resolve_session_artifact(&base, "inside.csv").is_ok());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn grid_comparison_rejects_matrix_dimensions_that_disagree_with_metadata() {
        let before = scan(vec![0.0; 4]);
        let mut after = scan(vec![1.0; 4]);
        after.grid.width = 3;
        assert!(compare_grids(&before, &after)
            .unwrap_err()
            .contains("dimensions must match"));
    }

    #[test]
    fn full_series_compares_consecutive_and_first_scan_without_resampling() {
        let base = temp_dir("full-series");
        fs::create_dir_all(base.join("native")).unwrap();
        fs::create_dir_all(base.join("grids")).unwrap();
        let scans: Vec<Value> = (0..3)
            .map(|index| {
                let source_rel = format!("native/scan-{index}.native");
                let grid_rel = format!("grids/scan-{index}.csv");
                let source_text = format!("native source {index}");
                fs::write(base.join(&source_rel), &source_text).unwrap();
                let delta = index as f64 * 10.0;
                let grid_text =
                    format!("ALADYN_HEIGHT_GRID_CSV_V1\n{delta},{delta}\n{delta},{delta}\n");
                fs::write(base.join(&grid_rel), &grid_text).unwrap();
                let grid_sha256 = sha256_bytes(grid_text.as_bytes());
                json!({
                    "profile_window_id": "same-window",
                    "delay_after_pen_up_ms": index as f64 * 1000.0,
                    "mean_height_um": delta,
                    "max_height_um": delta,
                    "scan_path": source_rel,
                    "source_sha256": sha256_bytes(source_text.as_bytes()),
                    "areal_scan": {
                        "grid_path": grid_rel,
                        "grid_sha256": grid_sha256,
                        "grid_format": "aladyn-height-grid-csv-v1",
                        "coordinate_frame_id": "fixture-a",
                        "reference_plane_id": "glass-plane-a",
                        "width_samples": 2,
                        "height_samples": 2,
                        "origin_x_mm": 0.0,
                        "origin_y_mm": 0.0,
                        "spacing_x_mm": 1.0,
                        "spacing_y_mm": 1.0,
                        "height_unit": "um",
                        "sample_order": "row-major-y-increasing-x-fastest",
                        "registration_method": "fixture_locked",
                        "registration_uncertainty_xy_um": 0.5
                    }
                })
            })
            .collect();

        let trial = json!({
            "trial_id": "synthetic-recovery",
            "trial_type": "recovery",
            "profile_measurements": scans
        });
        let pairs = analyze_recovery_trial(&base, &trial).unwrap().unwrap();
        assert_eq!(pairs.len(), 3);
        assert!((pairs[0].net_volume_delta_mm3 - 0.01).abs() < 1e-12);
        assert!((pairs[1].net_volume_delta_mm3 - 0.01).abs() < 1e-12);
        assert!((pairs[2].net_volume_delta_mm3 - 0.02).abs() < 1e-12);
        assert_eq!(pairs[2].comparison_label, "change from first scan");

        let native_scan_one = base.join("native/scan-1.native");
        fs::write(&native_scan_one, "tampered native data").unwrap();
        assert!(analyze_recovery_trial(&base, &trial)
            .unwrap_err()
            .contains("source SHA-256 mismatch"));
        fs::write(&native_scan_one, "native source 1").unwrap();

        let normalized_scan_one = base.join("grids/scan-1.csv");
        fs::write(&normalized_scan_one, "tampered grid data").unwrap();
        assert!(analyze_recovery_trial(&base, &trial)
            .unwrap_err()
            .contains("grid SHA-256 mismatch"));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn grid_comparison_rejects_zero_valid_overlap() {
        let before = scan(vec![f64::NAN; 4]);
        let after = scan(vec![0.0; 4]);
        assert!(compare_grids(&before, &after)
            .unwrap_err()
            .contains("no complete"));
    }
}
