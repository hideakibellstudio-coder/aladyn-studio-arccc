import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  PenInputDiagnosticsController,
  PenInputDiagnosticsRecorder,
  type PenInputSampleBatch,
} from "./pen-input-diagnostics";
import type { NativePointerDeliveryEvent } from "../../../bridge/boundary/contracts/pointer-delivery";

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
    assert.equal(report.schemaVersion, "aladyn.pen-input-diagnostics/v2");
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

  it("correlates submitted native pointer frames with ACKs and keeps uncertain commits separate", () => {
    const recorder = new PenInputDiagnosticsRecorder(4);
    recorder.start();

    const firstSubmission: NativePointerDeliveryEvent = {
      stage: "submitted",
      requestId: "session-a:41",
      sessionId: "session-a",
      sequence: 41,
      pointerOperationCount: 1,
      pointerSampleCount: 2,
      firstSampleTimestampMs: 100,
      lastSampleTimestampMs: 104,
      submittedAtMonotonicMs: 10,
    };
    assert.equal(recorder.recordDelivery(firstSubmission), true);
    assert.deepEqual(recorder.snapshot().delivery, {
      pointerSamplesSubmitted: 2,
      pointerSamplesAcknowledged: 0,
      pointerSamplesUnconfirmed: 0,
      pointerSamplesInFlight: 2,
      pointerRequestsSubmitted: 1,
      pointerRequestsAcknowledged: 0,
      pointerRequestsUnconfirmed: 0,
      pointerRequestsInFlight: 1,
      lastAcknowledgedSequence: null,
      medianAckRoundTripMs: null,
      p95AckRoundTripMs: null,
      maxAckRoundTripMs: null,
      retainedAckRequestCount: 0,
    });

    const firstAck: NativePointerDeliveryEvent = {
      ...firstSubmission,
      stage: "acknowledged",
      completedAtMonotonicMs: 14,
      roundTripMs: 4,
      acknowledgedSequence: 41,
      stateRevision: 12,
      renderRevision: 9,
    };
    assert.equal(recorder.recordDelivery(firstAck), true);
    assert.equal(recorder.snapshot().delivery.pointerSamplesAcknowledged, 2);
    assert.equal(recorder.snapshot().delivery.pointerSamplesInFlight, 0);
    assert.equal(recorder.snapshot().delivery.medianAckRoundTripMs, 4);
    assert.equal(recorder.snapshot().delivery.lastAcknowledgedSequence, 41);

    const secondSubmission: NativePointerDeliveryEvent = {
      stage: "submitted",
      requestId: "session-a:42",
      sessionId: "session-a",
      sequence: 42,
      pointerOperationCount: 1,
      pointerSampleCount: 1,
      firstSampleTimestampMs: 105,
      lastSampleTimestampMs: 105,
      submittedAtMonotonicMs: 20,
    };
    assert.equal(recorder.recordDelivery(secondSubmission), true);
    recorder.stop();

    const uncertainCommit: NativePointerDeliveryEvent = {
      ...secondSubmission,
      stage: "unconfirmed",
      completedAtMonotonicMs: 28,
      roundTripMs: 8,
      acknowledgedSequence: null,
      stateRevision: null,
      renderRevision: null,
    };
    assert.equal(recorder.recordDelivery(uncertainCommit), true);
    assert.equal(recorder.recordDelivery({
      ...secondSubmission,
      requestId: "session-a:43",
      sequence: 43,
    }), false);

    const final = recorder.snapshot().delivery;
    assert.equal(final.pointerSamplesSubmitted, 3);
    assert.equal(final.pointerSamplesAcknowledged, 2);
    assert.equal(final.pointerSamplesUnconfirmed, 1);
    assert.equal(final.pointerRequestsUnconfirmed, 1);
    assert.equal(final.pointerRequestsInFlight, 0);
    assert.equal(final.maxAckRoundTripMs, 4);

    const report = recorder.exportReport("2026-11-24T12:00:00.000Z");
    assert.equal(report.schemaVersion, "aladyn.pen-input-diagnostics/v2");
    assert.deepEqual(report.deliveryEvents.map((event) => ({
      sequence: event.sequence,
      outcome: event.outcome,
      roundTripMs: event.roundTripMs,
    })), [
      { sequence: 41, outcome: "acknowledged", roundTripMs: 4 },
      { sequence: 42, outcome: "unconfirmed", roundTripMs: 8 },
    ]);
  });

  it("retains in-flight native frames after capture stops until their ACK or uncertainty arrives", () => {
    let now = 0;
    const controller = new PenInputDiagnosticsController(8, 100, () => now);
    controller.start();
    const submission: NativePointerDeliveryEvent = {
      stage: "submitted",
      requestId: "session-b:9",
      sessionId: "session-b",
      sequence: 9,
      pointerOperationCount: 1,
      pointerSampleCount: 5,
      firstSampleTimestampMs: 1,
      lastSampleTimestampMs: 8,
      submittedAtMonotonicMs: 50,
    };
    controller.recordDelivery(submission);
    controller.stop();

    assert.equal(controller.snapshot().delivery.pointerSamplesInFlight, 5);
    now = 150;
    controller.recordDelivery({
      ...submission,
      stage: "acknowledged",
      completedAtMonotonicMs: 58,
      roundTripMs: 8,
      acknowledgedSequence: 9,
      stateRevision: 10,
      renderRevision: 8,
    });
    assert.equal(controller.snapshot().delivery.pointerSamplesAcknowledged, 5);
    assert.equal(controller.snapshot().delivery.pointerRequestsInFlight, 0);
  });

  it("immediately publishes late ACKs after capture stops, without waiting for the active-capture throttle", () => {
    let now = 0;
    const controller = new PenInputDiagnosticsController(8, 100, () => now);
    const observed: number[] = [];
    controller.subscribe((snapshot) => {
      observed.push(snapshot.delivery.pointerSamplesAcknowledged);
    });

    controller.start();
    const submission: NativePointerDeliveryEvent = {
      stage: "submitted",
      requestId: "session-c:12",
      sessionId: "session-c",
      sequence: 12,
      pointerOperationCount: 1,
      pointerSampleCount: 3,
      firstSampleTimestampMs: 1,
      lastSampleTimestampMs: 5,
      submittedAtMonotonicMs: 10,
    };
    controller.recordDelivery(submission);
    controller.stop();

    now = 12;
    controller.recordDelivery({
      ...submission,
      stage: "acknowledged",
      completedAtMonotonicMs: 12,
      roundTripMs: 2,
      acknowledgedSequence: 12,
      stateRevision: 13,
      renderRevision: 10,
    });

    assert.deepEqual(observed, [0, 0, 0, 3]);
  });

  it("rejects capacities that cannot form a useful recent window", () => {
    assert.throws(() => new PenInputDiagnosticsRecorder(1), RangeError);
    assert.throws(() => new PenInputDiagnosticsRecorder(1.5), RangeError);
    assert.throws(() => new PenInputDiagnosticsController(8, 0), RangeError);
    assert.throws(() => new PenInputDiagnosticsController(8, Number.NaN), RangeError);
  });
});
