import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { NativeEngineSessionClient, type NativeSessionTransport } from "./native-session-client";
import { NativeStudioBridgeAdapter } from "./native-studio-bridge-adapter";
import { BezierLutCurve } from "../engine";
import type { ColorRGBA } from "../engine";
import type { NativeSessionRequest } from "./boundary/contracts/native-session";
import type { NativePointerDeliveryEvent } from "./boundary/contracts/pointer-delivery";
import {
  NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES,
  NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
  NativeSessionFrameFlag,
} from "./boundary/contracts/native-session";

const SESSION_ID = "native-adapter-test-session";
const WIDTH = 2;
const HEIGHT = 2;
const TEST_PRESETS = [
  { id: "g-pen-ink", isEraser: false },
  { id: "precision-eraser", isEraser: true },
] as const;

function encodeFrame(
  sequence: number,
  stateRevision: number,
  documentGeneration: number,
  activeStrokeTipPos: { x: number; y: number } | null,
  activeColor: ColorRGBA = { r: 0, g: 0, b: 0, a: 255 },
  activePresetId = "g-pen-ink",
): Uint8Array {
  const snapshot = new TextEncoder().encode(JSON.stringify({
    contractVersion: "1.3.0",
    protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
    sessionId: SESSION_ID,
    stateRevision,
    renderRevision: stateRevision,
    documentGeneration,
    hasOpenDocument: false,
    documentName: "",
    dpi: 300,
    canvasWidth: WIDTH,
    canvasHeight: HEIGHT,
    activePresetId,
    activePreset: TEST_PRESETS.find((preset) => preset.id === activePresetId) ?? TEST_PRESETS[0],
    presets: TEST_PRESETS,
    textures: [],
    activeColor,
    secondaryColor: { r: 255, g: 255, b: 255, a: 255 },
    activeHsv: { h: 0, s: 0, v: 0 },
    gamutWarning: false,
    colorSpace: "SRGB_ENCODED",
    iccProfile: "sRGB IEC61966-2.1",
    symmetryMode: "NONE",
    layers: [],
    activeStrokeTipPos,
    activeLayerUid: 0,
    paperColor: { r: 255, g: 255, b: 255, a: 255 },
    paperVisible: true,
    paperTextureId: "none",
    paperTextureStrength: 0,
    canUndo: false,
    canRedo: false,
    undoCount: 0,
    redoCount: 0,
    selectionRect: null,
    selectionInverted: false,
    activeTiles: [],
    pressureCalibration: { floor: 0, ceiling: 1, gamma: 1 },
    telemetry: {
      totalStrokes: 0,
      totalDabs: 0,
      lastStrokeMs: 0,
      avgMsPerDab: 0,
      lastCompositingMs: 0,
      cowDetachments: 0,
      activeTilesCount: 0,
      allocatedMemoryKiB: 0,
      canvasPixelHash: "00000000",
    },
  }));

  const pixels = new Uint8Array(WIDTH * HEIGHT * 4);
  const result = new Uint8Array(NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES + snapshot.length + pixels.length);
  result.set(new TextEncoder().encode("A4FR"));
  const view = new DataView(result.buffer);
  view.setUint16(4, NATIVE_ENGINE_SESSION_PROTOCOL_VERSION, true);
  view.setUint16(6,
    NativeSessionFrameFlag.HasSnapshot |
    NativeSessionFrameFlag.HasPixelPayload |
    NativeSessionFrameFlag.FullCanvas,
    true,
  );
  view.setBigUint64(8, BigInt(sequence), true);
  view.setBigUint64(16, BigInt(stateRevision), true);
  view.setBigUint64(24, BigInt(stateRevision), true);
  view.setUint32(32, 0, true);
  view.setUint32(36, 0, true);
  view.setUint32(40, WIDTH, true);
  view.setUint32(44, HEIGHT, true);
  view.setUint32(48, WIDTH, true);
  view.setUint32(52, HEIGHT, true);
  view.setUint32(56, snapshot.length, true);
  view.setUint32(60, pixels.length, true);
  result.set(snapshot, NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES);
  result.set(pixels, NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES + snapshot.length);
  return result;
}

class RecordingTransport implements NativeSessionTransport {
  readonly requests: NativeSessionRequest[] = [];
  private revision = 0;
  private generation = 0;
  private tip: { x: number; y: number } | null = null;
  private activeColor: ColorRGBA;
  private activePresetId = "g-pen-ink";

  constructor(
    initialActiveColor: ColorRGBA = { r: 0, g: 0, b: 0, a: 255 },
  ) {
    this.activeColor = { ...initialActiveColor };
  }

  async bootstrap(): Promise<Uint8Array> {
    return encodeFrame(0, 0, 0, null, this.activeColor, this.activePresetId);
  }

  async execute(request: NativeSessionRequest): Promise<Uint8Array> {
    assert.equal(request.sessionId, SESSION_ID);
    assert.equal(request.sequence, this.revision + 1);
    assert.equal(request.expectedStateRevision, this.revision);
    this.requests.push(request);
    this.revision++;

    for (const operation of request.operations) {
      if (operation.kind === "pointer_down") {
        this.tip = { x: operation.sample.x, y: operation.sample.y };
      } else if (operation.kind === "pointer_move_batch") {
        const last = operation.samples.at(-1);
        if (last) this.tip = { x: last.x, y: last.y };
      } else if (operation.kind === "pointer_up" || operation.kind === "pointer_cancel") {
        this.tip = null;
      } else if (operation.kind === "set_active_color") {
        this.activeColor = { ...operation.color };
      } else if (operation.kind === "select_preset") {
        this.activePresetId = operation.presetId;
      } else if (operation.kind === "create_document" ||
        operation.kind === "close_document" ||
        operation.kind === "import_lumen") {
        this.generation++;
      }
    }

    return encodeFrame(
      this.revision,
      this.revision,
      this.generation,
      this.tip,
      this.activeColor,
      this.activePresetId,
    );
  }

  async importRasterRgba(): Promise<Uint8Array> {
    throw new Error("Raster import is not part of this adapter test.");
  }

  async readLayerThumbnail(): Promise<Uint8Array> {
    throw new Error("Thumbnail reads are not part of this adapter test.");
  }

  async renderExportBuffer(): Promise<Uint8Array> {
    throw new Error("Export reads are not part of this adapter test.");
  }

  async exportLumen(): Promise<string> {
    return "{}";
  }
}

describe("NativeStudioBridgeAdapter", () => {
  it("selects the eraser from the native preset catalog and restores the previous brush", async () => {
    const transport = new RecordingTransport();
    const session = new NativeEngineSessionClient(transport);
    await session.bootstrap();
    const bridge = new NativeStudioBridgeAdapter(session);

    await bridge.setTool("eraser");

    assert.equal(bridge.getSnapshot().activeTool, "eraser");
    assert.equal(session.snapshot.activePreset.id, "precision-eraser");
    assert.equal(session.snapshot.activePreset.isEraser, true);
    assert.equal(transport.requests[0]?.operations[0]?.kind, "select_preset");
    if (transport.requests[0]?.operations[0]?.kind === "select_preset") {
      assert.equal(transport.requests[0].operations[0].presetId, "precision-eraser");
    }

    await bridge.setTool("brush");

    assert.equal(bridge.getSnapshot().activeTool, "brush");
    assert.equal(session.snapshot.activePreset.id, "g-pen-ink");
    assert.equal(session.snapshot.activePreset.isEraser, false);
    assert.equal(transport.requests[1]?.operations[0]?.kind, "select_preset");
    if (transport.requests[1]?.operations[0]?.kind === "select_preset") {
      assert.equal(transport.requests[1].operations[0].presetId, "g-pen-ink");
    }
  });

  it("sends only Bézier control points and inversion state across native IPC", async () => {
    const transport = new RecordingTransport();
    const session = new NativeEngineSessionClient(transport);
    await session.bootstrap();
    const bridge = new NativeStudioBridgeAdapter(session);
    const curve = new BezierLutCurve(
      { x: 0.18, y: 0.08 },
      { x: 0.82, y: 0.92 },
      true,
      true,
    );

    await bridge.updateActivePresetCurves({
      pressureSizeCurve: curve,
      velocitySizeCurve: curve,
    });

    const operation = transport.requests[0]?.operations[0];
    assert.ok(operation);
    assert.equal(operation.kind, "update_active_preset");
    if (operation.kind === "update_active_preset") {
      const patch = operation.patch as Record<string, unknown>;
      for (const key of ["pressureSizeCurve", "velocitySizeCurve"]) {
        const encodedCurve = patch[key] as Record<string, unknown>;
        assert.deepEqual(Object.keys(encodedCurve).sort(), ["enabled", "inverted", "p1", "p2"]);
        assert.equal(encodedCurve.inverted, true);
        assert.deepEqual(encodedCurve.p1, { x: 0.18, y: 0.08 });
      }
    }
  });

  it("preserves the accepted primary-color alpha when setting a color through HSV", async () => {
    const transport = new RecordingTransport({
      r: 24,
      g: 48,
      b: 72,
      a: 73,
    });
    const session = new NativeEngineSessionClient(transport);
    await session.bootstrap();
    const bridge = new NativeStudioBridgeAdapter(session);

    await bridge.setColorHsv({ h: 210, s: 70, v: 80 });

    const operation = transport.requests[0]?.operations[0];
    assert.ok(operation);
    assert.equal(operation.kind, "set_active_color");
    if (operation.kind === "set_active_color") {
      assert.deepEqual(operation.color, {
        r: 61,
        g: 133,
        b: 204,
        a: 73,
      });
    }
    assert.equal(session.snapshot.activeColor.a, 73);
  });

  it("requires a bootstrapped native session and preserves every pointer sample in protocol-sized batches", async () => {
    const transport = new RecordingTransport();
    const session = new NativeEngineSessionClient(transport);
    assert.throws(
      () => new NativeStudioBridgeAdapter(session),
      /bootstrapped native session/,
    );

    await session.bootstrap();
    const bridge = new NativeStudioBridgeAdapter(session);
    const deliveryEvents: NativePointerDeliveryEvent[] = [];
    bridge.subscribePointerDelivery((event) => deliveryEvents.push(event));
    assert.equal(bridge.getSnapshot().activeTool, "brush");

    await bridge.pointerDown({
      x: 0,
      y: 0,
      pressure: 0.5,
      tiltX: 0,
      tiltY: 0,
      timestampMs: 0,
    });

    const sampleCount = 515;
    for (let index = 0; index < sampleCount; index++) {
      await bridge.pointerMove({
        x: index + 1,
        y: index * 2,
        pressure: 0.5 + (index % 2) * 0.1,
        tiltX: index % 10,
        tiltY: 0,
        timestampMs: index + 1,
      }, true);
    }

    await bridge.pointerUp();

    assert.deepEqual(
      transport.requests.map((request) => request.operations[0]?.kind),
      ["pointer_down", "pointer_move_batch", "pointer_move_batch", "pointer_up"],
    );
    const batches = transport.requests
      .filter((request) => request.operations[0]?.kind === "pointer_move_batch")
      .map((request) => request.operations[0])
      .filter((operation): operation is Extract<NonNullable<typeof operation>, { kind: "pointer_move_batch" }> =>
        operation?.kind === "pointer_move_batch",
      );

    assert.equal(batches.length, 2);
    assert.equal(batches[0]?.samples.length, 512);
    assert.equal(batches[1]?.samples.length, 3);
    assert.equal(
      batches.reduce((total, batch) => total + batch.samples.length, 0),
      sampleCount,
    );
    assert.deepEqual(batches[0]?.samples[0], {
      x: 1,
      y: 0,
      pressure: 0.5,
      tiltX: 0,
      tiltY: 0,
      timestampMs: 1,
    });
    assert.deepEqual(batches[1]?.samples.at(-1), {
      x: 515,
      y: 1028,
      pressure: 0.5,
      tiltX: 4,
      tiltY: 0,
      timestampMs: 515,
    });
    assert.equal(bridge.getActiveStrokeTipPos(), null);
    const acknowledged = deliveryEvents.filter((event) => event.stage === "acknowledged");
    assert.deepEqual(acknowledged.map((event) => event.pointerSampleCount), [1, 512, 3]);
    assert.deepEqual(acknowledged.map((event) => event.sequence), [1, 2, 3]);
  });

  it("keeps unsubmitted pointer samples out of a cancelled stroke without reordering accepted native operations", async () => {
    const transport = new RecordingTransport();
    const session = new NativeEngineSessionClient(transport);
    await session.bootstrap();
    const bridge = new NativeStudioBridgeAdapter(session);

    await bridge.pointerDown({
      x: 10, y: 10, pressure: 0.7, tiltX: 0, tiltY: 0, timestampMs: 1,
    });
    await bridge.pointerMove({
      x: 20, y: 20, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 2,
    }, true);
    await bridge.cancelActiveStroke();

    assert.deepEqual(
      transport.requests.map((request) => request.operations[0]?.kind),
      ["pointer_down", "pointer_cancel"],
    );
    assert.equal(bridge.getActiveStrokeTipPos(), null);
  });
});
