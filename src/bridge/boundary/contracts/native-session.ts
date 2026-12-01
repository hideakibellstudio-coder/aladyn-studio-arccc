import type {
  BlendMode,
  BrushPreset,
  ColorHSV,
  ColorSpaceMode,
  ICCProfileId,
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

// Protocol v2 adds canonical Layer/Group, document, selection, preset and color operations to the v1 frame envelope.
export const NATIVE_ENGINE_SESSION_PROTOCOL_VERSION = 2 as const;
export const NATIVE_ENGINE_SESSION_FRAME_MAGIC = "A4FR";
export const NATIVE_ENGINE_SESSION_FRAME_HEADER_BYTES = 64;
export const NATIVE_ENGINE_SESSION_MAX_OPERATIONS = 64;
export const NATIVE_ENGINE_SESSION_MAX_POINTER_SAMPLES = 512;
export const NATIVE_ENGINE_SESSION_READ_MAGIC = "A4RD";
export const NATIVE_ENGINE_SESSION_READ_HEADER_BYTES = 64;
export const NATIVE_ENGINE_SESSION_MAX_THUMBNAIL_DIMENSION = 512;
export const NATIVE_ENGINE_SESSION_MAX_THUMBNAIL_BYTES = 1024 * 1024;
export const NATIVE_ENGINE_SESSION_MAX_EXPORT_BYTES = 256 * 1024 * 1024;

export const enum NativeSessionBinaryReadKind {
  LayerThumbnail = 1,
  ExportBuffer = 2,
}

export interface NativeSessionReadGuard {
  readonly protocolVersion: typeof NATIVE_ENGINE_SESSION_PROTOCOL_VERSION;
  readonly sessionId: string;
  readonly expectedStateRevision: number;
  readonly expectedRenderRevision: number;
  readonly expectedDocumentGeneration: number;
}

export interface NativeSessionLayerThumbnailRequest extends NativeSessionReadGuard {
  readonly layerUid: number;
  readonly width: number;
  readonly height: number;
}

export interface NativeSessionExportBufferRequest extends NativeSessionReadGuard {
  readonly includePaper?: boolean;
  readonly onlyActiveLayer?: boolean;
  readonly scale?: number;
}

export interface NativeSessionBinaryReadResponse {
  readonly kind: NativeSessionBinaryReadKind;
  readonly sessionId: string;
  readonly stateRevision: number;
  readonly renderRevision: number;
  readonly documentGeneration: number;
  readonly width: number;
  readonly height: number;
  readonly layerUid: number;
  readonly pixels: Uint8Array;
}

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

/** Metadata carried in Tauri IPC headers beside the raw RGBA8 request body. */
export interface NativeSessionRasterImportRequest {
  readonly protocolVersion: typeof NATIVE_ENGINE_SESSION_PROTOCOL_VERSION;
  readonly sessionId: string;
  readonly sequence: number;
  readonly expectedStateRevision: number;
  readonly expectedDocumentGeneration: number;
  readonly width: number;
  readonly height: number;
  readonly documentName: string;
}

export interface NativeLayerPropertiesPatch {
  readonly name?: string;
  readonly visible?: boolean;
  readonly locked?: boolean;
  readonly alphaLock?: boolean;
  readonly clippingMask?: boolean;
  readonly opacity?: number;
  readonly blendMode?: BlendMode;
  readonly parentUid?: number | null;
  readonly collapsed?: boolean;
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
  | { readonly kind: "set_symmetry_mode"; readonly mode: "NONE" | "VERTICAL" | "HORIZONTAL" | "QUAD" | "RADIAL_6" }
  | { readonly kind: "set_active_layer"; readonly uid: number }
  | { readonly kind: "add_layer"; readonly name?: string; readonly parentUid?: number | null }
  | { readonly kind: "add_group"; readonly name?: string; readonly parentUid?: number | null }
  | { readonly kind: "duplicate_layer"; readonly uid: number }
  | { readonly kind: "delete_layer"; readonly uid: number }
  | { readonly kind: "reorder_layer"; readonly uid: number; readonly direction: "up" | "down" }
  | { readonly kind: "merge_layer_down"; readonly uid: number }
  | { readonly kind: "flatten_group"; readonly groupUid: number }
  | { readonly kind: "set_layer_parent"; readonly uid: number; readonly parentUid: number | null }
  | { readonly kind: "set_layer_collapsed"; readonly uid: number; readonly collapsed: boolean }
  | { readonly kind: "set_group_pass_through"; readonly uid: number; readonly passThrough: boolean }
  | { readonly kind: "update_layer_properties"; readonly uid: number; readonly patch: NativeLayerPropertiesPatch }
  | { readonly kind: "clear_active_layer" }
  | { readonly kind: "fill_active_layer_or_selection" }
  | { readonly kind: "invert_active_layer_colors" }
  | { readonly kind: "flood_fill"; readonly x: number; readonly y: number; readonly tolerance: number }
  | { readonly kind: "invert_selection" }
  | { readonly kind: "expand_selection"; readonly pixels: number }
  | { readonly kind: "set_selection_rect"; readonly rect: Rect | null }
  | { readonly kind: "flatten_visible_layers" }
  | { readonly kind: "flip_document_pixels"; readonly horizontal: boolean }
  | { readonly kind: "rotate_document_180" }
  | { readonly kind: "resize_canvas_dimensions"; readonly newWidth: number; readonly newHeight: number }
  | { readonly kind: "set_color_space"; readonly mode: ColorSpaceMode }
  | { readonly kind: "set_icc_profile"; readonly profile: ICCProfileId }
  | { readonly kind: "set_pressure_calibration"; readonly floor: number; readonly ceiling: number; readonly gamma: number }
  | { readonly kind: "swap_primary_secondary_colors" }
  | { readonly kind: "tick_stroke_catchup"; readonly currentTimeMs: number }
  | { readonly kind: "update_active_preset"; readonly patch: Partial<BrushPreset> };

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
  readonly activeStrokeTipPos: Point2D | null;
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

const VALID_LAYER_BLEND_MODES = new Set<string>([
  "NORMAL",
  "MULTIPLY",
  "SCREEN",
  "OVERLAY",
  "DARKEN",
  "LIGHTEN",
  "COLOR_DODGE",
  "COLOR_BURN",
  "SOFT_LIGHT",
  "HARD_LIGHT",
  "DIFFERENCE",
  "EXCLUSION",
  "LUMINOSITY",
  "ERASE",
  "PASS_THROUGH",
]);

function validateLayerUid(value: unknown, label: string): void {
  if (!Number.isSafeInteger(value) || (value as number) < 1 || (value as number) > 0xffff_ffff) {
    fail("INVALID_LAYER_UID", label + " must be an integer in [1, 4294967295].");
  }
}

function validateOptionalParentUid(value: unknown, label: string): void {
  if (value !== undefined && value !== null) validateLayerUid(value, label);
}

function validateLayerPropertiesPatch(value: unknown, label: string): void {
  if (!isRecord(value)) fail("INVALID_LAYER_PATCH", label + " must be an object.");
  const allowed = new Set([
    "name", "visible", "locked", "alphaLock", "clippingMask",
    "opacity", "blendMode", "parentUid", "collapsed",
  ]);
  const keys = Object.keys(value);
  if (keys.length === 0) fail("INVALID_LAYER_PATCH", label + " must contain at least one property.");
  for (const key of keys) {
    if (!allowed.has(key)) fail("INVALID_LAYER_PATCH", label + " contains unsupported property " + key + ".");
  }
  if (value.name !== undefined && typeof value.name !== "string") {
    fail("INVALID_LAYER_PATCH", label + ".name must be a string.");
  }
  for (const field of ["visible", "locked", "alphaLock", "clippingMask", "collapsed"] as const) {
    if (value[field] !== undefined && typeof value[field] !== "boolean") {
      fail("INVALID_LAYER_PATCH", label + "." + field + " must be boolean.");
    }
  }
  if (value.opacity !== undefined &&
    (!isFiniteNumber(value.opacity) || value.opacity < 0 || value.opacity > 1)) {
    fail("INVALID_LAYER_PATCH", label + ".opacity must be finite and in [0,1].");
  }
  if (value.blendMode !== undefined &&
    (typeof value.blendMode !== "string" || !VALID_LAYER_BLEND_MODES.has(value.blendMode))) {
    fail("INVALID_LAYER_PATCH", label + ".blendMode is not a supported BlendMode.");
  }
  validateOptionalParentUid(value.parentUid, label + ".parentUid");
}

const VALID_PRESET_PATCH_KEYS = new Set([
  "id", "nameKey", "defaultName", "category", "engineType", "tipShapeId",
  "sizePx", "minSizeRatio", "minOpacityRatio", "opacity", "flow", "hardness",
  "spacingRatio", "stabilizer", "stabilizerEnabled", "roundness", "angleDeg",
  "followTrajectory", "pressureSize", "pressureOpacity", "textureId",
  "textureStrength", "wetMix", "isEraser", "pressureSizeCurve",
  "pressureFlowCurve", "velocitySizeCurve", "minVelocitySizeRatio", "velocityToFlow", "scatterCount",
  "scatterRadius", "endTaperMode", "endTaperLength", "pencilParams",
  "markerParams", "watercolorParams", "oilParams", "smudgeParams", "blurParams",
]);

function validatePresetMaterialBlock(
  value: unknown,
  label: string,
  ranges: readonly (readonly [string, number, number])[],
  booleanFields: readonly string[] = [],
): void {
  if (value === undefined || value === null) return;
  if (!isRecord(value)) fail("INVALID_PRESET_PATCH", label + " must be an object or null.");

  const allowed = new Set([
    ...ranges.map(([field]) => field),
    ...booleanFields,
  ]);
  for (const key of Object.keys(value)) {
    if (!allowed.has(key)) {
      fail("INVALID_PRESET_PATCH", label + " contains unsupported property " + key + ".");
    }
  }
  for (const [field, minimum, maximum] of ranges) {
    const raw = value[field];
    if (raw !== undefined &&
      (!isFiniteNumber(raw) || raw < minimum || raw > maximum)) {
      fail(
        "INVALID_PRESET_PATCH",
        label + "." + field + " must be finite and in [" + minimum + "," + maximum + "].",
      );
    }
  }
  for (const field of booleanFields) {
    if (value[field] !== undefined && typeof value[field] !== "boolean") {
      fail("INVALID_PRESET_PATCH", label + "." + field + " must be boolean.");
    }
  }
}

function validatePresetPatch(value: unknown, label: string): void {
  if (!isRecord(value)) fail("INVALID_PRESET_PATCH", label + " must be an object.");
  const keys = Object.keys(value);
  if (keys.length === 0) fail("INVALID_PRESET_PATCH", label + " must contain at least one property.");
  for (const key of keys) {
    if (!VALID_PRESET_PATCH_KEYS.has(key)) {
      fail("INVALID_PRESET_PATCH", label + " contains unsupported preset property " + key + ".");
    }
  }
  for (const field of ["minVelocitySizeRatio", "textureStrength"] as const) {
    const raw = value[field];
    if (raw !== undefined &&
      (!isFiniteNumber(raw) || raw < 0 || raw > 1)) {
      fail("INVALID_PRESET_PATCH", label + "." + field + " must be finite and in [0,1].");
    }
  }
  validatePresetMaterialBlock(value.pencilParams, label + ".pencilParams", [
    ["graphiteHardness", 0, 1],
  ], ["tiltShadingEnabled"]);
  validatePresetMaterialBlock(value.markerParams, label + ".markerParams", [
    ["solventWetness", 0, 1],
    ["edgeDarkening", 0, 1],
  ]);
  validatePresetMaterialBlock(value.watercolorParams, label + ".watercolorParams", [
    ["waterLevel", 0, 1],
    ["pigmentBleed", 0, 1],
    ["fringeIntensity", 0, 1],
    ["granulation", 0, 1],
  ]);
  validatePresetMaterialBlock(value.oilParams, label + ".oilParams", [
    ["impastoDepth", 0, 1],
    ["bristleGrooves", 0, 1],
    ["specularBrilliance", 0, 1],
    ["viscosity", 0, 1],
    ["paintDepletion", 0, 1],
  ]);
  validatePresetMaterialBlock(value.smudgeParams, label + ".smudgeParams", [
    ["mixRatio", 0, 1],
    ["colorPickup", 0, 1],
    ["smudgeStretch", 0, 1],
  ]);
  validatePresetMaterialBlock(value.blurParams, label + ".blurParams", [
    ["blurRadius", 1, 5],
    ["blurStrength", 0, 1],
  ]);
}

function validateSelectionRect(value: unknown, label: string): void {
  if (value === null) return;
  if (!isRecord(value)) fail("INVALID_SELECTION_RECT", label + " must be a rect object or null.");
  for (const field of ["x", "y", "width", "height"] as const) {
    if (!isFiniteNumber(value[field])) {
      fail("INVALID_SELECTION_RECT", label + "." + field + " must be finite.");
    }
  }
  if ((value.width as number) < 0 || (value.height as number) < 0) {
    fail("INVALID_SELECTION_RECT", label + " width and height must be non-negative.");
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
      case "set_active_layer":
      case "duplicate_layer":
      case "delete_layer":
      case "merge_layer_down":
      case "set_layer_collapsed":
      case "set_group_pass_through":
        validateLayerUid(operation.uid, label + ".uid");
        if (operation.kind === "set_layer_collapsed" && typeof operation.collapsed !== "boolean") {
          fail("INVALID_LAYER_COLLAPSED", label + ".collapsed must be boolean.");
        }
        if (operation.kind === "set_group_pass_through" && typeof operation.passThrough !== "boolean") {
          fail("INVALID_GROUP_PASS_THROUGH", label + ".passThrough must be boolean.");
        }
        break;
      case "add_layer":
      case "add_group":
        if (operation.name !== undefined && typeof operation.name !== "string") {
          fail("INVALID_LAYER_NAME", label + ".name must be a string.");
        }
        validateOptionalParentUid(operation.parentUid, label + ".parentUid");
        break;
      case "reorder_layer":
        validateLayerUid(operation.uid, label + ".uid");
        if (operation.direction !== "up" && operation.direction !== "down") {
          fail("INVALID_LAYER_DIRECTION", label + ".direction must be \"up\" or \"down\".");
        }
        break;
      case "flatten_group":
        validateLayerUid(operation.groupUid, label + ".groupUid");
        break;
      case "set_layer_parent":
        validateLayerUid(operation.uid, label + ".uid");
        validateOptionalParentUid(operation.parentUid, label + ".parentUid");
        break;
      case "update_layer_properties":
        validateLayerUid(operation.uid, label + ".uid");
        validateLayerPropertiesPatch(operation.patch, label + ".patch");
        break;
      case "clear_active_layer":
      case "fill_active_layer_or_selection":
      case "invert_active_layer_colors":
      case "invert_selection":
      case "flatten_visible_layers":
      case "rotate_document_180":
      case "swap_primary_secondary_colors":
        break;
      case "flood_fill": {
        const x = operation.x;
        const y = operation.y;
        const tolerance = operation.tolerance;
        if (!isFiniteNumber(x) || !Number.isInteger(x) || x < -0x8000_0000 || x > 0x7fff_ffff ||
          !isFiniteNumber(y) || !Number.isInteger(y) || y < -0x8000_0000 || y > 0x7fff_ffff ||
          !isFiniteNumber(tolerance) || !Number.isInteger(tolerance) || tolerance < 0 || tolerance > 255) {
          fail("INVALID_FLOOD_FILL", label + " requires signed 32-bit coordinates and tolerance in [0,255].");
        }
        break;
      }
      case "expand_selection": {
        const pixels = operation.pixels;
        if (!isFiniteNumber(pixels) || Math.abs(pixels) > 4096) {
          fail("INVALID_SELECTION_EXPANSION", label + ".pixels must be finite and in [-4096,4096].");
        }
        break;
      }
      case "set_selection_rect":
        validateSelectionRect(operation.rect, label + ".rect");
        break;
      case "flip_document_pixels":
        if (typeof operation.horizontal !== "boolean") {
          fail("INVALID_FLIP_AXIS", label + ".horizontal must be boolean.");
        }
        break;
      case "resize_canvas_dimensions": {
        const newWidth = operation.newWidth;
        const newHeight = operation.newHeight;
        if (!isFiniteNumber(newWidth) || !Number.isInteger(newWidth) || newWidth < 128 || newWidth > 4096 ||
          !isFiniteNumber(newHeight) || !Number.isInteger(newHeight) || newHeight < 128 || newHeight > 4096) {
          fail("INVALID_RESIZE_DIMENSIONS", label + " newWidth and newHeight must be integers in [128,4096].");
        }
        break;
      }
      case "set_color_space":
        if (operation.mode !== "SRGB_ENCODED" && operation.mode !== "LINEAR_LIGHT") {
          fail("INVALID_COLOR_SPACE", label + ".mode is not supported.");
        }
        break;
      case "set_icc_profile": {
        const profile = operation.profile;
        if (typeof profile !== "string" ||
          !["sRGB IEC61966-2.1", "Display P3", "Adobe RGB (1998)"].includes(profile)) {
          fail("INVALID_ICC_PROFILE", label + ".profile is not supported.");
        }
        break;
      }
      case "set_pressure_calibration":
        if (!isFiniteNumber(operation.floor) || operation.floor < 0 || operation.floor > 0.5 ||
          !isFiniteNumber(operation.ceiling) || operation.ceiling < 0.1 || operation.ceiling > 1 ||
          !isFiniteNumber(operation.gamma) || operation.gamma < 0.1 || operation.gamma > 5) {
          fail("INVALID_PRESSURE_CALIBRATION", label + " requires floor [0,0.5], ceiling [0.1,1], and gamma [0.1,5].");
        }
        break;
      case "tick_stroke_catchup":
        if (!isFiniteNumber(operation.currentTimeMs) || operation.currentTimeMs < 0) {
          fail("INVALID_CATCHUP_TIME", label + ".currentTimeMs must be finite and non-negative.");
        }
        break;
      case "update_active_preset":
        validatePresetPatch(operation.patch, label + ".patch");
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

export function decodeNativeSessionBinaryRead(
  input: ArrayBuffer | ArrayBufferView,
): NativeSessionBinaryReadResponse {
  const bytes = toBytes(input);
  const headerBytes = NATIVE_ENGINE_SESSION_READ_HEADER_BYTES;
  if (bytes.byteLength < headerBytes) {
    fail("READ_TRUNCATED", "Native binary read is shorter than its fixed header.");
  }
  if (String.fromCharCode(bytes[0], bytes[1], bytes[2], bytes[3]) !== NATIVE_ENGINE_SESSION_READ_MAGIC) {
    fail("READ_BAD_MAGIC", "Native binary read magic is invalid.");
  }

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const protocolVersion = view.getUint16(4, true);
  if (protocolVersion !== NATIVE_ENGINE_SESSION_PROTOCOL_VERSION) {
    fail("READ_VERSION_MISMATCH", "Native binary read protocol version is unsupported.");
  }

  const rawKind = view.getUint16(6, true);
  if (rawKind !== NativeSessionBinaryReadKind.LayerThumbnail &&
    rawKind !== NativeSessionBinaryReadKind.ExportBuffer) {
    fail("READ_UNKNOWN_KIND", "Native binary read kind is unsupported.");
  }

  const stateRevision = Number(view.getBigUint64(8, true));
  const renderRevision = Number(view.getBigUint64(16, true));
  const documentGeneration = Number(view.getBigUint64(24, true));
  if (![stateRevision, renderRevision, documentGeneration].every(Number.isSafeInteger)) {
    fail("READ_INTEGER_RANGE", "Native binary read revisions exceed JavaScript's safe integer range.");
  }

  const width = readU32(view, 32);
  const height = readU32(view, 36);
  const layerUid = readU32(view, 40);
  const payloadBytes = readU32(view, 44);
  const sessionIdBytes = readU32(view, 48);
  for (let index = 52; index < headerBytes; index++) {
    if (bytes[index] !== 0) {
      fail("READ_RESERVED_HEADER_BITS", "Native binary read reserved header bytes must be zero.");
    }
  }

  if (width < 1 || height < 1 || width > 16384 || height > 16384 ||
    payloadBytes !== width * height * 4) {
    fail("READ_PIXEL_LENGTH", "Native binary read payload must be tight RGBA8 pixels matching its dimensions.");
  }
  if (sessionIdBytes < 1 || sessionIdBytes > 1024 ||
    headerBytes + sessionIdBytes + payloadBytes !== bytes.byteLength) {
    fail("READ_LENGTH_MISMATCH", "Native binary read lengths do not match the received buffer.");
  }

  if (rawKind === NativeSessionBinaryReadKind.LayerThumbnail) {
    if (layerUid < 1 ||
      width > NATIVE_ENGINE_SESSION_MAX_THUMBNAIL_DIMENSION ||
      height > NATIVE_ENGINE_SESSION_MAX_THUMBNAIL_DIMENSION ||
      payloadBytes > NATIVE_ENGINE_SESSION_MAX_THUMBNAIL_BYTES) {
      fail("READ_THUMBNAIL_BOUNDS", "Native thumbnail response exceeds its UID, dimensions, or byte bounds.");
    }
  } else if (layerUid !== 0 || payloadBytes > NATIVE_ENGINE_SESSION_MAX_EXPORT_BYTES) {
    fail("READ_EXPORT_BOUNDS", "Native export response exceeds its byte bound or carries a thumbnail UID.");
  }

  const sessionStart = headerBytes;
  const payloadStart = sessionStart + sessionIdBytes;
  let sessionId: string;
  try {
    sessionId = new TextDecoder("utf-8", { fatal: true }).decode(bytes.subarray(sessionStart, payloadStart));
  } catch {
    fail("READ_INVALID_SESSION_ID", "Native binary read session ID is not valid UTF-8.");
  }
  if (sessionId.trim().length === 0) {
    fail("READ_INVALID_SESSION_ID", "Native binary read session ID is empty.");
  }

  return {
    kind: rawKind as NativeSessionBinaryReadKind,
    sessionId,
    stateRevision,
    renderRevision,
    documentGeneration,
    width,
    height,
    layerUid,
    pixels: bytes.subarray(payloadStart),
  };
}
