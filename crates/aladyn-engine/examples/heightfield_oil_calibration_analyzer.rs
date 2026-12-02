//! Offline analyzer for measured oil-paint calibration sessions.
//!
//! Input is a JSON session following docs/architecture/heightfield-oil-calibration-session.schema.json.
//! The analyzer calculates observed mass/volume/thickness/profile metrics and
//! descriptive statistics for explicitly declared within-session replicate groups.
//! It does not fit physical parameters or turn synthetic fixtures into evidence.
//!
//! Run:
//! cargo run --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_calibration_analyzer -- path/to/session.json

use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;

#[derive(Debug, Clone)]
struct TrialMetrics {
    id: String,
    kind: String,
    footprint_area_mm2: Option<f64>,
    observed_brush_mass_loss_mg: Option<f64>,
    brush_evaporation_loss_mg: Option<f64>,
    brush_transfer_mass_mg: Option<f64>,
    observed_surface_mass_gain_mg: Option<f64>,
    surface_evaporation_loss_mg: Option<f64>,
    surface_transfer_mass_mg: Option<f64>,
    brush_transfer_mm3: Option<f64>,
    surface_transfer_mm3: Option<f64>,
    mean_film_delta_um: Option<f64>,
    scale_quantization_bound_mg: Option<f64>,
    brush_control_uncertainty_bound_mg: Option<f64>,
    surface_control_uncertainty_bound_mg: Option<f64>,
    closure_error_mg: Option<f64>,
    closure_limit_mg: Option<f64>,
    closure_ok: Option<bool>,
    gross_deposit_mm3: Option<f64>,
    gross_pickup_mm3: Option<f64>,
    profile_retention_ratio: Option<f64>,
}

#[derive(Debug, Clone)]
struct DescriptiveStats {
    count: usize,
    mean: f64,
    sample_sd: Option<f64>,
    standard_error_of_mean: Option<f64>,
    minimum: f64,
    maximum: f64,
}

#[derive(Debug, Clone)]
struct NumericSpread {
    label: &'static str,
    unit: &'static str,
    count: usize,
    minimum: f64,
    maximum: f64,
}

#[derive(Debug, Clone)]
struct ReplicateSummary {
    group_id: String,
    kind: String,
    condition_name: Option<String>,
    trial_count: usize,
    footprint_area_mm2: Option<DescriptiveStats>,
    brush_transfer_mass_mg: Option<DescriptiveStats>,
    surface_transfer_mass_mg: Option<DescriptiveStats>,
    mean_film_delta_um: Option<DescriptiveStats>,
    mass_closure_residual_mg: Option<DescriptiveStats>,
    observed_input_spreads: Vec<NumericSpread>,
}

fn number(object: &Value, key: &str) -> Option<f64> {
    object.get(key)?.as_f64().filter(|value| value.is_finite())
}

fn string<'a>(object: &'a Value, key: &str) -> Option<&'a str> {
    object
        .get(key)?
        .as_str()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn required_positive(
    object: &Value,
    key: &str,
    context: &str,
    issues: &mut Vec<String>,
) -> Option<f64> {
    match number(object, key) {
        Some(value) if value > 0.0 => Some(value),
        Some(_) => {
            issues.push(format!("{context}.{key} must be greater than zero"));
            None
        }
        None => {
            issues.push(format!(
                "{context}.{key} is missing or is not a finite number"
            ));
            None
        }
    }
}

fn collect_placeholder_issues(value: &Value, path: &str, issues: &mut Vec<String>) {
    match value {
        Value::String(text) if text.starts_with("FILL-IN") => {
            issues.push(format!("{path} still contains a template placeholder"));
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                collect_placeholder_issues(item, &format!("{path}[{index}]"), issues);
            }
        }
        Value::Object(items) => {
            for (key, item) in items {
                collect_placeholder_issues(item, &format!("{path}.{key}"), issues);
            }
        }
        _ => {}
    }
}

fn validate_session(root: &Value) -> Result<(f64, f64, Vec<Value>), Vec<String>> {
    let mut issues = Vec::new();
    collect_placeholder_issues(root, "session", &mut issues);

    if root.get("schema_version").and_then(Value::as_u64) != Some(1) {
        issues.push("schema_version must equal 1".to_string());
    }
    if string(root, "session_id").is_none() {
        issues.push("session_id is required".to_string());
    }

    let material = root.get("material").unwrap_or(&Value::Null);
    let density = required_positive(material, "density_g_cm3", "material", &mut issues);
    if string(material, "density_method").is_none() {
        issues.push("material.density_method must describe how density was measured".to_string());
    }

    let brush = root.get("brush").unwrap_or(&Value::Null);
    for key in ["brush_id", "brush_type", "wetting_protocol"] {
        if string(brush, key).is_none() {
            issues.push(format!("brush.{key} is required"));
        }
    }
    required_positive(brush, "nominal_width_mm", "brush", &mut issues);
    required_positive(brush, "bristle_length_mm", "brush", &mut issues);

    let substrate = root.get("substrate").unwrap_or(&Value::Null);
    for key in ["substrate_id", "material", "surface_description"] {
        if string(substrate, key).is_none() {
            issues.push(format!("substrate.{key} is required"));
        }
    }

    let environment = root.get("environment").unwrap_or(&Value::Null);
    if number(environment, "temperature_c").is_none() {
        issues.push("environment.temperature_c must be a finite measured value".to_string());
    }

    let instrumentation = root.get("instrumentation").unwrap_or(&Value::Null);
    let resolution = required_positive(
        instrumentation,
        "scale_resolution_mg",
        "instrumentation",
        &mut issues,
    );

    let trials = match root.get("trials").and_then(Value::as_array) {
        Some(trials) if !trials.is_empty() => trials.clone(),
        _ => {
            issues.push("trials must contain at least one measured trial".to_string());
            Vec::new()
        }
    };

    let mut ids = HashSet::new();
    for (index, trial) in trials.iter().enumerate() {
        let context = format!("trials[{index}]");
        let id = string(trial, "trial_id");
        if id.is_none() {
            issues.push(format!("{context}.trial_id is required"));
        } else if !ids.insert(id.unwrap().to_string()) {
            issues.push(format!("{context}.trial_id must be unique"));
        }

        let kind = string(trial, "trial_type");
        if !matches!(
            kind,
            Some("footprint" | "deposit" | "pickup" | "mixed_exchange" | "recovery")
        ) {
            issues.push(format!(
                "{context}.trial_type must be footprint, deposit, pickup, mixed_exchange, or recovery"
            ));
        }
        match trial.get("repeat_index").and_then(Value::as_u64) {
            Some(value) if value >= 1 => {}
            _ => issues.push(format!(
                "{context}.repeat_index must be an integer greater than or equal to 1"
            )),
        }

        if matches!(kind, Some("deposit" | "pickup" | "mixed_exchange")) {
            for key in [
                "initial_brush_mass_mg",
                "final_brush_mass_mg",
                "initial_surface_mass_mg",
                "final_surface_mass_mg",
            ] {
                match number(trial, key) {
                    Some(value) if value >= 0.0 => {}
                    Some(_) => issues.push(format!("{context}.{key} cannot be negative")),
                    None => issues.push(format!(
                        "{context}.{key} is required for a mass-transfer trial"
                    )),
                }
            }
            required_positive(trial, "coated_area_mm2", &context, &mut issues);
            required_positive(trial, "duration_ms", &context, &mut issues);

            let controls = trial.get("evaporation_controls").unwrap_or(&Value::Null);
            let brush_control = controls.get("brush_witness").unwrap_or(&Value::Null);
            let surface_control = controls.get("surface_witness").unwrap_or(&Value::Null);
            for (control, name) in [
                (brush_control, "brush_witness"),
                (surface_control, "surface_witness"),
            ] {
                if string(control, "method").is_none() {
                    issues.push(format!(
                        "{context}.evaporation_controls.{name}.method is required"
                    ));
                }
                for key in ["initial_mass_mg", "final_mass_mg"] {
                    match number(control, key) {
                        Some(value) if value >= 0.0 => {}
                        Some(_) => issues.push(format!("{context}.evaporation_controls.{name}.{key} cannot be negative")),
                        None => issues.push(format!("{context}.evaporation_controls.{name}.{key} must be a finite measured value")),
                    }
                }
                required_positive(
                    control,
                    "elapsed_ms",
                    &format!("{context}.evaporation_controls.{name}"),
                    &mut issues,
                );
                match number(control, "uncertainty_bound_mg") {
                    Some(value) if value >= 0.0 => {}
                    Some(_) => issues.push(format!("{context}.evaporation_controls.{name}.uncertainty_bound_mg cannot be negative")),
                    None => issues.push(format!("{context}.evaporation_controls.{name}.uncertainty_bound_mg is required")),
                }
                match (
                    number(control, "initial_mass_mg"),
                    number(control, "final_mass_mg"),
                ) {
                    (Some(initial), Some(final_mass)) if final_mass > initial => {
                        issues.push(format!("{context}.evaporation_controls.{name} final mass cannot exceed initial mass for an evaporation witness"));
                    }
                    _ => {}
                }
            }
            required_positive(brush_control, "initial_mass_mg", &context, &mut issues);
            required_positive(surface_control, "coated_area_mm2", &context, &mut issues);
            required_positive(surface_control, "initial_mass_mg", &context, &mut issues);
            if let (Some(duration), Some(brush_time), Some(surface_time)) = (
                number(trial, "duration_ms"),
                number(brush_control, "elapsed_ms"),
                number(surface_control, "elapsed_ms"),
            ) {
                for (name, witness_time) in [
                    ("brush_witness", brush_time),
                    ("surface_witness", surface_time),
                ] {
                    if (witness_time - duration).abs() / duration > 0.01 {
                        issues.push(format!("{context}.evaporation_controls.{name}.elapsed_ms must match trial duration within 1%"));
                    }
                }
            }
            if let (Some(area), Some(witness_area)) = (
                number(trial, "coated_area_mm2"),
                number(surface_control, "coated_area_mm2"),
            ) {
                if (witness_area - area).abs() / area > 0.01 {
                    issues.push(format!("{context}.evaporation_controls.surface_witness.coated_area_mm2 must match trial coated area within 1%"));
                }
            }
        }

        let surface_regions = match trial.get("surface_regions") {
            None | Some(Value::Null) => None,
            Some(Value::Array(regions)) => Some(regions),
            Some(_) => {
                issues.push(format!(
                    "{context}.surface_regions must be null or an array"
                ));
                None
            }
        };
        if let Some(regions) = surface_regions {
            let mut region_ids = HashSet::new();
            for (region_index, region) in regions.iter().enumerate() {
                let region_context = format!("{context}.surface_regions[{region_index}]");
                if string(region, "region_id").is_none() {
                    issues.push(format!("{region_context}.region_id is required"));
                } else if !region_ids.insert(string(region, "region_id").unwrap().to_string()) {
                    issues.push(format!(
                        "{region_context}.region_id must be unique within the trial"
                    ));
                }
                required_positive(region, "area_mm2", &region_context, &mut issues);
                for key in ["initial_mean_height_um", "final_mean_height_um"] {
                    match number(region, key) {
                        Some(value) if value >= 0.0 => {}
                        Some(_) => {
                            issues.push(format!("{region_context}.{key} cannot be negative"))
                        }
                        None => {
                            issues.push(format!("{region_context}.{key} must be a finite number"))
                        }
                    }
                }
            }
        }

        let profile_measurements = match trial.get("profile_measurements") {
            None | Some(Value::Null) => None,
            Some(Value::Array(samples)) => Some(samples),
            Some(_) => {
                issues.push(format!(
                    "{context}.profile_measurements must be null or an array"
                ));
                None
            }
        };
        if let Some(samples) = profile_measurements {
            let mut previous_delay = -1.0;
            let mut profile_window: Option<String> = None;
            for (sample_index, sample) in samples.iter().enumerate() {
                let sample_context = format!("{context}.profile_measurements[{sample_index}]");
                match string(sample, "profile_window_id") {
                    Some(window_id) => {
                        if let Some(previous) = &profile_window {
                            if previous != window_id {
                                issues.push(format!("{sample_context}.profile_window_id must match every scan in the same profile series"));
                            }
                        } else {
                            profile_window = Some(window_id.to_string());
                        }
                    }
                    None => issues.push(format!("{sample_context}.profile_window_id is required to prove spatial-window consistency")),
                }
                let delay = number(sample, "delay_after_pen_up_ms");
                match delay {
                    Some(value) if value >= 0.0 && value >= previous_delay => {
                        previous_delay = value;
                    }
                    _ => issues.push(format!(
                        "{sample_context}.delay_after_pen_up_ms must be finite, nonnegative, and ordered"
                    )),
                }
                let mean_height = number(sample, "mean_height_um");
                let max_height = number(sample, "max_height_um");
                for (key, value) in [
                    ("mean_height_um", mean_height),
                    ("max_height_um", max_height),
                ] {
                    if value.is_none() {
                        issues.push(format!("{sample_context}.{key} must be a finite number"));
                    }
                }
                if matches!((mean_height, max_height), (Some(mean), Some(max)) if max < mean) {
                    issues.push(format!(
                        "{sample_context}.max_height_um cannot be lower than mean_height_um"
                    ));
                }
            }
        }

        if kind == Some("footprint") {
            required_positive(trial, "footprint_area_mm2", &context, &mut issues);
        }
        if kind == Some("recovery")
            && profile_measurements.map_or(true, |samples| samples.len() < 2)
        {
            issues.push(format!(
                "{context}.profile_measurements requires at least two ordered scans"
            ));
        }
    }

    // A replicate group is an operator-declared set of independent trials under
    // one intended condition. Enforce type/label consistency and unique indices;
    // measured input spreads are reported later rather than silently normalized.
    let mut replicate_groups: BTreeMap<String, (String, Option<String>, HashSet<u64>)> =
        BTreeMap::new();
    for (index, trial) in trials.iter().enumerate() {
        let group_id = match trial.get("replicate_group_id") {
            None | Some(Value::Null) => continue,
            Some(Value::String(value)) if !value.trim().is_empty() => value.trim().to_string(),
            Some(Value::String(_)) => {
                issues.push(format!(
                    "trials[{index}].replicate_group_id cannot be empty"
                ));
                continue;
            }
            Some(_) => {
                issues.push(format!(
                    "trials[{index}].replicate_group_id must be a string or null"
                ));
                continue;
            }
        };
        let (Some(kind), Some(repeat_index)) = (
            string(trial, "trial_type"),
            trial.get("repeat_index").and_then(Value::as_u64),
        ) else {
            continue;
        };
        let condition_name = string(trial, "condition_name").map(str::to_string);
        if condition_name.is_none() {
            issues.push(format!(
                "trials[{index}].condition_name is required when replicate_group_id is set"
            ));
        }
        let entry = replicate_groups
            .entry(group_id.clone())
            .or_insert_with(|| (kind.to_string(), condition_name.clone(), HashSet::new()));
        if entry.0 != kind {
            issues.push(format!(
                "replicate group '{group_id}' mixes trial types '{}' and '{kind}'",
                entry.0
            ));
        }
        if entry.1 != condition_name {
            issues.push(format!(
                "replicate group '{group_id}' has inconsistent condition_name labels"
            ));
        }
        if !entry.2.insert(repeat_index) {
            issues.push(format!(
                "replicate group '{group_id}' repeats repeat_index {repeat_index}"
            ));
        }
    }

    match (density, resolution) {
        (Some(density), Some(resolution)) if issues.is_empty() => Ok((density, resolution, trials)),
        _ => Err(issues),
    }
}

fn analyze_trial(trial: &Value, density_g_cm3: f64, scale_resolution_mg: f64) -> TrialMetrics {
    let id = string(trial, "trial_id").unwrap_or("unnamed").to_string();
    let kind = string(trial, "trial_type").unwrap_or("unknown").to_string();

    let mut metrics = TrialMetrics {
        id,
        kind,
        footprint_area_mm2: number(trial, "footprint_area_mm2"),
        observed_brush_mass_loss_mg: None,
        brush_evaporation_loss_mg: None,
        brush_transfer_mass_mg: None,
        observed_surface_mass_gain_mg: None,
        surface_evaporation_loss_mg: None,
        surface_transfer_mass_mg: None,
        brush_transfer_mm3: None,
        surface_transfer_mm3: None,
        mean_film_delta_um: None,
        scale_quantization_bound_mg: None,
        brush_control_uncertainty_bound_mg: None,
        surface_control_uncertainty_bound_mg: None,
        closure_error_mg: None,
        closure_limit_mg: None,
        closure_ok: None,
        gross_deposit_mm3: None,
        gross_pickup_mm3: None,
        profile_retention_ratio: None,
    };

    let is_mass_trial = matches!(
        metrics.kind.as_str(),
        "deposit" | "pickup" | "mixed_exchange"
    );
    if is_mass_trial {
        let observed_brush_loss = number(trial, "initial_brush_mass_mg").unwrap()
            - number(trial, "final_brush_mass_mg").unwrap();
        let observed_surface_gain = number(trial, "final_surface_mass_mg").unwrap()
            - number(trial, "initial_surface_mass_mg").unwrap();
        let controls = trial
            .get("evaporation_controls")
            .expect("validated evaporation controls");
        let brush_witness = controls
            .get("brush_witness")
            .expect("validated brush witness");
        let surface_witness = controls
            .get("surface_witness")
            .expect("validated surface witness");
        let brush_evaporation = number(brush_witness, "initial_mass_mg").unwrap()
            - number(brush_witness, "final_mass_mg").unwrap();
        let surface_evaporation = number(surface_witness, "initial_mass_mg").unwrap()
            - number(surface_witness, "final_mass_mg").unwrap();
        let brush_transfer_mass = observed_brush_loss - brush_evaporation;
        let surface_transfer_mass = observed_surface_gain + surface_evaporation;
        let closure_error = brush_transfer_mass - surface_transfer_mass;
        let brush_control_uncertainty = number(brush_witness, "uncertainty_bound_mg").unwrap();
        let surface_control_uncertainty = number(surface_witness, "uncertainty_bound_mg").unwrap();
        // Eight balance readings contribute a conservative four-resolution quantization
        // envelope; estimated control uncertainty is then added linearly (worst case).
        let quantization_bound = 4.0 * scale_resolution_mg;
        let closure_limit =
            quantization_bound + brush_control_uncertainty + surface_control_uncertainty;
        let area_mm2 = number(trial, "coated_area_mm2").unwrap();
        let brush_transfer = brush_transfer_mass / density_g_cm3;
        let surface_transfer = surface_transfer_mass / density_g_cm3;

        metrics.observed_brush_mass_loss_mg = Some(observed_brush_loss);
        metrics.brush_evaporation_loss_mg = Some(brush_evaporation);
        metrics.brush_transfer_mass_mg = Some(brush_transfer_mass);
        metrics.observed_surface_mass_gain_mg = Some(observed_surface_gain);
        metrics.surface_evaporation_loss_mg = Some(surface_evaporation);
        metrics.surface_transfer_mass_mg = Some(surface_transfer_mass);
        metrics.brush_transfer_mm3 = Some(brush_transfer);
        metrics.surface_transfer_mm3 = Some(surface_transfer);
        metrics.mean_film_delta_um = Some(surface_transfer * 1_000.0 / area_mm2);
        metrics.scale_quantization_bound_mg = Some(quantization_bound);
        metrics.brush_control_uncertainty_bound_mg = Some(brush_control_uncertainty);
        metrics.surface_control_uncertainty_bound_mg = Some(surface_control_uncertainty);
        metrics.closure_error_mg = Some(closure_error);
        metrics.closure_limit_mg = Some(closure_limit);
        metrics.closure_ok = Some(closure_error.abs() <= closure_limit);
    }

    if let Some(regions) = trial.get("surface_regions").and_then(Value::as_array) {
        if !regions.is_empty() {
            let mut deposited = 0.0;
            let mut picked_up = 0.0;
            for region in regions {
                let area = number(region, "area_mm2").unwrap();
                let delta_height = number(region, "final_mean_height_um").unwrap()
                    - number(region, "initial_mean_height_um").unwrap();
                let delta_volume = delta_height * area / 1_000.0;
                if delta_volume >= 0.0 {
                    deposited += delta_volume;
                } else {
                    picked_up += -delta_volume;
                }
            }
            metrics.gross_deposit_mm3 = Some(deposited);
            metrics.gross_pickup_mm3 = Some(picked_up);
        }
    }

    if let Some(samples) = trial
        .get("profile_measurements")
        .and_then(Value::as_array)
        .filter(|samples| samples.len() >= 2)
    {
        let first_height = number(&samples[0], "mean_height_um").unwrap();
        let last_height = number(samples.last().unwrap(), "mean_height_um").unwrap();
        if first_height > 0.0 {
            metrics.profile_retention_ratio = Some(last_height / first_height);
        }
    }

    metrics
}

fn descriptive_stats(values: &[f64]) -> Option<DescriptiveStats> {
    let finite: Vec<f64> = values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .collect();
    if finite.is_empty() {
        return None;
    }

    let count = finite.len();
    let mean = finite.iter().sum::<f64>() / count as f64;
    let minimum = finite.iter().copied().fold(f64::INFINITY, f64::min);
    let maximum = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let sample_sd = if count >= 2 {
        let sum_squared_deviations = finite
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>();
        Some((sum_squared_deviations / (count - 1) as f64).sqrt())
    } else {
        None
    };
    let standard_error_of_mean = sample_sd.map(|sd| sd / (count as f64).sqrt());

    Some(DescriptiveStats {
        count,
        mean,
        sample_sd,
        standard_error_of_mean,
        minimum,
        maximum,
    })
}

fn metric_stats<F>(
    indices: &[usize],
    metrics: &[TrialMetrics],
    value: F,
) -> Option<DescriptiveStats>
where
    F: Fn(&TrialMetrics) -> Option<f64>,
{
    let values: Vec<f64> = indices
        .iter()
        .filter_map(|index| value(&metrics[*index]))
        .collect();
    descriptive_stats(&values)
}

fn summarize_replicate_groups(trials: &[Value], metrics: &[TrialMetrics]) -> Vec<ReplicateSummary> {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, trial) in trials.iter().enumerate() {
        if let Some(group_id) = string(trial, "replicate_group_id") {
            groups.entry(group_id.to_string()).or_default().push(index);
        }
    }

    groups
        .into_iter()
        .filter_map(|(group_id, indices)| {
            let first_index = *indices.first()?;
            let kind = metrics.get(first_index)?.kind.clone();
            let condition_name = string(&trials[first_index], "condition_name").map(str::to_string);

            let mut observed_input_spreads = Vec::new();
            for (key, label, unit) in [
                ("normal_force_n", "normal force", "N"),
                ("contact_angle_deg", "contact angle", "deg"),
                ("speed_mm_s", "stroke speed", "mm/s"),
                ("path_length_mm", "path length", "mm"),
                ("duration_ms", "trial duration", "ms"),
                ("coated_area_mm2", "coated area", "mm2"),
            ] {
                let values: Vec<f64> = indices
                    .iter()
                    .filter_map(|index| number(&trials[*index], key))
                    .collect();
                if let Some(stats) = descriptive_stats(&values) {
                    observed_input_spreads.push(NumericSpread {
                        label,
                        unit,
                        count: stats.count,
                        minimum: stats.minimum,
                        maximum: stats.maximum,
                    });
                }
            }

            Some(ReplicateSummary {
                group_id,
                kind,
                condition_name,
                trial_count: indices.len(),
                footprint_area_mm2: metric_stats(&indices, metrics, |m| m.footprint_area_mm2),
                brush_transfer_mass_mg: metric_stats(&indices, metrics, |m| {
                    m.brush_transfer_mass_mg
                }),
                surface_transfer_mass_mg: metric_stats(&indices, metrics, |m| {
                    m.surface_transfer_mass_mg
                }),
                mean_film_delta_um: metric_stats(&indices, metrics, |m| m.mean_film_delta_um),
                mass_closure_residual_mg: metric_stats(&indices, metrics, |m| m.closure_error_mg),
                observed_input_spreads,
            })
        })
        .collect()
}

fn print_descriptive_stats(label: &str, stats: Option<&DescriptiveStats>, unit: &str) {
    let Some(stats) = stats else {
        return;
    };
    print!(
        "  {label}: n={} mean={:.6} {unit}; range=[{:.6}, {:.6}] {unit}",
        stats.count, stats.mean, stats.minimum, stats.maximum
    );
    match (stats.sample_sd, stats.standard_error_of_mean) {
        (Some(sd), Some(sem)) => {
            print!("; sample SD={sd:.6} {unit}; u(mean)=s/sqrt(n)={sem:.6} {unit}");
        }
        _ => print!("; sample SD/u(mean) unavailable (n < 2)"),
    }
    if stats.count < 5 {
        println!("; below initial-screen count target (5)");
    } else {
        println!("; initial-screen count met only, not calibration approval");
    }
}

fn print_replicate_summaries(summaries: &[ReplicateSummary]) {
    if summaries.is_empty() {
        println!("\nReplicate analysis: no trials declare replicate_group_id; no cross-trial statistics computed.");
        return;
    }

    println!("\n=== REPEATABILITY / WITHIN-SESSION REPLICATE SUMMARIES ===");
    for summary in summaries {
        println!("\n--- group '{}' [{}] ---", summary.group_id, summary.kind);
        if let Some(name) = &summary.condition_name {
            println!("  Condition: {name}");
        }
        println!("  Independent trials declared: {}", summary.trial_count);
        println!(
            "  Group count target: initial screen >=5 independent repetitions; response-specific n is shown below"
        );

        print_descriptive_stats("Footprint area", summary.footprint_area_mm2.as_ref(), "mm2");
        print_descriptive_stats(
            "Brush transfer estimate",
            summary.brush_transfer_mass_mg.as_ref(),
            "mg",
        );
        print_descriptive_stats(
            "Surface transfer estimate",
            summary.surface_transfer_mass_mg.as_ref(),
            "mg",
        );
        print_descriptive_stats(
            "Mean film thickness change",
            summary.mean_film_delta_um.as_ref(),
            "um",
        );
        print_descriptive_stats(
            "Mass-closure residual",
            summary.mass_closure_residual_mg.as_ref(),
            "mg",
        );

        if !summary.observed_input_spreads.is_empty() {
            println!("  Observed input spreads (reported, not auto-corrected):");
            for spread in &summary.observed_input_spreads {
                println!(
                    "    {}: n={} range=[{:.6}, {:.6}] {}",
                    spread.label, spread.count, spread.minimum, spread.maximum, spread.unit
                );
            }
        }

        if summary.kind == "recovery" {
            println!("  Profile time series are not pooled here; scans must first be aligned by measured delay and spatial window.");
        }
    }

    println!("\nInterpretation: u(mean)=sample SD/sqrt(n) is a descriptive Type-A component for independent observations under the same condition; it is not the total uncertainty budget or a coverage interval.");
    println!("Groups are operator-declared. Inspect the displayed force/speed/duration/area ranges before treating trials as genuinely equivalent.");
    println!("These summaries describe within-session variation only; they do not estimate day-to-day reproducibility.");
}

fn print_optional(label: &str, value: Option<f64>, unit: &str) {
    match value {
        Some(value) => println!("  {label:<35} {value:>14.6} {unit}"),
        None => println!("  {label:<35} not measured"),
    }
}

fn run(path: &str) -> Result<(), String> {
    let source =
        fs::read_to_string(path).map_err(|error| format!("could not read {path}: {error}"))?;
    let root: Value = serde_json::from_str(&source)
        .map_err(|error| format!("invalid JSON in {path}: {error}"))?;
    let (density, resolution, trials) = validate_session(&root)
        .map_err(|issues| format!("session validation failed:\n- {}", issues.join("\n- ")))?;

    println!("=== ALADYN OIL CALIBRATION SESSION ANALYSIS ===");
    println!("Session: {}", string(&root, "session_id").unwrap());
    println!("Density: {density:.6} g/cm3 (measured input)");
    println!("Scale resolution: {resolution:.6} mg");
    println!("Trials: {}", trials.len());
    println!("No model coefficients are fitted by this analyzer.");

    let trial_metrics: Vec<TrialMetrics> = trials
        .iter()
        .map(|trial| analyze_trial(trial, density, resolution))
        .collect();

    for metrics in &trial_metrics {
        println!("\n--- {} [{}] ---", metrics.id, metrics.kind);
        print_optional(
            "Observed brush mass loss (+)",
            metrics.observed_brush_mass_loss_mg,
            "mg",
        );
        print_optional(
            "Brush evaporation witness loss",
            metrics.brush_evaporation_loss_mg,
            "mg",
        );
        print_optional(
            "Brush transfer estimate after witness correction",
            metrics.brush_transfer_mass_mg,
            "mg",
        );
        print_optional(
            "Observed surface mass gain (+)",
            metrics.observed_surface_mass_gain_mg,
            "mg",
        );
        print_optional(
            "Surface evaporation witness loss",
            metrics.surface_evaporation_loss_mg,
            "mg",
        );
        print_optional(
            "Brush witness uncertainty bound",
            metrics.brush_control_uncertainty_bound_mg,
            "mg",
        );
        print_optional(
            "Surface witness uncertainty bound",
            metrics.surface_control_uncertainty_bound_mg,
            "mg",
        );
        print_optional(
            "Balance quantization bound (8 readings)",
            metrics.scale_quantization_bound_mg,
            "mg",
        );
        print_optional(
            "Surface transfer estimate after witness correction",
            metrics.surface_transfer_mass_mg,
            "mg",
        );
        print_optional(
            "Brush-side transfer estimate",
            metrics.brush_transfer_mm3,
            "mm3",
        );
        print_optional(
            "Surface-side transfer estimate",
            metrics.surface_transfer_mm3,
            "mm3",
        );
        print_optional(
            "Mean wet-film thickness change",
            metrics.mean_film_delta_um,
            "um",
        );
        print_optional(
            "Gross regional deposition",
            metrics.gross_deposit_mm3,
            "mm3",
        );
        print_optional("Gross regional pickup", metrics.gross_pickup_mm3, "mm3");
        print_optional(
            "Profile mean-height retention",
            metrics.profile_retention_ratio,
            "ratio",
        );
        if let (Some(error), Some(limit), Some(ok)) = (
            metrics.closure_error_mg,
            metrics.closure_limit_mg,
            metrics.closure_ok,
        ) {
            println!(
                "  {:<35} {:>14.6} mg (limit {:.6} mg): {}",
                "Mass-closure residual",
                error,
                limit,
                if ok {
                    "within conservative measurement envelope"
                } else {
                    "OUTSIDE conservative measurement envelope"
                }
            );
        }
    }

    println!(
        "\nInterpretation: mass closure includes independent brush and surface evaporation controls; the uncertainty envelope is a screening check, not proof of a physical model."
    );
    println!("Regional height measurements are only netted over the regions actually supplied.");
    let replicate_summaries = summarize_replicate_groups(&trials, &trial_metrics);
    print_replicate_summaries(&replicate_summaries);
    Ok(())
}

fn main() {
    let mut args = env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!(
            "Usage: cargo run --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_calibration_analyzer -- <session.json>"
        );
        std::process::exit(2);
    };
    if args.next().is_some() {
        eprintln!("Expected exactly one session JSON path");
        std::process::exit(2);
    }
    if let Err(error) = run(&path) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::{analyze_trial, descriptive_stats, summarize_replicate_groups, validate_session};
    use serde_json::{json, Value};

    // Synthetic fixtures validate unit conversions and accounting code only.
    // They are not physical measurements and are not calibration evidence.

    #[test]
    fn gravimetric_wet_film_thickness_uses_mass_density_and_area() {
        let fixture = json!({
            "trial_id": "synthetic",
            "trial_type": "deposit",
            "initial_brush_mass_mg": 1000.0,
            "final_brush_mass_mg": 900.0,
            "initial_surface_mass_mg": 5000.0,
            "final_surface_mass_mg": 5096.0,
            "coated_area_mm2": 10000.0,
            "duration_ms": 10000.0,
            "evaporation_controls": {
                "brush_witness": {
                    "initial_mass_mg": 100.0, "final_mass_mg": 98.0,
                    "elapsed_ms": 10000.0, "uncertainty_bound_mg": 0.5,
                    "method": "synthetic brush witness"
                },
                "surface_witness": {
                    "initial_mass_mg": 100.0, "final_mass_mg": 98.0,
                    "coated_area_mm2": 10000.0, "elapsed_ms": 10000.0,
                    "uncertainty_bound_mg": 0.5,
                    "method": "synthetic matched-area surface witness"
                }
            }
        });
        let metrics = analyze_trial(&fixture, 1.0, 1.0);
        assert!((metrics.mean_film_delta_um.unwrap() - 9.8).abs() < 1e-12);
        assert_eq!(metrics.brush_transfer_mass_mg, Some(98.0));
        assert_eq!(metrics.surface_transfer_mass_mg, Some(98.0));
        assert_eq!(metrics.closure_error_mg, Some(0.0));
        assert_eq!(metrics.scale_quantization_bound_mg, Some(4.0));
        assert_eq!(metrics.brush_control_uncertainty_bound_mg, Some(0.5));
        assert_eq!(metrics.surface_control_uncertainty_bound_mg, Some(0.5));
        assert_eq!(metrics.closure_limit_mg, Some(5.0));
        assert_eq!(metrics.closure_ok, Some(true));
    }

    #[test]
    fn pickup_mass_balance_keeps_both_transfer_signs_negative_after_evaporation_correction() {
        let fixture = json!({
            "trial_id": "synthetic-pickup",
            "trial_type": "pickup",
            "initial_brush_mass_mg": 100.0,
            "final_brush_mass_mg": 108.0,
            "initial_surface_mass_mg": 200.0,
            "final_surface_mass_mg": 190.0,
            "coated_area_mm2": 100.0,
            "duration_ms": 1000.0,
            "evaporation_controls": {
                "brush_witness": {
                    "initial_mass_mg": 20.0, "final_mass_mg": 19.0,
                    "elapsed_ms": 1000.0, "uncertainty_bound_mg": 0.0,
                    "method": "synthetic pickup brush witness"
                },
                "surface_witness": {
                    "initial_mass_mg": 20.0, "final_mass_mg": 19.0,
                    "coated_area_mm2": 100.0, "elapsed_ms": 1000.0,
                    "uncertainty_bound_mg": 0.0,
                    "method": "synthetic pickup surface witness"
                }
            }
        });
        let metrics = analyze_trial(&fixture, 1.0, 1.0);
        assert_eq!(metrics.brush_transfer_mass_mg, Some(-9.0));
        assert_eq!(metrics.surface_transfer_mass_mg, Some(-9.0));
        assert_eq!(metrics.brush_transfer_mm3, Some(-9.0));
        assert_eq!(metrics.surface_transfer_mm3, Some(-9.0));
        assert_eq!(metrics.closure_error_mg, Some(0.0));
    }

    #[test]
    fn regional_profiles_preserve_gross_deposition_and_pickup_separately() {
        let fixture = json!({
            "trial_id": "synthetic-split",
            "trial_type": "mixed_exchange",
            "initial_brush_mass_mg": 1000.0,
            "final_brush_mass_mg": 998.0,
            "initial_surface_mass_mg": 5000.0,
            "final_surface_mass_mg": 5002.0,
            "coated_area_mm2": 1000.0,
            "duration_ms": 1000.0,
            "evaporation_controls": {
                "brush_witness": {
                    "initial_mass_mg": 100.0, "final_mass_mg": 100.0,
                    "elapsed_ms": 1000.0, "uncertainty_bound_mg": 0.0, "method": "synthetic"
                },
                "surface_witness": {
                    "initial_mass_mg": 100.0, "final_mass_mg": 100.0,
                    "coated_area_mm2": 1000.0, "elapsed_ms": 1000.0,
                    "uncertainty_bound_mg": 0.0, "method": "synthetic"
                }
            },
            "surface_regions": [
                {
                    "region_id": "deposit-zone",
                    "area_mm2": 100.0,
                    "initial_mean_height_um": 0.0,
                    "final_mean_height_um": 40.0
                },
                {
                    "region_id": "pickup-zone",
                    "area_mm2": 100.0,
                    "initial_mean_height_um": 60.0,
                    "final_mean_height_um": 40.0
                }
            ]
        });
        let metrics = analyze_trial(&fixture, 1.0, 1.0);
        assert_eq!(metrics.gross_deposit_mm3, Some(4.0));
        assert_eq!(metrics.gross_pickup_mm3, Some(2.0));
    }

    #[test]
    fn profile_retention_compares_first_and_last_measured_height() {
        let fixture = json!({
            "trial_id": "synthetic-recovery",
            "trial_type": "recovery",
            "profile_measurements": [
                {"profile_window_id": "same-region", "delay_after_pen_up_ms": 0.0, "mean_height_um": 100.0, "max_height_um": 160.0},
                {"profile_window_id": "same-region", "delay_after_pen_up_ms": 1000.0, "mean_height_um": 80.0, "max_height_um": 120.0}
            ]
        });
        let metrics = analyze_trial(&fixture, 1.0, 1.0);
        assert_eq!(metrics.profile_retention_ratio, Some(0.8));
    }

    #[test]
    fn missing_brush_evaporation_witness_rejects_mass_transfer_trial() {
        let fixture = json!({
            "schema_version": 1,
            "session_id": "missing-brush-control",
            "material": {"density_g_cm3": 1.0, "density_method": "test"},
            "brush": {
                "brush_id": "test", "brush_type": "flat", "nominal_width_mm": 3.0,
                "bristle_length_mm": 10.0, "wetting_protocol": "test"
            },
            "substrate": {
                "substrate_id": "test", "material": "test", "surface_description": "test"
            },
            "instrumentation": {"scale_resolution_mg": 1.0},
            "environment": {"temperature_c": 23.0},
            "trials": [{
                "trial_id": "deposit-1", "trial_type": "deposit", "repeat_index": 1,
                "initial_brush_mass_mg": 100.0, "final_brush_mass_mg": 90.0,
                "initial_surface_mass_mg": 200.0, "final_surface_mass_mg": 210.0,
                "coated_area_mm2": 100.0, "duration_ms": 1000.0,
                "evaporation_controls": {
                    "surface_witness": {
                        "initial_mass_mg": 20.0, "final_mass_mg": 19.0,
                        "coated_area_mm2": 100.0, "elapsed_ms": 1000.0,
                        "uncertainty_bound_mg": 0.5, "method": "test"
                    }
                }
            }]
        });
        let errors = validate_session(&fixture).unwrap_err();
        assert!(errors
            .iter()
            .any(|issue| issue.contains("brush_witness.initial_mass_mg")));
    }

    #[test]
    fn closure_envelope_includes_both_evaporation_control_uncertainties() {
        let fixture = json!({
            "trial_id": "synthetic-uncertainty",
            "trial_type": "deposit",
            "initial_brush_mass_mg": 1000.0,
            "final_brush_mass_mg": 900.0,
            "initial_surface_mass_mg": 5000.0,
            "final_surface_mass_mg": 5096.0,
            "coated_area_mm2": 10000.0,
            "duration_ms": 10000.0,
            "evaporation_controls": {
                "brush_witness": {
                    "initial_mass_mg": 100.0, "final_mass_mg": 98.0,
                    "elapsed_ms": 10000.0, "uncertainty_bound_mg": 2.0, "method": "synthetic"
                },
                "surface_witness": {
                    "initial_mass_mg": 100.0, "final_mass_mg": 98.0,
                    "coated_area_mm2": 10000.0, "elapsed_ms": 10000.0,
                    "uncertainty_bound_mg": 3.0, "method": "synthetic"
                }
            }
        });
        let metrics = analyze_trial(&fixture, 1.0, 1.0);
        assert_eq!(metrics.closure_limit_mg, Some(9.0));
    }

    #[test]
    fn session_rejects_profile_scans_from_different_spatial_windows() {
        let fixture = json!({
            "schema_version": 1,
            "session_id": "profile-window-test",
            "material": {"density_g_cm3": 1.0, "density_method": "test"},
            "brush": {
                "brush_id": "test", "brush_type": "flat", "nominal_width_mm": 3.0,
                "bristle_length_mm": 10.0, "wetting_protocol": "test"
            },
            "substrate": {
                "substrate_id": "test", "material": "test", "surface_description": "test"
            },
            "instrumentation": {"scale_resolution_mg": 1.0},
            "environment": {"temperature_c": 23.0},
            "trials": [{
                "trial_id": "recovery-1", "trial_type": "recovery", "repeat_index": 1,
                "profile_measurements": [
                    {"profile_window_id": "roi-a", "delay_after_pen_up_ms": 0.0, "mean_height_um": 10.0, "max_height_um": 15.0},
                    {"profile_window_id": "roi-b", "delay_after_pen_up_ms": 1000.0, "mean_height_um": 8.0, "max_height_um": 12.0}
                ]
            }]
        });
        let errors = validate_session(&fixture).unwrap_err();
        assert!(errors
            .iter()
            .any(|issue| issue.contains("profile_window_id")));
    }

    #[test]
    fn profile_scan_scalar_heights_are_signed_but_maximum_must_bound_mean() {
        let mut fixture = json!({
            "schema_version": 1,
            "session_id": "signed-profile-height-test",
            "material": {"density_g_cm3": 1.0, "density_method": "test"},
            "brush": {
                "brush_id": "test", "brush_type": "flat", "nominal_width_mm": 3.0,
                "bristle_length_mm": 10.0, "wetting_protocol": "test"
            },
            "substrate": {
                "substrate_id": "test", "material": "test", "surface_description": "test"
            },
            "instrumentation": {"scale_resolution_mg": 1.0},
            "environment": {"temperature_c": 23.0},
            "trials": [{
                "trial_id": "recovery-1", "trial_type": "recovery", "repeat_index": 1,
                "profile_measurements": [
                    {"profile_window_id": "roi-a", "delay_after_pen_up_ms": 0.0, "mean_height_um": -5.0, "max_height_um": -1.0},
                    {"profile_window_id": "roi-a", "delay_after_pen_up_ms": 1000.0, "mean_height_um": -2.0, "max_height_um": 3.0}
                ]
            }]
        });
        assert!(validate_session(&fixture).is_ok());

        fixture["trials"][0]["profile_measurements"][0]["max_height_um"] = json!(-6.0);
        let errors = validate_session(&fixture).unwrap_err();
        assert!(errors
            .iter()
            .any(|issue| issue.contains("max_height_um cannot be lower than mean_height_um")));
    }

    #[test]
    fn session_rejects_malformed_control_uncertainty_and_missing_repeat_index() {
        let fixture = json!({
            "schema_version": 1,
            "session_id": "malformed-controls-test",
            "material": {"density_g_cm3": 1.0, "density_method": "test"},
            "brush": {
                "brush_id": "test", "brush_type": "flat", "nominal_width_mm": 3.0,
                "bristle_length_mm": 10.0, "wetting_protocol": "test"
            },
            "substrate": {
                "substrate_id": "test", "material": "test", "surface_description": "test"
            },
            "instrumentation": {"scale_resolution_mg": 1.0},
            "environment": {"temperature_c": 23.0},
            "trials": [{
                "trial_id": "deposit-1", "trial_type": "deposit",
                "initial_brush_mass_mg": 100.0, "final_brush_mass_mg": 90.0,
                "initial_surface_mass_mg": 200.0, "final_surface_mass_mg": 210.0,
                "coated_area_mm2": 100.0, "duration_ms": 1000.0,
                "evaporation_controls": {
                    "brush_witness": {
                        "initial_mass_mg": 20.0, "final_mass_mg": 19.0,
                        "elapsed_ms": 1000.0, "uncertainty_bound_mg": "bad", "method": "test"
                    },
                    "surface_witness": {
                        "initial_mass_mg": 20.0, "final_mass_mg": 19.0,
                        "coated_area_mm2": 100.0, "elapsed_ms": 1000.0,
                        "uncertainty_bound_mg": 0.5, "method": "test"
                    }
                }
            }]
        });
        let errors = validate_session(&fixture).unwrap_err();
        assert!(errors
            .iter()
            .any(|issue| issue.contains("brush_witness.uncertainty_bound_mg")));
        assert!(errors.iter().any(|issue| issue.contains("repeat_index")));
    }

    #[test]
    fn session_rejects_evaporation_witnesses_with_mismatched_time_or_area() {
        let fixture = json!({
            "schema_version": 1,
            "session_id": "mismatched-controls",
            "material": {"density_g_cm3": 1.0, "density_method": "test"},
            "brush": {
                "brush_id": "test", "brush_type": "flat", "nominal_width_mm": 3.0,
                "bristle_length_mm": 10.0, "wetting_protocol": "test"
            },
            "substrate": {
                "substrate_id": "test", "material": "test", "surface_description": "test"
            },
            "instrumentation": {"scale_resolution_mg": 1.0},
            "environment": {"temperature_c": 23.0},
            "trials": [{
                "trial_id": "deposit-1", "trial_type": "deposit", "repeat_index": 1,
                "initial_brush_mass_mg": 100.0, "final_brush_mass_mg": 90.0,
                "initial_surface_mass_mg": 200.0, "final_surface_mass_mg": 210.0,
                "coated_area_mm2": 100.0, "duration_ms": 1000.0,
                "evaporation_controls": {
                    "brush_witness": {
                        "initial_mass_mg": 20.0, "final_mass_mg": 19.0,
                        "elapsed_ms": 1500.0, "uncertainty_bound_mg": 0.5, "method": "test"
                    },
                    "surface_witness": {
                        "initial_mass_mg": 20.0, "final_mass_mg": 19.0,
                        "coated_area_mm2": 120.0, "elapsed_ms": 1000.0,
                        "uncertainty_bound_mg": 0.5, "method": "test"
                    }
                }
            }]
        });
        let errors = validate_session(&fixture).unwrap_err();
        assert!(errors
            .iter()
            .any(|issue| issue.contains("brush_witness.elapsed_ms")));
        assert!(errors
            .iter()
            .any(|issue| issue.contains("surface_witness.coated_area_mm2")));
    }

    #[test]
    fn session_rejects_unreplaced_template_placeholders() {
        let fixture = json!({"session_id": "FILL-IN-SESSION-ID"});
        let errors = validate_session(&fixture).unwrap_err();
        assert!(errors
            .iter()
            .any(|issue| issue.contains("session.session_id")));
    }

    #[test]
    fn session_rejects_missing_density_or_scale_resolution() {
        let fixture = json!({
            "schema_version": 1,
            "session_id": "synthetic-invalid",
            "material": {"density_method": "fixture"},
            "instrumentation": {},
            "trials": [{
                "trial_id": "t1",
                "trial_type": "footprint",
                "footprint_area_mm2": 20.0
            }]
        });
        assert!(validate_session(&fixture).is_err());
    }

    #[test]
    fn replicate_statistics_use_sample_standard_deviation_and_standard_error_of_mean() {
        let stats = descriptive_stats(&[8.0, 10.0, 12.0, 10.0, 10.0]).unwrap();
        assert_eq!(stats.count, 5);
        assert!((stats.mean - 10.0).abs() < 1e-12);
        assert!((stats.sample_sd.unwrap() - 2.0_f64.sqrt()).abs() < 1e-12);
        assert!((stats.standard_error_of_mean.unwrap() - (2.0_f64 / 5.0).sqrt()).abs() < 1e-12);
        assert_eq!(stats.minimum, 8.0);
        assert_eq!(stats.maximum, 12.0);
    }

    #[test]
    fn replicate_groups_summarize_only_declared_groups_and_expose_observed_input_spread() {
        let trials: Vec<Value> = (1..=5)
            .map(|repeat| {
                json!({
                    "trial_id": format!("footprint-{repeat}"),
                    "trial_type": "footprint",
                    "repeat_index": repeat,
                    "replicate_group_id": "flat-brush-load-low",
                    "condition_name": "low normal load",
                    "normal_force_n": 0.5 + repeat as f64 * 0.01,
                    "footprint_area_mm2": 20.0 + repeat as f64
                })
            })
            .chain(std::iter::once(json!({
                "trial_id": "ungrouped",
                "trial_type": "footprint",
                "repeat_index": 1,
                "footprint_area_mm2": 99.0
            })))
            .collect();
        let metrics: Vec<_> = trials
            .iter()
            .map(|trial| analyze_trial(trial, 1.0, 1.0))
            .collect();

        let summaries = summarize_replicate_groups(&trials, &metrics);
        assert_eq!(summaries.len(), 1);
        let summary = &summaries[0];
        assert_eq!(summary.trial_count, 5);
        let footprint = summary.footprint_area_mm2.as_ref().unwrap();
        assert_eq!(footprint.count, 5);
        assert_eq!(footprint.mean, 23.0);
        assert_eq!(footprint.minimum, 21.0);
        assert_eq!(footprint.maximum, 25.0);
        assert_eq!(summary.observed_input_spreads.len(), 1);
        assert_eq!(summary.observed_input_spreads[0].count, 5);
        assert!((summary.observed_input_spreads[0].maximum - 0.55).abs() < 1e-12);
    }

    #[test]
    fn session_requires_condition_name_for_declared_replicate_group() {
        let fixture = json!({
            "schema_version": 1,
            "session_id": "missing-condition-label",
            "material": {"density_g_cm3": 1.0, "density_method": "measured"},
            "brush": {
                "brush_id": "flat-1", "brush_type": "flat", "nominal_width_mm": 3.0,
                "bristle_length_mm": 10.0, "wetting_protocol": "controlled loading"
            },
            "substrate": {
                "substrate_id": "glass-1", "material": "glass", "surface_description": "clean glass"
            },
            "instrumentation": {"scale_resolution_mg": 1.0},
            "environment": {"temperature_c": 23.0},
            "trials": [{
                "trial_id": "footprint-1", "trial_type": "footprint", "repeat_index": 1,
                "replicate_group_id": "load-low", "footprint_area_mm2": 20.0
            }]
        });
        let errors = validate_session(&fixture).unwrap_err();
        assert!(errors
            .iter()
            .any(|issue| issue.contains("condition_name is required")));
    }

    #[test]
    fn session_rejects_duplicate_repeat_index_inside_a_declared_group() {
        let fixture = json!({
            "schema_version": 1,
            "session_id": "duplicate-repeat-index",
            "material": {"density_g_cm3": 1.0, "density_method": "measured"},
            "brush": {
                "brush_id": "flat-1", "brush_type": "flat", "nominal_width_mm": 3.0,
                "bristle_length_mm": 10.0, "wetting_protocol": "controlled loading"
            },
            "substrate": {
                "substrate_id": "glass-1", "material": "glass", "surface_description": "clean glass"
            },
            "instrumentation": {"scale_resolution_mg": 1.0},
            "environment": {"temperature_c": 23.0},
            "trials": [
                {
                    "trial_id": "footprint-1", "trial_type": "footprint", "repeat_index": 1,
                    "replicate_group_id": "load-low", "condition_name": "low load",
                    "footprint_area_mm2": 20.0
                },
                {
                    "trial_id": "footprint-2", "trial_type": "footprint", "repeat_index": 1,
                    "replicate_group_id": "load-low", "condition_name": "low load",
                    "footprint_area_mm2": 21.0
                }
            ]
        });
        let errors = validate_session(&fixture).unwrap_err();
        assert!(errors
            .iter()
            .any(|issue| issue.contains("repeats repeat_index 1")));
    }

    #[test]
    fn session_rejects_inconsistent_condition_labels_inside_a_declared_group() {
        let fixture = json!({
            "schema_version": 1,
            "session_id": "inconsistent-group-label",
            "material": {"density_g_cm3": 1.0, "density_method": "measured"},
            "brush": {
                "brush_id": "flat-1", "brush_type": "flat", "nominal_width_mm": 3.0,
                "bristle_length_mm": 10.0, "wetting_protocol": "controlled loading"
            },
            "substrate": {
                "substrate_id": "glass-1", "material": "glass", "surface_description": "clean glass"
            },
            "instrumentation": {"scale_resolution_mg": 1.0},
            "environment": {"temperature_c": 23.0},
            "trials": [
                {
                    "trial_id": "footprint-1", "trial_type": "footprint", "repeat_index": 1,
                    "replicate_group_id": "load-group", "condition_name": "low load",
                    "footprint_area_mm2": 20.0
                },
                {
                    "trial_id": "footprint-2", "trial_type": "footprint", "repeat_index": 2,
                    "replicate_group_id": "load-group", "condition_name": "high load",
                    "footprint_area_mm2": 21.0
                }
            ]
        });
        let errors = validate_session(&fixture).unwrap_err();
        assert!(errors
            .iter()
            .any(|issue| issue.contains("inconsistent condition_name")));
    }
}
