import type {
  BrushPreset,
  ColorHSV,
  ColorRGBA,
  CreateDocumentSpec,
  EngineTelemetrySnapshot,
  LayerMetadata,
  Point2D,
  PointerSample,
  PressureCalibrationSpec,
  Rect,
  TextureDescriptor,
  TileCoord,
} from "../../../engine";

export const NATIVE_ENGINE_SESSION_PROTOCOL_VERSION = 1 as const;
export const NATIVE_ENGINE_SESSION_FRAME_MAGIC = "A4FR";
export const NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES = 64;
export const NATIVE_ENGINE_SESSION_MAX_OPERATIONS = 64;
export const NATIVE_ENGINE_SESSION_MAX_POINTER_SAMPLES = 512;

export const enum NativeSessionFrameFlag {
  HasSnapshot = 1 << 0,
  HasPixelPayload = 1 << 1,
  FullCanvas = 1 << 2,
  DocumentOpen = 1 << 3,
  StrokeActive = 1 << 4,
}

export interface NativeSessionRequest {
  readonly protocolVersion: typeof NATIVE_ENGINE_SESSION_PROTOCOL_VERSION;
  readonly sessionId: string;
  readonly sequence: number;
  readonly expectedStateRevision: number;
  readonly expectedDocumentGeneration: number;
  readonly operations: readonly NativeSessionOperation[];
}

export type NativeSessionOperation =
  | { readonly kind: "pointer_down"; readonly sample: PointerSample }
  | { readonly kind: "pointer_move_batch"; readonly samples: readonly PointerSample[] }
  | { readonly kind: "pointer_up" }
  | { readonly kind: "pointer_cancel" }
  | { readonly kind: "undo" }
  | { readonly kind: "redo" }
  | { readonly kind: "create_document"; readonly spec: CreateDocumentSpec }
  | { readonly kind: "close_document" }
  | { readonly kind: "import_lumen"; readonly json: string }
  | { readonly kind: "select_preset"; readonly presetId: string }
  | { readonly kind: "set_active_color"; readonly color: ColorRGBA }
  | { readonly kind: "set_secondary_color"; readonly color: ColorRGBA }
  | { readonly kind: "set_paper_color"; readonly color: ColorRGBA }
  | { readonly kind: "set_paper_visible"; readonly visible: boolean }
  | { readonly kind: "set_paper_texture"; readonly textureId: string; readonly strength: number }
  | { readonly kind: "set_symmetry_mode"; readonly mode: "NONE" | "VERTICAL" | "HORIZONTAL" | "QUAD" | "RADIAL_6" };

export interface NativeEngineSnapshot {
  readonly contractVersion: string;
  readonly protocolVersion: typeof NATIVE_ENGINE_SESSION_PROTOCOL_VERSION;
  readonly sessionId: string;
  readonly stateRevision: number;
  readonly renderRevision: number;
  readonly documentGeneration: number;
  readonly hasOpenDocument: boolean;
  readonly documentName: string;
  readonly dpi: number;
  readonly canvasWidth: number;
  readonly canvasHeight: number;
  readonly activePresetId: string;
  readonly activePreset: BrushPreset;
  readonly presets: readonly BrushPreset[];
  readonly textures: readonly TextureDescriptor[];
  readonly activeColor: ColorRGBA;
  readonly secondaryColor: ColorRGBA;
  readonly activeHsv: ColorHSV;
  readonly gamutWarning: boolean;
  readonly colorSpace: string;
  readonly iccProfile: string;
  readonly symmetryMode: string;
  readonly layers: readonly LayerMetadata[];
  readonly activeLayerUid: number;
  readonly paperColor: ColorRGBA;
  readonly paperVisible: boolean;
  readonly paperTextureId: string;
  readonly paperTextureStrength: number;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  readonly undoCount: number;
  readonly redoCount: number;
  readonly selectionRect: Rect | null;
  readonly selectionInverted: boolean;
  readonly activeTiles: readonly TileCoord[];
  readonly pressureCalibration: PressureCalibrationSpec;
  readonly telemetry: EngineTelemetrySnapshot;
}

export interface NativeSessionFrameResponse {
  readonly protocolVersion: typeof NATIVE_ENGINE_SESSION_PROTOCOL_VERSION;
  readonly flags: number;
  readonly sequence: number;
  readonly stateRevision: number;
  readonly renderRevision: number;
  readonly rect: Rect | null;
  readonly documentWidth: number;
  readonly documentHeight: number;
  readonly hasOpenDocument: boolean;
  readonly strokeActive: boolean;
  readonly fullCanvas: boolean;
  readonly snapshot: NativeEngineSnapshot;
  /** Tight RGBA8 rows matching rect; empty when rect is null. */
  readonly pixels: Uint8Array;
}

export class NativeSessionProtocolError extends Error {
  public readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = "NativeSessionProtocolError";
    this.code = code;
  }
}

function fail(code: string, message: string): never {
  throw new NativeSessionProtocolError(code, message);
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function validateColor(value: unknown, label: string): asserts value is ColorRGBA {
  if (!isRecord(value)) fail("INVALID_COLOR", label + " must be an object.");
  for (const channel of ["r", "g", "b", "a"] as const) {
    const sample = value[channel];
    if (!Number.isInteger(sample) || (sample as number) < 0 || (sample as number) > 255) {
      fail("INVALID_COLOR", label + "." + channel + " must be an integer in [0,255].");
    }
  }
}

function validatePointerSample(value: unknown, label: string): asserts value is PointerSample {
  if (!isRecord(value)) fail("INVALID_POINTER_SAMPLE", label + " must be an object.");
  for (const field of ["x", "y", "pressure", "tiltX", "tiltY", "timestampMs"] as const) {
    if (!isFiniteNumber(value[field])) {
      fail("INVALID_POINTER_SAMPLE", label + "." + field + " must be finite.");
    }
  }
  if ((value.pressure as number) < 0 || (value.pressure as number) > 1) {
    fail("INVALID_POINTER_SAMPLE", label + ".pressure must be in [0,1].");
  }
  for (const field of ["tiltX", "tiltY"] as const) {
    if ((value[field] as number) < -90 || (value[field] as number) > 90) {
      fail("INVALID_POINTER_SAMPLE", label + "." + field + " must be in [-90,90].");
    }
  }
  if ((value.timestampMs as number) < 0) {
    fail("INVALID_POINTER_SAMPLE", label + ".timestampMs must be non-negative.");
  }
}

function validateDocumentSpec(value: unknown): asserts value is CreateDocumentSpec {
  if (!isRecord(value)) fail("INVALID_DOCUMENT_SPEC", "create_document.spec must be an object.");
  for (const dimension of ["width", "height"] as const) {
    const amount = value[dimension];
    if (!Number.isInteger(amount) || (amount as number) < 64 || (amount as number) > 4096) {
      fail("INVALID_DOCUMENT_SPEC", "Document " + dimension + " must be an integer in [64,4096].");
    }
  }
  if (value.dpi !== undefined && (!isFiniteNumber(value.dpi) || value.dpi < 72 || value.dpi > 1200)) {
    fail("INVALID_DOCUMENT_SPEC", "Document dpi must be in [72,1200].");
  }
  if (value.paperColor !== undefined) validateColor(value.paperColor, "paperColor");
  if (value.paperVisible !== undefined && typeof value.paperVisible !== "boolean") {
    fail("INVALID_DOCUMENT_SPEC", "paperVisible must be boolean.");
  }
  if (value.paperTextureId !== undefined && typeof value.paperTextureId !== "string") {
    fail("INVALID_DOCUMENT_SPEC", "paperTextureId must be a string.");
  }
  if (value.paperTextureStrength !== undefined &&
    (!isFiniteNumber(value.paperTextureStrength) || value.paperTextureStrength < 0 || value.paperTextureStrength > 1)) {
    fail("INVALID_DOCUMENT_SPEC", "paperTextureStrength must be in [0,1].");
  }
}

export function validateNativeSessionRequest(value: unknown): asserts value is NativeSessionRequest {
  if (!isRecord(value)) fail("INVALID_REQUEST", "Native session request must be an object.");
  if (value.protocolVersion !== NATIVE_ENGINE_SESSION_PROTOCOL_VERSION) {
    fail("PROTOCOL_VERSION_MISMATCH", "Unsupported native session protocol version.");
  }
  if (typeof value.sessionId !== "string" || value.sessionId.trim().length === 0) {
    fail("INVALID_SESSION_ID", "sessionId must be a non-empty string.");
  }
  if (!Number.isSafeInteger(value.sequence) || (value.sequence as number) < 1) {
    fail("INVALID_SEQUENCE", "sequence must be a positive safe integer.");
  }
  for (const field of ["expectedStateRevision", "expectedDocumentGeneration"] as const) {
    if (!Number.isSafeInteger(value[field]) || (value[field] as number) < 0) {
      fail("INVALID_REVISION", field + " must be a non-negative safe integer.");
    }
  }
  if (!Array.isArray(value.operations) || value.operations.length < 1 ||
    value.operations.length > NATIVE_ENGINE_SESSION_MAX_OPERATIONS) {
    fail("INVALID_OPERATIONS", "A frame must contain 1..=" + NATIVE_ENGINE_SESSION_MAX_OPERATIONS + " operations.");
  }

  let totalSamples = 0;
  let imports = 0;
  let documentMutations = 0;
  for (let index = 0; index < value.operations.length; index++) {
    const operation = value.operations[index];
    const label = "operations[" + index + "]";
    if (!isRecord(operation) || typeof operation.kind !== "string") {
      fail("INVALID_OPERATION", label + " must have a string kind.");
    }
    switch (operation.kind) {
      case "pointer_down":
        validatePointerSample(operation.sample, label + ".sample");
        totalSamples++;
        break;
      case "pointer_move_batch":
        if (!Array.isArray(operation.samples) || operation.samples.length < 1) {
          fail("INVALID_POINTER_BATCH", label + ".samples must contain at least one sample.");
        }
        for (let sampleIndex = 0; sampleIndex < operation.samples.length; sampleIndex++) {
          validatePointerSample(operation.samples[sampleIndex], label + ".samples[" + sampleIndex + "]");
        }
        totalSamples += operation.samples.length;
        break;
      case "pointer_up":
      case "pointer_cancel":
      case "undo":
      case "redo":
        break;
      case "close_document":
        documentMutations++;
        break;
      case "create_document":
        validateDocumentSpec(operation.spec);
        documentMutations++;
        break;
      case "import_lumen":
        imports++;
        documentMutations++;
        if (typeof operation.json !== "string" || operation.json.length === 0) {
          fail("INVALID_DOCUMENT_IMPORT", label + ".json must be a non-empty string.");
        }
        break;
      case "select_preset":
        if (typeof operation.presetId !== "string" || operation.presetId.trim().length === 0) {
          fail("INVALID_PRESET_ID", label + ".presetId must be a non-empty string.");
        }
        break;
      case "set_active_color":
      case "set_secondary_color":
      case "set_paper_color":
        validateColor(operation.color, label + ".color");
        break;
      case "set_paper_visible":
        if (typeof operation.visible !== "boolean") {
          fail("INVALID_PAPER_VISIBILITY", label + ".visible must be boolean.");
        }
        break;
      case "set_paper_texture":
        if (typeof operation.textureId !== "string" || !isFiniteNumber(operation.strength) ||
          operation.strength < 0 || operation.strength > 1) {
          fail("INVALID_PAPER_TEXTURE", label + " requires textureId and strength in [0,1].");
        }
        break;
      case "set_symmetry_mode":
        if (!["NONE", "VERTICAL", "HORIZONTAL", "QUAD", "RADIAL_6"].includes(String(operation.mode))) {
          fail("INVALID_SYMMETRY_MODE", label + ".mode is not supported.");
        }
        break;
      default:
        fail("UNKNOWN_OPERATION", label + " has unsupported operation kind.");
    }
  }
  if (totalSamples > NATIVE_ENGINE_SESSION_MAX_POINTER_SAMPLES) {
    fail("POINTER_BATCH_TOO_LARGE", "A frame may contain at most " +
      NATIVE_ENGINE_SESSION_MAX_POINTER_SAMPLES + " pointer samples.");
  }
  if (imports > 0 && (imports !== 1 || value.operations.length !== 1)) {
    fail("IMPORT_MUST_BE_ISOLATED", "import_lumen must be the only operation in its frame.");
  }
  if (documentMutations > 1) {
    fail("MULTIPLE_DOCUMENT_LIFECYCLE_OPERATIONS",
      "A frame may contain at most one create/close/import document operation.");
  }
}

function toBytes(input: ArrayBuffer | ArrayBufferView): Uint8Array {
  if (input instanceof ArrayBuffer) return new Uint8Array(input);
  return new Uint8Array(input.buffer, input.byteOffset, input.byteLength);
}

function readU32(view: DataView, offset: number): number {
  return view.getUint32(offset, true);
}

export function decodeNativeSessionFrame(
  input: ArrayBuffer | ArrayBufferView,
): NativeSessionFrameResponse {
  const bytes = toBytes(input);
  const headerBytes = NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES;
  if (bytes.byteLength < headerBytes) {
    fail("FRAME_TRUNCATED", "Native session frame is shorter than its fixed header.");
  }
  if (String.fromCharCode(bytes[0], bytes[1], bytes[2], bytes[3]) !== NATIVE_ENGINE_SESSION_FRAME_MAGIC) {
    fail("FRAME_BAD_MAGIC", "Native session frame magic is invalid.");
  }

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const protocolVersion = view.getUint16(4, true);
  if (protocolVersion !== NATIVE_ENGINE_SESSION_PROTOCOL_VERSION) {
    fail("FRAME_VERSION_MISMATCH", "Native session frame version is unsupported.");
  }

  const flags = view.getUint16(6, true);
  const knownFlags = NativeSessionFrameFlag.HasSnapshot |
    NativeSessionFrameFlag.HasPixelPayload |
    NativeSessionFrameFlag.FullCanvas |
    NativeSessionFrameFlag.DocumentOpen |
    NativeSessionFrameFlag.StrokeActive;
  if ((flags & ~knownFlags) !== 0) fail("FRAME_UNKNOWN_FLAGS", "Native session frame contains unknown flag bits.");

  const sequence = Number(view.getBigUint64(8, true));
  const stateRevision = Number(view.getBigUint64(16, true));
  const renderRevision = Number(view.getBigUint64(24, true));
  if (![sequence, stateRevision, renderRevision].every(Number.isSafeInteger)) {
    fail("FRAME_INTEGER_RANGE", "Native session frame counters exceed JavaScript's safe integer range.");
  }

  const x = readU32(view, 32);
  const y = readU32(view, 36);
  const width = readU32(view, 40);
  const height = readU32(view, 44);
  const documentWidth = readU32(view, 48);
  const documentHeight = readU32(view, 52);
  const snapshotBytes = readU32(view, 56);
  const pixelBytes = readU32(view, 60);
  const expectedLength = headerBytes + snapshotBytes + pixelBytes;
  if (expectedLength !== bytes.byteLength) {
    fail("FRAME_LENGTH_MISMATCH", "Native session frame lengths do not match the received buffer.");
  }

  const hasSnapshot = (flags & NativeSessionFrameFlag.HasSnapshot) !== 0;
  const hasPixels = (flags & NativeSessionFrameFlag.HasPixelPayload) !== 0;
  const fullCanvas = (flags & NativeSessionFrameFlag.FullCanvas) !== 0;
  const hasOpenDocument = (flags & NativeSessionFrameFlag.DocumentOpen) !== 0;
  const strokeActive = (flags & NativeSessionFrameFlag.StrokeActive) !== 0;

  if (!hasSnapshot || snapshotBytes === 0) {
    fail("FRAME_SNAPSHOT_MISSING", "Every native session frame must contain a state snapshot.");
  }
  if (documentWidth < 1 || documentHeight < 1) {
    fail("FRAME_DOCUMENT_DIMENSIONS", "Native session frame document dimensions must be positive.");
  }

  let rect: Rect | null = null;
  if (hasPixels) {
    if (width < 1 || height < 1 || pixelBytes !== width * height * 4) {
      fail("FRAME_PIXEL_LENGTH", "Dirty RGBA payload length must equal rect.width * rect.height * 4.");
    }
    if (x + width > documentWidth || y + height > documentHeight) {
      fail("FRAME_RECT_OUT_OF_BOUNDS", "Dirty rectangle exceeds document dimensions.");
    }
    rect = { x, y, width, height };
  } else {
    if (pixelBytes !== 0 || x !== 0 || y !== 0 || width !== 0 || height !== 0 || fullCanvas) {
      fail("FRAME_EMPTY_PIXEL_FLAGS", "A frame without pixel data must not carry a rectangle or full-canvas flag.");
    }
  }
  if (fullCanvas && (!hasPixels || x !== 0 || y !== 0 ||
    width !== documentWidth || height !== documentHeight)) {
    fail("FRAME_INVALID_FULL_CANVAS", "Full-canvas payload must cover the complete document.");
  }

  const snapshotStart = headerBytes;
  const snapshotEnd = snapshotStart + snapshotBytes;
  let snapshot: NativeEngineSnapshot;
  try {
    snapshot = JSON.parse(new TextDecoder().decode(bytes.subarray(snapshotStart, snapshotEnd))) as NativeEngineSnapshot;
  } catch {
    fail("FRAME_INVALID_SNAPSHOT", "Native session snapshot is not valid UTF-8 JSON.");
  }

  if (snapshot.protocolVersion !== protocolVersion ||
    snapshot.stateRevision !== stateRevision ||
    snapshot.renderRevision !== renderRevision ||
    !Number.isSafeInteger(snapshot.documentGeneration) ||
    typeof snapshot.sessionId !== "string" || snapshot.sessionId.length === 0 ||
    typeof snapshot.hasOpenDocument !== "boolean" ||
    snapshot.hasOpenDocument !== hasOpenDocument ||
    snapshot.canvasWidth !== documentWidth || snapshot.canvasHeight !== documentHeight) {
    fail("FRAME_SNAPSHOT_HEADER_MISMATCH", "Native session snapshot metadata disagrees with the frame header.");
  }

  return {
    protocolVersion,
    flags,
    sequence,
    stateRevision,
    renderRevision,
    rect,
    documentWidth,
    documentHeight,
    hasOpenDocument,
    strokeActive,
    fullCanvas,
    snapshot,
    pixels: bytes.slice(snapshotEnd),
  };
}
