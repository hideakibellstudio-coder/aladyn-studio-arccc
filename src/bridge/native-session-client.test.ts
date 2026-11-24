import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  createTauriNativeSessionTransport,
  NativeEngineSessionClient,
  type NativeSessionTransport,
} from "./native-session-client";
import {
  NativeSessionBinaryReadKind,
  NativeSessionFrameFlag,
  NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES,
  NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
  NATIVE_ENGINE_SESSION_READ_HEADER_BYTES,
  type NativeSessionExportBufferRequest,
  type NativeSessionLayerThumbnailRequest,
  type NativeSessionRasterImportRequest,
  type NativeSessionRequest,
} from "./boundary/contracts/native-session";

function makeFrame(
  sequence: number,
  stateRevision: number,
  documentGeneration: number,
  sessionId: string,
  width = 2,
  height = 2,
  documentName = "Fake document",
  pixels = new Uint8Array(width * height * 4),
): Uint8Array {
  const snapshot = new TextEncoder().encode(JSON.stringify({
    contractVersion: "1.3.0",
    protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
    sessionId,
    stateRevision,
    renderRevision: stateRevision,
    documentGeneration,
    hasOpenDocument: documentGeneration > 0,
    documentName,
    dpi: 300,
    canvasWidth: width,
    canvasHeight: height,
    layers: [{ uid: 1, nodeType: "group" }, { uid: 2, nodeType: "drawing" }],
    activeStrokeTipPos: null,
  }));
  const result = new Uint8Array(NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES + snapshot.length + pixels.length);
  result.set(new TextEncoder().encode("A4FR"));
  const view = new DataView(result.buffer);
  view.setUint16(4, NATIVE_ENGINE_SESSION_PROTOCOL_VERSION, true);
  view.setUint16(6,
    NativeSessionFrameFlag.HasSnapshot |
    NativeSessionFrameFlag.HasPixelPayload |
    NativeSessionFrameFlag.FullCanvas |
    (documentGeneration > 0 ? NativeSessionFrameFlag.DocumentOpen : 0),
    true,
  );
  view.setBigUint64(8, BigInt(sequence), true);
  view.setBigUint64(16, BigInt(stateRevision), true);
  view.setBigUint64(24, BigInt(stateRevision), true);
  view.setUint32(32, 0, true);
  view.setUint32(36, 0, true);
  view.setUint32(40, width, true);
  view.setUint32(44, height, true);
  view.setUint32(48, width, true);
  view.setUint32(52, height, true);
  view.setUint32(56, snapshot.length, true);
  view.setUint32(60, pixels.length, true);
  result.set(snapshot, NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES);
  result.set(pixels, NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES + snapshot.length);
  return result;
}

function makeBinaryRead(
  kind: NativeSessionBinaryReadKind,
  sessionId: string,
  stateRevision: number,
  renderRevision: number,
  documentGeneration: number,
  width: number,
  height: number,
  layerUid: number,
  pixels = new Uint8Array(width * height * 4),
): Uint8Array {
  const sessionBytes = new TextEncoder().encode(sessionId);
  const result = new Uint8Array(
    NATIVE_ENGINE_SESSION_READ_HEADER_BYTES + sessionBytes.byteLength + pixels.byteLength,
  );
  result.set(new TextEncoder().encode("A4RD"));
  const view = new DataView(result.buffer);
  view.setUint16(4, NATIVE_ENGINE_SESSION_PROTOCOL_VERSION, true);
  view.setUint16(6, kind, true);
  view.setBigUint64(8, BigInt(stateRevision), true);
  view.setBigUint64(16, BigInt(renderRevision), true);
  view.setBigUint64(24, BigInt(documentGeneration), true);
  view.setUint32(32, width, true);
  view.setUint32(36, height, true);
  view.setUint32(40, layerUid, true);
  view.setUint32(44, pixels.byteLength, true);
  view.setUint32(48, sessionBytes.byteLength, true);
  result.set(sessionBytes, NATIVE_ENGINE_SESSION_READ_HEADER_BYTES);
  result.set(pixels, NATIVE_ENGINE_SESSION_READ_HEADER_BYTES + sessionBytes.byteLength);
  return result;
}

const unusedBinaryRead = async (): Promise<Uint8Array> => {
  throw new Error("Binary reads are not configured for this test.");
};

function makeFullFrameWithPixels(
  sequence: number,
  stateRevision: number,
  documentGeneration: number,
  sessionId: string,
  pixels: Uint8Array,
): Uint8Array {
  assert.equal(pixels.byteLength, 16);
  const frame = makeFrame(sequence, stateRevision, documentGeneration, sessionId);
  frame.set(pixels, frame.byteLength - pixels.byteLength);
  return frame;
}

function makeDirtyFrame(
  sequence: number,
  stateRevision: number,
  documentGeneration: number,
  sessionId: string,
  rect: { x: number; y: number; width: number; height: number },
  pixels: Uint8Array,
): Uint8Array {
  assert.equal(pixels.byteLength, rect.width * rect.height * 4);
  const fullFrame = makeFrame(sequence, stateRevision, documentGeneration, sessionId);
  const fullView = new DataView(fullFrame.buffer, fullFrame.byteOffset, fullFrame.byteLength);
  const snapshotBytes = fullView.getUint32(56, true);
  const snapshot = fullFrame.slice(
    NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES,
    NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES + snapshotBytes,
  );
  const result = new Uint8Array(
    NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES + snapshot.byteLength + pixels.byteLength,
  );
  result.set(fullFrame.subarray(0, NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES));
  const view = new DataView(result.buffer);
  view.setUint16(6,
    NativeSessionFrameFlag.HasSnapshot |
    NativeSessionFrameFlag.HasPixelPayload |
    (documentGeneration > 0 ? NativeSessionFrameFlag.DocumentOpen : 0),
    true,
  );
  view.setUint32(32, rect.x, true);
  view.setUint32(36, rect.y, true);
  view.setUint32(40, rect.width, true);
  view.setUint32(44, rect.height, true);
  view.setUint32(56, snapshot.byteLength, true);
  view.setUint32(60, pixels.byteLength, true);
  result.set(snapshot, NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES);
  result.set(pixels, NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES + snapshot.byteLength);
  return result;
}

class FakeTransport implements NativeSessionTransport {
  readonly requests: NativeSessionRequest[] = [];
  readonly thumbnailRequests: NativeSessionLayerThumbnailRequest[] = [];
  readonly exportBufferRequests: NativeSessionExportBufferRequest[] = [];
  private readonly sessionId = "fake-session";
  private revision = 0;
  private generation = 0;
  private failNext = false;
  exports = 0;

  failOneRequest(): void {
    this.failNext = true;
  }

  async bootstrap(): Promise<Uint8Array> {
    return makeFrame(this.revision, this.revision, this.generation, this.sessionId);
  }

  async importRasterRgba(
    _request: NativeSessionRasterImportRequest,
    _rgbaBytes: Uint8Array | Uint8ClampedArray,
  ): Promise<Uint8Array> {
    throw new Error("FakeTransport raster import is not configured for this test.");
  }

  async readLayerThumbnail(request: NativeSessionLayerThumbnailRequest): Promise<Uint8Array> {
    this.thumbnailRequests.push(request);
    assert.equal(request.sessionId, this.sessionId);
    assert.equal(request.expectedStateRevision, this.revision);
    assert.equal(request.expectedRenderRevision, this.revision);
    assert.equal(request.expectedDocumentGeneration, this.generation);
    return makeBinaryRead(
      NativeSessionBinaryReadKind.LayerThumbnail,
      request.sessionId,
      request.expectedStateRevision,
      request.expectedRenderRevision,
      request.expectedDocumentGeneration,
      request.width,
      request.height,
      request.layerUid,
      new Uint8Array(request.width * request.height * 4).fill(77),
    );
  }

  async renderExportBuffer(request: NativeSessionExportBufferRequest): Promise<Uint8Array> {
    this.exportBufferRequests.push(request);
    assert.equal(request.sessionId, this.sessionId);
    assert.equal(request.expectedStateRevision, this.revision);
    assert.equal(request.expectedRenderRevision, this.revision);
    assert.equal(request.expectedDocumentGeneration, this.generation);
    const scale = Math.max(0.25, Math.min(4, request.scale ?? 1));
    const width = Math.max(1, Math.round(2 * scale));
    const height = Math.max(1, Math.round(2 * scale));
    return makeBinaryRead(
      NativeSessionBinaryReadKind.ExportBuffer,
      request.sessionId,
      request.expectedStateRevision,
      request.expectedRenderRevision,
      request.expectedDocumentGeneration,
      width,
      height,
      0,
      new Uint8Array(width * height * 4).fill(129),
    );
  }

  async exportLumen(): Promise<string> {
    this.exports++;
    return JSON.stringify({ generation: this.generation, document: "fake" });
  }

  async execute(request: NativeSessionRequest): Promise<Uint8Array> {
    this.requests.push(request);
    assert.equal(request.sessionId, this.sessionId);
    assert.equal(request.sequence, this.revision + 1);
    assert.equal(request.expectedStateRevision, this.revision);
    assert.equal(request.expectedDocumentGeneration, this.generation);

    this.revision++;
    if (request.operations.some((operation) => operation.kind === "create_document" ||
      operation.kind === "close_document" || operation.kind === "import_lumen")) {
      this.generation++;
    }
    if (this.failNext) {
      this.failNext = false;
      throw new Error("simulated IPC response lost after host commit");
    }
    return makeFrame(request.sequence, this.revision, this.generation, this.sessionId);
  }
}

describe("NativeEngineSessionClient", () => {
  it("passes raster pixels as the top-level Tauri raw IPC body with revision headers", async () => {
    const pixels = new Uint8ClampedArray(new ArrayBuffer(64), 8, 32);
    pixels.fill(173);
    let receivedCommand = "";
    let receivedBody: Record<string, unknown> | ArrayBuffer | ArrayBufferView | undefined;
    let receivedHeaders: Record<string, string> | undefined;
    const transport = createTauriNativeSessionTransport(async <T>(
      command: string,
      args?: Record<string, unknown> | ArrayBuffer | ArrayBufferView,
      options?: { headers?: Record<string, string> },
    ): Promise<T> => {
      receivedCommand = command;
      receivedBody = args;
      receivedHeaders = options?.headers;
      return new ArrayBuffer(0) as T;
    });

    await transport.importRasterRgba({
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: "raw-transport-session",
      sequence: 7,
      expectedStateRevision: 6,
      expectedDocumentGeneration: 2,
      width: 4,
      height: 2,
      documentName: "pintura óleo 100%.png",
    }, pixels);

    assert.equal(receivedCommand, "native_session_import_raster");
    assert.ok(ArrayBuffer.isView(receivedBody));
    assert.equal((receivedBody as ArrayBufferView).buffer, pixels.buffer);
    assert.equal((receivedBody as ArrayBufferView).byteOffset, pixels.byteOffset);
    assert.equal((receivedBody as ArrayBufferView).byteLength, pixels.byteLength);
    assert.equal(receivedHeaders?.["x-aladyn-protocol-version"], "2");
    assert.equal(receivedHeaders?.["x-aladyn-session-id"], "raw-transport-session");
    assert.equal(receivedHeaders?.["x-aladyn-sequence"], "7");
    assert.equal(receivedHeaders?.["x-aladyn-state-revision"], "6");
    assert.equal(receivedHeaders?.["x-aladyn-document-generation"], "2");
    assert.equal(receivedHeaders?.["x-aladyn-width"], "4");
    assert.equal(receivedHeaders?.["x-aladyn-height"], "2");
    assert.equal(receivedHeaders?.["x-aladyn-document-name"], "pintura%20%C3%B3leo%20100%25.png");
  });

  it("routes thumbnail and export binary reads through the dedicated Tauri commands", async () => {
    const calls: Array<{ command: string; args?: Record<string, unknown> | ArrayBuffer | ArrayBufferView }> = [];
    const transport = createTauriNativeSessionTransport(async <T>(
      command: string,
      args?: Record<string, unknown> | ArrayBuffer | ArrayBufferView,
    ): Promise<T> => {
      calls.push({ command, args });
      return new ArrayBuffer(64) as T;
    });
    const guard = {
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: "read-transport-session",
      expectedStateRevision: 11,
      expectedRenderRevision: 9,
      expectedDocumentGeneration: 3,
    };
    const thumbnailRequest: NativeSessionLayerThumbnailRequest = {
      ...guard,
      layerUid: 12,
      width: 38,
      height: 28,
    };
    const exportRequest: NativeSessionExportBufferRequest = {
      ...guard,
      includePaper: false,
      onlyActiveLayer: true,
      scale: 2,
    };

    await transport.readLayerThumbnail(thumbnailRequest);
    await transport.renderExportBuffer(exportRequest);

    assert.deepEqual(calls.map((call) => call.command), [
      "native_session_read_layer_thumbnail",
      "native_session_render_export_buffer",
    ]);
    assert.deepEqual(calls[0]?.args, { request: thumbnailRequest });
    assert.deepEqual(calls[1]?.args, { request: exportRequest });
  });

  it("requires bootstrap and binds the client to one returned session", async () => {
    const transport = new FakeTransport();
    const client = new NativeEngineSessionClient(transport);

    assert.equal(client.isBootstrapped, false);
    assert.throws(() => client.snapshot, /Call bootstrap/);
    const frame = await client.bootstrap();

    assert.equal(client.isBootstrapped, true);
    assert.equal(frame.sequence, 0);
    assert.equal(client.snapshot.sessionId, "fake-session");
    assert.equal(client.getSnapshot(), client.snapshot);
    assert.equal(client.isGroup(1), true);
    assert.equal(client.isGroup(2), false);
    assert.deepEqual(client.getLastDamageRect(), { x: 0, y: 0, width: 2, height: 2 });
    await assert.rejects(() => client.bootstrap(), /use resynchronize/);
  });

  it("imports raster bytes through the serialized binary transport and adopts one full-canvas generation", async () => {
    const pixels = new Uint8ClampedArray(16 * 16 * 4);
    for (let offset = 0; offset < pixels.length; offset += 4) {
      pixels[offset] = 20;
      pixels[offset + 1] = 40;
      pixels[offset + 2] = 60;
      pixels[offset + 3] = 255;
    }
    let receivedBytes: Uint8Array | Uint8ClampedArray | null = null;
    const receivedRequests: NativeSessionRasterImportRequest[] = [];
    const transport: NativeSessionTransport = {
      bootstrap: async () => makeFrame(0, 0, 0, "raster-session"),
      execute: async () => {
        throw new Error("JSON frame execution is not expected in this test");
      },
      importRasterRgba: async (request, bytes) => {
        receivedRequests.push(request);
        receivedBytes = bytes;
        return makeFrame(
          request.sequence,
          request.expectedStateRevision + 1,
          request.expectedDocumentGeneration + 1,
          request.sessionId,
          request.width,
          request.height,
          request.documentName,
          new Uint8Array(bytes),
        );
      },
      readLayerThumbnail: unusedBinaryRead,
      renderExportBuffer: unusedBinaryRead,
      exportLumen: async () => "{}",
    };
    const client = new NativeEngineSessionClient(transport);

    await client.bootstrap();
    client.consumePendingDamageRect();
    const frame = await client.importRasterRgba(16, 16, pixels, "foto-óleo.png");

    assert.equal(receivedBytes, pixels);
    assert.equal(receivedRequests[0]?.protocolVersion, NATIVE_ENGINE_SESSION_PROTOCOL_VERSION);
    assert.equal(receivedRequests[0]?.sequence, 1);
    assert.equal(receivedRequests[0]?.expectedStateRevision, 0);
    assert.equal(receivedRequests[0]?.expectedDocumentGeneration, 0);
    assert.equal(receivedRequests[0]?.documentName, "foto-óleo.png");
    assert.equal(frame.sequence, 1);
    assert.equal(frame.fullCanvas, true);
    assert.equal(frame.documentWidth, 16);
    assert.equal(frame.documentHeight, 16);
    assert.equal(client.snapshot.documentGeneration, 1);
    assert.equal(client.snapshot.documentName, "foto-óleo.png");
    assert.deepEqual(Array.from(client.getCompositedPixels()), Array.from(pixels));
    assert.deepEqual(client.consumePendingDamageRect(), { x: 0, y: 0, width: 16, height: 16 });

    await assert.rejects(
      () => client.importRasterRgba(16, 16, new Uint8Array(12), "invalid.png"),
      /width \* height \* 4/,
    );
    assert.equal(client.isResyncRequired, false);
  });

  it("requires resynchronization after a raw raster import response is lost after host commit", async () => {
    let bootstrapCount = 0;
    const pixels = new Uint8Array(16 * 16 * 4).fill(255);
    const transport: NativeSessionTransport = {
      bootstrap: async () => {
        bootstrapCount++;
        return bootstrapCount === 1
          ? makeFrame(0, 0, 0, "raster-resync-session")
          : makeFrame(1, 1, 1, "raster-resync-session", 16, 16, "committed.png", pixels);
      },
      execute: async () => {
        throw new Error("unexpected execute");
      },
      importRasterRgba: async () => {
        throw new Error("simulated raw IPC response lost after host commit");
      },
      readLayerThumbnail: unusedBinaryRead,
      renderExportBuffer: unusedBinaryRead,
      exportLumen: async () => "{}",
    };
    const client = new NativeEngineSessionClient(transport);
    await client.bootstrap();
    await assert.rejects(
      () => client.importRasterRgba(16, 16, pixels, "committed.png"),
      /response lost after host commit/,
    );
    assert.equal(client.isResyncRequired, true);
    await assert.rejects(
      () => client.importRasterRgba(16, 16, pixels, "retry.png"),
      /call resynchronize/,
    );

    const synchronized = await client.resynchronize();
    assert.equal(synchronized.sequence, 1);
    assert.equal(client.snapshot.documentGeneration, 1);
    assert.equal(client.snapshot.documentName, "committed.png");
    assert.equal(client.isResyncRequired, false);
    assert.deepEqual(Array.from(client.getCompositedPixels()), Array.from(pixels));
  });

  it("applies tight dirty RGBA rows to the owned cache before notifying state and damage subscribers", async () => {
    const initialPixels = Uint8Array.from({ length: 16 }, (_, index) => index + 1);
    const dirtyPixels = Uint8Array.from([101, 102, 103, 104, 105, 106, 107, 108]);
    const transport: NativeSessionTransport = {
      bootstrap: async () => makeFullFrameWithPixels(0, 0, 0, "cache-session", initialPixels),
      execute: async (request) => {
        if (request.sequence === 1) {
          return makeDirtyFrame(
            1, 1, 0, "cache-session",
            { x: 1, y: 0, width: 1, height: 2 },
            dirtyPixels,
          );
        }
        assert.equal(request.sequence, 2);
        return makeDirtyFrame(
          2, 2, 0, "cache-session",
          { x: 0, y: 1, width: 1, height: 1 },
          Uint8Array.from([201, 202, 203, 204]),
        );
      },
      importRasterRgba: async () => {
        throw new Error("raster import is not configured for this test");
      },
      readLayerThumbnail: unusedBinaryRead,
      renderExportBuffer: unusedBinaryRead,
      exportLumen: async () => "{}",
    };
    const client = new NativeEngineSessionClient(transport);
    let stateNotifications = 0;
    let damageNotifications = 0;
    client.subscribe(() => {
      stateNotifications++;
      // The pixel cache must already reflect a dirty frame when observers run.
      if (client.snapshot.stateRevision === 1) {
        assert.equal(client.getCompositedPixels()[4], 101);
      }
    });
    client.subscribeDamage(() => damageNotifications++);

    await client.bootstrap();
    assert.deepEqual(Array.from(client.getCompositedPixels()), Array.from(initialPixels));
    assert.deepEqual(client.consumePendingDamageRect(), { x: 0, y: 0, width: 2, height: 2 });
    assert.equal(stateNotifications, 1);
    assert.equal(damageNotifications, 1);

    const ownedCache = client.getCompositedPixels();
    await client.execute([{ kind: "pointer_down", sample: {
      x: 1, y: 1, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 1,
    } }]);

    assert.equal(client.getCompositedPixels(), ownedCache);
    assert.deepEqual(Array.from(client.getCompositedPixels()), [
      1, 2, 3, 4, 101, 102, 103, 104,
      9, 10, 11, 12, 105, 106, 107, 108,
    ]);
    assert.deepEqual(client.getLastDamageRect(), { x: 1, y: 0, width: 1, height: 2 });

    await client.execute([{ kind: "pointer_move_batch", samples: [{
      x: 2, y: 2, pressure: 0.6, tiltX: 0, tiltY: 0, timestampMs: 2,
    }] }]);
    assert.deepEqual(Array.from(client.getCompositedPixels()), [
      1, 2, 3, 4, 101, 102, 103, 104,
      201, 202, 203, 204, 105, 106, 107, 108,
    ]);
    assert.deepEqual(client.getLastDamageRect(), { x: 0, y: 1, width: 1, height: 1 });
    // Two unconsumed dirty frames are merged into one safe upload rectangle.
    assert.deepEqual(client.consumePendingDamageRect(), { x: 0, y: 0, width: 2, height: 2 });
    assert.equal(stateNotifications, 3);
    assert.equal(damageNotifications, 3);
  });

  it("replaces the pixel cache and publishes full damage after same-session resynchronization", async () => {
    const before = Uint8Array.from({ length: 16 }, () => 7);
    const after = Uint8Array.from({ length: 16 }, () => 9);
    let bootstrapCount = 0;
    const transport: NativeSessionTransport = {
      bootstrap: async () => {
        bootstrapCount++;
        return bootstrapCount === 1
          ? makeFullFrameWithPixels(0, 0, 0, "resync-cache-session", before)
          : makeFullFrameWithPixels(1, 1, 0, "resync-cache-session", after);
      },
      execute: async () => {
        throw new Error("simulated lost IPC response");
      },
      importRasterRgba: async () => {
        throw new Error("raster import is not configured for this test");
      },
      readLayerThumbnail: unusedBinaryRead,
      renderExportBuffer: unusedBinaryRead,
      exportLumen: async () => "{}",
    };
    const client = new NativeEngineSessionClient(transport);
    let damageNotifications = 0;
    client.subscribe(() => {
      if (client.snapshot.stateRevision === 1) {
        assert.equal(client.isResyncRequired, false);
      }
    });
    client.subscribeDamage(() => damageNotifications++);

    await client.bootstrap();
    client.consumePendingDamageRect();
    await assert.rejects(
      () => client.execute([{ kind: "undo" }]),
      /simulated lost IPC response/,
    );
    await client.resynchronize();

    assert.deepEqual(Array.from(client.getCompositedPixels()), Array.from(after));
    assert.deepEqual(client.consumePendingDamageRect(), { x: 0, y: 0, width: 2, height: 2 });
    assert.equal(damageNotifications, 2);
    assert.equal(client.isResyncRequired, false);
  });

  it("samples the accepted composited cache and commits the eyedropper color atomically through FIFO", async () => {
    const width = 128;
    const height = 128;
    const sessionId = "sample-session";
    const pixels = new Uint8Array(width * height * 4);
    pixels.set([1, 2, 3, 10], 0);
    pixels.set([4, 5, 6, 20], 4);
    pixels.set([11, 12, 13, 40], (100 * width + 100) * 4);
    let revision = 0;
    const requests: NativeSessionRequest[] = [];
    const transport: NativeSessionTransport & { requests: NativeSessionRequest[] } = {
      requests,
      bootstrap: async () => makeFrame(0, 0, 0, sessionId),
      execute: async (request) => {
        requests.push(request);
        revision = request.sequence;
        return makeFrame(
          request.sequence, revision, 1, sessionId,
          width, height, "Sample document", pixels,
        );
      },
      importRasterRgba: async () => {
        throw new Error("Raster import is not part of the eyedropper test.");
      },
      readLayerThumbnail: unusedBinaryRead,
      renderExportBuffer: unusedBinaryRead,
      exportLumen: async () => "{}",
    };
    const client = new NativeEngineSessionClient(transport);
    await client.bootstrap();
    await client.execute([{ kind: "create_document", spec: {
      width, height, seedStarterArtwork: false,
    } }]);

    const sampled = await client.sampleColorAt(1.9, -100);
    assert.deepEqual(sampled, { r: 4, g: 5, b: 6, a: 255 });
    assert.deepEqual(requests[1]?.operations, [
      { kind: "set_active_color", color: sampled },
    ]);
    assert.equal(client.snapshot.stateRevision, 2);

    const clamped = await client.sampleColorAt(100, 100);
    assert.deepEqual(clamped, { r: 11, g: 12, b: 13, a: 255 });
    assert.deepEqual(requests[2]?.operations, [
      { kind: "set_active_color", color: clamped },
    ]);
    assert.equal(client.snapshot.stateRevision, 3);
  });

  it("returns the legacy white eyedropper value without mutation when no document is open", async () => {
    const transport = new FakeTransport();
    const client = new NativeEngineSessionClient(transport);
    await client.bootstrap();

    assert.deepEqual(await client.sampleColorAt(0, 0), { r: 255, g: 255, b: 255, a: 255 });
    assert.equal(transport.requests.length, 0);
    assert.equal(client.snapshot.stateRevision, 0);
  });

  it("reads layer thumbnails and rendered export buffers as revision-guarded RGBA8 binary payloads", async () => {
    const transport = new FakeTransport();
    const client = new NativeEngineSessionClient(transport);
    await client.bootstrap();
    await client.execute([{ kind: "create_document", spec: {
      width: 128, height: 128, seedStarterArtwork: false,
    } }]);

    const thumbnail = await client.readLayerThumbnailPixels(2, 38, 28);
    assert.equal(thumbnail.byteLength, 38 * 28 * 4);
    assert.equal(thumbnail[0], 77);
    assert.equal(transport.thumbnailRequests.length, 1);
    assert.equal(transport.thumbnailRequests[0]?.layerUid, 2);
    assert.equal(transport.thumbnailRequests[0]?.width, 38);
    assert.equal(transport.thumbnailRequests[0]?.height, 28);
    assert.equal(transport.thumbnailRequests[0]?.expectedStateRevision, 1);
    assert.equal(transport.thumbnailRequests[0]?.expectedDocumentGeneration, 1);

    const rendered = await client.renderExportBuffer({
      includePaper: false,
      onlyActiveLayer: true,
      scale: 2,
    });
    assert.deepEqual({ width: rendered.width, height: rendered.height }, { width: 4, height: 4 });
    assert.equal(rendered.buffer.byteLength, 4 * 4 * 4);
    assert.equal(rendered.buffer[0], 129);
    assert.equal(transport.exportBufferRequests.length, 1);
    assert.equal(transport.exportBufferRequests[0]?.includePaper, false);
    assert.equal(transport.exportBufferRequests[0]?.onlyActiveLayer, true);
    assert.equal(transport.exportBufferRequests[0]?.scale, 2);
    assert.equal(transport.exportBufferRequests[0]?.expectedStateRevision, 1);
    assert.equal(transport.exportBufferRequests[0]?.expectedRenderRevision, 1);
    assert.equal(client.snapshot.stateRevision, 1);
  });

  it("rejects stale binary read acknowledgements without mutating the native session state", async () => {
    const transport = new FakeTransport();
    const client = new NativeEngineSessionClient({
      bootstrap: () => transport.bootstrap(),
      execute: (request) => transport.execute(request),
      importRasterRgba: (request, bytes) => transport.importRasterRgba(request, bytes),
      readLayerThumbnail: async (request) => makeBinaryRead(
        NativeSessionBinaryReadKind.LayerThumbnail,
        request.sessionId,
        request.expectedStateRevision - 1,
        request.expectedRenderRevision,
        request.expectedDocumentGeneration,
        request.width,
        request.height,
        request.layerUid,
      ),
      renderExportBuffer: (request) => transport.renderExportBuffer(request),
      exportLumen: () => transport.exportLumen(),
    });
    await client.bootstrap();
    await client.execute([{ kind: "create_document", spec: {
      width: 128, height: 128, seedStarterArtwork: false,
    } }]);

    await assert.rejects(() => client.readLayerThumbnailPixels(2, 38, 28), /does not match/);
    assert.equal(client.snapshot.stateRevision, 1);
    assert.equal(client.isResyncRequired, false);
  });

  it("serializes overlapping requests FIFO and advances revisions after each acknowledgement", async () => {
    const transport = new FakeTransport();
    const client = new NativeEngineSessionClient(transport);
    await client.bootstrap();

    const first = client.execute([{ kind: "pointer_down", sample: {
      x: 10, y: 10, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 1,
    } }]);
    const second = client.execute([{ kind: "pointer_cancel" }]);
    const [firstFrame, secondFrame] = await Promise.all([first, second]);

    assert.deepEqual(transport.requests.map((request) => request.sequence), [1, 2]);
    assert.deepEqual(transport.requests.map((request) => request.expectedStateRevision), [0, 1]);
    assert.equal(firstFrame.stateRevision, 1);
    assert.equal(secondFrame.stateRevision, 2);
    assert.equal(client.snapshot.stateRevision, 2);
  });

  it("serializes export behind document mutations without advancing state revisions", async () => {
    const transport = new FakeTransport();
    const client = new NativeEngineSessionClient(transport);
    await client.bootstrap();

    const create = client.execute([{ kind: "create_document", spec: {
      width: 128, height: 128, seedStarterArtwork: false,
    } }]);
    const exportPromise = client.exportLumen();
    await create;
    const json = await exportPromise;

    assert.equal(JSON.parse(json).generation, 1);
    assert.equal(transport.exports, 1);
    assert.equal(client.snapshot.stateRevision, 1);
    assert.equal(client.snapshot.documentGeneration, 1);
  });

  it("requires full resynchronization after an IPC response is lost after host commit", async () => {
    const transport = new FakeTransport();
    const client = new NativeEngineSessionClient(transport);
    await client.bootstrap();
    transport.failOneRequest();

    const operation = [{ kind: "undo" }] as const;
    await assert.rejects(() => client.execute(operation), /response lost after host commit/);
    assert.equal(client.snapshot.stateRevision, 0);
    assert.equal(client.isResyncRequired, true);
    await assert.rejects(() => client.execute(operation), /call resynchronize/);

    const synchronized = await client.resynchronize();
    assert.equal(synchronized.sequence, 1);
    assert.equal(synchronized.stateRevision, 1);
    assert.equal(client.isResyncRequired, false);

    const nextOperation = await client.execute(operation);
    assert.equal(nextOperation.sequence, 2);
    assert.equal(nextOperation.stateRevision, 2);
    assert.deepEqual(transport.requests.map((request) => request.sequence), [1, 2]);
  });

  it("rejects frames with a state or generation mismatch without adopting them", async () => {
    const transport = new FakeTransport();
    const client = new NativeEngineSessionClient({
      bootstrap: () => transport.bootstrap(),
      execute: async () => makeFrame(1, 3, 0, "fake-session"),
      importRasterRgba: (request, rgbaBytes) => transport.importRasterRgba(request, rgbaBytes),
      readLayerThumbnail: (request) => transport.readLayerThumbnail(request),
      renderExportBuffer: (request) => transport.renderExportBuffer(request),
      exportLumen: () => transport.exportLumen(),
    });
    await client.bootstrap();

    await assert.rejects(
      () => client.execute([{ kind: "undo" }]),
      /did not advance exactly once/,
    );
    assert.equal(client.snapshot.stateRevision, 0);
  });

  it("correlates pointer batches with their existing sequence ACK and measures request-to-adopt duration", async () => {
    const transport = new FakeTransport();
    const clock = [10, 18, 20, 35];
    const client = new NativeEngineSessionClient(transport, () => clock.shift() ?? 35);
    const events: Array<Parameters<Parameters<typeof client.subscribePointerDelivery>[0]>[0]> = [];
    client.subscribePointerDelivery((event) => events.push(event));
    await client.bootstrap();

    await client.execute([{ kind: "pointer_down", sample: {
      x: 1, y: 2, pressure: 0.4, tiltX: 2, tiltY: -3, timestampMs: 100,
    } }]);
    await client.execute([{ kind: "pointer_move_batch", samples: [
      { x: 2, y: 3, pressure: 0.5, tiltX: 3, tiltY: -4, timestampMs: 103 },
      { x: 3, y: 4, pressure: 0.6, tiltX: 4, tiltY: -5, timestampMs: 107 },
      { x: 4, y: 5, pressure: 0.7, tiltX: 5, tiltY: -6, timestampMs: 110 },
    ] }]);

    assert.deepEqual(transport.requests.map((request) => request.sequence), [1, 2]);
    assert.deepEqual(events.map((event) => event.stage), [
      "submitted", "acknowledged", "submitted", "acknowledged",
    ]);
    assert.equal(events[0]?.requestId, "fake-session:1");
    assert.equal(events[0]?.pointerSampleCount, 1);
    assert.equal(events[1]?.stage, "acknowledged");
    if (events[1]?.stage === "acknowledged") {
      assert.equal(events[1].acknowledgedSequence, 1);
      assert.equal(events[1].roundTripMs, 8);
      assert.equal(events[1].stateRevision, 1);
    }
    assert.equal(events[2]?.requestId, "fake-session:2");
    assert.equal(events[2]?.pointerSampleCount, 3);
    assert.equal(events[2]?.firstSampleTimestampMs, 103);
    assert.equal(events[2]?.lastSampleTimestampMs, 110);
    assert.equal(events[3]?.stage, "acknowledged");
    if (events[3]?.stage === "acknowledged") {
      assert.equal(events[3].acknowledgedSequence, 2);
      assert.equal(events[3].roundTripMs, 15);
      assert.equal(events[3].stateRevision, 2);
    }
  });

  it("marks a pointer batch unconfirmed when its IPC response is lost after host commit", async () => {
    const transport = new FakeTransport();
    transport.failOneRequest();
    const clock = [100, 125];
    const client = new NativeEngineSessionClient(transport, () => clock.shift() ?? 125);
    const events: Array<Parameters<Parameters<typeof client.subscribePointerDelivery>[0]>[0]> = [];
    client.subscribePointerDelivery((event) => events.push(event));
    await client.bootstrap();

    await assert.rejects(
      () => client.execute([{ kind: "pointer_move_batch", samples: [
        { x: 8, y: 9, pressure: 0.8, tiltX: 10, tiltY: -12, timestampMs: 250 },
        { x: 9, y: 10, pressure: 0.7, tiltX: 11, tiltY: -13, timestampMs: 254 },
      ] }]),
      /response lost after host commit/,
    );

    assert.equal(client.isResyncRequired, true);
    assert.deepEqual(events.map((event) => event.stage), ["submitted", "unconfirmed"]);
    assert.equal(events[1]?.pointerSampleCount, 2);
    assert.equal(events[1]?.stage, "unconfirmed");
    if (events[1]?.stage === "unconfirmed") {
      assert.equal(events[1].acknowledgedSequence, null);
      assert.equal(events[1].roundTripMs, 25);
    }
  });
});
