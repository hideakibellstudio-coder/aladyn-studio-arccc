import {
  decodeNativeSessionBinaryRead,
  decodeNativeSessionFrame,
  NativeSessionBinaryReadKind,
  NATIVE_ENGINE_SESSION_MAX_EXPORT_BYTES,
  NATIVE_ENGINE_SESSION_MAX_THUMBNAIL_BYTES,
  NATIVE_ENGINE_SESSION_MAX_THUMBNAIL_DIMENSION,
  NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
  NativeSessionProtocolError,
  validateNativeSessionRequest,
  type NativeEngineSnapshot,
  type NativeSessionExportBufferRequest,
  type NativeSessionFrameResponse,
  type NativeSessionLayerThumbnailRequest,
  type NativeSessionOperation,
  type NativeSessionRasterImportRequest,
  type NativeSessionReadGuard,
  type NativeSessionRequest,
} from "./boundary/contracts/native-session";
import type {
  NativePointerDeliveryCompletionEvent,
  NativePointerDeliveryEvent,
  NativePointerDeliveryFrame,
  NativePointerDeliverySubmissionEvent,
} from "./boundary/contracts/pointer-delivery";

export interface NativeSessionTransport {
  bootstrap(): Promise<ArrayBuffer | ArrayBufferView>;
  execute(request: NativeSessionRequest): Promise<ArrayBuffer | ArrayBufferView>;
  importRasterRgba(
    request: NativeSessionRasterImportRequest,
    rgbaBytes: Uint8Array | Uint8ClampedArray,
  ): Promise<ArrayBuffer | ArrayBufferView>;
  readLayerThumbnail(request: NativeSessionLayerThumbnailRequest): Promise<ArrayBuffer | ArrayBufferView>;
  renderExportBuffer(request: NativeSessionExportBufferRequest): Promise<ArrayBuffer | ArrayBufferView>;
  exportLumen(): Promise<string>;
}

type TauriInvokeOptions = {
  headers?: Record<string, string>;
};

type TauriInvoke = <T>(
  command: string,
  args?: Record<string, unknown> | ArrayBuffer | ArrayBufferView,
  options?: TauriInvokeOptions,
) => Promise<T>;
type TauriGlobal = {
  __TAURI__?: {
    core?: {
      invoke?: TauriInvoke;
    };
  };
};

function getTauriInvoke(): TauriInvoke {
  if (typeof window === "undefined") {
    throw new NativeSessionProtocolError(
      "TAURI_ENVIRONMENT_REQUIRED",
      "The native Engine session transport is only available inside the Tauri desktop runtime.",
    );
  }
  const invoke = (window as unknown as TauriGlobal).__TAURI__?.core?.invoke;
  if (typeof invoke !== "function") {
    throw new NativeSessionProtocolError(
      "TAURI_INVOKE_UNAVAILABLE",
      "The Tauri global invoke API is unavailable; enable withGlobalTauri or inject an explicit transport.",
    );
  }
  return invoke;
}

export function createTauriNativeSessionTransport(
  invoke: TauriInvoke = getTauriInvoke(),
): NativeSessionTransport {
  return {
    bootstrap: () => invoke<ArrayBuffer>("native_session_bootstrap"),
    execute: (request) => invoke<ArrayBuffer>("native_session_frame", { request }),
    importRasterRgba: (request, rgbaBytes) => {
      // Uint8ClampedArray from Canvas ImageData is re-viewed, not copied.
      const rawBytes = rgbaBytes instanceof Uint8Array
        ? rgbaBytes
        : new Uint8Array(rgbaBytes.buffer, rgbaBytes.byteOffset, rgbaBytes.byteLength);
      return invoke<ArrayBuffer>(
        "native_session_import_raster",
        rawBytes,
        {
          headers: {
            "x-aladyn-protocol-version": String(request.protocolVersion),
            "x-aladyn-session-id": request.sessionId,
            "x-aladyn-sequence": String(request.sequence),
            "x-aladyn-state-revision": String(request.expectedStateRevision),
            "x-aladyn-document-generation": String(request.expectedDocumentGeneration),
            "x-aladyn-width": String(request.width),
            "x-aladyn-height": String(request.height),
            "x-aladyn-document-name": encodeURIComponent(request.documentName),
          },
        },
      );
    },
    readLayerThumbnail: (request) =>
      invoke<ArrayBuffer>("native_session_read_layer_thumbnail", { request }),
    renderExportBuffer: (request) =>
      invoke<ArrayBuffer>("native_session_render_export_buffer", { request }),
    exportLumen: () => invoke<string>("native_session_export_lumen"),
  };
}

function validateFullCanvasFrame(frame: NativeSessionFrameResponse): void {
  if (!frame.fullCanvas || !frame.rect ||
    frame.rect.x !== 0 || frame.rect.y !== 0 ||
    frame.rect.width !== frame.documentWidth ||
    frame.rect.height !== frame.documentHeight ||
    frame.pixels.byteLength !== frame.documentWidth * frame.documentHeight * 4) {
    throw new NativeSessionProtocolError(
      "INVALID_BOOTSTRAP_PIXELS",
      "Native session synchronization must provide a complete RGBA8 canvas snapshot.",
    );
  }
}

/**
 * Ordered client for one native Engine owner.
 *
 * Requests are serialized FIFO. Revisions advance only after a valid ACK.
 * Any transport or response failure is treated as an uncertain commit: no
 * mutation is replayed and the caller must explicitly resynchronize from the
 * host's current full snapshot before submitting another frame.
 */
type NativeSessionRect = NonNullable<NativeSessionFrameResponse["rect"]>;

function monotonicNowMs(): number {
  return typeof performance !== "undefined" ? performance.now() : Date.now();
}

function getPointerDeliveryFrame(
  request: NativeSessionRequest,
): NativePointerDeliveryFrame | null {
  let pointerOperationCount = 0;
  let pointerSampleCount = 0;
  let firstSampleTimestampMs: number | null = null;
  let lastSampleTimestampMs: number | null = null;

  const recordTimestamp = (timestampMs: number) => {
    if (firstSampleTimestampMs === null) firstSampleTimestampMs = timestampMs;
    lastSampleTimestampMs = timestampMs;
  };

  for (const operation of request.operations) {
    if (operation.kind === "pointer_down") {
      pointerOperationCount += 1;
      pointerSampleCount += 1;
      recordTimestamp(operation.sample.timestampMs);
    } else if (operation.kind === "pointer_move_batch") {
      pointerOperationCount += 1;
      pointerSampleCount += operation.samples.length;
      for (const sample of operation.samples) recordTimestamp(sample.timestampMs);
    }
  }

  if (pointerSampleCount === 0 || firstSampleTimestampMs === null ||
    lastSampleTimestampMs === null) {
    return null;
  }

  return {
    requestId: request.sessionId + ":" + request.sequence,
    sessionId: request.sessionId,
    sequence: request.sequence,
    pointerOperationCount,
    pointerSampleCount,
    firstSampleTimestampMs,
    lastSampleTimestampMs,
  };
}

export class NativeEngineSessionClient {
  private readonly transport: NativeSessionTransport;
  private readonly now: () => number;
  private readonly listeners = new Set<() => void>();
  private readonly damageListeners = new Set<() => void>();
  private readonly pointerDeliveryListeners = new Set<(event: NativePointerDeliveryEvent) => void>();
  private queue: Promise<void> = Promise.resolve();
  private snapshotValue: NativeEngineSnapshot | null = null;
  private lastFrameValue: NativeSessionFrameResponse | null = null;
  private compositedPixelsValue: Uint8ClampedArray | null = null;
  private pendingDamageRect: NativeSessionRect | null = null;
  private sequence = 0;
  private needsResync = false;

  constructor(
    transport: NativeSessionTransport,
    now: () => number = monotonicNowMs,
  ) {
    this.transport = transport;
    this.now = now;
  }

  get isBootstrapped(): boolean {
    return this.snapshotValue !== null;
  }

  get isResyncRequired(): boolean {
    return this.needsResync;
  }

  get snapshot(): NativeEngineSnapshot {
    if (!this.snapshotValue) {
      throw new NativeSessionProtocolError(
        "SESSION_NOT_BOOTSTRAPPED",
        "Call bootstrap() before submitting native Engine operations.",
      );
    }
    return this.snapshotValue;
  }

  /** Compatibility read for consumers that use the existing Bridge naming. */
  getSnapshot(): NativeEngineSnapshot {
    return this.snapshot;
  }

  /** Read the latest accepted damage rectangle without consuming pending damage. */
  getLastDamageRect(): NativeSessionRect | null {
    const rect = this.lastFrameValue?.rect ?? null;
    return rect ? { ...rect } : null;
  }

  /** Layer-group classification is derived from the canonical session snapshot. */
  isGroup(uid: number): boolean {
    return this.snapshot.layers.some((layer) => layer.uid === uid && layer.nodeType === "group");
  }

  get lastFrame(): NativeSessionFrameResponse {
    if (!this.lastFrameValue) {
      throw new NativeSessionProtocolError(
        "SESSION_NOT_BOOTSTRAPPED",
        "No native Engine frame has been received yet.",
      );
    }
    return this.lastFrameValue;
  }

  /**
   * Subscribe to accepted session snapshots. Notifications run only after the
   * frame, revisions, and composited pixel cache have been adopted atomically.
   */
  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  /** Subscribe to accepted pixel damage (full bootstrap/resync or dirty rect). */
  subscribeDamage(listener: () => void): () => void {
    this.damageListeners.add(listener);
    return () => this.damageListeners.delete(listener);
  }

  /**
   * Observe pointer-containing frames at the existing request/ACK boundary.
   * This adds no IPC calls and does not change batching or frame sequencing.
   */
  subscribePointerDelivery(listener: (event: NativePointerDeliveryEvent) => void): () => void {
    this.pointerDeliveryListeners.add(listener);
    return () => this.pointerDeliveryListeners.delete(listener);
  }

  private emitPointerDelivery(event: NativePointerDeliveryEvent): void {
    for (const listener of this.pointerDeliveryListeners) {
      // Diagnostics must never change painting success or turn a valid ACK into a failure.
      try {
        listener(event);
      } catch {
        // Isolate observer failures from the serialized native session.
      }
    }
  }

  /**
   * Read-only-by-contract RGBA8 cache for the latest accepted frame.
   * The returned view is owned by this client and updated in place for dirty
   * frames; callers must not mutate it.
   */
  getCompositedPixels(): Uint8ClampedArray {
    if (!this.compositedPixelsValue) {
      throw new NativeSessionProtocolError(
        "SESSION_PIXELS_NOT_BOOTSTRAPPED",
        "Call bootstrap() before reading the native composited pixel cache.",
      );
    }
    return this.compositedPixelsValue;
  }

  /** Return and clear the union of unconsumed pixel damage notifications. */
  consumePendingDamageRect(): NativeSessionRect | null {
    const rect = this.pendingDamageRect;
    this.pendingDamageRect = null;
    return rect ? { ...rect } : null;
  }

  async bootstrap(): Promise<NativeSessionFrameResponse> {
    if (this.snapshotValue) {
      throw new NativeSessionProtocolError(
        "SESSION_ALREADY_BOOTSTRAPPED",
        "A client is bound to one native session; use resynchronize() after the initial bootstrap.",
      );
    }

    const frame = decodeNativeSessionFrame(await this.transport.bootstrap());
    if (frame.sequence !== 0 || frame.stateRevision !== 0 ||
      frame.snapshot.stateRevision !== 0 || frame.snapshot.documentGeneration !== 0) {
      throw new NativeSessionProtocolError(
        "INVALID_BOOTSTRAP_REVISION",
        "A new native session must start at sequence/revision/generation zero.",
      );
    }
    if (frame.snapshot.sessionId.trim().length === 0) {
      throw new NativeSessionProtocolError("INVALID_SESSION_ID", "Bootstrap returned an empty session id.");
    }
    validateFullCanvasFrame(frame);

    this.adoptFrame(frame);
    return frame;
  }

  /**
   * Re-reads the same host session after a possibly lost IPC response.
   * The host does not reset its Engine; it returns the current session state
   * and full RGBA buffer with its last acknowledged sequence/revisions.
   */
  resynchronize(): Promise<NativeSessionFrameResponse> {
    const result = this.queue.then(() => this.resynchronizeNow());
    this.queue = result.then(() => undefined, () => undefined);
    return result;
  }

  execute(operations: readonly NativeSessionOperation[]): Promise<NativeSessionFrameResponse> {
    const result = this.queue.then(() => this.executeNow(operations));
    this.queue = result.then(() => undefined, () => undefined);
    return result;
  }

  importRasterRgba(
    width: number,
    height: number,
    rgbaBytes: Uint8Array | Uint8ClampedArray,
    documentName = "Imagem Importada",
  ): Promise<NativeSessionFrameResponse> {
    const result = this.queue.then(() =>
      this.importRasterRgbaNow(width, height, rgbaBytes, documentName),
    );
    this.queue = result.then(() => undefined, () => undefined);
    return result;
  }

  exportLumen(): Promise<string> {
    const result = this.queue.then(async () => {
      if (this.needsResync) {
        throw new NativeSessionProtocolError(
          "SESSION_RESYNC_REQUIRED",
          "The previous IPC result was uncertain; call resynchronize() before exporting the document.",
        );
      }
      if (!this.snapshot.hasOpenDocument) {
        throw new NativeSessionProtocolError("NO_OPEN_DOCUMENT", "Cannot export without an open document.");
      }
      return this.transport.exportLumen();
    });
    this.queue = result.then(() => undefined, () => undefined);
    return result;
  }

  /**
   * Matches the synchronous Bridge eyedropper semantics over the accepted
   * composited cache, then commits the sampled primary color through the same
   * FIFO owner queue. No independent pixel query can race a pending frame.
   */
  sampleColorAt(
    x: number,
    y: number,
  ): Promise<Extract<NativeSessionOperation, { kind: "set_active_color" }>["color"]> {
    const result = this.queue.then(async () => {
      if (this.needsResync) {
        throw new NativeSessionProtocolError(
          "SESSION_RESYNC_REQUIRED",
          "The previous IPC result was uncertain; call resynchronize() before sampling the native canvas.",
        );
      }

      const current = this.snapshot;
      if (!current.hasOpenDocument) {
        return { r: 255, g: 255, b: 255, a: 255 };
      }

      const width = current.canvasWidth;
      const height = current.canvasHeight;
      const pixels = this.getCompositedPixels();
      if (width < 1 || height < 1 || pixels.byteLength !== width * height * 4) {
        throw new NativeSessionProtocolError(
          "INVALID_COMPOSITED_CACHE",
          "Native eyedropper cache must match the current document dimensions.",
        );
      }

      // Rust's float-to-usize cast maps NaN to zero; infinities saturate and
      // are then clamped to the final valid pixel, matching the facade.
      const floorOrZero = (value: number): number => Number.isNaN(value) ? 0 : Math.floor(value);
      const pixelX = Math.max(0, Math.min(width - 1, floorOrZero(x)));
      const pixelY = Math.max(0, Math.min(height - 1, floorOrZero(y)));
      const offset = (pixelY * width + pixelX) * 4;
      const color = {
        r: pixels[offset]!,
        g: pixels[offset + 1]!,
        b: pixels[offset + 2]!,
        a: 255,
      };

      await this.executeNow([{ kind: "set_active_color", color }]);
      return color;
    });
    this.queue = result.then(() => undefined, () => undefined);
    return result;
  }

  readLayerThumbnailPixels(
    layerUid: number,
    width: number,
    height: number,
  ): Promise<Uint8ClampedArray> {
    const result = this.queue.then(async () => {
      this.assertReadableSession();
      if (!Number.isSafeInteger(layerUid) || layerUid < 1 || layerUid > 0xffff_ffff ||
        !Number.isSafeInteger(width) || width < 1 || width > NATIVE_ENGINE_SESSION_MAX_THUMBNAIL_DIMENSION ||
        !Number.isSafeInteger(height) || height < 1 || height > NATIVE_ENGINE_SESSION_MAX_THUMBNAIL_DIMENSION ||
        width * height * 4 > NATIVE_ENGINE_SESSION_MAX_THUMBNAIL_BYTES) {
        throw new NativeSessionProtocolError(
          "INVALID_THUMBNAIL_READ",
          "Thumbnail UID must be a positive u32; dimensions must be in [1,512] and payload at most 1 MiB.",
        );
      }

      const guard = this.createReadGuard();
      const request: NativeSessionLayerThumbnailRequest = { ...guard, layerUid, width, height };
      const response = decodeNativeSessionBinaryRead(await this.transport.readLayerThumbnail(request));
      this.validateBinaryReadResponse(
        response,
        NativeSessionBinaryReadKind.LayerThumbnail,
        guard,
        layerUid,
        width,
        height,
      );
      return new Uint8ClampedArray(
        response.pixels.buffer,
        response.pixels.byteOffset,
        response.pixels.byteLength,
      );
    });
    this.queue = result.then(() => undefined, () => undefined);
    return result;
  }

  renderExportBuffer(options?: {
    includePaper?: boolean;
    onlyActiveLayer?: boolean;
    scale?: number;
  }): Promise<{ width: number; height: number; buffer: Uint8ClampedArray }> {
    const result = this.queue.then(async () => {
      this.assertReadableSession();
      const current = this.snapshot;
      const requestedScale = options?.scale ?? 1;
      if (!Number.isFinite(requestedScale)) {
        throw new NativeSessionProtocolError("INVALID_EXPORT_SCALE", "Export scale must be finite.");
      }
      const scale = Math.max(0.25, Math.min(4, requestedScale));
      const width = Math.max(1, Math.round(current.canvasWidth * scale));
      const height = Math.max(1, Math.round(current.canvasHeight * scale));
      const expectedBytes = width * height * 4;
      if (!Number.isSafeInteger(expectedBytes) || expectedBytes > NATIVE_ENGINE_SESSION_MAX_EXPORT_BYTES) {
        throw new NativeSessionProtocolError(
          "EXPORT_BUFFER_TOO_LARGE",
          "Rendered export buffer exceeds the 256 MiB native binary-read limit.",
        );
      }

      const guard = this.createReadGuard();
      const request: NativeSessionExportBufferRequest = {
        ...guard,
        ...(options?.includePaper === undefined ? {} : { includePaper: options.includePaper }),
        ...(options?.onlyActiveLayer === undefined ? {} : { onlyActiveLayer: options.onlyActiveLayer }),
        ...(options?.scale === undefined ? {} : { scale: options.scale }),
      };
      const response = decodeNativeSessionBinaryRead(await this.transport.renderExportBuffer(request));
      this.validateBinaryReadResponse(
        response,
        NativeSessionBinaryReadKind.ExportBuffer,
        guard,
        0,
        width,
        height,
      );
      return {
        width: response.width,
        height: response.height,
        buffer: new Uint8ClampedArray(
          response.pixels.buffer,
          response.pixels.byteOffset,
          response.pixels.byteLength,
        ),
      };
    });
    this.queue = result.then(() => undefined, () => undefined);
    return result;
  }

  private assertReadableSession(): void {
    if (this.needsResync) {
      throw new NativeSessionProtocolError(
        "SESSION_RESYNC_REQUIRED",
        "The previous IPC result was uncertain; call resynchronize() before reading native pixels.",
      );
    }
    if (!this.snapshot.hasOpenDocument) {
      throw new NativeSessionProtocolError("NO_OPEN_DOCUMENT", "Cannot read pixels without an open document.");
    }
  }

  private createReadGuard(): NativeSessionReadGuard {
    const current = this.snapshot;
    return {
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: current.sessionId,
      expectedStateRevision: current.stateRevision,
      expectedRenderRevision: current.renderRevision,
      expectedDocumentGeneration: current.documentGeneration,
    };
  }

  private validateBinaryReadResponse(
    response: ReturnType<typeof decodeNativeSessionBinaryRead>,
    kind: NativeSessionBinaryReadKind,
    guard: NativeSessionReadGuard,
    layerUid: number,
    width: number,
    height: number,
  ): void {
    if (response.kind !== kind ||
      response.sessionId !== guard.sessionId ||
      response.stateRevision !== guard.expectedStateRevision ||
      response.renderRevision !== guard.expectedRenderRevision ||
      response.documentGeneration !== guard.expectedDocumentGeneration ||
      response.layerUid !== layerUid ||
      response.width !== width ||
      response.height !== height ||
      response.pixels.byteLength !== width * height * 4) {
      throw new NativeSessionProtocolError(
        "BINARY_READ_RESPONSE_MISMATCH",
        "Native binary read response does not match the requested session, revisions, target, or dimensions.",
      );
    }
  }

  private async importRasterRgbaNow(
    width: number,
    height: number,
    rgbaBytes: Uint8Array | Uint8ClampedArray,
    documentName: string,
  ): Promise<NativeSessionFrameResponse> {
    if (this.needsResync) {
      throw new NativeSessionProtocolError(
        "SESSION_RESYNC_REQUIRED",
        "The previous IPC result was uncertain; call resynchronize() before importing raster pixels.",
      );
    }

    const nameBytes = new TextEncoder().encode(documentName);
    const expectedBytes = width * height * 4;
    if (!Number.isInteger(width) || width < 16 || width > 4096 ||
      !Number.isInteger(height) || height < 16 || height > 4096 ||
      !Number.isSafeInteger(expectedBytes) || expectedBytes > 64 * 1024 * 1024 ||
      rgbaBytes.byteLength !== expectedBytes) {
      throw new NativeSessionProtocolError(
        "INVALID_RASTER_IMPORT",
        "Raster dimensions must be in [16,4096] and RGBA8 bytes must equal width * height * 4 (maximum 64 MiB).",
      );
    }
    if (documentName.trim().length === 0 || nameBytes.byteLength > 1024) {
      throw new NativeSessionProtocolError(
        "INVALID_RASTER_DOCUMENT_NAME",
        "Raster document name must be non-empty and at most 1024 UTF-8 bytes.",
      );
    }

    const current = this.snapshot;
    const request: NativeSessionRasterImportRequest = {
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: current.sessionId,
      sequence: this.sequence + 1,
      expectedStateRevision: current.stateRevision,
      expectedDocumentGeneration: current.documentGeneration,
      width,
      height,
      documentName,
    };

    try {
      const raw = await this.transport.importRasterRgba(request, rgbaBytes);
      const frame = decodeNativeSessionFrame(raw);
      if (frame.sequence !== request.sequence) {
        throw new NativeSessionProtocolError(
          "RASTER_IMPORT_SEQUENCE_MISMATCH",
          "Native raster import acknowledged a different frame sequence.",
        );
      }
      if (frame.snapshot.sessionId !== request.sessionId) {
        throw new NativeSessionProtocolError(
          "RASTER_IMPORT_SESSION_MISMATCH",
          "Native raster import response belongs to a different session.",
        );
      }
      if (frame.stateRevision !== request.expectedStateRevision + 1 ||
        frame.snapshot.stateRevision !== frame.stateRevision) {
        throw new NativeSessionProtocolError(
          "RASTER_IMPORT_REVISION_MISMATCH",
          "Native raster import state revision did not advance exactly once.",
        );
      }
      if (frame.snapshot.documentGeneration !== request.expectedDocumentGeneration + 1) {
        throw new NativeSessionProtocolError(
          "RASTER_IMPORT_GENERATION_MISMATCH",
          "Native raster import must advance documentGeneration exactly once.",
        );
      }
      if (frame.renderRevision !== current.renderRevision + 1 ||
        frame.snapshot.renderRevision !== frame.renderRevision) {
        throw new NativeSessionProtocolError(
          "RASTER_IMPORT_RENDER_REVISION_MISMATCH",
          "Native raster import must advance renderRevision exactly once.",
        );
      }
      validateFullCanvasFrame(frame);
      if (frame.documentWidth !== width || frame.documentHeight !== height ||
        frame.snapshot.documentName !== documentName) {
        throw new NativeSessionProtocolError(
          "RASTER_IMPORT_DIMENSIONS_MISMATCH",
          "Native raster import response does not match the requested document dimensions and name.",
        );
      }

      this.adoptFrame(frame);
      return frame;
    } catch (error) {
      this.needsResync = true;
      throw error;
    }
  }

  private async resynchronizeNow(): Promise<NativeSessionFrameResponse> {
    const current = this.snapshot;
    const frame = decodeNativeSessionFrame(await this.transport.bootstrap());
    if (frame.snapshot.sessionId !== current.sessionId) {
      throw new NativeSessionProtocolError(
        "RESYNC_SESSION_MISMATCH",
        "Resynchronization returned a different native Engine session.",
      );
    }
    if (frame.sequence < this.sequence ||
      frame.stateRevision < current.stateRevision ||
      frame.snapshot.documentGeneration < current.documentGeneration) {
      throw new NativeSessionProtocolError(
        "RESYNC_REVISION_REGRESSION",
        "Resynchronization returned revisions older than the last acknowledged state.",
      );
    }
    validateFullCanvasFrame(frame);
    this.adoptFrame(frame, true);
    return frame;
  }

  private async executeNow(
    operations: readonly NativeSessionOperation[],
  ): Promise<NativeSessionFrameResponse> {
    if (this.needsResync) {
      throw new NativeSessionProtocolError(
        "SESSION_RESYNC_REQUIRED",
        "The previous IPC result was uncertain; call resynchronize() before sending another mutation.",
      );
    }

    const current = this.snapshot;
    const request: NativeSessionRequest = {
      protocolVersion: NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
      sessionId: current.sessionId,
      sequence: this.sequence + 1,
      expectedStateRevision: current.stateRevision,
      expectedDocumentGeneration: current.documentGeneration,
      operations,
    };
    validateNativeSessionRequest(request);

    const pointerDelivery = getPointerDeliveryFrame(request);
    const submittedAtMonotonicMs = pointerDelivery ? this.now() : null;
    if (pointerDelivery && submittedAtMonotonicMs !== null) {
      const submittedEvent: NativePointerDeliverySubmissionEvent = {
        ...pointerDelivery,
        stage: "submitted",
        submittedAtMonotonicMs,
      };
      this.emitPointerDelivery(submittedEvent);
    }

    try {
      const raw = await this.transport.execute(request);
      const frame = decodeNativeSessionFrame(raw);
      if (frame.sequence !== request.sequence) {
        throw new NativeSessionProtocolError(
          "ACK_SEQUENCE_MISMATCH",
          "Native host acknowledged a different frame sequence.",
        );
      }
      if (frame.snapshot.sessionId !== request.sessionId) {
        throw new NativeSessionProtocolError(
          "ACK_SESSION_MISMATCH",
          "Native host response belongs to a different session.",
        );
      }
      if (frame.stateRevision !== request.expectedStateRevision + 1 ||
        frame.snapshot.stateRevision !== frame.stateRevision) {
        throw new NativeSessionProtocolError(
          "ACK_REVISION_MISMATCH",
          "Native host state revision did not advance exactly once.",
        );
      }

      const hasLifecycleOperation = operations.some((operation) =>
        operation.kind === "create_document" ||
        operation.kind === "close_document" ||
        operation.kind === "import_lumen",
      );
      const expectedDocumentGeneration = current.documentGeneration + Number(hasLifecycleOperation);
      if (frame.snapshot.documentGeneration !== expectedDocumentGeneration) {
        throw new NativeSessionProtocolError(
          "ACK_DOCUMENT_GENERATION_MISMATCH",
          "Native host document generation did not match the submitted lifecycle operation.",
        );
      }

      const expectedRenderRevision = current.renderRevision + Number(frame.pixels.byteLength > 0);
      if (frame.renderRevision !== expectedRenderRevision ||
        frame.snapshot.renderRevision !== frame.renderRevision) {
        throw new NativeSessionProtocolError(
          "ACK_RENDER_REVISION_MISMATCH",
          "Native host render revision did not match the returned pixel payload.",
        );
      }

      this.adoptFrame(frame);
      if (pointerDelivery && submittedAtMonotonicMs !== null) {
        const completedAtMonotonicMs = this.now();
        const acknowledgedEvent: NativePointerDeliveryCompletionEvent = {
          ...pointerDelivery,
          stage: "acknowledged",
          submittedAtMonotonicMs,
          completedAtMonotonicMs,
          roundTripMs: Math.max(0, completedAtMonotonicMs - submittedAtMonotonicMs),
          acknowledgedSequence: frame.sequence,
          stateRevision: frame.stateRevision,
          renderRevision: frame.renderRevision,
        };
        this.emitPointerDelivery(acknowledgedEvent);
      }
      return frame;
    } catch (error) {
      if (pointerDelivery && submittedAtMonotonicMs !== null) {
        const completedAtMonotonicMs = this.now();
        const unconfirmedEvent: NativePointerDeliveryCompletionEvent = {
          ...pointerDelivery,
          stage: "unconfirmed",
          submittedAtMonotonicMs,
          completedAtMonotonicMs,
          roundTripMs: Math.max(0, completedAtMonotonicMs - submittedAtMonotonicMs),
          acknowledgedSequence: null,
          stateRevision: null,
          renderRevision: null,
        };
        this.emitPointerDelivery(unconfirmedEvent);
      }
      this.needsResync = true;
      throw error;
    }
  }

  private adoptFrame(frame: NativeSessionFrameResponse, clearResync = false): void {
    const expectedCanvasBytes = frame.documentWidth * frame.documentHeight * 4;
    let hasDamage = false;

    if (!frame.fullCanvas && this.snapshotValue &&
      (this.snapshotValue.canvasWidth !== frame.documentWidth ||
        this.snapshotValue.canvasHeight !== frame.documentHeight)) {
      throw new NativeSessionProtocolError(
        "FRAME_DIMENSIONS_WITHOUT_FULL_PIXELS",
        "Document dimensions changed without a full-canvas RGBA8 payload.",
      );
    }

    if (frame.fullCanvas) {
      if (!frame.rect || frame.rect.x !== 0 || frame.rect.y !== 0 ||
        frame.rect.width !== frame.documentWidth ||
        frame.rect.height !== frame.documentHeight ||
        frame.pixels.byteLength !== expectedCanvasBytes) {
        throw new NativeSessionProtocolError(
          "INVALID_FULL_CANVAS_CACHE_UPDATE",
          "A full-canvas frame must contain exactly documentWidth * documentHeight * 4 RGBA8 bytes.",
        );
      }
      // Replace the cache for bootstrap, resync, and document lifecycle changes.
      this.compositedPixelsValue = new Uint8ClampedArray(frame.pixels);
      this.pendingDamageRect = { ...frame.rect };
      hasDamage = true;
    } else if (frame.pixels.byteLength > 0) {
      const rect = frame.rect;
      const cache = this.compositedPixelsValue;
      if (!rect || !cache || cache.byteLength !== expectedCanvasBytes) {
        throw new NativeSessionProtocolError(
          "DIRTY_FRAME_WITHOUT_COMPATIBLE_CACHE",
          "A dirty frame requires an initialized RGBA8 cache with matching document dimensions.",
        );
      }
      const rowBytes = rect.width * 4;
      for (let row = 0; row < rect.height; row++) {
        const sourceStart = row * rowBytes;
        const targetStart = ((rect.y + row) * frame.documentWidth + rect.x) * 4;
        cache.set(
          frame.pixels.subarray(sourceStart, sourceStart + rowBytes),
          targetStart,
        );
      }
      this.mergeDamageRect(rect);
      hasDamage = true;
    } else if (this.compositedPixelsValue &&
      this.compositedPixelsValue.byteLength !== expectedCanvasBytes) {
      throw new NativeSessionProtocolError(
        "FRAME_DIMENSIONS_WITHOUT_FULL_PIXELS",
        "Document dimensions changed without a full-canvas RGBA8 payload.",
      );
    }

    // Commit state only after the incoming pixel payload has been applied.
    this.sequence = frame.sequence;
    this.snapshotValue = frame.snapshot;
    this.lastFrameValue = frame;
    if (clearResync) this.needsResync = false;

    // Observer failures must not turn an already-confirmed host mutation into
    // an ambiguous IPC result. Each subscriber is isolated from the session.
    this.notifyListeners(this.listeners);
    if (hasDamage) this.notifyListeners(this.damageListeners);
  }

  private mergeDamageRect(rect: NativeSessionRect): void {
    const current = this.pendingDamageRect;
    if (!current) {
      this.pendingDamageRect = { ...rect };
      return;
    }
    const left = Math.min(current.x, rect.x);
    const top = Math.min(current.y, rect.y);
    const right = Math.max(current.x + current.width, rect.x + rect.width);
    const bottom = Math.max(current.y + current.height, rect.y + rect.height);
    this.pendingDamageRect = {
      x: left,
      y: top,
      width: right - left,
      height: bottom - top,
    };
  }

  private notifyListeners(listeners: Set<() => void>): void {
    for (const listener of listeners) {
      try {
        listener();
      } catch (error) {
        console.error("[NativeEngineSessionClient] Session observer failed:", error);
      }
    }
  }
}
