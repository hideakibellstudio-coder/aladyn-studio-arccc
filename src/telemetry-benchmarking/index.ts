/**
 * ARCcC Pillar 5 - Telemetry & Benchmarking (The Judge & Evidence Lab)
 * Section 17.3: Evaluates runtime telemetry, behavioral invariants, and deterministic
 * pixel hashes against performance-baseline.json and memory-budget.json.
 */

import performanceBaseline from './baselines/performance-baseline.json';
import memoryBudget from './baselines/memory-budget.json';
import type { EngineTelemetrySnapshot } from '../bridge';

export interface BenchmarkGateResult {
  readonly gateName: string;
  readonly measured: string | number;
  readonly budget: string | number;
  readonly passed: boolean;
}

export interface TelemetryJudgeVerdict {
  readonly timestampIso: string;
  readonly allGatesPassed: boolean;
  readonly gates: readonly BenchmarkGateResult[];
  readonly pixelHash: string;
}

export const PERFORMANCE_BASELINE = performanceBaseline;
export const MEMORY_BUDGET = memoryBudget;

export class TelemetryBenchmarkJudge {
  public static evaluateSnapshot(
    telemetry: EngineTelemetrySnapshot,
    tileDimensionPx: number = 128,
    additionalBehavioralGates: readonly BenchmarkGateResult[] = []
  ): TelemetryJudgeVerdict {
    const gates: BenchmarkGateResult[] = [
      {
        gateName: 'Sparse Tile Geometry (Manifesto §6)',
        measured: `${tileDimensionPx}x${tileDimensionPx}px`,
        budget: `${performanceBaseline.budgets.tileDimensionPx}x${performanceBaseline.budgets.tileDimensionPx}px`,
        passed: tileDimensionPx === performanceBaseline.budgets.tileDimensionPx,
      },
      {
        gateName: 'Stroke Latency Budget (120-sample ref)',
        measured: `${telemetry.lastStrokeMs} ms`,
        budget: `<= ${performanceBaseline.budgets.maxStroke120SamplesMs} ms`,
        passed: telemetry.lastStrokeMs <= performanceBaseline.budgets.maxStroke120SamplesMs,
      },
      {
        gateName: 'Per-Dab Rasterization Cost',
        measured: `${telemetry.avgMsPerDab} ms/dab`,
        budget: `<= ${performanceBaseline.budgets.maxAvgMsPerDab} ms/dab`,
        passed: telemetry.avgMsPerDab <= performanceBaseline.budgets.maxAvgMsPerDab,
      },
      {
        gateName: 'Layer Stack Compositing Time',
        measured: `${telemetry.lastCompositingMs} ms`,
        budget: `<= ${performanceBaseline.budgets.maxCompositing1024x768Ms} ms`,
        passed: telemetry.lastCompositingMs <= performanceBaseline.budgets.maxCompositing1024x768Ms,
      },
      {
        gateName: 'Sparse Memory Proportionality (Law 12)',
        measured: `${telemetry.allocatedMemoryKiB} KiB (${telemetry.activeTilesCount} tiles)`,
        budget: `<= 3072 KiB (vs 3072 KiB full-frame per layer)`,
        passed: telemetry.allocatedMemoryKiB <= 3072,
      },
      ...additionalBehavioralGates,
    ];

    return {
      timestampIso: new Date().toISOString(),
      allGatesPassed: gates.every((g) => g.passed),
      gates,
      pixelHash: telemetry.canvasPixelHash,
    };
  }
}
