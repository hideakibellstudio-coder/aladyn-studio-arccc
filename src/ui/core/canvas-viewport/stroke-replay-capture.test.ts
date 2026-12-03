import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { NativePointerDeliveryEvent } from "../../../bridge/boundary/contracts/pointer-delivery";
import type { PointerSample } from "../../infrastructure/bridge-client";
import type { PointerInputEvent } from "./pointer-input";
import {
  StrokeReplayCaptureController,
  serializeStrokeReplayPointerEvent,
  type StrokeReplayCaptureMetadata,
} from "./stroke-replay-capture";

function pointer(overrides: Partial<PointerInputEvent> = {}): PointerInputEvent {
  return {
    pointerId: 9,
    pointerType: "pen",
    clientX: 10,
    clientY: 20,
    pageX: 10,
    pageY: 20,
    screenX: 10,
    screenY: 20,
    isPrimary: true,
    button: 0,
    buttons: 1,
    pressure: 0.5,
    tiltX: 12,
    tiltY: -8,
    twist: 0,
    tangentialPressure: 0,
    width: 1,
    height: 1,
    timeStamp: 100,
    isTrusted: true,
    ...overrides,
  };
}

function sample(overrides: Partial<PointerSample> = {}): PointerSample {
  return {
    x: 10,
    y: 20,
    pressure: 0.5,
    tiltX: 12,
    tiltY: -8,
    timestampMs: 100,
    ...overrides,
  };
}

function metadata(documentBaseJson = "{}"): StrokeReplayCaptureMetadata {
  return {
    documentBaseJson,
    environment: {
      capturedAt: "2026-12-03T20:00:00.000Z",
      performanceTimeOrigin: 1000,
      armedAtMonotonicMs: 25,
      userAgent: "test",
      platform: "test",
      language: "pt-BR",
      viewport: {
        rect: { left: 0, top: 0, width: 800, height: 600 },
        cssSize: { width: 800, height: 600 },
        devicePixelRatio: 1,
        transform: { zoom: 1, panX: 0, panY: 0, rotationDeg: 0, flipX: false },
      },
      document: {
        name: "test",
        width: 1024,
        height: 768,
        dpi: 300,
        documentBaseFormat: "application/vnd.aladyn.lumen+json",
        documentBaseByteLength: new TextEncoder().encode(documentBaseJson).byteLength,
        documentBaseSha256: "0".repeat(64),
      },
      engine: {
        bridgeContractVersion: "1.3.0",
        undoCount: 4,
        redoCount: 0,
        applicationVersion: "2.2.0",
        applicationCommit: null,
        activePresetId: "oil-test",
        activePreset: { id: "oil-test" },
        pressureCalibration: { floor: 0, ceiling: 1, gamma: 1 },
        activeColor: { r: 0, g: 0, b: 0, a: 255 },
        symmetryMode: "none",
        selectionRect: null,
        selectionInverted: false,
        activeLayer: { uid: 1, alphaLock: false },
      },
      windowsPenInventory: null,
      windowsPenInventoryQueryError: null,
      activeDeviceAssociation: {
        status: "unknown",
        pointerIdScope: "webview-local",
      },
    },
  };
}

function deliverySubmitted(requestId: string, sequence: number): NativePointerDeliveryEvent {
  return {
    stage: "submitted",
    requestId,
    sessionId: "session-test",
    sequence,
    pointerOperationCount: 1,
    pointerSampleCount: 1,
    firstSampleTimestampMs: sequence * 10,
    lastSampleTimestampMs: sequence * 10,
    submittedAtMonotonicMs: sequence * 10,
  };
}

function deliveryAcknowledged(requestId: string, sequence: number): NativePointerDeliveryEvent {
  return {
    stage: "acknowledged",
    requestId,
    sessionId: "session-test",
    sequence,
    pointerOperationCount: 1,
    pointerSampleCount: 1,
    firstSampleTimestampMs: sequence * 10,
    lastSampleTimestampMs: sequence * 10,
    submittedAtMonotonicMs: sequence * 10,
    completedAtMonotonicMs: sequence * 10 + 2,
    roundTripMs: 2,
    acknowledgedSequence: sequence,
    stateRevision: sequence + 1,
    renderRevision: sequence + 1,
  };
}

describe("StrokeReplayCaptureController", () => {
  it("ignores non-pen input while armed and captures a complete ordered pen stroke", () => {
    let now = 10;
    const controller = new StrokeReplayCaptureController(() => now++);
    controller.arm(metadata());

    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 4,
      rawEvent: pointer({ pointerId: 4, pointerType: "mouse" }),
      sample: sample(),
    });
    assert.equal(controller.snapshot().state, "armed");

    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer(),
      sample: sample(),
    });
    controller.recordCommand({
      kind: "pointer_move_batch",
      pointerId: 9,
      rawEvents: [pointer({ clientX: 11, timeStamp: 104 })],
      eventSources: ["coalesced"],
      eventSampleIndices: [0],
      samples: [sample({ x: 11, timestampMs: 104 })],
    });
    controller.recordCommand({
      kind: "tick_stroke_catchup",
      currentTimeMs: 125,
    });
    controller.recordCommand({
      kind: "pointer_up",
      strokePointerId: 9,
      triggerPointerId: 9,
      reason: "pointerup",
      rawEvent: pointer({ buttons: 0, pressure: 0, timeStamp: 130 }),
      eventKind: "pointerup",
    });

    const snapshot = controller.snapshot();
    assert.equal(snapshot.state, "complete");
    assert.equal(snapshot.commandCount, 4);
    assert.equal(snapshot.rawPointerEventCount, 3);
    assert.equal(snapshot.mappedPointerSampleCount, 2);
    assert.equal(snapshot.catchupTickCount, 1);
    assert.equal(snapshot.termination, "pointerup");

    const report = controller.exportReport("2026-12-03T20:01:00.000Z");
    assert.equal(report.schemaVersion, "aladyn.stroke-replay/v1");
    assert.deepEqual(report.commands.map((command) => command.sequence), [0, 1, 2, 3]);
    assert.deepEqual(report.commands.map((command) => command.kind), [
      "pointer_down",
      "pointer_move_batch",
      "tick_stroke_catchup",
      "pointer_up",
    ]);
    const move = report.commands[1];
    assert.equal(move.kind, "pointer_move_batch");
    if (move.kind === "pointer_move_batch") {
      assert.deepEqual(move.samples, [sample({ x: 11, timestampMs: 104 })]);
      assert.deepEqual(move.deferRecomposite, [false]);
      assert.equal(move.rawEvents[0].source, "coalesced");
      assert.equal(move.rawEvents[0].clientX, 11);
    }
    const tick = report.commands[2];
    assert.equal(tick.kind, "tick_stroke_catchup");
    if (tick.kind === "tick_stroke_catchup") assert.equal(tick.currentTimeMs, 125);
    assert.equal(report.documentBase.content, "{}");
    assert.match(report.environment.document.documentBaseSha256, /^[0-9a-f]{64}$/);
  });

  it("rate-limits snapshot publication while preserving immediate lifecycle transitions", () => {
    let now = 0;
    const controller = new StrokeReplayCaptureController(() => now);
    let publications = 0;
    controller.subscribe(() => { publications += 1; });
    controller.arm(metadata());
    const afterArm = publications;

    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer(),
      sample: sample(),
    });
    const afterDown = publications;
    assert.ok(afterDown > afterArm);

    controller.recordCommand({
      kind: "pointer_move_batch",
      pointerId: 9,
      rawEvents: [pointer({ clientX: 11, timeStamp: 110 })],
      eventSources: ["coalesced"],
      eventSampleIndices: [0],
      samples: [sample({ x: 11, timestampMs: 110 })],
    });
    controller.recordCommand({
      kind: "pointer_move_batch",
      pointerId: 9,
      rawEvents: [pointer({ clientX: 12, timeStamp: 120 })],
      eventSources: ["coalesced"],
      eventSampleIndices: [0],
      samples: [sample({ x: 12, timestampMs: 120 })],
    });
    assert.equal(publications, afterDown);

    now = 101;
    controller.recordCommand({
      kind: "pointer_move_batch",
      pointerId: 9,
      rawEvents: [pointer({ clientX: 13, timeStamp: 130 })],
      eventSources: ["coalesced"],
      eventSampleIndices: [0],
      samples: [sample({ x: 13, timestampMs: 130 })],
    });
    assert.ok(publications > afterDown);

    const beforeTerminal = publications;
    controller.recordCommand({
      kind: "pointer_up",
      strokePointerId: 9,
      triggerPointerId: 9,
      reason: "pointerup",
      rawEvent: pointer({ buttons: 0, pressure: 0, timeStamp: 140 }),
      eventKind: "pointerup",
    });
    assert.ok(publications > beforeTerminal);
  });

  it("stores raw-only parent events without inventing an additional mapped sample", () => {
    const controller = new StrokeReplayCaptureController(() => 20);
    controller.arm(metadata());
    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer(),
      sample: sample(),
    });
    controller.recordCommand({
      kind: "pointer_move_batch",
      pointerId: 9,
      rawEvents: [
        pointer({ clientX: 11, pressure: 0.6, timeStamp: 110, buttons: 1 }),
        pointer({ clientX: 11, pressure: 0.6, timeStamp: 110, buttons: 2, twist: 45 }),
      ],
      eventSources: ["coalesced", "dispatched"],
      eventSampleIndices: [0, null],
      samples: [sample({ x: 11, pressure: 0.6, timestampMs: 110 })],
    });
    controller.recordCommand({
      kind: "pointer_up",
      strokePointerId: 9,
      triggerPointerId: 9,
      reason: "pointerup",
      rawEvent: pointer({ buttons: 0, pressure: 0, timeStamp: 120 }),
      eventKind: "pointerup",
    });

    const report = controller.exportReport();
    const move = report.commands[1];
    assert.equal(move.kind, "pointer_move_batch");
    if (move.kind === "pointer_move_batch") {
      assert.equal(move.rawEvents.length, 2);
      assert.deepEqual(move.rawEvents.map((raw) => raw.mappedSampleIndex), [0, null]);
      assert.equal(move.samples.length, 1);
      assert.equal(move.rawEvents[1].buttons, 2);
      assert.equal(move.rawEvents[1].twist, 45);
    }
    assert.equal(report.counts.rawPointerEvents, 4);
    assert.equal(report.counts.mappedPointerSamples, 2);
  });

  it("keeps late physical pointer-up observation separate after implicit engine termination", () => {
    const controller = new StrokeReplayCaptureController(() => 50);
    controller.arm(metadata());
    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer(),
      sample: sample(),
    });
    controller.recordCommand({
      kind: "pointer_up",
      strokePointerId: 9,
      triggerPointerId: 9,
      reason: "implicit_contact_release",
      rawEvent: pointer({ buttons: 0, pressure: 0, timeStamp: 120 }),
      eventKind: "pointermove",
    });
    controller.recordCommand({
      kind: "pointer_event_observed",
      pointerId: 9,
      rawEvent: pointer({ buttons: 0, pressure: 0, timeStamp: 122 }),
      eventKind: "pointerup",
    });

    const report = controller.exportReport();
    assert.equal(report.commands[1].kind, "pointer_up");
    assert.equal(report.commands[2].kind, "pointer_event_observed");
    const observed = report.commands[2];
    if (observed.kind === "pointer_event_observed") {
      assert.equal(observed.rawEvent.eventKind, "pointerup");
      assert.equal(observed.rawEvent.timeStamp, 122);
    }
    assert.equal(report.termination, "pointerup");
  });

  it("records cancellation as a terminal command distinct from pointer-up", () => {
    const controller = new StrokeReplayCaptureController(() => 50);
    controller.arm(metadata());
    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer(),
      sample: sample(),
    });
    controller.recordCommand({
      kind: "pointer_cancel",
      strokePointerId: 9,
      triggerPointerId: 12,
      reason: "multi_touch_preemption",
      rawEvent: pointer({
        pointerId: 12,
        pointerType: "touch",
        pressure: 0.65,
        timeStamp: 120,
      }),
      eventKind: "pointerdown",
    });

    const report = controller.exportReport();
    assert.equal(report.termination, "pointercancel");
    const terminal = report.commands[1];
    assert.equal(terminal.kind, "pointer_cancel");
    if (terminal.kind === "pointer_cancel") {
      assert.equal(terminal.reason, "multi_touch_preemption");
      assert.equal(terminal.triggerPointerId, 12);
      assert.equal(terminal.rawEvent.pointerType, "touch");
      assert.equal(terminal.rawEvent.eventKind, "pointerdown");
    }
  });

  it("closes late-terminal observation when the next stroke begins", () => {
    const controller = new StrokeReplayCaptureController(() => 30);
    controller.arm(metadata());
    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer(),
      sample: sample(),
    });
    controller.recordCommand({
      kind: "pointer_up",
      strokePointerId: 9,
      triggerPointerId: 9,
      reason: "pointerup",
      rawEvent: pointer({ buttons: 0, pressure: 0, timeStamp: 110 }),
      eventKind: "pointerup",
    });
    controller.recordCommand({
      kind: "pointer_event_observed",
      pointerId: 9,
      rawEvent: pointer({ buttons: 0, pressure: 0, timeStamp: 112 }),
      eventKind: "lostpointercapture",
    });
    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer({ timeStamp: 200 }),
      sample: sample({ timestampMs: 200 }),
    });
    controller.recordCommand({
      kind: "pointer_event_observed",
      pointerId: 9,
      rawEvent: pointer({ buttons: 0, pressure: 0, timeStamp: 210 }),
      eventKind: "pointerup",
    });

    const report = controller.exportReport();
    assert.equal(report.commands.length, 3);
    assert.equal(report.commands[2].kind, "pointer_event_observed");
    if (report.commands[2].kind === "pointer_event_observed") {
      assert.equal(report.commands[2].rawEvent.eventKind, "lostpointercapture");
    }
  });

  it("retains the physical pointer-cancel observation after multi-touch preemption", () => {
    const controller = new StrokeReplayCaptureController(() => 30);
    controller.arm(metadata());
    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer(),
      sample: sample(),
    });
    controller.recordCommand({
      kind: "pointer_cancel",
      strokePointerId: 9,
      triggerPointerId: 12,
      reason: "multi_touch_preemption",
      rawEvent: pointer({ pointerId: 12, pointerType: "touch", timeStamp: 110 }),
      eventKind: "pointerdown",
    });
    controller.recordCommand({
      kind: "pointer_event_observed",
      pointerId: 9,
      rawEvent: pointer({ buttons: 0, pressure: 0, timeStamp: 115 }),
      eventKind: "pointercancel",
    });

    const report = controller.exportReport();
    assert.equal(report.termination, "pointercancel");
    const lateEvent = report.commands[2];
    assert.equal(lateEvent.kind, "pointer_event_observed");
    if (lateEvent.kind === "pointer_event_observed") {
      assert.equal(lateEvent.rawEvent.eventKind, "pointercancel");
      assert.equal(lateEvent.rawEvent.pointerId, 9);
    }
  });

  it("refuses export when a stroke is incomplete or manually interrupted", () => {
    const controller = new StrokeReplayCaptureController(() => 10);
    controller.arm(metadata());
    assert.throws(() => controller.exportReport(), /complete/);
    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer(),
      sample: sample(),
    });
    controller.abort("developer closed the capture before pointer-up");
    assert.equal(controller.snapshot().state, "invalid");
    assert.throws(() => controller.exportReport(), /complete/);
  });

  it("marks an overflow invalid instead of silently dropping raw events", () => {
    const controller = new StrokeReplayCaptureController(() => 10, {
      maxRawPointerEvents: 1,
    });
    controller.arm(metadata());
    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer(),
      sample: sample(),
    });
    controller.recordCommand({
      kind: "pointer_move_batch",
      pointerId: 9,
      rawEvents: [pointer({ timeStamp: 110 })],
      eventSources: ["dispatched"],
      eventSampleIndices: [0],
      samples: [sample({ timestampMs: 110 })],
    });
    assert.equal(controller.snapshot().state, "invalid");
    assert.match(controller.snapshot().invalidReason ?? "", /lossless/i);
    assert.throws(() => controller.exportReport(), /complete/);
  });

  it("correlates only requests submitted during the stroke and waits for late ACKs", () => {
    const controller = new StrokeReplayCaptureController(() => 10);
    controller.arm(metadata());

    // A prior unrelated completion while merely armed must not enter the archive.
    controller.recordDelivery(deliveryAcknowledged("old-request", 2));
    assert.equal(controller.snapshot().deliveryEventCount, 0);

    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer(),
      sample: sample(),
    });
    controller.recordDelivery(deliverySubmitted("stroke-request-1", 3));
    assert.equal(controller.snapshot().pendingDeliveryCount, 1);

    controller.recordCommand({
      kind: "pointer_up",
      strokePointerId: 9,
      triggerPointerId: 9,
      reason: "pointerup",
      rawEvent: pointer({ buttons: 0, pressure: 0, timeStamp: 110 }),
      eventKind: "pointerup",
    });
    assert.equal(controller.snapshot().state, "complete");
    assert.equal(controller.snapshot().pendingDeliveryCount, 1);
    assert.throws(() => controller.exportReport(), /acknowledgements are still pending/);

    // A late completion is accepted after pointer-up but only for its requestId.
    controller.recordDelivery(deliveryAcknowledged("unrelated", 4));
    assert.equal(controller.snapshot().pendingDeliveryCount, 1);
    controller.recordDelivery(deliveryAcknowledged("stroke-request-1", 3));
    assert.equal(controller.snapshot().pendingDeliveryCount, 0);

    const report = controller.exportReport();
    assert.deepEqual(report.deliveryEvents.map((event) => event.stage), [
      "submitted",
      "acknowledged",
    ]);
    assert.deepEqual(report.deliveryEvents.map((event) => event.requestId), [
      "stroke-request-1",
      "stroke-request-1",
    ]);
  });

  it("does not leak a prior capture request completion after the capture is cleared", () => {
    const controller = new StrokeReplayCaptureController(() => 10);
    controller.arm(metadata());
    controller.recordCommand({
      kind: "pointer_down",
      pointerId: 9,
      rawEvent: pointer(),
      sample: sample(),
    });
    controller.recordDelivery(deliverySubmitted("capture-one-request", 5));
    controller.clear();

    controller.arm(metadata());
    controller.recordDelivery(deliveryAcknowledged("capture-one-request", 5));
    assert.equal(controller.snapshot().deliveryEventCount, 0);
    assert.equal(controller.snapshot().pendingDeliveryCount, 0);
  });

  it("rejects a malformed document-base SHA-256 fingerprint", () => {
    const controller = new StrokeReplayCaptureController(() => 10);
    const invalid = metadata();
    assert.throws(() => controller.arm({
      ...invalid,
      environment: {
        ...invalid.environment,
        document: {
          ...invalid.environment.document,
          documentBaseSha256: "not-a-hash",
        },
      },
    }), /SHA-256/);
    assert.equal(controller.snapshot().state, "idle");
  });

  it("rejects an oversized base document before arming", () => {
    const controller = new StrokeReplayCaptureController(() => 10, {
      maxDocumentBaseBytes: 3,
    });
    assert.throws(() => controller.arm(metadata("1234")), /capture limit/);
    assert.equal(controller.snapshot().state, "idle");
  });

  it("keeps absent and non-finite raw event fields distinguishable", () => {
    const raw = serializeStrokeReplayPointerEvent(
      pointer({
        clientX: Number.NaN,
        pageX: undefined,
        altitudeAngle: Number.POSITIVE_INFINITY,
      }),
      "pointermove",
      "dispatched",
      0,
    );
    assert.equal(raw.clientX, null);
    assert.equal(raw.pageX, null);
    assert.equal(raw.altitudeAngle, null);
    assert.ok(raw.nonFiniteFields.includes("clientX"));
    assert.ok(raw.nonFiniteFields.includes("altitudeAngle"));
    assert.ok(raw.missingFields.includes("pageX"));
    assert.equal(raw.pressure, 0.5);
    const missingPointerType = serializeStrokeReplayPointerEvent(
      pointer({ pointerType: undefined }),
      "pointermove",
      "dispatched",
      1,
    );
    assert.ok(missingPointerType.missingFields.includes("pointerType"));
  });
});
