/**
 * ARCcC Pillar 1 - Core Level 4: Stroke Engine
 * Pointer sample smoothing (stabilizer), velocity calculation, and distance-based dab emission.
 * Law 1: The stroke is sacred. Law 10: Determinism (no wall-clock drift in physics).
 */

import { PointerSample, clamp, lerp } from '../../utils';
import { distance2D, angleBetween2D, interpolatePointerSample } from '../math';

export interface StabilizerState {
  smoothedSample: PointerSample | null;
  residualDistance: number;
  rawHistory: PointerSample[];
}

export class StrokeEngine {
  public static createState(): StabilizerState {
    return {
      smoothedSample: null,
      residualDistance: 0,
      rawHistory: [],
    };
  }

  /**
   * Applies deterministic lazy-rope / EMA stabilization based on stabilizerStrength (0..1).
   */
  public static stabilizeSample(
    state: StabilizerState,
    raw: PointerSample,
    stabilizerStrength: number
  ): PointerSample {
    state.rawHistory.push(raw);
    if (!state.smoothedSample || stabilizerStrength <= 0.01) {
      state.smoothedSample = { ...raw };
      return state.smoothedSample;
    }

    // Smoothing factor: higher stabilizerStrength -> stronger pull inertia
    const alpha = clamp(1.0 - stabilizerStrength * 0.88, 0.08, 1.0);
    const prev = state.smoothedSample;
    const next: PointerSample = {
      x: lerp(prev.x, raw.x, alpha),
      y: lerp(prev.y, raw.y, alpha),
      pressure: lerp(prev.pressure, raw.pressure, alpha),
      tiltX: lerp(prev.tiltX, raw.tiltX, alpha),
      tiltY: lerp(prev.tiltY, raw.tiltY, alpha),
      timestampMs: raw.timestampMs,
    };
    state.smoothedSample = next;
    return next;
  }

  /**
   * Walks along the segment from `prev` to `curr` and emits evenly spaced samples.
   */
  public static emitSpacedSamples(
    state: StabilizerState,
    prev: PointerSample | null,
    curr: PointerSample,
    stepDistancePx: number
  ): { samples: PointerSample[]; angles: number[] } {
    const safeStep = Math.max(0.75, stepDistancePx);
    if (!prev) {
      state.residualDistance = 0;
      return { samples: [curr], angles: [0] };
    }

    const segLen = distance2D(prev, curr);
    if (segLen < 0.001) {
      return { samples: [], angles: [] };
    }

    const angle = angleBetween2D(prev, curr);
    const samples: PointerSample[] = [];
    const angles: number[] = [];

    let dist = safeStep - state.residualDistance;
    while (dist <= segLen) {
      const t = dist / segLen;
      samples.push(interpolatePointerSample(prev, curr, t));
      angles.push(angle);
      dist += safeStep;
    }

    state.residualDistance = segLen - (dist - safeStep);
    return { samples, angles };
  }
}
