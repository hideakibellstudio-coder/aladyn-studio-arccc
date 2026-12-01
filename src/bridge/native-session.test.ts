import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  decodeNativeSessionBinaryRead,
  decodeNativeSessionFrame,
  NativeSessionBinaryReadKind,
  NativeSessionFrameFlag,
  NativeSessionProtocolError,
  NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES,
  NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
  NATIVE_ENGINE_SESSION_READ_HEADER_BYTES,
  validateNativeSessionRequest,
} from "./boundary/contracts/native-session";

function writeU32(view: DataView, offset: number, value: number): void {
  view.setUint32(offset, value, true);
}

function createSnapshot(overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    contractVersion: "1.3.0",
    protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
    sessionId: "native-session-test",
    stateRevision: 4,
    renderRevision: 3,
    documentGeneration: 2,
    hasOpenDocument: true,
    documentName: "Test",
    dpi: 300,
    canvasWidth: 8,
    canvasHeight: 4,
    ...overrides,
  };
}

function createFrame(options: {
  flags?: number;
  sequence?: number;
  stateRevision?: number;
  renderRevision?: number;
  x?: number;
  y?: number;
  width?: number;
  height?: number;
  documentWidth?: number;
  documentHeight?: number;
  pixels?: Uint8Array;
  snapshot?: Record<string, unknown>;
} = {}): Uint8Array {
  const pixels = options.pixels ?? new Uint8Array(4 * 2 * 4);
  const snapshot = new TextEncoder().encode(JSON.stringify(options.snapshot ?? createSnapshot()));
  const flags = options.flags ?? (
    NativeSessionFrameFlag.HasSnapshot |
    NativeSessionFrameFlag.HasPixelPayload |
    NativeSessionFrameFlag.DocumentOpen
  );
  const result = new Uint8Array(
    NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES + snapshot.byteLength + pixels.byteLength,
  );
  result.set(new TextEncoder().encode("A4FR"), 0);
  const view = new DataView(result.buffer);
  view.setUint16(4, NATIVE_ENGINE_SESSION_PROTOCOL_VERSION, true);
  view.setUint16(6, flags, true);
  view.setBigUint64(8, BigInt(options.sequence ?? 7), true);
  view.setBigUint64(16, BigInt(options.stateRevision ?? 4), true);
  view.setBigUint64(24, BigInt(options.renderRevision ?? 3), true);
  writeU32(view, 32, options.x ?? 2);
  writeU32(view, 36, options.y ?? 1);
  writeU32(view, 40, options.width ?? 4);
  writeU32(view, 44, options.height ?? 2);
  writeU32(view, 48, options.documentWidth ?? 8);
  writeU32(view, 52, options.documentHeight ?? 4);
  writeU32(view, 56, snapshot.byteLength);
  writeU32(view, 60, pixels.byteLength);
  result.set(snapshot, NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES);
  result.set(pixels, NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES + snapshot.byteLength);
  return result;
}

function createBinaryRead(options: {
  kind?: NativeSessionBinaryReadKind;
  sessionId?: string;
  stateRevision?: number;
  renderRevision?: number;
  documentGeneration?: number;
  width?: number;
  height?: number;
  layerUid?: number;
  pixels?: Uint8Array;
} = {}): Uint8Array {
  const kind = options.kind ?? NativeSessionBinaryReadKind.LayerThumbnail;
  const sessionBytes = new TextEncoder().encode(options.sessionId ?? "native-session-test");
  const width = options.width ?? 2;
  const height = options.height ?? 2;
  const layerUid = options.layerUid ?? 9;
  const pixels = options.pixels ?? new Uint8Array(width * height * 4).fill(42);
  const result = new Uint8Array(
    NATIVE_ENGINE_SESSION_READ_HEADER_BYTES + sessionBytes.byteLength + pixels.byteLength,
  );
  result.set(new TextEncoder().encode("A4RD"));
  const view = new DataView(result.buffer);
  view.setUint16(4, NATIVE_ENGINE_SESSION_PROTOCOL_VERSION, true);
  view.setUint16(6, kind, true);
  view.setBigUint64(8, BigInt(options.stateRevision ?? 4), true);
  view.setBigUint64(16, BigInt(options.renderRevision ?? 3), true);
  view.setBigUint64(24, BigInt(options.documentGeneration ?? 2), true);
  view.setUint32(32, width, true);
  view.setUint32(36, height, true);
  view.setUint32(40, layerUid, true);
  view.setUint32(44, pixels.byteLength, true);
  view.setUint32(48, sessionBytes.byteLength, true);
  result.set(sessionBytes, NATIVE_ENGINE_SESSION_READ_HEADER_BYTES);
  result.set(pixels, NATIVE_ENGINE_SESSION_READ_HEADER_BYTES + sessionBytes.byteLength);
  return result;
}

function expectProtocolError(fn: () => unknown, code: string): void {
  assert.throws(fn, (error: unknown) =>
    error instanceof NativeSessionProtocolError && error.code === code,
  );
}

const sample = {
  x: 10.25,
  y: 20.5,
  pressure: 0.7,
  tiltX: 12,
  tiltY: -7,
  timestampMs: 120,
};

describe("Native Engine Session protocol v2", () => {
  it("decodes revision-guarded binary thumbnail and export buffers without copying the pixel slice", () => {
    const bytes = createBinaryRead({
      kind: NativeSessionBinaryReadKind.LayerThumbnail,
      sessionId: "binary-test-session",
      width: 38,
      height: 28,
      layerUid: 17,
    });
    const padded = new Uint8Array(bytes.byteLength + 10);
    padded.set(bytes, 5);
    const decoded = decodeNativeSessionBinaryRead(
      new Uint8Array(padded.buffer, 5, bytes.byteLength),
    );

    assert.equal(decoded.kind, NativeSessionBinaryReadKind.LayerThumbnail);
    assert.equal(decoded.sessionId, "binary-test-session");
    assert.equal(decoded.stateRevision, 4);
    assert.equal(decoded.renderRevision, 3);
    assert.equal(decoded.documentGeneration, 2);
    assert.equal(decoded.width, 38);
    assert.equal(decoded.height, 28);
    assert.equal(decoded.layerUid, 17);
    assert.equal(decoded.pixels.byteLength, 38 * 28 * 4);
    assert.equal(decoded.pixels[0], 42);
    assert.equal(decoded.pixels.buffer, padded.buffer);
    assert.equal(decoded.pixels.byteOffset, 5 + NATIVE_ENGINE_SESSION_READ_HEADER_BYTES +
      new TextEncoder().encode("binary-test-session").byteLength);

    const exportBytes = createBinaryRead({
      kind: NativeSessionBinaryReadKind.ExportBuffer,
      width: 256,
      height: 192,
      layerUid: 0,
      pixels: new Uint8Array(256 * 192 * 4),
    });
    const exportResult = decodeNativeSessionBinaryRead(exportBytes);
    assert.equal(exportResult.kind, NativeSessionBinaryReadKind.ExportBuffer);
    assert.equal(exportResult.width, 256);
    assert.equal(exportResult.height, 192);
    assert.equal(exportResult.layerUid, 0);
    assert.equal(exportResult.pixels.byteLength, 256 * 192 * 4);
  });

  it("rejects malformed binary read envelopes, unexpected reserved bits and bad payload dimensions", () => {
    const wrongMagic = createBinaryRead();
    wrongMagic[0] = 0;
    expectProtocolError(() => decodeNativeSessionBinaryRead(wrongMagic), "READ_BAD_MAGIC");

    const unknownKind = createBinaryRead();
    new DataView(unknownKind.buffer).setUint16(6, 99, true);
    expectProtocolError(() => decodeNativeSessionBinaryRead(unknownKind), "READ_UNKNOWN_KIND");

    const reserved = createBinaryRead();
    reserved[63] = 1;
    expectProtocolError(() => decodeNativeSessionBinaryRead(reserved), "READ_RESERVED_HEADER_BITS");

    const badPayload = createBinaryRead();
    new DataView(badPayload.buffer).setUint32(44, 15, true);
    expectProtocolError(() => decodeNativeSessionBinaryRead(badPayload), "READ_PIXEL_LENGTH");

    const invalidSession = createBinaryRead();
    invalidSession[NATIVE_ENGINE_SESSION_READ_HEADER_BYTES] = 0xff;
    expectProtocolError(() => decodeNativeSessionBinaryRead(invalidSession), "READ_INVALID_SESSION_ID");

    const truncated = createBinaryRead().subarray(0, 63);
    expectProtocolError(() => decodeNativeSessionBinaryRead(truncated), "READ_TRUNCATED");

    const invalidThumbnail = createBinaryRead({ width: 513, height: 1, pixels: new Uint8Array(513 * 4) });
    expectProtocolError(() => decodeNativeSessionBinaryRead(invalidThumbnail), "READ_THUMBNAIL_BOUNDS");

    const exportWithLayer = createBinaryRead({
      kind: NativeSessionBinaryReadKind.ExportBuffer,
      layerUid: 5,
    });
    expectProtocolError(() => decodeNativeSessionBinaryRead(exportWithLayer), "READ_EXPORT_BOUNDS");
  });

  it("decodes an RGBA dirty-region response and verifies snapshot revision agreement", () => {
    const bytes = createFrame();
    const decoded = decodeNativeSessionFrame(bytes);

    assert.equal(decoded.protocolVersion, NATIVE_ENGINE_SESSION_PROTOCOL_VERSION);
    assert.equal(decoded.sequence, 7);
    assert.equal(decoded.stateRevision, 4);
    assert.equal(decoded.renderRevision, 3);
    assert.deepEqual(decoded.rect, { x: 2, y: 1, width: 4, height: 2 });
    assert.equal(decoded.documentWidth, 8);
    assert.equal(decoded.documentHeight, 4);
    assert.equal(decoded.pixels.byteLength, 32);
    assert.equal(decoded.snapshot.sessionId, "native-session-test");
  });

  it("decodes a full-canvas bootstrap or lifecycle refresh", () => {
    const pixels = new Uint8Array(8 * 4 * 4);
    const bytes = createFrame({
      flags: NativeSessionFrameFlag.HasSnapshot |
        NativeSessionFrameFlag.HasPixelPayload |
        NativeSessionFrameFlag.FullCanvas,
      x: 0,
      y: 0,
      width: 8,
      height: 4,
      documentWidth: 8,
      documentHeight: 4,
      pixels,
      snapshot: createSnapshot({ hasOpenDocument: false, canvasWidth: 8, canvasHeight: 4 }),
    });

    const decoded = decodeNativeSessionFrame(bytes);
    assert.equal(decoded.fullCanvas, true);
    assert.deepEqual(decoded.rect, { x: 0, y: 0, width: 8, height: 4 });
    assert.equal(decoded.pixels.byteLength, 128);
  });

  it("accepts an ArrayBufferView with a non-zero byte offset", () => {
    const frame = createFrame();
    const wrapped = new Uint8Array(frame.byteLength + 12);
    wrapped.set(frame, 6);

    const decoded = decodeNativeSessionFrame(wrapped.subarray(6, 6 + frame.byteLength));
    assert.equal(decoded.sequence, 7);
    assert.equal(decoded.pixels.byteLength, 32);
  });

  it("rejects truncated data, wrong magic and unsupported versions", () => {
    expectProtocolError(() => decodeNativeSessionFrame(new Uint8Array(10)), "FRAME_TRUNCATED");

    const badMagic = createFrame();
    badMagic[0] = 0;
    expectProtocolError(() => decodeNativeSessionFrame(badMagic), "FRAME_BAD_MAGIC");

    const badVersion = createFrame();
    new DataView(badVersion.buffer).setUint16(4, NATIVE_ENGINE_SESSION_PROTOCOL_VERSION - 1, true);
    expectProtocolError(() => decodeNativeSessionFrame(badVersion), "FRAME_VERSION_MISMATCH");
  });

  it("rejects payload length mismatch, out-of-bounds rectangles and invalid full-canvas flags", () => {
    const badLength = createFrame();
    new DataView(badLength.buffer).setUint32(60, 31, true);
    expectProtocolError(() => decodeNativeSessionFrame(badLength), "FRAME_LENGTH_MISMATCH");

    const outOfBounds = createFrame({ x: 6, width: 4 });
    expectProtocolError(() => decodeNativeSessionFrame(outOfBounds), "FRAME_RECT_OUT_OF_BOUNDS");

    const notFull = createFrame({
      flags: NativeSessionFrameFlag.HasSnapshot |
        NativeSessionFrameFlag.HasPixelPayload |
        NativeSessionFrameFlag.FullCanvas,
    });
    expectProtocolError(() => decodeNativeSessionFrame(notFull), "FRAME_INVALID_FULL_CANVAS");
  });

  it("rejects snapshot metadata that disagrees with the frame header", () => {
    const bytes = createFrame({
      snapshot: createSnapshot({ renderRevision: 9 }),
    });
    expectProtocolError(() => decodeNativeSessionFrame(bytes), "FRAME_SNAPSHOT_HEADER_MISMATCH");
  });

  it("validates ordered pointer frame requests and bounded sample batches", () => {
    const valid = {
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: "native-session-test",
      sequence: 1,
      expectedStateRevision: 0,
      expectedDocumentGeneration: 0,
      operations: [
        { kind: "pointer_down", sample },
        { kind: "pointer_move_batch", samples: [sample, { ...sample, x: 10.4 }] },
        { kind: "pointer_up" },
      ],
    };
    assert.doesNotThrow(() => validateNativeSessionRequest(valid));

    const oversized = {
      ...valid,
      operations: [{
        kind: "pointer_move_batch",
        samples: Array.from({ length: 513 }, () => sample),
      }],
    };
    expectProtocolError(() => validateNativeSessionRequest(oversized), "POINTER_BATCH_TOO_LARGE");
  });

  it("validates the complete Layer/Group mutation family in protocol v2", () => {
    const request = {
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: "native-session-test",
      sequence: 1,
      expectedStateRevision: 0,
      expectedDocumentGeneration: 0,
      operations: [
        { kind: "set_active_layer", uid: 1 },
        { kind: "add_layer", name: "Ink", parentUid: 2 },
        { kind: "add_group", name: "Folder" },
        { kind: "duplicate_layer", uid: 1 },
        { kind: "delete_layer", uid: 1 },
        { kind: "reorder_layer", uid: 1, direction: "up" },
        { kind: "merge_layer_down", uid: 1 },
        { kind: "flatten_group", groupUid: 2 },
        { kind: "set_layer_parent", uid: 1, parentUid: null },
        { kind: "set_layer_collapsed", uid: 2, collapsed: true },
        { kind: "set_group_pass_through", uid: 2, passThrough: false },
        {
          kind: "update_layer_properties",
          uid: 1,
          patch: {
            name: "Ink",
            visible: true,
            locked: false,
            alphaLock: false,
            clippingMask: false,
            opacity: 0.75,
            blendMode: "MULTIPLY",
            parentUid: null,
            collapsed: false,
          },
        },
      ],
    };
    assert.doesNotThrow(() => validateNativeSessionRequest(request));
  });

  it("rejects invalid Layer/Group UIDs, directions and property patches", () => {
    const base = {
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: "native-session-test",
      sequence: 1,
      expectedStateRevision: 0,
      expectedDocumentGeneration: 0,
      operations: [{ kind: "set_active_layer", uid: 1 }],
    };
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "set_active_layer", uid: 0 }],
    }), "INVALID_LAYER_UID");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "set_layer_parent", uid: 1, parentUid: 0 }],
    }), "INVALID_LAYER_UID");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "reorder_layer", uid: 1, direction: "sideways" }],
    }), "INVALID_LAYER_DIRECTION");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_layer_properties", uid: 1, patch: { opacity: 1.1 } }],
    }), "INVALID_LAYER_PATCH");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_layer_properties", uid: 1, patch: { unexpected: true } }],
    }), "INVALID_LAYER_PATCH");
  });

  it("validates the selection, canvas, color, calibration and preset operations in protocol v2", () => {
    const request = {
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: "native-session-test",
      sequence: 1,
      expectedStateRevision: 0,
      expectedDocumentGeneration: 0,
      operations: [
        { kind: "clear_active_layer" },
        { kind: "fill_active_layer_or_selection" },
        { kind: "invert_active_layer_colors" },
        { kind: "flood_fill", x: -2, y: 12, tolerance: 255 },
        { kind: "invert_selection" },
        { kind: "expand_selection", pixels: -4 },
        { kind: "set_selection_rect", rect: { x: 10, y: 12, width: 40, height: 32 } },
        { kind: "set_selection_rect", rect: null },
        { kind: "flatten_visible_layers" },
        { kind: "flip_document_pixels", horizontal: true },
        { kind: "rotate_document_180" },
        { kind: "resize_canvas_dimensions", newWidth: 256, newHeight: 192 },
        { kind: "set_color_space", mode: "LINEAR_LIGHT" },
        { kind: "set_icc_profile", profile: "Display P3" },
        { kind: "set_pressure_calibration", floor: 0.1, ceiling: 0.95, gamma: 1.2 },
        { kind: "swap_primary_secondary_colors" },
        { kind: "tick_stroke_catchup", currentTimeMs: 42 },
        { kind: "update_active_preset", patch: { sizePx: 18 } },
      ],
    };
    assert.doesNotThrow(() => validateNativeSessionRequest(request));
    assert.doesNotThrow(() => validateNativeSessionRequest({
      ...request,
      operations: [{
        kind: "update_active_preset",
        patch: {
          minVelocitySizeRatio: 0.35,
          velocitySizeCurve: {
            p1: { x: 0.33, y: 0.33 },
            p2: { x: 0.66, y: 0.66 },
            enabled: true,
            inverted: true,
          },
          textureStrength: 0,
          pencilParams: { graphiteHardness: 0, tiltShadingEnabled: false },
          markerParams: { solventWetness: 1, edgeDarkening: 0 },
          watercolorParams: {
            waterLevel: 1,
            pigmentBleed: 0,
            fringeIntensity: 0,
            granulation: 1,
          },
          oilParams: {
            impastoDepth: 0,
            bristleGrooves: 1,
            specularBrilliance: 0,
            viscosity: 1,
            paintDepletion: 0,
          },
          smudgeParams: { mixRatio: 0, colorPickup: 0, smudgeStretch: 1 },
          blurParams: { blurRadius: 5, blurStrength: 0 },
        },
      }],
    }));
  });

  it("rejects invalid selection, resize, color, calibration and preset operations", () => {
    const base = {
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: "native-session-test",
      sequence: 1,
      expectedStateRevision: 0,
      expectedDocumentGeneration: 0,
      operations: [{ kind: "clear_active_layer" }],
    };
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "set_selection_rect", rect: { x: 0, y: 0, width: -1, height: 2 } }],
    }), "INVALID_SELECTION_RECT");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "resize_canvas_dimensions", newWidth: 8192, newHeight: 128 }],
    }), "INVALID_RESIZE_DIMENSIONS");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "set_color_space", mode: "DISPLAY_P3" }],
    }), "INVALID_COLOR_SPACE");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "set_pressure_calibration", floor: 0.6, ceiling: 0.9, gamma: 1 }],
    }), "INVALID_PRESSURE_CALIBRATION");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_active_preset", patch: { unknownParameter: 1 } }],
    }), "INVALID_PRESET_PATCH");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_active_preset", patch: { minVelocitySizeRatio: -0.01 } }],
    }), "INVALID_PRESET_PATCH");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_active_preset", patch: { minVelocitySizeRatio: 1.01 } }],
    }), "INVALID_PRESET_PATCH");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_active_preset", patch: { minVelocitySizeRatio: Number.NaN } }],
    }), "INVALID_PRESET_PATCH");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_active_preset", patch: { watercolorParams: { pigmentBleed: -0.01 } } }],
    }), "INVALID_PRESET_PATCH");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_active_preset", patch: { blurParams: { blurRadius: 5.01 } } }],
    }), "INVALID_PRESET_PATCH");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_active_preset", patch: { smudgeParams: { mixRatio: "high" } } }],
    }), "INVALID_PRESET_PATCH");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_active_preset", patch: { markerParams: { solventWetness: 0.5, unknown: true } } }],
    }), "INVALID_PRESET_PATCH");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_active_preset", patch: { pencilParams: { tiltShadingEnabled: 1 } } }],
    }), "INVALID_PRESET_PATCH");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_active_preset", patch: { oilParams: { viscosity: 1.01 } } }],
    }), "INVALID_PRESET_PATCH");
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "update_active_preset", patch: { textureStrength: -0.01 } }],
    }), "INVALID_PRESET_PATCH");
  });

  it("rejects more than one document lifecycle operation in a frame", () => {
    const request = {
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: "native-session-test",
      sequence: 1,
      expectedStateRevision: 0,
      expectedDocumentGeneration: 0,
      operations: [
        { kind: "create_document", spec: { width: 128, height: 128 } },
        { kind: "close_document" },
      ],
    };
    expectProtocolError(() => validateNativeSessionRequest(request), "MULTIPLE_DOCUMENT_LIFECYCLE_OPERATIONS");
  });

  it("rejects invalid coordinates/pressure, revisions and import mixed with another mutation", () => {
    const base = {
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: "native-session-test",
      sequence: 1,
      expectedStateRevision: 0,
      expectedDocumentGeneration: 0,
      operations: [{ kind: "pointer_down", sample }],
    };
    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [{ kind: "pointer_down", sample: { ...sample, pressure: 1.1 } }],
    }), "INVALID_POINTER_SAMPLE");

    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      expectedStateRevision: -1,
    }), "INVALID_REVISION");

    expectProtocolError(() => validateNativeSessionRequest({
      ...base,
      operations: [
        { kind: "import_lumen", json: "{}" },
        { kind: "undo" },
      ],
    }), "IMPORT_MUST_BE_ISOLATED");
  });
});
