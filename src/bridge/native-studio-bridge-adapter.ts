import type {
  ActiveToolId,
  StudioBridge,
  StudioStateSnapshot,
  ViewportTransform,
} from "./boundary/contracts";
import {
  ARCCC_MODULE_CATALOG,
  BRIDGE_CONTRACT_VERSION,
  NATIVE_ENGINE_SESSION_MAX_POINTER_SAMPLES,
  NATIVE_ENGINE_SESSION_PROTOCOL_VERSION,
  NativeSessionProtocolError,
  type NativeSessionOperation,
} from "./boundary/contracts";
import type {
  BezierLutCurve,
  BlendMode,
  BrushPreset,
  ColorHSV,
  ColorRGBA,
  ColorSpaceMode,
  CreateDocumentSpec,
  ExportRenderOptions,
  ICCProfileId,
  Point2D,
  PointerSample,
  Rect,
  SymmetryMode,
} from "../engine";
import type { NativePointerDeliveryEvent } from "./boundary/contracts/pointer-delivery";
import { ColorEngine } from "../engine/core/color";
import { TILE_SIZE } from "../engine/utils/tile-constants";
import {
  documentToScreenPoint,
  screenToDocumentPoint,
} from "../engine/core/math";
import { NativeEngineSessionClient } from "./native-session-client";

const INITIAL_DOCUMENT_DPI = 300;
const DEFAULT_DOCUMENT_WIDTH = 1024;
const DEFAULT_DOCUMENT_HEIGHT = 768;

function isSamePoint(a: Point2D | null, b: Point2D | null): boolean {
  return a === b || (!!a && !!b && a.x === b.x && a.y === b.y);
}

/**
 * Sole UI adapter for the Tauri-owned Rust painting session.
 *
 * Document state, layer state, selection, history, brush presets, colors and
 * composited pixels remain authoritative in NativeEngineSessionClient/Rust.
 * Only active tool selection, the last non-eraser preset selection, and
 * not-yet-submitted pointer samples are transient UI-side state.
 */
export class NativeStudioBridgeAdapter implements StudioBridge {
  private readonly session: NativeEngineSessionClient;
  private readonly listeners = new Set<() => void>();
  private readonly damageListeners = new Set<() => void>();
  private activeTool: ActiveToolId = "brush";
  private lastNonEraserPresetId = "g-pen-ink";
  private strokeActive = false;
  private pendingMoveSamples: PointerSample[] = [];
  private strokeFlushPromise: Promise<void> | null = null;

  constructor(session: NativeEngineSessionClient) {
    if (!session.isBootstrapped) {
      throw new NativeSessionProtocolError(
        "SESSION_NOT_BOOTSTRAPPED",
        "NativeStudioBridgeAdapter requires a bootstrapped native session.",
      );
    }

    const snapshot = session.snapshot;
    if (snapshot.protocolVersion !== NATIVE_ENGINE_SESSION_PROTOCOL_VERSION ||
      snapshot.contractVersion !== BRIDGE_CONTRACT_VERSION ||
      snapshot.sessionId.trim().length === 0) {
      throw new NativeSessionProtocolError(
        "NATIVE_ADAPTER_CONTRACT_MISMATCH",
        "The native session protocol, contract version, or session identity is invalid.",
      );
    }

    const frame = session.lastFrame;
    const expectedBytes = snapshot.canvasWidth * snapshot.canvasHeight * 4;
    if (!frame.fullCanvas || frame.pixels.byteLength !== expectedBytes ||
      session.getCompositedPixels().byteLength !== expectedBytes) {
      throw new NativeSessionProtocolError(
        "NATIVE_ADAPTER_FRAME_MISMATCH",
        "The bootstrapped native frame and accepted RGBA8 cache do not match document dimensions.",
      );
    }

    this.session = session;
    const activePreset = snapshot.activePreset;
    if (activePreset.isEraser) {
      this.activeTool = "eraser";
    } else {
      this.lastNonEraserPresetId = activePreset.id;
    }

    this.session.subscribe(() => this.emitChange());
    this.session.subscribeDamage(() => this.emitDamage());
  }

  private emitChange(): void {
    for (const listener of this.listeners) listener();
  }

  private emitDamage(): void {
    for (const listener of this.damageListeners) listener();
  }

  private execute(operation: NativeSessionOperation) {
    return this.session.execute([operation]);
  }

  private localToolChange(tool: ActiveToolId): void {
    if (this.activeTool === tool) return;
    this.activeTool = tool;
    this.emitChange();
  }

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  subscribeDamage(listener: () => void): () => void {
    this.damageListeners.add(listener);
    return () => this.damageListeners.delete(listener);
  }

  subscribePointerDelivery(listener: (event: NativePointerDeliveryEvent) => void): () => void {
    return this.session.subscribePointerDelivery(listener);
  }

  getSnapshot(): StudioStateSnapshot {
    const native = this.session.snapshot;
    return {
      ...native,
      contractVersion: BRIDGE_CONTRACT_VERSION,
      activeTool: this.activeTool,
      colorSpace: native.colorSpace as ColorSpaceMode,
      iccProfile: native.iccProfile as ICCProfileId,
      symmetryMode: native.symmetryMode as SymmetryMode,
    };
  }

  screenToDocumentPoint(
    screenX: number,
    screenY: number,
    viewportCenterX: number,
    viewportCenterY: number,
    viewport: ViewportTransform,
  ): Point2D {
    const snapshot = this.session.snapshot;
    return screenToDocumentPoint(
      { x: screenX, y: screenY },
      snapshot.canvasWidth,
      snapshot.canvasHeight,
      { x: viewportCenterX, y: viewportCenterY },
      viewport,
    );
  }

  documentToScreenPoint(
    docX: number,
    docY: number,
    viewportCenterX: number,
    viewportCenterY: number,
    viewport: ViewportTransform,
  ): Point2D {
    const snapshot = this.session.snapshot;
    return documentToScreenPoint(
      { x: docX, y: docY },
      snapshot.canvasWidth,
      snapshot.canvasHeight,
      { x: viewportCenterX, y: viewportCenterY },
      viewport,
    );
  }

  getCompositedPixels(): Uint8ClampedArray {
    return this.session.getCompositedPixels();
  }

  getLastDamageRect(): Rect | null {
    return this.session.getLastDamageRect();
  }

  consumePendingDamageRect(): Rect | null {
    return this.session.consumePendingDamageRect();
  }

  getLayerThumbnailPixels(
    uid: number,
    thumbW = 48,
    thumbH = 36,
  ): Promise<Uint8ClampedArray> {
    return this.session.readLayerThumbnailPixels(uid, thumbW, thumbH);
  }

  async setTool(tool: ActiveToolId): Promise<void> {
    const current = this.session.snapshot.activePreset;

    if (tool === "eraser" && !current.isEraser) {
      // The native Rust session owns the preset catalog. Resolve the eraser
      // from that catalog instead of assuming a legacy WASM preset identifier.
      const eraserPreset = this.session.snapshot.presets.find((preset) => preset.isEraser);
      if (!eraserPreset) {
        throw new NativeSessionProtocolError(
          "ERASER_PRESET_UNAVAILABLE",
          "The native Engine session does not expose a registered eraser preset.",
        );
      }

      await this.execute({ kind: "select_preset", presetId: eraserPreset.id });
      this.lastNonEraserPresetId = current.id;
    } else if (tool === "brush" && current.isEraser) {
      await this.execute({
        kind: "select_preset",
        presetId: this.lastNonEraserPresetId,
      });
    }

    this.localToolChange(tool);
  }

  async selectPreset(presetId: string): Promise<void> {
    await this.execute({ kind: "select_preset", presetId });
    const preset = this.session.snapshot.activePreset;
    if (preset.isEraser) {
      this.localToolChange("eraser");
    } else {
      this.lastNonEraserPresetId = preset.id;
      if (this.activeTool === "eraser") this.localToolChange("brush");
      else this.emitChange();
    }
  }

  updateActivePreset(patch: Partial<BrushPreset>): Promise<void> {
    return this.execute({ kind: "update_active_preset", patch })
      .then(() => undefined);
  }

  getPressureCalibration() {
    return this.session.snapshot.pressureCalibration;
  }

  setPressureCalibration(floor: number, ceiling: number, gamma: number): Promise<void> {
    return this.execute({
      kind: "set_pressure_calibration",
      floor,
      ceiling,
      gamma,
    }).then(() => undefined);
  }

  updateActivePresetCurves(patch: {
    pressureSizeCurve?: BezierLutCurve;
    pressureFlowCurve?: BezierLutCurve;
    velocitySizeCurve?: BezierLutCurve;
  }): Promise<void> {
    const serializeCurve = (curve: BezierLutCurve): BezierLutCurve => ({
      p1: { ...curve.p1 },
      p2: { ...curve.p2 },
      enabled: curve.enabled,
      inverted: curve.inverted,
    } as BezierLutCurve);

    const serialized: Record<string, unknown> = {};
    if (patch.pressureSizeCurve) {
      serialized.pressureSizeCurve = serializeCurve(patch.pressureSizeCurve);
    }
    if (patch.pressureFlowCurve) {
      serialized.pressureFlowCurve = serializeCurve(patch.pressureFlowCurve);
    }
    if (patch.velocitySizeCurve) {
      serialized.velocitySizeCurve = serializeCurve(patch.velocitySizeCurve);
    }
    return this.updateActivePreset(serialized as Partial<BrushPreset>);
  }

  setColorRgba(color: ColorRGBA): Promise<void> {
    return this.execute({ kind: "set_active_color", color }).then(() => undefined);
  }

  setSecondaryColorRgba(color: ColorRGBA): Promise<void> {
    return this.execute({ kind: "set_secondary_color", color }).then(() => undefined);
  }

  setColorHsv(hsv: ColorHSV): Promise<void> {
    return this.setColorRgba(ColorEngine.hsvToRgb(hsv, this.session.snapshot.activeColor.a));
  }

  swapPrimarySecondaryColors(): Promise<void> {
    return this.execute({ kind: "swap_primary_secondary_colors" }).then(() => undefined);
  }

  setColorSpace(mode: ColorSpaceMode): Promise<void> {
    return this.execute({ kind: "set_color_space", mode }).then(() => undefined);
  }

  setIccProfile(profile: ICCProfileId): Promise<void> {
    return this.execute({ kind: "set_icc_profile", profile }).then(() => undefined);
  }

  setSymmetryMode(mode: SymmetryMode): Promise<void> {
    return this.execute({ kind: "set_symmetry_mode", mode }).then(() => undefined);
  }

  async pointerDown(sample: PointerSample): Promise<void> {
    if (this.activeTool === "brush" || this.activeTool === "eraser") {
      this.strokeActive = true;
      try {
        await this.execute({ kind: "pointer_down", sample });
      } catch (error) {
        this.strokeActive = false;
        this.pendingMoveSamples = [];
        throw error;
      }
      return;
    }

    if (this.activeTool === "fill") {
      await this.floodFill(Math.floor(sample.x), Math.floor(sample.y));
      return;
    }

    if (this.activeTool === "eyedropper") {
      await this.sampleColorAt(sample.x, sample.y);
      this.localToolChange("brush");
    }
  }

  pointerMove(sample: PointerSample, deferRecomposite = false): Promise<void> {
    if (!this.strokeActive ||
      (this.activeTool !== "brush" && this.activeTool !== "eraser")) {
      return Promise.resolve();
    }

    this.pendingMoveSamples.push(sample);
    return deferRecomposite ? Promise.resolve() : this.flushStrokeFrame();
  }

  async flushStrokeFrame(): Promise<void> {
    if (this.strokeFlushPromise) return this.strokeFlushPromise;

    const draining = (async () => {
      while (this.pendingMoveSamples.length > 0) {
        const samples = this.pendingMoveSamples.splice(
          0,
          NATIVE_ENGINE_SESSION_MAX_POINTER_SAMPLES,
        );
        await this.execute({ kind: "pointer_move_batch", samples });
      }
    })();

    this.strokeFlushPromise = draining.finally(() => {
      this.strokeFlushPromise = null;
    });
    return this.strokeFlushPromise;
  }

  async tickStrokeCatchup(currentTimeMs: number): Promise<boolean> {
    if (!this.strokeActive) return false;
    await this.flushStrokeFrame();
    const before = this.session.snapshot.activeStrokeTipPos;
    await this.execute({
      kind: "tick_stroke_catchup",
      currentTimeMs,
    });
    return !isSamePoint(before, this.session.snapshot.activeStrokeTipPos);
  }

  getActiveStrokeTipPos(): Point2D | null {
    return this.session.snapshot.activeStrokeTipPos;
  }

  async pointerUp(): Promise<void> {
    if (!this.strokeActive && this.pendingMoveSamples.length === 0) return;
    await this.flushStrokeFrame();
    await this.execute({ kind: "pointer_up" });
    this.strokeActive = false;
  }

  async cancelActiveStroke(): Promise<void> {
    if (!this.strokeActive && this.pendingMoveSamples.length === 0) return;
    // Only samples not yet submitted are discarded. Operations already queued
    // in NativeEngineSessionClient remain FIFO-ordered before this cancellation.
    this.pendingMoveSamples = [];
    await this.execute({ kind: "pointer_cancel" });
    this.strokeActive = false;
  }

  setSelectionRect(rect: Rect | null): Promise<void> {
    return this.execute({ kind: "set_selection_rect", rect }).then(() => undefined);
  }

  invertSelection(): Promise<void> {
    return this.execute({ kind: "invert_selection" }).then(() => undefined);
  }

  expandSelection(px: number): Promise<void> {
    return this.execute({ kind: "expand_selection", pixels: px }).then(() => undefined);
  }

  selectAll(): Promise<void> {
    const snapshot = this.session.snapshot;
    return this.setSelectionRect({
      x: 0,
      y: 0,
      width: snapshot.canvasWidth,
      height: snapshot.canvasHeight,
    });
  }

  selectCenterRegion(): Promise<void> {
    const snapshot = this.session.snapshot;
    return this.setSelectionRect({
      x: Math.round(snapshot.canvasWidth * 0.25),
      y: Math.round(snapshot.canvasHeight * 0.25),
      width: Math.round(snapshot.canvasWidth * 0.5),
      height: Math.round(snapshot.canvasHeight * 0.5),
    });
  }

  setActiveLayer(uid: number): Promise<void> {
    return this.execute({ kind: "set_active_layer", uid }).then(() => undefined);
  }

  addLayer(name?: string, parentUid?: number): Promise<void> {
    return this.execute({
      kind: "add_layer",
      ...(name === undefined ? {} : { name }),
      ...(parentUid === undefined ? {} : { parentUid }),
    }).then(() => undefined);
  }

  duplicateLayer(uid: number): Promise<void> {
    return this.execute({ kind: "duplicate_layer", uid }).then(() => undefined);
  }

  deleteLayer(uid: number): Promise<void> {
    return this.execute({ kind: "delete_layer", uid }).then(() => undefined);
  }

  reorderLayer(uid: number, direction: "up" | "down"): Promise<void> {
    return this.execute({ kind: "reorder_layer", uid, direction }).then(() => undefined);
  }

  mergeLayerDown(uid: number): Promise<void> {
    return this.execute({ kind: "merge_layer_down", uid }).then(() => undefined);
  }

  async addGroup(name?: string, parentUid?: number): Promise<number> {
    const previousUids = new Set(this.session.snapshot.layers.map((layer) => layer.uid));
    await this.execute({
      kind: "add_group",
      ...(name === undefined ? {} : { name }),
      ...(parentUid === undefined ? {} : { parentUid }),
    });
    const created = this.session.snapshot.layers
      .filter((layer) => !previousUids.has(layer.uid) && layer.nodeType === "group")
      .sort((a, b) => b.uid - a.uid)[0];
    return created?.uid ?? 0;
  }

  async setLayerParent(uid: number, parentUid: number | null): Promise<boolean> {
    const before = this.session.snapshot.layers.find((layer) => layer.uid === uid)?.parentUid;
    await this.execute({ kind: "set_layer_parent", uid, parentUid });
    const after = this.session.snapshot.layers.find((layer) => layer.uid === uid)?.parentUid;
    return before !== after && after === parentUid;
  }

  async setLayerCollapsed(uid: number, collapsed: boolean): Promise<boolean> {
    const before = this.session.snapshot.layers.find((layer) => layer.uid === uid)?.collapsed;
    await this.execute({ kind: "set_layer_collapsed", uid, collapsed });
    const after = this.session.snapshot.layers.find((layer) => layer.uid === uid)?.collapsed;
    return before !== after && after === collapsed;
  }

  async setGroupPassThrough(uid: number, passThrough: boolean): Promise<boolean> {
    const before = this.session.snapshot.layers.find((layer) => layer.uid === uid)?.passThrough;
    await this.execute({ kind: "set_group_pass_through", uid, passThrough });
    const after = this.session.snapshot.layers.find((layer) => layer.uid === uid)?.passThrough;
    return before !== after && after === passThrough;
  }

  async flattenGroup(groupUid: number): Promise<boolean> {
    const existed = this.session.snapshot.layers.some(
      (layer) => layer.uid === groupUid && layer.nodeType === "group",
    );
    if (!existed) return false;
    await this.execute({ kind: "flatten_group", groupUid });
    return !this.session.snapshot.layers.some(
      (layer) => layer.uid === groupUid && layer.nodeType === "group",
    );
  }

  isGroup(uid: number): boolean {
    return this.session.isGroup(uid);
  }

  updateLayerProperties(
    uid: number,
    patch: {
      name?: string;
      visible?: boolean;
      locked?: boolean;
      alphaLock?: boolean;
      clippingMask?: boolean;
      opacity?: number;
      blendMode?: BlendMode;
      parentUid?: number | null;
      collapsed?: boolean;
    },
  ): Promise<void> {
    return this.execute({
      kind: "update_layer_properties",
      uid,
      patch,
    }).then(() => undefined);
  }

  setPaperColor(color: ColorRGBA): Promise<void> {
    return this.execute({ kind: "set_paper_color", color }).then(() => undefined);
  }

  setPaperVisible(visible: boolean): Promise<void> {
    return this.execute({ kind: "set_paper_visible", visible }).then(() => undefined);
  }

  setPaperTexture(textureId: string, strength: number): Promise<void> {
    return this.execute({
      kind: "set_paper_texture",
      textureId,
      strength,
    }).then(() => undefined);
  }

  undo(): Promise<void> {
    return this.execute({ kind: "undo" }).then(() => undefined);
  }

  redo(): Promise<void> {
    return this.execute({ kind: "redo" }).then(() => undefined);
  }

  sampleColorAt(x: number, y: number): Promise<ColorRGBA> {
    return this.session.sampleColorAt(x, y);
  }

  floodFill(x: number, y: number, tolerance = 32): Promise<void> {
    return this.execute({
      kind: "flood_fill",
      x,
      y,
      tolerance,
    }).then(() => undefined);
  }

  clearActiveLayer(): Promise<void> {
    return this.execute({ kind: "clear_active_layer" }).then(() => undefined);
  }

  fillActiveLayerOrSelection(): Promise<void> {
    return this.execute({ kind: "fill_active_layer_or_selection" }).then(() => undefined);
  }

  invertActiveLayerColors(): Promise<void> {
    return this.execute({ kind: "invert_active_layer_colors" }).then(() => undefined);
  }

  flipDocumentPixels(axis: "horizontal" | "vertical"): Promise<void> {
    return this.execute({
      kind: "flip_document_pixels",
      horizontal: axis === "horizontal",
    }).then(() => undefined);
  }

  rotateDocument180(): Promise<void> {
    return this.execute({ kind: "rotate_document_180" }).then(() => undefined);
  }

  resizeCanvasDimensions(newWidth: number, newHeight: number): Promise<void> {
    return this.execute({
      kind: "resize_canvas_dimensions",
      newWidth,
      newHeight,
    }).then(() => undefined);
  }

  flattenVisibleLayers(): Promise<void> {
    return this.execute({ kind: "flatten_visible_layers" }).then(() => undefined);
  }

  createDocument(spec: CreateDocumentSpec): Promise<void> {
    return this.execute({ kind: "create_document", spec }).then(() => undefined);
  }

  closeDocument(): Promise<void> {
    return this.execute({ kind: "close_document" }).then(() => undefined);
  }

  resetNewDocument(
    width = DEFAULT_DOCUMENT_WIDTH,
    height = DEFAULT_DOCUMENT_HEIGHT,
    seedStarter = false,
  ): Promise<void> {
    return this.createDocument({
      name: seedStarter ? "Ilustração Estúdio" : "Sem Título",
      width,
      height,
      dpi: INITIAL_DOCUMENT_DPI,
      seedStarterArtwork: seedStarter,
    });
  }

  exportLumenJson(): Promise<string> {
    return this.session.exportLumen();
  }

  importLumenJson(json: string): Promise<void> {
    return this.execute({ kind: "import_lumen", json }).then(() => undefined);
  }

  importRasterImageRgba(
    width: number,
    height: number,
    rgbaBytes: Uint8Array | Uint8ClampedArray,
    documentName = "Imagem Importada",
  ): Promise<void> {
    return this.session.importRasterRgba(width, height, rgbaBytes, documentName).then(() => undefined);
  }

  renderExportBuffer(options?: ExportRenderOptions): Promise<{
    width: number;
    height: number;
    buffer: Uint8ClampedArray;
  }> {
    return this.session.renderExportBuffer(options);
  }

  validateArchitectureIntegrity() {
    const snapshot = this.session.snapshot;
    const layerUids = snapshot.layers.map((layer) => layer.uid);
    const uniqueLayerUids = new Set(layerUids);
    const activeLayerExists = !snapshot.hasOpenDocument ||
      snapshot.layers.some((layer) => layer.uid === snapshot.activeLayerUid);
    const validLayers = uniqueLayerUids.size === layerUids.length && activeLayerExists;
    const validContract = snapshot.contractVersion === BRIDGE_CONTRACT_VERSION &&
      snapshot.protocolVersion === NATIVE_ENGINE_SESSION_PROTOCOL_VERSION;
    return {
      valid: validLayers && validContract && !this.session.isResyncRequired,
      tileSizePx: TILE_SIZE,
      contractVersion: BRIDGE_CONTRACT_VERSION,
      layerIntegrity: {
        valid: validLayers,
        ...(validLayers ? {} : { reason: "Layer UIDs must be unique and the active layer must exist." }),
      },
      modulesCount: ARCCC_MODULE_CATALOG.length,
    };
  }
}
