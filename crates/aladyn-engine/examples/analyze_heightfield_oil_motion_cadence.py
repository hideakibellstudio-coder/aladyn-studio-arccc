#!/usr/bin/env python3
"""Paired analysis for the synthetic oil-gradient motion/cadence holdout CSV."""

from __future__ import annotations

import argparse
import csv
import statistics
from collections import defaultdict
from pathlib import Path

METHODS = (
    "central",
    "adaptive_2_8deg",
    "sobel",
    "tip_gated_adaptive_2_8deg",
)
FIELDS = ("rounded", "crossfade")
STROKE_KEYS = (
    "material_case",
    "brush_size_px",
    "curve",
    "pressure_profile",
    "pose_spacing_ratio",
)
CONTROL_ZERO_FIELDS = (
    "control_height_mae_vs_engine",
    "control_height_max_vs_engine",
    "control_height_support_mismatch",
    "production_rgb_changed_pixels",
    "production_rgb_max_channel_error",
)


def mean(values: list[float]) -> float:
    return statistics.fmean(values) if values else 0.0


def load_rows(path: Path) -> list[dict[str, str]]:
    with path.open("r", encoding="utf-8-sig", newline="") as stream:
        rows = list(csv.DictReader(stream))
    if not rows:
        raise ValueError(f"CSV is empty: {path}")
    return rows


def analyze(path: Path) -> None:
    rows = load_rows(path)
    expected_columns = {
        *STROKE_KEYS,
        "height_variant",
        "method",
        "rgb_mae_vs_engine",
        "normal_mean_delta_vs_central_deg",
        "normal_max_delta_vs_central_deg",
        "shade_mae_vs_central",
        "neighbor_mean_angle_deg",
        "neighbor_p95_angle_deg",
        "mean_sobel_weight",
        *CONTROL_ZERO_FIELDS,
    }
    missing = expected_columns.difference(rows[0])
    if missing:
        raise ValueError(f"CSV is missing required columns: {sorted(missing)}")
    if len(rows) != 960:
        raise ValueError(f"Expected 960 data rows, found {len(rows)}")

    field_groups: dict[tuple[str, ...], dict[str, dict[str, str]]] = defaultdict(dict)
    stroke_fields: dict[tuple[str, ...], dict[str, dict[str, dict[str, str]]]] = defaultdict(
        lambda: defaultdict(dict)
    )
    for row in rows:
        if row["method"] not in METHODS or row["height_variant"] not in FIELDS:
            raise ValueError(
                f"Unknown method/field pair: {row['method']}/{row['height_variant']}"
            )
        stroke_key = tuple(row[key] for key in STROKE_KEYS)
        field_key = stroke_key + (row["height_variant"],)
        if row["method"] in field_groups[field_key]:
            raise ValueError(f"Duplicate method row for {field_key}: {row['method']}")
        field_groups[field_key][row["method"]] = row
        stroke_fields[stroke_key][row["height_variant"]][row["method"]] = row

    if len(stroke_fields) != 120 or len(field_groups) != 240:
        raise ValueError(
            f"Expected 120 strokes and 240 field groups; got "
            f"{len(stroke_fields)} strokes and {len(field_groups)} fields"
        )
    for key, methods in field_groups.items():
        if set(methods) != set(METHODS):
            raise ValueError(f"Incomplete method group {key}: {sorted(methods)}")
    for key, fields in stroke_fields.items():
        if set(fields) != set(FIELDS):
            raise ValueError(f"Incomplete height-field pair for stroke {key}")

    control_failures = []
    for row in rows:
        for field in CONTROL_ZERO_FIELDS:
            if abs(float(row[field])) > 1e-12:
                control_failures.append((row, field, row[field]))
    if control_failures:
        raise AssertionError(
            f"{len(control_failures)} production-control violations; "
            f"first={control_failures[0]}"
        )

    stroke_deltas: dict[str, dict[str, list[float]]] = defaultdict(
        lambda: defaultdict(list)
    )
    stroke_field_deltas: dict[str, dict[str, list[tuple[float, float]]]] = defaultdict(
        lambda: defaultdict(list)
    )
    for stroke_key, fields in stroke_fields.items():
        material = stroke_key[0]
        for method in METHODS[1:]:
            pair = []
            for height in FIELDS:
                delta = (
                    float(fields[height][method]["rgb_mae_vs_engine"])
                    - float(fields[height]["central"]["rgb_mae_vs_engine"])
                )
                pair.append(delta)
            stroke_field_deltas[material][method].append((pair[0], pair[1]))
            stroke_deltas[material][method].append(mean(pair))

    # The gate is required to be exactly neutral for non-bristle materials.
    gate_metrics = (
        "rgb_mae_vs_engine",
        "normal_mean_delta_vs_central_deg",
        "normal_max_delta_vs_central_deg",
        "shade_mae_vs_central",
        "neighbor_mean_angle_deg",
        "neighbor_p95_angle_deg",
        "mean_sobel_weight",
    )
    for stroke_key, fields in stroke_fields.items():
        if stroke_key[0] != "baseline_round":
            continue
        for height in FIELDS:
            for field in gate_metrics:
                gated = float(fields[height]["tip_gated_adaptive_2_8deg"][field])
                central = float(fields[height]["central"][field])
                if abs(gated - central) > 1e-12:
                    raise AssertionError(
                        f"Tip gate changed baseline control {stroke_key}/{height}/{field}"
                    )

    # In this experiment the gate and the general adaptive mode must be the
    # same pipeline on rough-bristle; this guards against hidden divergence.
    for stroke_key, fields in stroke_fields.items():
        if stroke_key[0] != "rough_bristle":
            continue
        for height in FIELDS:
            for field in gate_metrics:
                gated = float(fields[height]["tip_gated_adaptive_2_8deg"][field])
                adaptive = float(fields[height]["adaptive_2_8deg"][field])
                if abs(gated - adaptive) > 1e-12:
                    raise AssertionError(
                        f"Tip gate/adaptive mismatch {stroke_key}/{height}/{field}"
                    )

    print(f"CSV: {path}")
    print(f"rows={len(rows)}; complete_strokes={len(stroke_fields)}; "
          f"paired_field_groups={len(field_groups)}")
    print("production_control_failures=0")

    for material in ("baseline_round", "rough_bristle"):
        print(f"\n[{material}] stroke-level units={len(stroke_deltas[material]['adaptive_2_8deg'])}")
        for method in METHODS[1:]:
            deltas = stroke_deltas[material][method]
            pairs = stroke_field_deltas[material][method]
            both_better = sum(a < -1e-9 and b < -1e-9 for a, b in pairs)
            any_better = sum(a < -1e-9 or b < -1e-9 for a, b in pairs)
            wins = sum(delta < -1e-9 for delta in deltas)
            losses = sum(delta > 1e-9 for delta in deltas)
            ties = len(deltas) - wins - losses
            print(
                f"  {method}: better={wins}/{len(deltas)} "
                f"worse={losses} ties={ties}; both_fields_better={both_better}; "
                f"at_least_one_field_better={any_better}; "
                f"mean_delta={mean(deltas):+.6f}; "
                f"range={min(deltas):+.6f}..{max(deltas):+.6f}"
            )

    rough_rows = [row for row in rows if row["material_case"] == "rough_bristle"]
    print("\n[rough-bristle output envelope]")
    for method in METHODS:
        selected = [row for row in rough_rows if row["method"] == method]
        print(
            f"  {method}: RGB_MAE={mean([float(r['rgb_mae_vs_engine']) for r in selected]):.6f}; "
            f"neighbor_angle={mean([float(r['neighbor_mean_angle_deg']) for r in selected]):.6f}; "
            f"neighbor_p95={mean([float(r['neighbor_p95_angle_deg']) for r in selected]):.6f}; "
            f"shade_delta={mean([float(r['shade_mae_vs_central']) for r in selected]):.6f}"
        )

    # Every rough-bristle stroke must improve on both final fields.
    rough_gate_pairs = stroke_field_deltas["rough_bristle"]["tip_gated_adaptive_2_8deg"]
    if len(rough_gate_pairs) != 60 or not all(
        a < -1e-9 and b < -1e-9 for a, b in rough_gate_pairs
    ):
        raise AssertionError("Rough-bristle tip-gated improvement is not 60/60 on both fields")
    baseline_gate_deltas = stroke_deltas["baseline_round"]["tip_gated_adaptive_2_8deg"]
    if len(baseline_gate_deltas) != 60 or any(abs(d) > 1e-12 for d in baseline_gate_deltas):
        raise AssertionError("Tip gate is not exactly neutral for all baseline-round strokes")

    print("\nassertions: 60/60 rough-bristle strokes improve on both fields; "
          "60/60 baseline-round strokes remain exactly central; PASS")


def main() -> None:
    default_csv = (
        Path(__file__).resolve().parents[1]
        / "target"
        / "heightfield-diagnostics"
        / "oil_bristle_gradient_motion_cadence_holdout.csv"
    )
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--csv", type=Path, default=default_csv)
    args = parser.parse_args()
    analyze(args.csv)


if __name__ == "__main__":
    main()
