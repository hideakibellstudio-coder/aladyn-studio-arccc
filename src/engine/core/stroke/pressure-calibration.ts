/**
 * Pure pressure-signal calibration and sample statistics for the UI.
 *
 * This module deliberately contains no pointer interpolation, stabilizer,
 * spacing, dab emission or rasterization logic. The active stroke pipeline
 * remains in the native Rust engine.
 */
import { clamp } from "../../utils";

export interface PressureCalibrationSpec {
  readonly floor: number;   // 0.0 .. 0.5 (deadzone)
  readonly ceiling: number; // 0.1 .. 1.0 (max pressure)
  readonly gamma: number;   // 0.1 .. 5.0 (curve)
}

export interface PressureSummary {
  readonly count: number;
  readonly peak: number;
  readonly habitual: number; // p95 of non-deadzone samples
}

/**
 * Maps a raw digitizer pressure value into the normalized 0.0 .. 1.0 range.
 * The Rust engine applies the accepted calibration to actual stroke samples.
 */
export class PressureCalibration {
  public floor: number;
  public ceiling: number;
  public gamma: number;

  constructor(floor: number = 0.0, ceiling: number = 1.0, gamma: number = 1.0) {
    this.floor = clamp(floor, 0.0, 0.5);
    this.ceiling = Math.max(0.1, Math.min(1.0, ceiling));
    this.gamma = clamp(gamma, 0.1, 5.0);
  }

  public isIdentity(): boolean {
    return this.floor === 0.0 && this.ceiling === 1.0 && this.gamma === 1.0;
  }

  public apply(raw: number): number {
    if (this.isIdentity()) return clamp(raw, 0.0, 1.0);
    const lo = clamp(this.floor, 0.0, 0.98);
    const hi = clamp(this.ceiling, lo + 0.01, 1.0);
    const unit = clamp((raw - lo) / (hi - lo), 0.0, 1.0);
    const g = clamp(this.gamma, 0.1, 5.0);
    return g === 1.0 ? unit : Math.pow(unit, g);
  }

  public toSpec(): PressureCalibrationSpec {
    return { floor: this.floor, ceiling: this.ceiling, gamma: this.gamma };
  }

  public static fromSpec(spec?: Partial<PressureCalibrationSpec>): PressureCalibration {
    if (!spec) return new PressureCalibration();
    return new PressureCalibration(
      typeof spec.floor === "number" && Number.isFinite(spec.floor) ? spec.floor : 0.0,
      typeof spec.ceiling === "number" && Number.isFinite(spec.ceiling) ? spec.ceiling : 1.0,
      typeof spec.gamma === "number" && Number.isFinite(spec.gamma) ? spec.gamma : 1.0,
    );
  }
}

export function summarizePressures(samples: readonly number[]): PressureSummary | null {
  const measured = samples.filter((pressure) => pressure > 0.01);
  if (measured.length === 0) return null;

  const sorted = [...measured].sort((a, b) => a - b);
  const peak = sorted[sorted.length - 1];
  const idx95 = Math.min(sorted.length - 1, Math.floor(sorted.length * 0.95));

  return {
    count: measured.length,
    peak,
    habitual: sorted[idx95],
  };
}

export function suggestCalibrationFromSamples(
  samples: readonly number[],
): PressureCalibration | null {
  const summary = summarizePressures(samples);
  if (!summary || summary.count < 30) return null;
  if (summary.habitual >= 0.9) return new PressureCalibration(0.0, 1.0, 1.0);

  const ceiling = clamp(Math.round(summary.habitual * 100) / 100, 0.15, 0.95);
  return new PressureCalibration(0.0, ceiling, 1.0);
}
