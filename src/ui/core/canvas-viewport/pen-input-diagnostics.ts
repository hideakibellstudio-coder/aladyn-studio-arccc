import type { PointerSample } from "../../infrastructure/bridge-client";

export type PenInputPhase = "down" | "move";

export interface PenInputSampleBatch {
  pointerType: string;
  pointerId: number;
  phase: PenInputPhase;
  /** Exactly the samples passed by CanvasViewport to the StudioBridge. */
  samples: readonly PointerSample[];
  /** Additional coalesced samples in this event, excluding its first sample. */
  coalescedSamples: number;
}

export interface PenInputDiagnosticSample {
  pressure: number;
  tiltX: number;
  tiltY: number;
  timestampMs: number;
}

export interface PenInputDiagnosticsSnapshot {
  isCapturing: boolean;
  sampleCount: number;
  retainedSampleCount: number;
  droppedSamples: number;
  eventCount: number;
  coalescedSamples: number;
  invalidSamples: number;
  nonMonotonicTimestamps: number;
  captureDurationMs: number;
  pressureMin: number | null;
  pressureMax: number | null;
  pressureMean: number | null;
  pressureStdDev: number | null;
  pressureP05Retained: number | null;
  pressureP95Retained: number | null;
  distinctPressureBucketsRetained: number;
  tiltXMin: number | null;
  tiltXMax: number | null;
  tiltYMin: number | null;
  tiltYMax: number | null;
  medianSampleIntervalMs: number | null;
  p95SampleIntervalMs: number | null;
  maxSampleIntervalMs: number | null;
  lastSample: PenInputDiagnosticSample | null;
}

export interface PenInputDiagnosticsReport {
  schemaVersion: "aladyn.pen-input-diagnostics/v1";
  exportedAt: string;
  capacity: number;
  summary: PenInputDiagnosticsSnapshot;
  /** The most recent retained sample window, in chronological order. */
  samples: readonly PenInputDiagnosticSample[];
}

const DEFAULT_CAPACITY = 4096;

function percentile(sorted: readonly number[], fraction: number): number | null {
  if (sorted.length === 0) return null;
  const position = (sorted.length - 1) * fraction;
  const lowerIndex = Math.floor(position);
  const upperIndex = Math.ceil(position);
  const blend = position - lowerIndex;
  return sorted[lowerIndex] + (sorted[upperIndex] - sorted[lowerIndex]) * blend;
}

/**
 * Bounded recorder for a deliberate physical-pen measurement run.
 * Every accepted sample is the same normalized PointerSample that the canvas
 * forwards to StudioBridge. Percentiles describe the retained recent window;
 * min/max/mean and counters cover the entire capture.
 */
export class PenInputDiagnosticsRecorder {
  private readonly capacity: number;
  private readonly retained: Array<PenInputDiagnosticSample | undefined>;
  private nextWriteIndex = 0;
  private retainedCount = 0;
  private isCapturing = false;

  private sampleCount = 0;
  private droppedSamples = 0;
  private eventCount = 0;
  private coalescedSamples = 0;
  private invalidSamples = 0;
  private nonMonotonicTimestamps = 0;

  private firstTimestampMs: number | null = null;
  private lastTimestampMs: number | null = null;
  private previousTimestampMs: number | null = null;

  private pressureMin: number | null = null;
  private pressureMax: number | null = null;
  private pressureMean = 0;
  private pressureM2 = 0;
  private tiltXMin: number | null = null;
  private tiltXMax: number | null = null;
  private tiltYMin: number | null = null;
  private tiltYMax: number | null = null;
  private maxSampleIntervalMs: number | null = null;

  public constructor(capacity = DEFAULT_CAPACITY) {
    if (!Number.isInteger(capacity) || capacity < 2) {
      throw new RangeError("Pen diagnostics capacity must be an integer of at least 2.");
    }
    this.capacity = capacity;
    this.retained = new Array<PenInputDiagnosticSample | undefined>(capacity);
  }

  public start(): void {
    this.resetMeasurements();
    this.isCapturing = true;
  }

  public stop(): void {
    this.isCapturing = false;
  }

  public clear(): void {
    this.resetMeasurements();
    this.isCapturing = false;
  }

  public recordBatch(batch: PenInputSampleBatch): void {
    if (!this.isCapturing || batch.pointerType !== "pen" || batch.samples.length === 0) {
      return;
    }

    this.eventCount += 1;
    this.coalescedSamples += Math.max(
      0,
      Math.trunc(Number.isFinite(batch.coalescedSamples) ? batch.coalescedSamples : 0),
    );

    for (const sample of batch.samples) {
      if (
        !Number.isFinite(sample.pressure) ||
        !Number.isFinite(sample.tiltX) ||
        !Number.isFinite(sample.tiltY) ||
        !Number.isFinite(sample.timestampMs)
      ) {
        this.invalidSamples += 1;
        continue;
      }

      this.recordValidSample(
        Math.min(1, Math.max(0, sample.pressure)),
        sample.tiltX,
        sample.tiltY,
        sample.timestampMs,
      );
    }
  }

  public exportReport(exportedAt = new Date().toISOString()): PenInputDiagnosticsReport {
    return {
      schemaVersion: "aladyn.pen-input-diagnostics/v1",
      exportedAt,
      capacity: this.capacity,
      summary: this.snapshot(),
      samples: this.getRetainedSamples().map((sample) => ({ ...sample })),
    };
  }

  public snapshot(): PenInputDiagnosticsSnapshot {
    const samples = this.getRetainedSamples();
    const pressures = samples.map((sample) => sample.pressure).sort((a, b) => a - b);
    const intervals: number[] = [];
    const pressureBuckets = new Set<number>();

    for (const sample of samples) {
      pressureBuckets.add(Math.round(sample.pressure * 1000));
    }

    for (let index = 1; index < samples.length; index += 1) {
      const delta = samples[index].timestampMs - samples[index - 1].timestampMs;
      if (delta >= 0) intervals.push(delta);
    }
    intervals.sort((a, b) => a - b);

    return {
      isCapturing: this.isCapturing,
      sampleCount: this.sampleCount,
      retainedSampleCount: this.retainedCount,
      droppedSamples: this.droppedSamples,
      eventCount: this.eventCount,
      coalescedSamples: this.coalescedSamples,
      invalidSamples: this.invalidSamples,
      nonMonotonicTimestamps: this.nonMonotonicTimestamps,
      captureDurationMs:
        this.firstTimestampMs !== null && this.lastTimestampMs !== null
          ? Math.max(0, this.lastTimestampMs - this.firstTimestampMs)
          : 0,
      pressureMin: this.pressureMin,
      pressureMax: this.pressureMax,
      pressureMean: this.sampleCount > 0 ? this.pressureMean : null,
      pressureStdDev:
        this.sampleCount > 0 ? Math.sqrt(this.pressureM2 / this.sampleCount) : null,
      pressureP05Retained: percentile(pressures, 0.05),
      pressureP95Retained: percentile(pressures, 0.95),
      distinctPressureBucketsRetained: pressureBuckets.size,
      tiltXMin: this.tiltXMin,
      tiltXMax: this.tiltXMax,
      tiltYMin: this.tiltYMin,
      tiltYMax: this.tiltYMax,
      medianSampleIntervalMs: percentile(intervals, 0.5),
      p95SampleIntervalMs: percentile(intervals, 0.95),
      maxSampleIntervalMs: this.maxSampleIntervalMs,
      // Snapshots are immutable even when the ring later reuses its storage.
      lastSample: samples.length > 0 ? { ...samples[samples.length - 1] } : null,
    };
  }

  private recordValidSample(
    pressure: number,
    tiltX: number,
    tiltY: number,
    timestampMs: number,
  ): void {
    this.sampleCount += 1;
    if (this.firstTimestampMs === null) this.firstTimestampMs = timestampMs;
    this.lastTimestampMs = timestampMs;

    if (this.previousTimestampMs !== null) {
      const interval = timestampMs - this.previousTimestampMs;
      if (interval < 0) {
        this.nonMonotonicTimestamps += 1;
      } else {
        this.maxSampleIntervalMs =
          this.maxSampleIntervalMs === null
            ? interval
            : Math.max(this.maxSampleIntervalMs, interval);
      }
    }
    this.previousTimestampMs = timestampMs;

    this.pressureMin =
      this.pressureMin === null ? pressure : Math.min(this.pressureMin, pressure);
    this.pressureMax =
      this.pressureMax === null ? pressure : Math.max(this.pressureMax, pressure);

    const delta = pressure - this.pressureMean;
    this.pressureMean += delta / this.sampleCount;
    this.pressureM2 += delta * (pressure - this.pressureMean);

    this.tiltXMin = this.tiltXMin === null ? tiltX : Math.min(this.tiltXMin, tiltX);
    this.tiltXMax = this.tiltXMax === null ? tiltX : Math.max(this.tiltXMax, tiltX);
    this.tiltYMin = this.tiltYMin === null ? tiltY : Math.min(this.tiltYMin, tiltY);
    this.tiltYMax = this.tiltYMax === null ? tiltY : Math.max(this.tiltYMax, tiltY);

    const retainedSample = this.retained[this.nextWriteIndex];
    if (retainedSample) {
      // Reuse bounded ring storage after the first capacity-sized allocation.
      retainedSample.pressure = pressure;
      retainedSample.tiltX = tiltX;
      retainedSample.tiltY = tiltY;
      retainedSample.timestampMs = timestampMs;
    } else {
      this.retained[this.nextWriteIndex] = { pressure, tiltX, tiltY, timestampMs };
    }
    this.nextWriteIndex = (this.nextWriteIndex + 1) % this.capacity;
    if (this.retainedCount < this.capacity) {
      this.retainedCount += 1;
    } else {
      this.droppedSamples += 1;
    }
  }

  private getRetainedSamples(): PenInputDiagnosticSample[] {
    const samples: PenInputDiagnosticSample[] = [];
    const startIndex =
      (this.nextWriteIndex - this.retainedCount + this.capacity) % this.capacity;

    for (let index = 0; index < this.retainedCount; index += 1) {
      const sample = this.retained[(startIndex + index) % this.capacity];
      if (sample) samples.push(sample);
    }
    return samples;
  }

  private resetMeasurements(): void {
    this.nextWriteIndex = 0;
    this.retainedCount = 0;
    this.sampleCount = 0;
    this.droppedSamples = 0;
    this.eventCount = 0;
    this.coalescedSamples = 0;
    this.invalidSamples = 0;
    this.nonMonotonicTimestamps = 0;
    this.firstTimestampMs = null;
    this.lastTimestampMs = null;
    this.previousTimestampMs = null;
    this.pressureMin = null;
    this.pressureMax = null;
    this.pressureMean = 0;
    this.pressureM2 = 0;
    this.tiltXMin = null;
    this.tiltXMax = null;
    this.tiltYMin = null;
    this.tiltYMax = null;
    this.maxSampleIntervalMs = null;
    this.retained.fill(undefined);
  }
}


type PenDiagnosticsListener = (snapshot: PenInputDiagnosticsSnapshot) => void;

/**
 * Observable wrapper that keeps diagnostic refreshes out of the studio root
 * React render tree. The canvas only records batches; subscribers (the inspector
 * tab) receive bounded-rate snapshots while they are mounted.
 */
export class PenInputDiagnosticsController {
  private readonly recorder: PenInputDiagnosticsRecorder;
  private readonly listeners = new Set<PenDiagnosticsListener>();
  private readonly publicationIntervalMs: number;
  private readonly now: () => number;
  private isCapturing = false;
  private lastPublishedAtMs = 0;

  public constructor(
    capacity = DEFAULT_CAPACITY,
    publicationIntervalMs = 100,
    now: () => number = () => performance.now(),
  ) {
    if (!Number.isFinite(publicationIntervalMs) || publicationIntervalMs < 1) {
      throw new RangeError("Pen diagnostics publication interval must be at least 1 ms.");
    }
    this.recorder = new PenInputDiagnosticsRecorder(capacity);
    this.publicationIntervalMs = publicationIntervalMs;
    this.now = now;
  }

  public start(): void {
    this.recorder.start();
    this.isCapturing = true;
    this.lastPublishedAtMs = this.now();
    this.publish();
  }

  public stop(): void {
    this.recorder.stop();
    this.isCapturing = false;
    this.publish();
  }

  public clear(): void {
    this.recorder.clear();
    this.isCapturing = false;
    this.publish();
  }

  public recordBatch(batch: PenInputSampleBatch): void {
    if (!this.isCapturing || batch.pointerType !== "pen" || batch.samples.length === 0) {
      return;
    }

    this.recorder.recordBatch(batch);
    if (this.listeners.size === 0) return;

    const now = this.now();
    if (
      batch.phase === "down" ||
      now - this.lastPublishedAtMs >= this.publicationIntervalMs
    ) {
      this.lastPublishedAtMs = now;
      this.publish();
    }
  }

  public snapshot(): PenInputDiagnosticsSnapshot {
    return this.recorder.snapshot();
  }

  public exportReport(exportedAt?: string): PenInputDiagnosticsReport {
    return exportedAt === undefined
      ? this.recorder.exportReport()
      : this.recorder.exportReport(exportedAt);
  }

  public subscribe(listener: PenDiagnosticsListener): () => void {
    this.listeners.add(listener);
    listener(this.recorder.snapshot());
    return () => {
      this.listeners.delete(listener);
    };
  }

  private publish(): void {
    if (this.listeners.size === 0) return;
    const snapshot = this.recorder.snapshot();
    for (const listener of this.listeners) {
      listener(snapshot);
    }
  }
}
