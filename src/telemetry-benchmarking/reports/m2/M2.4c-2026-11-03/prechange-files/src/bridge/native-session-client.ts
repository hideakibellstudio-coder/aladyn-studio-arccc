import {
  decodeNativeSessionFrame,
  NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
  NativeSessionProtocolError,
  validateNativeSessionRequest,
  type NativeEngineSnapshot,
  type NativeSessionFrameResponse,
  type NativeSessionOperation,
  type NativeSessionRequest,
} from "./boundary/contracts/native-session";

export interface NativeSessionTransport {
  bootstrap(): Promise<ArrayBuffer | ArrayBufferView>;
  execute(request: NativeSessionRequest): Promise<ArrayBuffer | ArrayBufferView>;
  exportLumen(): Promise<string>;
}

type TauriInvoke = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;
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

export function createTauriNativeSessionTransport(): NativeSessionTransport {
  return {
    bootstrap: () => getTauriInvoke()<Uint8Array>("native_session_bootstrap"),
    execute: (request) => getTauriInvoke()<Uint8Array>("native_session_frame", { request }),
    exportLumen: () => getTauriInvoke()<string>("native_session_export_lumen"),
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
export class NativeEngineSessionClient {
  private readonly transport: NativeSessionTransport;
  private queue: Promise<void> = Promise.resolve();
  private snapshotValue: NativeEngineSnapshot | null = null;
  private lastFrameValue: NativeSessionFrameResponse | null = null;
  private sequence = 0;
  private needsResync = false;

  constructor(transport: NativeSessionTransport) {
    this.transport = transport;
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

  get lastFrame(): NativeSessionFrameResponse {
    if (!this.lastFrameValue) {
      throw new NativeSessionProtocolError(
        "SESSION_NOT_BOOTSTRAPPED",
        "No native Engine frame has been received yet.",
      );
    }
    return this.lastFrameValue;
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
    this.adoptFrame(frame);
    this.needsResync = false;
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
      return frame;
    } catch (error) {
      this.needsResync = true;
      throw error;
    }
  }

  private adoptFrame(frame: NativeSessionFrameResponse): void {
    this.sequence = frame.sequence;
    this.snapshotValue = frame.snapshot;
    this.lastFrameValue = frame;
  }
}
