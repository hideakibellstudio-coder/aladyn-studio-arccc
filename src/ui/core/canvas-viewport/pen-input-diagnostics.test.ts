import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  PenInputDiagnosticsController,
  PenInputDiagnosticsRecorder,
  type PenInputSampleBatch,
} from "./pen-input-diagnostics";

function batch(
  pressureValues: number[],
  timestampStart = 100,
  overrides: Partial<PenInputSampleBatch> = {},
): PenInputSampleBatch {
  return {
    pointerType: "pen",
    pointerId: 7,
    phase: "move",
    coalescedSamples: Math.max(0, pressureValues.length - 1),
    samples: pressureValues.map((pressure, index) => ({
      x: index,
      y: index * 2,
      pressure,
      tiltX: index * 3,
      tiltY: index === 0 ? 0 : -index * 2,
      timestampMs: timestampStart + index * 5,
    })),
    ...overrides,
  };
}

describe("PenInputDiagnosticsRecorder", () => {
  it("records the same coalesced samples sent to the bridge and computes pressure and tilt statistics", () => {
    const recorder = new PenInputDiagnosticsRecorder();
    recorder.start();
    recorder.recordBatch(batch([0.2, 0.4, 0.8], 100, { coalescedSamples: 2 }));

    const snapshot = recorder.snapshot();
    assert.equal(snapshot.sampleCount, 3);
    assert.equal(snapshot.retainedSampleCount, 3);
    assert.equal(snapshot.eventCount, 1);
    assert.equal(snapshot.coalescedSamples, 2);
    assert.equal(snapshot.pressureMin, 0.2);
    assert.equal(snapshot.pressureMax, 0.8);
    assert.ok(Math.abs((snapshot.pressureMean ?? 0) - (1.4 / 3)) < 1e-12);
    assert.ok((snapshot.pressureStdDev ?? 0) > 0);
    assert.equal(snapshot.tiltXMin, 0);
    assert.equal(snapshot.tiltXMax, 6);
    assert.equal(snapshot.tiltYMin, -4);
    assert.equal(snapshot.tiltYMax, 0);
    assert.equal(snapshot.captureDurationMs, 10);
    assert.equal(snapshot.medianSampleIntervalMs, 5);
    assert.equal(snapshot.p95SampleIntervalMs, 5);
    assert.equal(snapshot.maxSampleIntervalMs, 5);
    assert.deepEqual(snapshot.lastSample, {
      pressure: 0.8,
      tiltX: 6,
      tiltY: -4,
      timestampMs: 110,
    });
  });

  it("ignores non-pen input and samples outside an active capture", () => {
    const recorder = new PenInputDiagnosticsRecorder();
    recorder.recordBatch(batch([0.3]));
    recorder.start();
    recorder.recordBatch(batch([0.7], 120, { pointerType: "mouse" }));

    const snapshot = recorder.snapshot();
    assert.equal(snapshot.sampleCount, 0);
    assert.equal(snapshot.eventCount, 0);
    assert.equal(snapshot.pressureMean, null);
    assert.equal(snapshot.lastSample, null);
  });

  it("keeps a bounded recent window while total counters and pressure mean cover the full capture", () => {
    const recorder = new PenInputDiagnosticsRecorder(3);
    recorder.start();
    for (let index = 1; index <= 5; index += 1) {
      recorder.recordBatch(batch([index / 10], index * 10, { coalescedSamples: 0 }));
    }

    const snapshot = recorder.snapshot();
    assert.equal(snapshot.sampleCount, 5);
    assert.equal(snapshot.retainedSampleCount, 3);
    assert.equal(snapshot.droppedSamples, 2);
    assert.equal(snapshot.eventCount, 5);
    assert.equal(snapshot.pressureMin, 0.1);
    assert.equal(snapshot.pressureMax, 0.5);
    assert.equal(snapshot.pressureMean, 0.3);
    assert.ok(Math.abs((snapshot.pressureP05Retained ?? 0) - 0.31) < 1e-12);
    assert.ok(Math.abs((snapshot.pressureP95Retained ?? 0) - 0.49) < 1e-12);
    assert.equal(snapshot.distinctPressureBucketsRetained, 3);
  });

  it("counts malformed values and non-monotonic timestamps without poisoning the distribution", () => {
    const recorder = new PenInputDiagnosticsRecorder();
    recorder.start();
    recorder.recordBatch(batch([0.25, 0.5], 100));
    recorder.recordBatch(batch([0.75], 90));
    recorder.recordBatch(batch([Number.NaN, 1.5, -0.2], 110));

    const snapshot = recorder.snapshot();
    assert.equal(snapshot.sampleCount, 5);
    assert.equal(snapshot.invalidSamples, 1);
    assert.equal(snapshot.nonMonotonicTimestamps, 1);
    assert.equal(snapshot.pressureMin, 0);
    assert.equal(snapshot.pressureMax, 1);
    assert.equal(snapshot.captureDurationMs, 20);
    assert.equal(snapshot.lastSample?.pressure, 0);
  });

  it("stops recording, restarts with a clean run, and clears deterministically", () => {
    const recorder = new PenInputDiagnosticsRecorder();
    recorder.start();
    recorder.recordBatch(batch([0.2]));
    recorder.stop();
    recorder.recordBatch(batch([0.9], 200));
    assert.equal(recorder.snapshot().sampleCount, 1);
    assert.equal(recorder.snapshot().isCapturing, false);

    recorder.start();
    assert.equal(recorder.snapshot().sampleCount, 0);
    recorder.recordBatch(batch([0.8], 300));
    recorder.clear();

    const cleared = recorder.snapshot();
    assert.equal(cleared.sampleCount, 0);
    assert.equal(cleared.eventCount, 0);
    assert.equal(cleared.isCapturing, false);
    assert.equal(cleared.lastSample, null);
  });

  it("keeps published snapshots immutable when the bounded ring wraps", () => {
    const recorder = new PenInputDiagnosticsRecorder(2);
    recorder.start();
    recorder.recordBatch(batch([0.1, 0.2], 100));

    const published = recorder.snapshot();
    assert.equal(published.lastSample?.pressure, 0.2);

    recorder.recordBatch(batch([0.3, 0.4], 110));
    assert.equal(published.lastSample?.pressure, 0.2);
    assert.equal(recorder.snapshot().lastSample?.pressure, 0.4);
  });

  it("exports a versioned report with the retained raw sample window", () => {
    const recorder = new PenInputDiagnosticsRecorder(3);
    recorder.start();
    recorder.recordBatch(batch([0.1, 0.2, 0.3, 0.4], 100));

    const report = recorder.exportReport("2026-11-23T12:00:00.000Z");
    assert.equal(report.schemaVersion, "aladyn.pen-input-diagnostics/v1");
    assert.equal(report.exportedAt, "2026-11-23T12:00:00.000Z");
    assert.equal(report.capacity, 3);
    assert.equal(report.summary.sampleCount, 4);
    assert.equal(report.summary.droppedSamples, 1);
    assert.deepEqual(report.samples.map((sample) => sample.pressure), [0.2, 0.3, 0.4]);

    recorder.recordBatch(batch([0.9], 150));
    assert.deepEqual(report.samples.map((sample) => sample.pressure), [0.2, 0.3, 0.4]);
  });

  it("publishes bounded-rate snapshots only to active diagnostic subscribers", () => {
    let now = 0;
    const controller = new PenInputDiagnosticsController(8, 100, () => now);
    const publishedCounts: number[] = [];
    const unsubscribe = controller.subscribe((snapshot) => {
      publishedCounts.push(snapshot.sampleCount);
    });

    controller.start();
    controller.recordBatch(batch([0.1], 100, { phase: "down", coalescedSamples: 0 }));
    now = 40;
    controller.recordBatch(batch([0.2], 105));
    now = 100;
    controller.recordBatch(batch([0.3], 110));

    assert.deepEqual(publishedCounts, [0, 0, 1, 3]);
    unsubscribe();
    now = 200;
    controller.recordBatch(batch([0.4], 115));
    assert.deepEqual(publishedCounts, [0, 0, 1, 3]);
    assert.equal(controller.snapshot().sampleCount, 4);
  });

  it("retains samples even before the inspector subscribes and stops accepting input after stop", () => {
    let now = 0;
    const controller = new PenInputDiagnosticsController(8, 100, () => now);
    controller.start();
    controller.recordBatch(batch([0.4, 0.6], 100));
    controller.stop();
    controller.recordBatch(batch([0.9], 110));

    let observedSamples = -1;
    const unsubscribe = controller.subscribe((snapshot) => {
      observedSamples = snapshot.sampleCount;
    });
    assert.equal(observedSamples, 2);
    unsubscribe();
  });

  it("rejects capacities that cannot form a useful recent window", () => {
    assert.throws(() => new PenInputDiagnosticsRecorder(1), RangeError);
    assert.throws(() => new PenInputDiagnosticsRecorder(1.5), RangeError);
    assert.throws(() => new PenInputDiagnosticsController(8, 0), RangeError);
    assert.throws(() => new PenInputDiagnosticsController(8, Number.NaN), RangeError);
  });
});
