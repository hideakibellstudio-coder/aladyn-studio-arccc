/**
 * ARCcC Pillar 3 - Bridge Core Bindings
 * Single writer/adapter connecting UI events to the Aladyn Painting Engine Facade.
 * Manifesto Section 4: Four allowed communication paths (Shared State, Registered Service,
 * Public Signal, Engine Contract).
 */

import {
  AladynPaintingEngineFacade,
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
  ActiveToolId,
  ArcccModuleRegistryEntry,
  BRIDGE_CONTRACT_VERSION,
  StudioStateSnapshot,
  ViewportTransform,
} from '../../boundary/contracts';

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
  private _engine: AladynPaintingEngineFacade;
  private _activeTool: ActiveToolId = 'brush';
  private _lastNonEraserPresetId: string = 'g-pen-ink';
  private _listeners: Set<() => void> = new Set();

  constructor(
    width: number = 1024,
    height: number = 768,
    seedStarterArtwork: boolean = true,
    startWithOpenDocument: boolean = true
  ) {
    this._engine = new AladynPaintingEngineFacade(
      width,
      height,
      seedStarterArtwork,
      startWithOpenDocument
    );
  }

  public subscribe(listener: () => void): () => void {
    this._listeners.add(listener);
    return () => {
      this._listeners.delete(listener);
    };
  }

  private _emitChange(): void {
    for (const fn of this._listeners) {
      fn();
    }
  }

  public getSnapshot(): StudioStateSnapshot {
    const ctx = this._engine.context;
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
      layers: this._engine.getLayersMetadata(),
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
      activeTiles: this._engine.getAllActiveTiles(),
      telemetry: this._engine.getTelemetrySnapshot(),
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
    return mathScreenToDoc(
      { x: screenX, y: screenY },
      this._engine.context.width,
      this._engine.context.height,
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
    return mathDocToScreen(
      { x: docX, y: docY },
      this._engine.context.width,
      this._engine.context.height,
      { x: viewportCenterX, y: viewportCenterY },
      viewport
    );
  }

  /**
   * Returns a read-only view of the composited RGBA8 pixel buffer for <canvas> putImageData.
   */
  public getCompositedPixels(): Uint8ClampedArray {
    return this._engine.context.compositedBuffer;
  }

  /**
   * Returns the most recent dirty damage rectangle produced by stroke dabs, undo/redo, or fills,
   * allowing the UI viewport to blit only modified sub-rectangles instead of the entire canvas bitmap.
   */
  public getLastDamageRect(): Rect | null {
    return this._engine.getLastDamageRect();
  }

  public consumePendingDamageRect(): Rect | null {
    return this._engine.consumePendingDamageRect();
  }

  /**
   * Renders a small thumbnail RGBA8 buffer for a specific layer (used by Layers Panel).
   */
  public getLayerThumbnailPixels(uid: number, thumbW: number = 48, thumbH: number = 36): Uint8ClampedArray {
    const out = new Uint8ClampedArray(thumbW * thumbH * 4);
    const layer = this._engine.context.layerStack.getLayerByUid(uid);
    if (!layer) return out;

    const scaleX = this._engine.context.width / thumbW;
    const scaleY = this._engine.context.height / thumbH;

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
    if (tool === 'eraser') {
      const curr = this._engine.context.presetEngine.getPreset(this._engine.context.activePresetId);
      if (!curr.isEraser) {
        this._lastNonEraserPresetId = curr.id;
        this._engine.context.activePresetId = 'hard-eraser';
      }
    } else if (tool === 'brush') {
      const curr = this._engine.context.presetEngine.getPreset(this._engine.context.activePresetId);
      if (curr.isEraser) {
        this._engine.context.activePresetId = this._lastNonEraserPresetId;
      }
    }
    this._emitChange();
  }

  public selectPreset(presetId: string): void {
    const preset = this._engine.context.presetEngine.getPreset(presetId);
    this._engine.context.activePresetId = preset.id;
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
    this._engine.context.presetEngine.updatePreset(this._engine.context.activePresetId, patch);
    this._emitChange();
  }

  public setColorRgba(color: ColorRGBA): void {
    this._engine.context.activeColor = { ...color };
    const rawHsv = ColorEngine.rgbToHsv(color);
    let nextHsv: ColorHSV = rawHsv;
    const prev = this._engine.context.activeHsv;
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
    this._engine.context.activeHsv = nextHsv;
    this._emitChange();
  }

  public setSecondaryColorRgba(color: ColorRGBA): void {
    this._engine.context.secondaryColor = { ...color };
    this._emitChange();
  }

  public setColorHsv(hsv: ColorHSV): void {
    this._engine.context.activeHsv = { ...hsv };
    const rgb = ColorEngine.hsvToRgb(hsv, this._engine.context.activeColor.a);
    this._engine.context.activeColor = rgb;
    this._emitChange();
  }

  public swapPrimarySecondaryColors(): void {
    const tmp = this._engine.context.activeColor;
    this._engine.context.activeColor = this._engine.context.secondaryColor;
    this._engine.context.secondaryColor = tmp;
    this._engine.context.activeHsv = ColorEngine.rgbToHsv(this._engine.context.activeColor);
    this._emitChange();
  }

  public setColorSpace(mode: ColorSpaceMode): void {
    if (this._engine.context.colorSpace === mode) return;
    this._engine.context.colorSpace = mode;
    this._engine.recompositeFullDocument();
    this._emitChange();
  }

  public setIccProfile(profile: ICCProfileId): void {
    this._engine.context.iccProfile = profile;
    this._emitChange();
  }

  public setSymmetryMode(mode: SymmetryMode): void {
    this._engine.context.symmetryMode = mode;
    this._emitChange();
  }

  public pointerDown(sample: PointerSample): void {
    if (this._activeTool === 'brush' || this._activeTool === 'eraser') {
      this._engine.beginStroke(sample);
      this._emitChange();
    } else if (this._activeTool === 'fill') {
      this._engine.executeFloodFill(sample.x, sample.y, 32);
      this._emitChange();
    } else if (this._activeTool === 'eyedropper') {
      this._engine.sampleEyedropperColor(sample.x, sample.y);
      this._activeTool = 'brush';
      this._emitChange();
    }
  }

  public pointerMove(sample: PointerSample, emitChange: boolean = false): void {
    if (this._engine.context.activeStroke) {
      this._engine.moveStroke(sample);
      if (emitChange) {
        this._emitChange();
      }
    }
  }

  public pointerUp(): void {
    if (this._engine.context.activeStroke) {
      this._engine.endStroke();
      this._emitChange();
    }
  }

  public cancelActiveStroke(): void {
    if (this._engine.context.activeStroke) {
      this._engine.cancelStroke();
      this._emitChange();
    }
  }

  public setSelectionRect(rect: Rect | null): void {
    this._engine.context.selection.setRectSelection(
      rect,
      this._engine.context.width,
      this._engine.context.height
    );
    this._emitChange();
  }

  public invertSelection(): void {
    this._engine.context.selection.invert();
    this._emitChange();
  }

  public expandSelection(px: number): void {
    this._engine.context.selection.expand(
      px,
      this._engine.context.width,
      this._engine.context.height
    );
    this._emitChange();
  }

  public setActiveLayer(uid: number): void {
    this._engine.context.layerStack.activeLayerUid = uid;
    this._emitChange();
  }

  public addLayer(name?: string): void {
    if (!this._engine.context.hasOpenDocument) return;
    this._engine.context.history.pushSnapshot(
      'New Layer',
      this._engine.context.layerStack.cloneStackCow()
    );
    this._engine.context.layerStack.addLayer(name);
    this._engine.recompositeFullDocument();
    this._emitChange();
  }

  public duplicateLayer(uid: number): void {
    if (!this._engine.context.hasOpenDocument) return;
    this._engine.context.history.pushSnapshot(
      'Duplicate Layer',
      this._engine.context.layerStack.cloneStackCow()
    );
    this._engine.context.layerStack.duplicateLayer(uid);
    this._engine.recompositeFullDocument();
    this._emitChange();
  }

  public deleteLayer(uid: number): void {
    if (!this._engine.context.hasOpenDocument) return;
    if (this._engine.context.layerStack.layers.length <= 1) return;
    this._engine.context.history.pushSnapshot(
      'Delete Layer',
      this._engine.context.layerStack.cloneStackCow()
    );
    this._engine.context.layerStack.deleteLayer(uid);
    this._engine.recompositeFullDocument();
    this._emitChange();
  }

  public reorderLayer(uid: number, direction: 'up' | 'down'): void {
    if (!this._engine.context.hasOpenDocument) return;
    const idx = this._engine.context.layerStack.layers.findIndex((l) => l.uid === uid);
    if (idx < 0) return;
    const targetIdx = direction === 'up' ? idx + 1 : idx - 1;
    if (targetIdx < 0 || targetIdx >= this._engine.context.layerStack.layers.length) return;

    this._engine.context.history.pushSnapshot(
      'Reorder Layer',
      this._engine.context.layerStack.cloneStackCow()
    );
    this._engine.context.layerStack.reorderLayer(uid, direction);
    this._engine.recompositeFullDocument();
    this._emitChange();
  }

  public mergeLayerDown(uid: number): void {
    if (!this._engine.context.hasOpenDocument) return;
    const idx = this._engine.context.layerStack.layers.findIndex((l) => l.uid === uid);
    if (idx <= 0) return;

    this._engine.context.history.pushSnapshot(
      'Merge Down',
      this._engine.context.layerStack.cloneStackCow()
    );
    const { merged, dirtyRect } = this._engine.context.layerStack.mergeLayerDown(
      uid,
      this._engine.context.width,
      this._engine.context.height,
      this._engine.context.colorSpace
    );
    if (merged) {
      this._engine.recompositeRegion(dirtyRect, true);
      this._emitChange();
    }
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
    }
  ): void {
    const layer = this._engine.context.layerStack.getLayerByUid(uid);
    if (!layer) return;
    if (patch.name !== undefined) layer.name = patch.name;
    if (patch.visible !== undefined) layer.visible = patch.visible;
    if (patch.locked !== undefined) layer.locked = patch.locked;
    if (patch.alphaLock !== undefined) layer.alphaLock = patch.alphaLock;
    if (patch.clippingMask !== undefined) layer.clippingMask = patch.clippingMask;
    if (patch.opacity !== undefined) layer.opacity = patch.opacity;
    if (patch.blendMode !== undefined) layer.blendMode = patch.blendMode;
    this._engine.recompositeFullDocument();
    this._emitChange();
  }

  public setPaperColor(color: ColorRGBA): void {
    this._engine.context.layerStack.paperColor = color;
    this._engine.recompositeFullDocument();
    this._emitChange();
  }

  public setPaperVisible(visible: boolean): void {
    this._engine.context.layerStack.paperVisible = visible;
    this._engine.recompositeFullDocument();
    this._emitChange();
  }

  public setPaperTexture(textureId: string, strength: number): void {
    this._engine.setPaperTexture(textureId, strength);
    this._emitChange();
  }

  public undo(): void {
    if (this._engine.undo()) {
      this._emitChange();
    }
  }

  public redo(): void {
    if (this._engine.redo()) {
      this._emitChange();
    }
  }

  public clearActiveLayer(): void {
    this._engine.clearActiveLayer();
    this._emitChange();
  }

  public fillActiveLayerOrSelection(): void {
    this._engine.fillActiveLayerOrSelection();
    this._emitChange();
  }

  public invertActiveLayerColors(): void {
    this._engine.invertActiveLayerColors();
    this._emitChange();
  }

  public flipDocumentPixels(axis: 'horizontal' | 'vertical'): void {
    this._engine.flipDocumentPixels(axis);
    this._emitChange();
  }

  public rotateDocument180(): void {
    this._engine.rotateDocument180();
    this._emitChange();
  }

  public resizeCanvasDimensions(newWidth: number, newHeight: number): void {
    this._engine.resizeCanvasDimensions(newWidth, newHeight);
    this._emitChange();
  }

  public flattenVisibleLayers(): void {
    this._engine.flattenVisibleLayers();
    this._emitChange();
  }

  public selectAll(): void {
    this._engine.context.selection.setRectSelection(
      { x: 0, y: 0, width: this._engine.context.width, height: this._engine.context.height },
      this._engine.context.width,
      this._engine.context.height
    );
    this._emitChange();
  }

  public selectCenterRegion(): void {
    const w = this._engine.context.width;
    const h = this._engine.context.height;
    this._engine.context.selection.setRectSelection(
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
    this._engine.createDocument(spec);
    this._emitChange();
  }

  public closeDocument(): void {
    this._engine.closeDocument();
    this._emitChange();
  }

  public resetNewDocument(width: number = 1024, height: number = 768, seedStarter: boolean = false): void {
    this._engine.createDocument({
      name: seedStarter ? 'Ilustração Estúdio' : 'Sem Título',
      width,
      height,
      dpi: 300,
      seedStarterArtwork: seedStarter,
    });
    this._emitChange();
  }

  public exportLumenJson(): string {
    return this._engine.exportLumenPackage();
  }

  public importLumenJson(json: string): void {
    this._engine.importLumenPackage(json);
    this._emitChange();
  }

  public importRasterImageRgba(
    width: number,
    height: number,
    rgbaBytes: Uint8Array | Uint8ClampedArray,
    documentName: string = 'Imagem Importada'
  ): void {
    this._engine.importRasterImageRgba(width, height, rgbaBytes, documentName);
    this._emitChange();
  }

  public renderExportBuffer(options?: ExportRenderOptions): {
    width: number;
    height: number;
    buffer: Uint8ClampedArray;
  } {
    return this._engine.renderExportBuffer(options);
  }

  public validateArchitectureIntegrity(): {
    valid: boolean;
    tileSizePx: number;
    contractVersion: string;
    layerIntegrity: { valid: boolean; reason?: string };
    modulesCount: number;
  } {
    return {
      valid: this._engine.context.layerStack.validateIntegrity().valid,
      tileSizePx: TILE_SIZE,
      contractVersion: BRIDGE_CONTRACT_VERSION,
      layerIntegrity: this._engine.context.layerStack.validateIntegrity(),
      modulesCount: ARCCC_MODULE_CATALOG.length,
    };
  }
}
