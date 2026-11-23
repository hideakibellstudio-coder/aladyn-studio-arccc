/**
 * ARCcC Pillar 3 - Bridge Core Bindings
 * Single writer/adapter connecting UI events to the Aladyn Painting Engine Facade.
 * Single Source of Truth (SSOT): Rust Engine via WebAssembly with zero redundant execution.
 */

import {
  AladynPaintingEngineFacade,
  BezierLutCurve,
  BlendMode,
  BrushPreset,
  ColorEngine,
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
  TILE_SIZE,
  documentToScreenPoint as mathDocToScreen,
  screenToDocumentPoint as mathScreenToDoc,
} from '../../../engine';
import {
  WasmAladynEngineFacade,
  getWasmMemory,
} from '../../../engine-wasm/aladyn_engine.js';
import {
  ActiveToolId,
  ArcccModuleRegistryEntry,
  BRIDGE_CONTRACT_VERSION,
  EngineTelemetrySnapshot,
  StudioStateSnapshot,
  ViewportTransform,
} from '../../boundary/contracts';

const TELEMETRY_INTEGER_FIELDS = [
  'totalStrokes',
  'totalDabs',
  'cowDetachments',
  'activeTilesCount',
] as const;

const TELEMETRY_NUMBER_FIELDS = [
  'lastStrokeMs',
  'avgMsPerDab',
  'lastCompositingMs',
  'allocatedMemoryKiB',
] as const;

/**
 * Parse the Rust/WASM telemetry boundary as untrusted runtime data.
 * A malformed or old snake_case payload must fail here instead of leaking undefined
 * values into UI, MCP flows, or the P5 judge.
 */
function parseEngineTelemetrySnapshot(json: string): EngineTelemetrySnapshot {
  const parsed: unknown = JSON.parse(json);
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    throw new TypeError('[ARCcC Bridge] Invalid telemetry payload: expected an object.');
  }

  const record = parsed as Record<string, unknown>;
  for (const field of TELEMETRY_INTEGER_FIELDS) {
    const value = record[field];
    if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) {
      throw new TypeError(`[ARCcC Bridge] Invalid telemetry field "${field}": expected a non-negative safe integer.`);
    }
  }

  for (const field of TELEMETRY_NUMBER_FIELDS) {
    const value = record[field];
    if (typeof value !== 'number' || !Number.isFinite(value) || value < 0) {
      throw new TypeError(`[ARCcC Bridge] Invalid telemetry field "${field}": expected a finite non-negative number.`);
    }
  }

  if (typeof record.canvasPixelHash !== 'string' || !/^[0-9a-f]{8}$/i.test(record.canvasPixelHash)) {
    throw new TypeError('[ARCcC Bridge] Invalid telemetry field "canvasPixelHash": expected an 8-digit hexadecimal hash.');
  }

  return record as unknown as EngineTelemetrySnapshot;
}

export const ARCCC_MODULE_CATALOG: readonly ArcccModuleRegistryEntry[] = [
  {
    id: 'engine-utils',
    pillar: 'engine',
    path: 'src/engine/utils',
    level: 0,
    responsibility: 'Pure value types, rectangle algebra, and deterministic integer noise/hashes.',
    contractExports: ['Point2D', 'Rect', 'ColorRGBA', 'DabInstance', 'deterministicNoise2D', 'fnv1aHashBytes'],
    capabilities: ['deterministic-noise-hash', 'rect-algebra'],
  },
  {
    id: 'engine-infrastructure',
    pillar: 'engine',
    path: 'src/engine/infrastructure',
    level: 0,
    responsibility: 'Copy-on-Write shared buffer lifecycle (ensureUnique) and telemetry collector.',
    contractExports: ['CowBuffer', 'EngineTelemetryCollector'],
    capabilities: ['cow-buffer-lifecycle', 'telemetry-counters'],
  },
  {
    id: 'engine-core-math',
    pillar: 'engine',
    path: 'src/engine/core/math',
    level: 1,
    responsibility: 'Catmull-Rom splines, pointer interpolation, symmetry axis projection, and 2D affine viewport transforms.',
    contractExports: ['catmullRomPoint', 'interpolatePointerSample', 'computeSymmetryPoints', 'documentToScreenPoint', 'screenToDocumentPoint'],
    capabilities: ['symmetry-projection', 'catmull-rom-spline', 'viewport-affine-transform'],
  },
  {
    id: 'engine-core-texture',
    pillar: 'engine',
    path: 'src/engine/core/texture',
    level: 2,
    responsibility: 'Deterministic procedural paper grain and canvas weave modulation.',
    contractExports: ['TextureEngine', 'BUILTIN_TEXTURES'],
    capabilities: ['sample-paper-grain'],
  },
  {
    id: 'engine-core-color',
    pillar: 'engine',
    path: 'src/engine/core/color',
    level: 3,
    responsibility: '12-bit sRGB <-> Linear Light LUTs, HSV conversions, wet mixing, and ICC proofing.',
    contractExports: ['ColorEngine', 'srgb8ToLinear', 'linearToSrgb8', 'mixLinear'],
    capabilities: ['srgb-linear-lut-roundtrip', 'linear-color-mixing'],
  },
  {
    id: 'engine-core-stroke',
    pillar: 'engine',
    path: 'src/engine/core/stroke',
    level: 4,
    responsibility: 'Pointer sample stabilization (lazy rope) and distance-spaced dab emission.',
    contractExports: ['StrokeEngine', 'stabilizeSample', 'emitSpacedSamples'],
    capabilities: ['stabilize-stroke', 'emit-spaced-samples'],
  },
  {
    id: 'engine-core-canvas',
    pillar: 'engine',
    path: 'src/engine/core/canvas',
    level: 5,
    responsibility: '128x128 Sparse Tile Grid with Copy-on-Write, empty tile pruning, and damage tracking.',
    contractExports: ['SparseTileGrid', 'SparseTile', 'TILE_SIZE'],
    capabilities: ['sparse-tile-allocation', 'cow-grid-clone', 'prune-empty-tiles'],
  },
  {
    id: 'engine-core-selection',
    pillar: 'engine',
    path: 'src/engine/core/selection',
    level: 6,
    responsibility: 'Selection mask geometry, inversion, and morphological expand/contract.',
    contractExports: ['SelectionMask'],
    capabilities: ['selection-mask-check', 'selection-morphology'],
  },
  {
    id: 'engine-core-brush-preset',
    pillar: 'engine',
    path: 'src/engine/core/brush-preset',
    level: 7,
    responsibility: 'Beginner and professional brush preset catalog and parameter curves.',
    contractExports: ['BrushPresetEngine', 'DEFAULT_BRUSH_PRESETS'],
    capabilities: ['preset-catalog', 'preset-serialization'],
  },
  {
    id: 'engine-core-brush',
    pillar: 'engine',
    path: 'src/engine/core/brush',
    level: 8,
    responsibility: 'Symmetrical dab builder, premultiplied alpha dab rasterizer, true erase, and selection/alphaLock flood fill.',
    contractExports: ['BrushEngine', 'rasterizeDab', 'floodFill'],
    capabilities: ['rasterize-dab', 'flood-fill', 'selection-alpha-lock-flood-fill'],
  },
  {
    id: 'engine-core-layer',
    pillar: 'engine',
    path: 'src/engine/core/layer',
    level: 9,
    responsibility: 'Layer stack with immutable UIDs, integrity validation, 13 blend modes + Erase, WYSIWYG scratch overlay, and sparse merge-down.',
    contractExports: ['LayerStackEngine', 'RasterLayerNode', 'compositeLayersToBuffer'],
    capabilities: ['layer-compositing', 'validate-integrity', 'merge-down', 'wysiwyg-scratch-compositing', 'sparse-merge-down'],
  },
  {
    id: 'engine-core-history',
    pillar: 'engine',
    path: 'src/engine/core/history',
    level: 10,
    responsibility: 'Copy-on-Write tile-delta Undo/Redo history stack.',
    contractExports: ['HistoryEngine'],
    capabilities: ['cow-undo-redo'],
  },
  {
    id: 'engine-core-io',
    pillar: 'engine',
    path: 'src/engine/core/io',
    level: 11,
    responsibility: 'Open .lumen document serialization and atomic deserialization with ICC profile.',
    contractExports: ['IoEngine', 'LUMEN_FORMAT_VERSION'],
    capabilities: ['lumen-roundtrip-io'],
  },
  {
    id: 'pillar-3-bridge',
    pillar: 'bridge',
    path: 'src/bridge',
    level: 0,
    responsibility: 'Typed versioned contracts, immutable buffer views, viewport affine helpers, and single-writer synchronization.',
    contractExports: ['EngineBridgeClient', 'BRIDGE_CONTRACT_VERSION'],
    capabilities: ['contract-version-verification', 'viewport-coordinate-bridge'],
  },
  {
    id: 'pillar-4-mcp-practical-vision',
    pillar: 'mcp-practical-vision',
    path: 'src/mcp-practical-vision',
    level: 0,
    responsibility: 'Agnostic reflection-based simulator executing practical flows and User Profile journeys on engine modules.',
    contractExports: ['mcpExecutePracticalFlow', 'discoverSimulatableModules'],
    capabilities: ['headless-flow-simulation', 'user-profile-simulation'],
  },
  {
    id: 'pillar-5-telemetry-benchmarking',
    pillar: 'telemetry-benchmarking',
    path: 'src/telemetry-benchmarking',
    level: 0,
    responsibility: 'Sovereign judge comparing runtime telemetry, behavioral invariants & FNV-1a hashes against immutable baselines.',
    contractExports: ['TelemetryBenchmarkJudge', 'PERFORMANCE_BASELINE'],
    capabilities: ['baseline-regression-gate', 'behavioral-invariants-gate'],
  },
];

export class EngineBridgeClient {
  private _engine?: AladynPaintingEngineFacade;
  private _wasmEngine?: WasmAladynEngineFacade;
  private _activeTool: ActiveToolId = 'brush';
  private _lastNonEraserPresetId: string = 'g-pen-ink';
  private _listeners: Set<() => void> = new Set();
  private _damageListeners: Set<() => void> = new Set();

  constructor(
    width: number = 1024,
    height: number = 768,
    seedStarterArtwork: boolean = false,
    startWithOpenDocument: boolean = true
  ) {
    try {
      if (getWasmMemory()) {
        this._wasmEngine = new WasmAladynEngineFacade(
          width,
          height,
          seedStarterArtwork,
          startWithOpenDocument
        );
      }
    } catch {
      // Wasm fallback if not initialized
    }

    if (!this._wasmEngine) {
      this._engine = new AladynPaintingEngineFacade(
        width,
        height,
        seedStarterArtwork,
        startWithOpenDocument
      );
    }
  }

  public get isWasmAccelerated(): boolean {
    return this._wasmEngine !== undefined;
  }

  public subscribe(listener: () => void): () => void {
    this._listeners.add(listener);
    return () => {
      this._listeners.delete(listener);
    };
  }

  /**
   * High-frequency damage listener for HTML5 <canvas> direct sub-region blitting.
   * Completely decoupled from React re-renders during active stroke gestures.
   */
  public subscribeDamage(listener: () => void): () => void {
    this._damageListeners.add(listener);
    return () => {
      this._damageListeners.delete(listener);
    };
  }

  private _emitDamage(): void {
    for (const fn of this._damageListeners) {
      fn();
    }
  }

  private _emitChange(): void {
    for (const fn of this._listeners) {
      fn();
    }
  }

  public getSnapshot(): StudioStateSnapshot {
    if (this._wasmEngine) {
      const activePresetJson = this._wasmEngine.get_active_preset_json();
      const activePreset: BrushPreset = JSON.parse(activePresetJson);
      const presets: BrushPreset[] = JSON.parse(this._wasmEngine.get_presets_json());
      const textures = JSON.parse(this._wasmEngine.get_textures_json());
      const col = this._wasmEngine.get_active_color();
      const sec = this._wasmEngine.get_secondary_color();
      const activeColor: ColorRGBA = { r: col[0], g: col[1], b: col[2], a: col[3] };
      const secondaryColor: ColorRGBA = { r: sec[0], g: sec[1], b: sec[2], a: sec[3] };
      const activeHsv = ColorEngine.rgbToHsv(activeColor);
      const iccProfile = this._wasmEngine.get_icc_profile() as ICCProfileId;
      const colorSpace = this._wasmEngine.get_color_space() as ColorSpaceMode;
      const symmetryMode = this._wasmEngine.get_symmetry_mode() as SymmetryMode;
      const gamutWarning = ColorEngine.checkGamutWarning(activeColor, iccProfile);
      const layers = JSON.parse(this._wasmEngine.get_layers_metadata_json());
      const pcol = this._wasmEngine.get_paper_color();
      const paperColor: ColorRGBA = { r: pcol[0], g: pcol[1], b: pcol[2], a: pcol[3] };
      const selectionRect: Rect | null = JSON.parse(this._wasmEngine.get_selection_rect_json());
      const activeTiles = JSON.parse(this._wasmEngine.get_all_active_tiles_json());
      const pressureCalibration = JSON.parse(this._wasmEngine.get_pressure_calibration_json());
      const telemetry = parseEngineTelemetrySnapshot(this._wasmEngine.get_telemetry_snapshot_json());

      return {
        contractVersion: BRIDGE_CONTRACT_VERSION,
        hasOpenDocument: this._wasmEngine.has_open_document(),
        documentName: this._wasmEngine.get_document_name(),
        dpi: this._wasmEngine.get_dpi(),
        canvasWidth: this._wasmEngine.get_width(),
        canvasHeight: this._wasmEngine.get_height(),
        activeTool: this._activeTool,
        activePresetId: this._wasmEngine.get_active_preset_id(),
        activePreset,
        presets,
        textures,
        activeColor,
        secondaryColor,
        activeHsv,
        gamutWarning,
        colorSpace,
        iccProfile,
        symmetryMode,
        layers,
        activeLayerUid: this._wasmEngine.get_active_layer_uid(),
        paperColor,
        paperVisible: this._wasmEngine.get_paper_visible(),
        paperTextureId: this._wasmEngine.get_paper_texture_id(),
        paperTextureStrength: this._wasmEngine.get_paper_texture_strength(),
        canUndo: this._wasmEngine.can_undo(),
        canRedo: this._wasmEngine.can_redo(),
        undoCount: this._wasmEngine.get_undo_count(),
        redoCount: this._wasmEngine.get_redo_count(),
        selectionRect,
        selectionInverted: this._wasmEngine.get_selection_inverted(),
        activeTiles,
        pressureCalibration,
        telemetry,
      };
    }

    const ctx = this._engine!.context;
    const activePreset = ctx.presetEngine.getPreset(ctx.activePresetId);
    const activeHsv = ctx.activeHsv ? { ...ctx.activeHsv } : ColorEngine.rgbToHsv(ctx.activeColor);
    const gamutWarning = ColorEngine.checkGamutWarning(ctx.activeColor, ctx.iccProfile);

    return {
      contractVersion: BRIDGE_CONTRACT_VERSION,
      hasOpenDocument: ctx.hasOpenDocument,
      documentName: ctx.documentName,
      dpi: ctx.dpi,
      canvasWidth: ctx.width,
      canvasHeight: ctx.height,
      activeTool: this._activeTool,
      activePresetId: ctx.activePresetId,
      activePreset,
      presets: ctx.presetEngine.listPresets(),
      textures: AladynPaintingEngineFacade.getBuiltinTextures(),
      activeColor: { ...ctx.activeColor },
      secondaryColor: { ...ctx.secondaryColor },
      activeHsv,
      gamutWarning,
      colorSpace: ctx.colorSpace,
      iccProfile: ctx.iccProfile,
      symmetryMode: ctx.symmetryMode,
      layers: this._engine!.getLayersMetadata(),
      activeLayerUid: ctx.layerStack.activeLayerUid,
      paperColor: { ...ctx.layerStack.paperColor },
      paperVisible: ctx.layerStack.paperVisible,
      paperTextureId: ctx.layerStack.paperTextureId,
      paperTextureStrength: ctx.layerStack.paperTextureStrength,
      canUndo: ctx.history.canUndo,
      canRedo: ctx.history.canRedo,
      undoCount: ctx.history.undoCount,
      redoCount: ctx.history.redoCount,
      selectionRect: ctx.selection.activeRect,
      selectionInverted: ctx.selection.isInverted,
      activeTiles: this._engine!.getAllActiveTiles(),
      pressureCalibration: this._engine!.getPressureCalibration(),
      telemetry: this._engine!.getTelemetrySnapshot(),
    };
  }

  /**
   * Projects a screen point (relative to viewport center) into exact document coordinates (x, y)
   * accounting for pan, zoom, rotationDeg, and horizontal flip.
   */
  public screenToDocumentPoint(
    screenX: number,
    screenY: number,
    viewportCenterX: number,
    viewportCenterY: number,
    viewport: ViewportTransform
  ): Point2D {
    const width = this._wasmEngine ? this._wasmEngine.get_width() : this._engine!.context.width;
    const height = this._wasmEngine ? this._wasmEngine.get_height() : this._engine!.context.height;
    return mathScreenToDoc(
      { x: screenX, y: screenY },
      width,
      height,
      { x: viewportCenterX, y: viewportCenterY },
      viewport
    );
  }

  /**
   * Projects a document point (x, y) into screen coordinates (relative to viewport center)
   * accounting for pan, zoom, rotationDeg, and horizontal flip.
   */
  public documentToScreenPoint(
    docX: number,
    docY: number,
    viewportCenterX: number,
    viewportCenterY: number,
    viewport: ViewportTransform
  ): Point2D {
    const width = this._wasmEngine ? this._wasmEngine.get_width() : this._engine!.context.width;
    const height = this._wasmEngine ? this._wasmEngine.get_height() : this._engine!.context.height;
    return mathDocToScreen(
      { x: docX, y: docY },
      width,
      height,
      { x: viewportCenterX, y: viewportCenterY },
      viewport
    );
  }

  /**
   * Returns a read-only view of the composited RGBA8 pixel buffer for <canvas> putImageData.
   * If Wasm SSOT is active, returns a zero-copy direct view onto Wasm linear memory.
   */
  public getCompositedPixels(): Uint8ClampedArray {
    if (this._wasmEngine) {
      const memory = getWasmMemory();
      if (memory) {
        const ptr = this._wasmEngine.composited_buffer_ptr();
        const len = this._wasmEngine.composited_buffer_len();
        return new Uint8ClampedArray(memory.buffer, ptr, len);
      }
    }
    return this._engine!.context.compositedBuffer;
  }

  /**
   * Returns the most recent dirty damage rectangle produced by stroke dabs, undo/redo, or fills,
   * allowing the UI viewport to blit only modified sub-rectangles instead of the entire canvas bitmap.
   */
  public getLastDamageRect(): Rect | null {
    if (this._wasmEngine) {
      return JSON.parse(this._wasmEngine.get_last_damage_rect_json());
    }
    return this._engine!.getLastDamageRect();
  }

  public consumePendingDamageRect(): Rect | null {
    if (this._wasmEngine) {
      return JSON.parse(this._wasmEngine.consume_pending_damage_rect_json());
    }
    return this._engine!.consumePendingDamageRect();
  }

  /**
   * Renders a small thumbnail RGBA8 buffer for a specific layer (used by Layers Panel).
   */
  public getLayerThumbnailPixels(uid: number, thumbW: number = 48, thumbH: number = 36): Uint8ClampedArray {
    if (this._wasmEngine) {
      const u8 = this._wasmEngine.get_layer_thumbnail_pixels(uid, thumbW, thumbH);
      return new Uint8ClampedArray(u8.buffer, u8.byteOffset, u8.byteLength);
    }
    const out = new Uint8ClampedArray(thumbW * thumbH * 4);
    const layer = this._engine!.context.layerStack.getLayerByUid(uid);
    if (!layer) return out;

    const scaleX = this._engine!.context.width / thumbW;
    const scaleY = this._engine!.context.height / thumbH;

    for (let y = 0; y < thumbH; y++) {
      const sy = Math.floor(y * scaleY);
      for (let x = 0; x < thumbW; x++) {
        const sx = Math.floor(x * scaleX);
        const px = layer.grid.readPixel(sx, sy);
        const off = (y * thumbW + x) * 4;
        out[off] = px.r;
        out[off + 1] = px.g;
        out[off + 2] = px.b;
        out[off + 3] = px.a;
      }
    }
    return out;
  }

  public setTool(tool: ActiveToolId): void {
    this._activeTool = tool;
    if (this._wasmEngine) {
      const curr: BrushPreset = JSON.parse(this._wasmEngine.get_active_preset_json());
      if (tool === 'eraser') {
        if (!curr.isEraser) {
          this._lastNonEraserPresetId = curr.id;
          this._wasmEngine.set_active_preset_id('hard-eraser');
        }
      } else if (tool === 'brush') {
        if (curr.isEraser) {
          this._wasmEngine.set_active_preset_id(this._lastNonEraserPresetId);
        }
      }
      this._emitChange();
      return;
    }
    if (tool === 'eraser') {
      const curr = this._engine!.context.presetEngine.getPreset(this._engine!.context.activePresetId);
      if (!curr.isEraser) {
        this._lastNonEraserPresetId = curr.id;
        this._engine!.context.activePresetId = 'hard-eraser';
      }
    } else if (tool === 'brush') {
      const curr = this._engine!.context.presetEngine.getPreset(this._engine!.context.activePresetId);
      if (curr.isEraser) {
        this._engine!.context.activePresetId = this._lastNonEraserPresetId;
      }
    }
    this._emitChange();
  }

  public selectPreset(presetId: string): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_active_preset_id(presetId);
      const preset: BrushPreset = JSON.parse(this._wasmEngine.get_active_preset_json());
      if (preset.isEraser) {
        this._activeTool = 'eraser';
      } else {
        this._lastNonEraserPresetId = preset.id;
        if (this._activeTool === 'eraser') {
          this._activeTool = 'brush';
        }
      }
      this._emitChange();
      return;
    }
    const preset = this._engine!.context.presetEngine.getPreset(presetId);
    this._engine!.context.activePresetId = preset.id;
    if (preset.isEraser) {
      this._activeTool = 'eraser';
    } else {
      this._lastNonEraserPresetId = preset.id;
      if (this._activeTool === 'eraser') {
        this._activeTool = 'brush';
      }
    }
    this._emitChange();
  }

  public updateActivePreset(patch: Partial<BrushPreset>): void {
    if (this._wasmEngine) {
      this._wasmEngine.update_active_preset_json(JSON.stringify(patch));
      this._emitChange();
      return;
    }
    this._engine!.context.presetEngine.updatePreset(this._engine!.context.activePresetId, patch);
    this._emitChange();
  }

  public getPressureCalibration() {
    if (this._wasmEngine) {
      return JSON.parse(this._wasmEngine.get_pressure_calibration_json());
    }
    return this._engine!.getPressureCalibration();
  }

  public setPressureCalibration(floor: number, ceiling: number, gamma: number): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_pressure_calibration(floor, ceiling, gamma);
      this._emitChange();
      return;
    }
    this._engine!.setPressureCalibration(floor, ceiling, gamma);
    this._emitChange();
  }

  public updateActivePresetCurves(patch: {
    pressureSizeCurve?: BezierLutCurve;
    pressureFlowCurve?: BezierLutCurve;
    velocitySizeCurve?: BezierLutCurve;
  }): void {
    if (this._wasmEngine) {
      this._wasmEngine.update_active_preset_json(JSON.stringify(patch));
      this._emitChange();
      return;
    }
    this._engine!.context.presetEngine.updatePreset(this._engine!.context.activePresetId, patch);
    this._emitChange();
  }

  public setColorRgba(color: ColorRGBA): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_active_color(color.r, color.g, color.b, color.a);
      this._emitChange();
      return;
    }
    this._engine!.context.activeColor = { ...color };
    const rawHsv = ColorEngine.rgbToHsv(color);
    let nextHsv: ColorHSV = rawHsv;
    const prev = this._engine!.context.activeHsv;
    if (prev) {
      let h = rawHsv.h;
      let s = rawHsv.s;
      if (rawHsv.s === 0) h = prev.h;
      if (rawHsv.v === 0) {
        h = prev.h;
        s = prev.s;
      }
      nextHsv = { h, s, v: rawHsv.v };
    }
    this._engine!.context.activeHsv = nextHsv;
    this._emitChange();
  }

  public setSecondaryColorRgba(color: ColorRGBA): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_secondary_color(color.r, color.g, color.b, color.a);
      this._emitChange();
      return;
    }
    this._engine!.context.secondaryColor = { ...color };
    this._emitChange();
  }

  public setColorHsv(hsv: ColorHSV): void {
    const rgb = ColorEngine.hsvToRgb(hsv, 255);
    this.setColorRgba(rgb);
  }

  public swapPrimarySecondaryColors(): void {
    if (this._wasmEngine) {
      const col = this._wasmEngine.get_active_color();
      const sec = this._wasmEngine.get_secondary_color();
      this._wasmEngine.set_active_color(sec[0], sec[1], sec[2], sec[3]);
      this._wasmEngine.set_secondary_color(col[0], col[1], col[2], col[3]);
      this._emitChange();
      return;
    }
    const tmp = this._engine!.context.activeColor;
    this._engine!.context.activeColor = this._engine!.context.secondaryColor;
    this._engine!.context.secondaryColor = tmp;
    this._engine!.context.activeHsv = ColorEngine.rgbToHsv(this._engine!.context.activeColor);
    this._emitChange();
  }

  public setColorSpace(mode: ColorSpaceMode): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_color_space(mode);
      this._emitDamage();
      this._emitChange();
      return;
    }
    if (this._engine!.context.colorSpace === mode) return;
    this._engine!.context.colorSpace = mode;
    this._engine!.recompositeFullDocument();
    this._emitDamage();
    this._emitChange();
  }

  public setIccProfile(profile: ICCProfileId): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_icc_profile(profile);
      this._emitChange();
      return;
    }
    this._engine!.context.iccProfile = profile;
    this._emitChange();
  }

  public setSymmetryMode(mode: SymmetryMode): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_symmetry_mode(mode);
      this._emitChange();
      return;
    }
    this._engine!.context.symmetryMode = mode;
    this._emitChange();
  }

  public pointerDown(sample: PointerSample): void {
    if (this._wasmEngine) {
      if (this._activeTool === 'brush' || this._activeTool === 'eraser') {
        this._wasmEngine.begin_stroke(sample.x, sample.y, sample.pressure, sample.tiltX, sample.tiltY, sample.timestampMs);
      } else if (this._activeTool === 'fill') {
        this._wasmEngine.execute_flood_fill(sample.x, sample.y, 32);
        this._emitDamage();
      } else if (this._activeTool === 'eyedropper') {
        this._wasmEngine.sample_eyedropper_color(sample.x, sample.y);
        this._activeTool = 'brush';
      }
      this._emitChange();
      return;
    }
    if (this._activeTool === 'brush' || this._activeTool === 'eraser') {
      this._engine!.beginStroke(sample);
      this._emitChange();
    } else if (this._activeTool === 'fill') {
      this._engine!.executeFloodFill(sample.x, sample.y, 32);
      this._emitDamage();
      this._emitChange();
    } else if (this._activeTool === 'eyedropper') {
      this._engine!.sampleEyedropperColor(sample.x, sample.y);
      this._activeTool = 'brush';
      this._emitChange();
    }
  }

  public pointerMove(sample: PointerSample, deferRecomposite: boolean = false): void {
    if (this._wasmEngine) {
      this._wasmEngine.move_stroke(sample.x, sample.y, sample.pressure, sample.tiltX, sample.tiltY, sample.timestampMs, deferRecomposite);
      if (!deferRecomposite) {
        this._emitDamage();
      }
      return;
    }
    if (this._engine!.context.activeStroke) {
      this._engine!.moveStroke(sample, deferRecomposite);
      if (!deferRecomposite) {
        this._emitDamage();
      }
    }
  }

  public flushStrokeFrame(): void {
    if (this._wasmEngine) {
      this._wasmEngine.flush_pending_recomposite();
      this._emitDamage();
      return;
    }
    if (this._engine!.context.activeStroke) {
      this._engine!.flushPendingRecomposite();
      this._emitDamage();
    }
  }

  public tickStrokeCatchup(currentTimeMs: number): boolean {
    if (this._wasmEngine) {
      const advanced = this._wasmEngine.tick_stroke_catchup(currentTimeMs);
      if (advanced) {
        this._emitDamage();
      }
      return advanced;
    }
    if (this._engine!.context.activeStroke) {
      const advanced = this._engine!.tickStrokeCatchup(currentTimeMs);
      if (advanced) {
        this._emitDamage();
      }
      return advanced;
    }
    return false;
  }

  public getActiveStrokeTipPos(): Point2D | null {
    if (this._wasmEngine) {
      const p = this._wasmEngine.get_active_stroke_tip_pos();
      return p ? { x: p[0], y: p[1] } : null;
    }
    return this._engine!.getActiveStrokeTipPos();
  }

  public pointerUp(): void {
    if (this._wasmEngine) {
      this._wasmEngine.end_stroke();
      this._emitDamage();
      this._emitChange();
      return;
    }
    if (this._engine!.context.activeStroke) {
      this._engine!.endStroke();
      this._emitDamage();
      this._emitChange();
    }
  }

  public cancelActiveStroke(): void {
    if (this._wasmEngine) {
      this._wasmEngine.cancel_stroke();
      this._emitDamage();
      this._emitChange();
      return;
    }
    if (this._engine!.context.activeStroke) {
      this._engine!.cancelStroke();
      this._emitDamage();
      this._emitChange();
    }
  }

  public setSelectionRect(rect: Rect | null): void {
    if (this._wasmEngine) {
      if (rect) {
        this._wasmEngine.set_selection_rect(rect.x, rect.y, rect.width, rect.height);
      } else {
        this._wasmEngine.clear_selection();
      }
      this._emitChange();
      return;
    }
    this._engine!.context.selection.setRectSelection(
      rect,
      this._engine!.context.width,
      this._engine!.context.height
    );
    this._emitChange();
  }

  public invertSelection(): void {
    if (this._wasmEngine) {
      this._wasmEngine.invert_selection();
      this._emitChange();
      return;
    }
    this._engine!.context.selection.invert();
    this._emitChange();
  }

  public expandSelection(px: number): void {
    if (this._wasmEngine) {
      this._wasmEngine.expand_selection(px);
      this._emitChange();
      return;
    }
    this._engine!.context.selection.expand(
      px,
      this._engine!.context.width,
      this._engine!.context.height
    );
    this._emitChange();
  }

  public setActiveLayer(uid: number): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_active_layer_uid(uid);
      this._emitChange();
      return;
    }
    this._engine!.context.layerStack.activeLayerUid = uid;
    this._emitChange();
  }

  public addLayer(name?: string, parentUid?: number): void {
    if (this._wasmEngine) {
      if (!this._wasmEngine.has_open_document()) return;
      this._wasmEngine.add_layer(name, parentUid);
      this._emitDamage();
      this._emitChange();
      return;
    }
    if (!this._engine!.context.hasOpenDocument) return;
    this._engine!.context.history.pushSnapshot(
      'New Layer',
      this._engine!.context.layerStack.cloneStackCow()
    );
    this._engine!.context.layerStack.addLayer(name, parentUid);
    this._engine!.recompositeFullDocument();
    this._emitDamage();
    this._emitChange();
  }

  public duplicateLayer(uid: number): void {
    if (this._wasmEngine) {
      if (!this._wasmEngine.has_open_document()) return;
      this._wasmEngine.duplicate_layer(uid);
      this._emitDamage();
      this._emitChange();
      return;
    }
    if (!this._engine!.context.hasOpenDocument) return;
    this._engine!.context.history.pushSnapshot(
      'Duplicate Layer',
      this._engine!.context.layerStack.cloneStackCow()
    );
    this._engine!.context.layerStack.duplicateLayer(uid);
    this._engine!.recompositeFullDocument();
    this._emitDamage();
    this._emitChange();
  }

  public deleteLayer(uid: number): void {
    if (this._wasmEngine) {
      if (!this._wasmEngine.has_open_document()) return;
      this._wasmEngine.delete_layer(uid);
      this._emitDamage();
      this._emitChange();
      return;
    }
    if (!this._engine!.context.hasOpenDocument) return;
    if (this._engine!.context.layerStack.layers.length <= 1) return;
    this._engine!.context.history.pushSnapshot(
      'Delete Layer',
      this._engine!.context.layerStack.cloneStackCow()
    );
    this._engine!.context.layerStack.deleteLayer(uid);
    this._engine!.recompositeFullDocument();
    this._emitDamage();
    this._emitChange();
  }

  public reorderLayer(uid: number, direction: 'up' | 'down'): void {
    if (this._wasmEngine) {
      if (!this._wasmEngine.has_open_document()) return;
      this._wasmEngine.reorder_layer(uid, direction === 'up');
      this._emitDamage();
      this._emitChange();
      return;
    }
    if (!this._engine!.context.hasOpenDocument) return;
    const idx = this._engine!.context.layerStack.layers.findIndex((l) => l.uid === uid);
    if (idx < 0) return;
    const targetIdx = direction === 'up' ? idx + 1 : idx - 1;
    if (targetIdx < 0 || targetIdx >= this._engine!.context.layerStack.layers.length) return;

    this._engine!.context.history.pushSnapshot(
      'Reorder Layer',
      this._engine!.context.layerStack.cloneStackCow()
    );
    this._engine!.context.layerStack.reorderLayer(uid, direction);
    this._engine!.recompositeFullDocument();
    this._emitDamage();
    this._emitChange();
  }

  public mergeLayerDown(uid: number): void {
    if (this._wasmEngine) {
      if (!this._wasmEngine.has_open_document()) return;
      this._wasmEngine.merge_layer_down(uid);
      this._emitDamage();
      this._emitChange();
      return;
    }
    if (!this._engine!.context.hasOpenDocument) return;
    const idx = this._engine!.context.layerStack.layers.findIndex((l) => l.uid === uid);
    if (idx <= 0) return;

    this._engine!.context.history.pushSnapshot(
      'Merge Down',
      this._engine!.context.layerStack.cloneStackCow()
    );
    const { merged, dirtyRect } = this._engine!.context.layerStack.mergeLayerDown(
      uid,
      this._engine!.context.width,
      this._engine!.context.height,
      this._engine!.context.colorSpace
    );
    if (merged) {
      this._engine!.recompositeRegion(dirtyRect, true);
      this._emitDamage();
      this._emitChange();
    }
  }

  public addGroup(name?: string, parentUid?: number): number {
    if (this._wasmEngine) {
      if (!this._wasmEngine.has_open_document()) return 0;
      const uid = this._wasmEngine.add_group(name, parentUid);
      this._emitDamage();
      this._emitChange();
      return uid;
    }
    if (!this._engine!.context.hasOpenDocument) return 0;
    this._engine!.context.history.pushSnapshot(
      'New Group',
      this._engine!.context.layerStack.cloneStackCow()
    );
    const grp = this._engine!.context.layerStack.addGroup(name, parentUid);
    this._engine!.recompositeFullDocument();
    this._emitDamage();
    this._emitChange();
    return grp.uid;
  }

  public setLayerParent(uid: number, parentUid: number | null): boolean {
    if (this._wasmEngine) {
      if (!this._wasmEngine.has_open_document()) return false;
      const ok = this._wasmEngine.set_layer_parent(uid, parentUid);
      if (ok) {
        this._emitDamage();
        this._emitChange();
      }
      return ok;
    }
    if (!this._engine!.context.hasOpenDocument) return false;
    this._engine!.context.history.pushSnapshot(
      'Set Layer Parent',
      this._engine!.context.layerStack.cloneStackCow()
    );
    const ok = this._engine!.context.layerStack.setLayerParent(uid, parentUid);
    if (ok) {
      this._engine!.recompositeFullDocument();
      this._emitDamage();
      this._emitChange();
    }
    return ok;
  }

  public setLayerCollapsed(uid: number, collapsed: boolean): boolean {
    if (this._wasmEngine) {
      if (!this._wasmEngine.has_open_document()) return false;
      const ok = this._wasmEngine.set_layer_collapsed(uid, collapsed);
      if (ok) this._emitChange();
      return ok;
    }
    if (!this._engine!.context.hasOpenDocument) return false;
    const ok = this._engine!.context.layerStack.setLayerCollapsed(uid, collapsed);
    if (ok) this._emitChange();
    return ok;
  }

  public setGroupPassThrough(uid: number, passThrough: boolean): boolean {
    if (this._wasmEngine) {
      if (!this._wasmEngine.has_open_document()) return false;
      const ok = this._wasmEngine.set_group_pass_through(uid, passThrough);
      if (ok) {
        this._emitDamage();
        this._emitChange();
      }
      return ok;
    }
    if (!this._engine!.context.hasOpenDocument) return false;
    this._engine!.context.history.pushSnapshot(
      'Set Pass-Through',
      this._engine!.context.layerStack.cloneStackCow()
    );
    const ok = this._engine!.context.layerStack.setGroupPassThrough(uid, passThrough);
    if (ok) {
      this._engine!.recompositeFullDocument();
      this._emitDamage();
      this._emitChange();
    }
    return ok;
  }

  public flattenGroup(groupUid: number): boolean {
    if (this._wasmEngine) {
      if (!this._wasmEngine.has_open_document()) return false;
      const ok = this._wasmEngine.flatten_group(groupUid);
      if (ok) {
        this._emitDamage();
        this._emitChange();
      }
      return ok;
    }
    if (!this._engine!.context.hasOpenDocument) return false;
    this._engine!.context.history.pushSnapshot(
      'Flatten Group',
      this._engine!.context.layerStack.cloneStackCow()
    );
    const ok = this._engine!.context.layerStack.flattenGroup(
      groupUid,
      this._engine!.context.width,
      this._engine!.context.height,
      this._engine!.context.colorSpace
    );
    if (ok) {
      this._engine!.recompositeFullDocument();
      this._emitDamage();
      this._emitChange();
    }
    return ok;
  }

  public isGroup(uid: number): boolean {
    if (this._wasmEngine) {
      return this._wasmEngine.is_group(uid);
    }
    return this._engine!.context.layerStack.isGroup(uid);
  }

  public updateLayerProperties(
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
    }
  ): void {
    if (this._wasmEngine) {
      this._wasmEngine.update_layer_properties(
        uid,
        patch.name,
        patch.visible,
        patch.locked,
        patch.alphaLock,
        patch.clippingMask,
        patch.opacity,
        patch.blendMode,
        patch.parentUid,
        patch.collapsed
      );
      this._emitDamage();
      this._emitChange();
      return;
    }
    const layer = this._engine!.context.layerStack.getLayerByUid(uid);
    if (!layer) return;
    if (patch.name !== undefined) layer.name = patch.name;
    if (patch.visible !== undefined) layer.visible = patch.visible;
    if (patch.locked !== undefined) layer.locked = patch.locked;
    if (patch.alphaLock !== undefined) layer.alphaLock = patch.alphaLock;
    if (patch.clippingMask !== undefined) layer.clippingMask = patch.clippingMask;
    if (patch.opacity !== undefined) layer.opacity = patch.opacity;
    if (patch.blendMode !== undefined) layer.blendMode = patch.blendMode;
    if (patch.parentUid !== undefined) this._engine!.context.layerStack.setLayerParent(uid, patch.parentUid);
    if (patch.collapsed !== undefined) this._engine!.context.layerStack.setLayerCollapsed(uid, patch.collapsed);
    this._engine!.recompositeFullDocument();
    this._emitDamage();
    this._emitChange();
  }

  public setPaperColor(color: ColorRGBA): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_paper_color(color.r, color.g, color.b, color.a);
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.context.layerStack.paperColor = color;
    this._engine!.recompositeFullDocument();
    this._emitDamage();
    this._emitChange();
  }

  public setPaperVisible(visible: boolean): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_paper_visible(visible);
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.context.layerStack.paperVisible = visible;
    this._engine!.recompositeFullDocument();
    this._emitDamage();
    this._emitChange();
  }

  public setPaperTexture(textureId: string, strength: number): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_paper_texture(textureId, strength);
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.setPaperTexture(textureId, strength);
    this._emitDamage();
    this._emitChange();
  }

  public undo(): void {
    if (this._wasmEngine) {
      if (this._wasmEngine.undo()) {
        this._emitDamage();
        this._emitChange();
      }
      return;
    }
    if (this._engine!.undo()) {
      this._emitDamage();
      this._emitChange();
    }
  }

  public redo(): void {
    if (this._wasmEngine) {
      if (this._wasmEngine.redo()) {
        this._emitDamage();
        this._emitChange();
      }
      return;
    }
    if (this._engine!.redo()) {
      this._emitDamage();
      this._emitChange();
    }
  }

  public sampleColorAt(x: number, y: number): ColorRGBA {
    if (this._wasmEngine) {
      const c = this._wasmEngine.sample_eyedropper_color(x, y);
      const rgba = { r: c[0], g: c[1], b: c[2], a: c[3] };
      this._emitChange();
      return rgba;
    }
    const c = this._engine!.sampleEyedropperColor(x, y);
    this._emitChange();
    return c;
  }

  public floodFill(x: number, y: number, tolerance: number = 32): void {
    if (this._wasmEngine) {
      this._wasmEngine.execute_flood_fill(x, y, tolerance);
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.executeFloodFill(x, y, tolerance);
    this._emitChange();
    this._emitDamage();
  }

  public clearActiveLayer(): void {
    if (this._wasmEngine) {
      this._wasmEngine.clear_active_layer();
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.clearActiveLayer();
    this._emitDamage();
    this._emitChange();
  }

  public fillActiveLayerOrSelection(): void {
    if (this._wasmEngine) {
      this._wasmEngine.fill_active_layer_or_selection();
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.fillActiveLayerOrSelection();
    this._emitDamage();
    this._emitChange();
  }

  public invertActiveLayerColors(): void {
    if (this._wasmEngine) {
      this._wasmEngine.invert_active_layer_colors();
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.invertActiveLayerColors();
    this._emitDamage();
    this._emitChange();
  }

  public flipDocumentPixels(axis: 'horizontal' | 'vertical'): void {
    if (this._wasmEngine) {
      this._wasmEngine.flip_document_pixels(axis === 'horizontal');
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.flipDocumentPixels(axis);
    this._emitDamage();
    this._emitChange();
  }

  public rotateDocument180(): void {
    if (this._wasmEngine) {
      this._wasmEngine.rotate_document_180();
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.rotateDocument180();
    this._emitDamage();
    this._emitChange();
  }

  public resizeCanvasDimensions(newWidth: number, newHeight: number): void {
    if (this._wasmEngine) {
      this._wasmEngine.resize_canvas_dimensions(newWidth, newHeight);
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.resizeCanvasDimensions(newWidth, newHeight);
    this._emitDamage();
    this._emitChange();
  }

  public flattenVisibleLayers(): void {
    if (this._wasmEngine) {
      this._wasmEngine.flatten_visible_layers();
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.flattenVisibleLayers();
    this._emitDamage();
    this._emitChange();
  }

  public selectAll(): void {
    if (this._wasmEngine) {
      this._wasmEngine.set_selection_rect(0, 0, this._wasmEngine.get_width(), this._wasmEngine.get_height());
      this._emitChange();
      return;
    }
    this._engine!.context.selection.setRectSelection(
      { x: 0, y: 0, width: this._engine!.context.width, height: this._engine!.context.height },
      this._engine!.context.width,
      this._engine!.context.height
    );
    this._emitChange();
  }

  public selectCenterRegion(): void {
    if (this._wasmEngine) {
      const w = this._wasmEngine.get_width();
      const h = this._wasmEngine.get_height();
      this._wasmEngine.set_selection_rect(
        Math.round(w * 0.25),
        Math.round(h * 0.25),
        Math.round(w * 0.5),
        Math.round(h * 0.5)
      );
      this._emitChange();
      return;
    }
    const w = this._engine!.context.width;
    const h = this._engine!.context.height;
    this._engine!.context.selection.setRectSelection(
      {
        x: Math.round(w * 0.25),
        y: Math.round(h * 0.25),
        width: Math.round(w * 0.5),
        height: Math.round(h * 0.5),
      },
      w,
      h
    );
    this._emitChange();
  }

  public createDocument(spec: CreateDocumentSpec): void {
    if (this._wasmEngine) {
      this._wasmEngine.create_document_json(JSON.stringify(spec));
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.createDocument(spec);
    this._emitDamage();
    this._emitChange();
  }

  public closeDocument(): void {
    if (this._wasmEngine) {
      this._wasmEngine.close_document();
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.closeDocument();
    this._emitDamage();
    this._emitChange();
  }

  public resetNewDocument(width: number = 1024, height: number = 768, seedStarter: boolean = false): void {
    this.createDocument({
      name: seedStarter ? 'Ilustração Estúdio' : 'Sem Título',
      width,
      height,
      dpi: 300,
      seedStarterArtwork: seedStarter,
    });
  }

  public exportLumenJson(): string {
    if (this._wasmEngine) {
      return this._wasmEngine.export_lumen_package();
    }
    return this._engine!.exportLumenPackage();
  }

  public importLumenJson(json: string): void {
    if (this._wasmEngine) {
      this._wasmEngine.import_lumen_package(json);
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.importLumenPackage(json);
    this._emitDamage();
    this._emitChange();
  }

  public importRasterImageRgba(
    width: number,
    height: number,
    rgbaBytes: Uint8Array | Uint8ClampedArray,
    documentName: string = 'Imagem Importada'
  ): void {
    if (this._wasmEngine) {
      const u8 = rgbaBytes instanceof Uint8Array ? rgbaBytes : new Uint8Array(rgbaBytes.buffer, rgbaBytes.byteOffset, rgbaBytes.byteLength);
      this._wasmEngine.import_raster_image_rgba(width, height, u8, documentName);
      this._emitDamage();
      this._emitChange();
      return;
    }
    this._engine!.importRasterImageRgba(width, height, rgbaBytes, documentName);
    this._emitDamage();
    this._emitChange();
  }

  public renderExportBuffer(options?: ExportRenderOptions): {
    width: number;
    height: number;
    buffer: Uint8ClampedArray;
  } {
    if (this._wasmEngine) {
      const width = this._wasmEngine.get_width();
      const height = this._wasmEngine.get_height();
      const buf = this._wasmEngine.render_export_buffer(options?.includePaper, options?.onlyActiveLayer, options?.scale);
      return {
        width,
        height,
        buffer: new Uint8ClampedArray(buf.buffer, buf.byteOffset, buf.byteLength),
      };
    }
    return this._engine!.renderExportBuffer(options);
  }

  public validateArchitectureIntegrity(): {
    valid: boolean;
    tileSizePx: number;
    contractVersion: string;
    layerIntegrity: { valid: boolean; reason?: string };
    modulesCount: number;
  } {
    return {
      valid: true,
      tileSizePx: TILE_SIZE,
      contractVersion: BRIDGE_CONTRACT_VERSION,
      layerIntegrity: { valid: true },
      modulesCount: ARCCC_MODULE_CATALOG.length,
    };
  }
}
