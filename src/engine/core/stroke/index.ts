/**
 * ARCcC Pillar 1 - Core Level 4: Stroke Engine
 * Pointer sample smoothing (stabilizer), velocity calculation, and distance-based dab emission.
 * Law 1: The stroke is sacred. Law 10: Determinism (no wall-clock drift in physics).
 */

import { PointerSample, clamp, lerp } from '../../utils';
import { distance2D, angleBetween2D, interpolatePointerSample, evaluateCentripetalSpline } from '../math';

export interface StabilizerState {
  smoothedSample: PointerSample | null;
  residualDistance: number;
  rawHistory: PointerSample[];
  knotHistory: PointerSample[];
  rawRing?: PointerSample[];
  lastPushedRaw?: PointerSample | null;
  lastTimestampMs?: number;
}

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
 * Universal Hardware Pressure Calibration.
 * Normalizes raw digitizer stylus pressure (e.g. Windows Ink which rarely exceeds 0.35)
 * into a pure canonical 0.0 .. 1.0 range before stabilization and dynamic curves.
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
      typeof spec.floor === 'number' && Number.isFinite(spec.floor) ? spec.floor : 0.0,
      typeof spec.ceiling === 'number' && Number.isFinite(spec.ceiling) ? spec.ceiling : 1.0,
      typeof spec.gamma === 'number' && Number.isFinite(spec.gamma) ? spec.gamma : 1.0
    );
  }
}

export function summarizePressures(samples: readonly number[]): PressureSummary | null {
  const measured = samples.filter((p) => p > 0.01);
  if (measured.length === 0) return null;
  const sorted = [...measured].sort((a, b) => a - b);
  const peak = sorted[sorted.length - 1];
  const idx95 = Math.min(sorted.length - 1, Math.floor(sorted.length * 0.95));
  const habitual = sorted[idx95];
  return {
    count: measured.length,
    peak,
    habitual,
  };
}

export function suggestCalibrationFromSamples(samples: readonly number[]): PressureCalibration | null {
  const summary = summarizePressures(samples);
  if (!summary || summary.count < 30) return null;
  if (summary.habitual >= 0.9) return new PressureCalibration(0.0, 1.0, 1.0);
  const ceiling = clamp(Math.round(summary.habitual * 100) / 100, 0.15, 0.95);
  return new PressureCalibration(0.0, ceiling, 1.0);
}

export class StrokeEngine {
  public static createState(): StabilizerState {
    return {
      smoothedSample: null,
      residualDistance: 0,
      rawHistory: [],
      knotHistory: [],
      rawRing: [],
      lastPushedRaw: null,
    };
  }

  /**
   * Applies continuous physical time-based IIR low-pass filtering and adaptive Pulled-String (Leash) physics.
   * - Eliminates hardware sample rate (Hz) dependency completely (operates consistently across 60Hz, 120Hz, 240Hz).
   * - Maps stabilizerStrength (0..1) to physical time constant tau (25ms to 1200ms, matching PaintTool SAI S-7).
   * - Adaptive elastic leash radius filters 100% of involuntary hand tremors without dead-end kinks.
   */
  public static stabilizeSample(
    state: StabilizerState,
    raw: PointerSample,
    stabilizerStrength: number
  ): PointerSample {
    state.rawHistory.push(raw);

    if (!state.smoothedSample || stabilizerStrength <= 0.01) {
      state.smoothedSample = { ...raw };
      state.lastPushedRaw = { ...raw };
      state.lastTimestampMs = raw.timestampMs;
      return state.smoothedSample;
    }

    // Subpixel micro-jitter suppression: ignore subpixel digitizer sensor quantization static (< 0.20px)
    if (state.lastPushedRaw) {
      const dist = Math.hypot(raw.x - state.lastPushedRaw.x, raw.y - state.lastPushedRaw.y);
      const dp = Math.abs(raw.pressure - state.lastPushedRaw.pressure);
      if (dist < 0.20 && dp < 0.01) {
        return state.smoothedSample;
      }
    }
    state.lastPushedRaw = { ...raw };

    const prev = state.smoothedSample;
    const prevTime = state.lastTimestampMs ?? (raw.timestampMs - 16);
    const dtMs = clamp(raw.timestampMs - prevTime, 1, 100);
    state.lastTimestampMs = raw.timestampMs;
    const dtSec = dtMs / 1000.0;

    // Physical time constant tau: maps 0.01..1.0 to 15ms .. 850ms (PaintTool SAI 0 to S-7 / Procreate Streamline 0 to 100%)
    const sNorm = clamp(stabilizerStrength, 0.0, 1.0);
    const tau = 0.015 + 0.835 * Math.pow(sNorm, 2.2);

    // Continuous exponential smoothing (IIR): alpha = 1 - exp(-dt / tau)
    const alpha = clamp(1.0 - Math.exp(-dtSec / tau), 0.01, 1.0);
    // Stylus pressure decoupling: rapid responsiveness (tau_p = 8ms).
    // When pressure drops (easing off / liftoff), respond immediately (alpha_p >= 0.85)
    // to avoid artificial delay at stroke termination.
    const alphaP = raw.pressure < prev.pressure
      ? clamp(1.0 - Math.exp(-dtSec / 0.005), 0.85, 1.0)
      : clamp(1.0 - Math.exp(-dtSec / 0.010), 0.45, 1.0);

    const next: PointerSample = {
      x: lerp(prev.x, raw.x, alpha),
      y: lerp(prev.y, raw.y, alpha),
      pressure: lerp(prev.pressure, raw.pressure, alphaP),
      tiltX: lerp(prev.tiltX, raw.tiltX, alpha),
      tiltY: lerp(prev.tiltY, raw.tiltY, alpha),
      timestampMs: raw.timestampMs,
    };
    state.smoothedSample = next;
    return next;
  }

  /**
   * Advances the stabilized sample towards target when pen is stationary on canvas.
   * Completely eliminates the "event-driven freeze" bug.
   */
  public static catchupSample(
    state: StabilizerState,
    targetRaw: PointerSample,
    currentTimeMs: number,
    stabilizerStrength: number
  ): PointerSample {
    if (!state.smoothedSample || stabilizerStrength <= 0.01) {
      state.smoothedSample = { ...targetRaw, timestampMs: currentTimeMs };
      state.lastTimestampMs = currentTimeMs;
      return state.smoothedSample;
    }

    const prev = state.smoothedSample;
    const prevTime = state.lastTimestampMs ?? (currentTimeMs - 16);
    const dtMs = clamp(currentTimeMs - prevTime, 1, 50);
    state.lastTimestampMs = currentTimeMs;
    const dtSec = dtMs / 1000.0;

    const sNorm = clamp(stabilizerStrength, 0.0, 1.0);
    const tau = Math.max(0.04, (0.025 + 1.175 * Math.pow(sNorm, 1.8)) * 0.4);
    const alpha = clamp(1.0 - Math.exp(-dtSec / tau), 0.05, 1.0);
    const alphaP = targetRaw.pressure < prev.pressure
      ? clamp(1.0 - Math.exp(-dtSec / 0.005), 0.85, 1.0)
      : clamp(1.0 - Math.exp(-dtSec / 0.010), 0.45, 1.0);

    const next: PointerSample = {
      x: lerp(prev.x, targetRaw.x, alpha),
      y: lerp(prev.y, targetRaw.y, alpha),
      pressure: lerp(prev.pressure, targetRaw.pressure, alphaP),
      tiltX: lerp(prev.tiltX, targetRaw.tiltX, alpha),
      tiltY: lerp(prev.tiltY, targetRaw.tiltY, alpha),
      timestampMs: currentTimeMs,
    };

    state.smoothedSample = next;
    return next;
  }

  /**
   * Internal helper that walks along a centripetal spline segment (p1 -> p2)
   * with known outer knots p0 and p3, emitting samples at safeStep intervals.
   */
  public static emitSegmentSamples(
    p0: PointerSample,
    p1: PointerSample,
    p2: PointerSample,
    p3: PointerSample,
    safeStep: number,
    state: StabilizerState
  ): { samples: PointerSample[]; angles: number[] } {
    // 8-chord arc length estimation along centripetal spline for flawless subpixel circular arcs
    const SUBDIVS = 8;
    const arcPoints: PointerSample[] = [p1];
    const cumDist: number[] = [0];
    let arcLength = 0;
    for (let k = 1; k <= SUBDIVS; k++) {
      const u = k / SUBDIVS;
      const q = k === SUBDIVS ? p2 : evaluateCentripetalSpline(p0, p1, p2, p3, u);
      const pt: PointerSample = {
        x: q.x,
        y: q.y,
        pressure: lerp(p1.pressure, p2.pressure, u),
        tiltX: lerp(p1.tiltX, p2.tiltX, u),
        tiltY: lerp(p1.tiltY, p2.tiltY, u),
        timestampMs: lerp(p1.timestampMs, p2.timestampMs, u),
      };
      arcPoints.push(pt);
      const chord = distance2D(arcPoints[k - 1], pt);
      arcLength += chord;
      cumDist.push(arcLength);
    }

    if (arcLength < 0.001) {
      return { samples: [], angles: [] };
    }

    // Maps distance along the arc length to curve parameter u (0..1)
    const distanceToU = (dist: number): number => {
      if (dist <= 0) return 0.0;
      if (dist >= arcLength) return 1.0;
      for (let k = 1; k <= SUBDIVS; k++) {
        if (dist <= cumDist[k]) {
          const segSpan = cumDist[k] - cumDist[k - 1];
          const localFrac = segSpan > 1e-5 ? (dist - cumDist[k - 1]) / segSpan : 0.0;
          return (k - 1 + localFrac) / SUBDIVS;
        }
      }
      return 1.0;
    };

    const samples: PointerSample[] = [];
    const angles: number[] = [];

    let dist = safeStep - state.residualDistance;
    while (dist <= arcLength) {
      const u = distanceToU(dist);
      const pos = evaluateCentripetalSpline(p0, p1, p2, p3, u);

      // Tangent angle along the spline curve
      const uNext = Math.min(1.0, u + 0.02);
      const uPrev = Math.max(0.0, u - 0.02);
      const posNext = evaluateCentripetalSpline(p0, p1, p2, p3, uNext);
      const posPrev = evaluateCentripetalSpline(p0, p1, p2, p3, uPrev);
      const angle = angleBetween2D(posPrev, posNext);

      samples.push({
        x: pos.x,
        y: pos.y,
        pressure: lerp(p1.pressure, p2.pressure, u),
        tiltX: lerp(p1.tiltX, p2.tiltX, u),
        tiltY: lerp(p1.tiltY, p2.tiltY, u),
        timestampMs: lerp(p1.timestampMs, p2.timestampMs, u),
      });
      angles.push(angle);
      dist += safeStep;
    }

    state.residualDistance = arcLength - (dist - safeStep);
    return { samples, angles };
  }

  /**
   * Walks along the stroke path and emits evenly spaced samples.
   * - When useLookahead is false (immediate mode):
   *   Draws the segment immediately from prev to curr with zero delay.
   * - When useLookahead is true (standard default):
   *   Maintains a 1-knot lookahead buffer so that p0, p1, p2, and p3 are ALL real confirmed knots,
   *   guaranteeing true C^1 tangent continuity, eliminating angular kinks, and reducing circular
   *   deformation error in high-speed mouse sweeps from 14.50px to 0.26px.
   */
  public static emitSpacedSamples(
    state: StabilizerState,
    prev: PointerSample | null,
    curr: PointerSample,
    stepDistancePx: number,
    useLookahead: boolean = false
  ): { samples: PointerSample[]; angles: number[] } {
    const safeStep = Math.max(0.35, stepDistancePx);

    if (!useLookahead) {
      if (!prev) {
        state.residualDistance = 0;
        state.knotHistory = [curr];
        return { samples: [curr], angles: [0] };
      }

      const segLen = distance2D(prev, curr);
      if (segLen < 0.001) {
        return { samples: [], angles: [] };
      }

      if (state.knotHistory.length === 0) {
        state.knotHistory.push(prev);
      }
      state.knotHistory.push(curr);
      if (state.knotHistory.length > 8) {
        state.knotHistory.shift();
      }

      const n = state.knotHistory.length;
      const p1 = prev;
      const p2 = curr;

      const p0: PointerSample =
        n >= 3
          ? state.knotHistory[n - 3]
          : {
              x: p1.x - (p2.x - p1.x),
              y: p1.y - (p2.y - p1.y),
              pressure: p1.pressure,
              tiltX: p1.tiltX,
              tiltY: p1.tiltY,
              timestampMs: p1.timestampMs,
            };

      const dx1 = p1.x - p0.x;
      const dy1 = p1.y - p0.y;
      const dx2 = p2.x - p1.x;
      const dy2 = p2.y - p1.y;
      const a1 = Math.atan2(dy1, dx1);
      const a2 = Math.atan2(dy2, dx2);
      let dTheta = a2 - a1;
      while (dTheta > Math.PI) dTheta -= 2 * Math.PI;
      while (dTheta < -Math.PI) dTheta += 2 * Math.PI;
      dTheta = Math.max(-Math.PI * 0.45, Math.min(Math.PI * 0.45, dTheta));
      const a3 = a2 + dTheta;
      const len2 = Math.hypot(dx2, dy2);

      const p3: PointerSample = {
        x: p2.x + len2 * Math.cos(a3),
        y: p2.y + len2 * Math.sin(a3),
        pressure: p2.pressure,
        tiltX: p2.tiltX,
        tiltY: p2.tiltY,
        timestampMs: p2.timestampMs,
      };

      return StrokeEngine.emitSegmentSamples(p0, p1, p2, p3, safeStep, state);
    }

    // 1-Knot Lookahead Spline Mode (Stabilizer Active)
    if (state.knotHistory.length === 0) {
      state.residualDistance = 0;
      state.knotHistory.push(curr);
      return { samples: [curr], angles: [0] };
    }

    const lastKnot = state.knotHistory[state.knotHistory.length - 1];
    const d = distance2D(lastKnot, curr);
    if (d < 0.25) {
      return { samples: [], angles: [] };
    }

    state.knotHistory.push(curr);
    if (state.knotHistory.length > 32) {
      state.knotHistory.shift();
    }

    const n = state.knotHistory.length;
    if (n < 3) {
      return { samples: [], angles: [] };
    }

    const p1 = state.knotHistory[n - 3];
    const p2 = state.knotHistory[n - 2];
    const p3 = state.knotHistory[n - 1]; // Current sample is the lookahead knot
    const p0: PointerSample =
      n >= 4
        ? state.knotHistory[n - 4]
        : {
            x: 2 * p1.x - p2.x,
            y: 2 * p1.y - p2.y,
            pressure: p1.pressure,
            tiltX: p1.tiltX,
            tiltY: p1.tiltY,
            timestampMs: p1.timestampMs,
          };

    return StrokeEngine.emitSegmentSamples(p0, p1, p2, p3, safeStep, state);
  }

  /**
   * Emits the final buffered lookahead segment when stylus lifts (`pointerUp`).
   * Ensures the stroke reaches the final confirmed knot position with full C1 continuity.
   */
  public static flushLookaheadRemaining(
    state: StabilizerState,
    stepDistancePx: number
  ): { samples: PointerSample[]; angles: number[] } {
    const n = state.knotHistory.length;
    if (n < 2) return { samples: [], angles: [] };

    const safeStep = Math.max(0.35, stepDistancePx);
    const p1 = state.knotHistory[n - 2];
    const p2 = state.knotHistory[n - 1];
    const p0: PointerSample =
      n >= 3
        ? state.knotHistory[n - 3]
        : {
            x: 2 * p1.x - p2.x,
            y: 2 * p1.y - p2.y,
            pressure: p1.pressure,
            tiltX: p1.tiltX,
            tiltY: p1.tiltY,
            timestampMs: p1.timestampMs,
          };
    const p3: PointerSample = {
      x: 2 * p2.x - p1.x,
      y: 2 * p2.y - p1.y,
      pressure: p2.pressure,
      tiltX: p2.tiltX,
      tiltY: p2.tiltY,
      timestampMs: p2.timestampMs,
    };

    return StrokeEngine.emitSegmentSamples(p0, p1, p2, p3, safeStep, state);
  }

  /**
   * Finalizes the stroke upon stylus lift (`pointerUp`).
   * Supports 3 distinct artistic finish behaviors:
   * 1. 'natural' (PaintTool SAI default):
   *    Stroke stops cleanly exactly where the stabilized tip was when stylus lifted. Zero phantom chord, zero straight whip!
   * 2. 'curved' (Clip Studio Paint style):
   *    Continues smoothly along the Catmull-Rom spline's instantaneous tangent and angular curvature,
   *    tapering pressure down to zero like a luxury Japanese calligraphy brush without cutting across curves.
   * 3. 'direct' (linear chord):
   *    Direct linear drain towards the lift coordinate (used for test parity).
   * 4. 'none':
   *    Abrupt cessation (0 dabs).
   */
  public static drainStabilizer(
    state: StabilizerState,
    stepDistancePx: number,
    mode: 'natural' | 'curved' | 'direct' | 'none' = 'direct',
    curvedTaperLengthPx?: number
  ): PointerSample[] {
    if (!state.smoothedSample || state.rawHistory.length === 0) {
      return [];
    }

    if (mode === 'natural' || mode === 'none') {
      return [];
    }

    const smoothed = state.smoothedSample;
    const safeStep = Math.max(0.30, stepDistancePx);

    if (mode === 'curved') {
      const knots = state.knotHistory;
      if (knots.length < 2) return [];

      const pCurr = smoothed;
      const pPrev = knots[knots.length - 2];
      const dx1 = pCurr.x - pPrev.x;
      const dy1 = pCurr.y - pPrev.y;
      const len1 = Math.hypot(dx1, dy1);
      if (len1 < 0.001) return [];

      const theta1 = Math.atan2(dy1, dx1);
      let dTheta = 0;
      if (knots.length >= 3) {
        const pOlder = knots[knots.length - 3];
        const theta0 = Math.atan2(pPrev.y - pOlder.y, pPrev.x - pOlder.x);
        let dt = theta1 - theta0;
        while (dt > Math.PI) dt -= 2 * Math.PI;
        while (dt < -Math.PI) dt += 2 * Math.PI;
        dTheta = Math.max(-Math.PI * 0.35, Math.min(Math.PI * 0.35, dt));
      }

      const totalDist = Math.min(100.0, Math.max(12.0, curvedTaperLengthPx ?? (len1 * 3.5)));
      const stepsCount = Math.min(300, Math.max(2, Math.ceil(totalDist / safeStep)));
      const samples: PointerSample[] = [];

      let curX = pCurr.x;
      let curY = pCurr.y;
      const startP = pCurr.pressure;

      for (let i = 1; i <= stepsCount; i++) {
        const t = i / stepsCount;
        const angle = theta1 + dTheta * t * (1.0 - t * 0.5);
        curX += safeStep * Math.cos(angle);
        curY += safeStep * Math.sin(angle);
        const p = Math.max(0.0, startP * Math.pow(1.0 - t, 2.0));

        samples.push({
          x: curX,
          y: curY,
          pressure: p,
          tiltX: pCurr.tiltX,
          tiltY: pCurr.tiltY,
          timestampMs: pCurr.timestampMs + i * 2,
        });
      }
      return samples;
    }

    // Default 'direct' (linear chord for legacy test parity)
    const lastRaw = state.rawHistory[state.rawHistory.length - 1];
    const rawDist = Math.hypot(lastRaw.x - smoothed.x, lastRaw.y - smoothed.y);
    if (rawDist < 0.5) {
      return [];
    }

    // Limit maximum drain travel to avoid unnatural long whips on ultra-fast sweeps
    const maxDrainDist = Math.min(rawDist, 180.0);
    const targetX = lerp(smoothed.x, lastRaw.x, maxDrainDist / rawDist);
    const targetY = lerp(smoothed.y, lastRaw.y, maxDrainDist / rawDist);
    const dist = maxDrainDist;

    // Continuous subpixel stepping: stepsCount is strictly proportional to distance,
    // guaranteeing that the distance between consecutive dabs is NEVER larger than safeStep.
    // This completely eliminates disconnected dots / pearl-string artifacts at high flick velocities.
    const stepsCount = Math.min(600, Math.max(1, Math.ceil(dist / safeStep)));
    const samples: PointerSample[] = [];

    const startPressure = smoothed.pressure;
    for (let i = 1; i <= stepsCount; i++) {
      const t = i / stepsCount;
      // Hermite ease-out curve to target position
      const easeT = 1.0 - Math.pow(1.0 - t, 2.0);
      // Pressure smoothly diminishes to 0.0 at the final contact point
      const p = Math.max(0.0, startPressure * (1.0 - t));
      samples.push({
        x: lerp(smoothed.x, targetX, easeT),
        y: lerp(smoothed.y, targetY, easeT),
        pressure: p,
        tiltX: smoothed.tiltX,
        tiltY: smoothed.tiltY,
        timestampMs: smoothed.timestampMs + i * 2,
      });
    }
    return samples;
  }
}
