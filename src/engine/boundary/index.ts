/**
 * ARCcC Pillar 1 - Engine Boundary (Public API Facade & Stateless Orchestrators)
 * Manifesto Section 3:
 * - Single Facade that translates and delegates to stateless orchestrators.
 * - One EngineDocumentContext per document.
 * - Active stroke in progress is rasterized to a scratch grid and composited WYSIWYG with the active layer,
 *   allowing atomic Esc cancellation (zero History/Redo pollution) or atomic commit on pointerUp.
 */

import {
  ColorHSV,
  ColorRGBA,
  ColorSpaceMode,
  ICCProfileId,
  PixelFormat,
  Point2D,
  PointerSample,
  Rect,
  SymmetryMode,
  fnv1aHashBytes,
  unionRect,
} from '../utils';
import { EngineTelemetryCollector, EngineTelemetrySnapshot } from '../infrastructure';
import {
  BUILTIN_TEXTURES,
  BrushEngine,
  BrushPreset,
  BrushPresetEngine,
  ColorEngine,
  HistoryEngine,
  IoEngine,
  LayerMetadata,
  LayerStackEngine,
  LayerStackSnapshot,
  RasterLayerNode,
  SelectionMask,
  SparseTileGrid,
  StabilizerState,
  StrokeEngine,
  PressureCalibration,
  PressureCalibrationSpec,
  BezierLutCurve,
  CurvePresetId,
  TILE_SIZE,
  TileCoord,
  StrokeInkLedger,
  BrushMaterialFactory,
  EngineType,
} from '../core';

export interface ActiveStrokeSession {
  readonly targetLayerUid: number;
  readonly preset: BrushPreset;
  readonly color: ColorRGBA;
  readonly scratchGrid: SparseTileGrid;
  readonly stabilizer: StabilizerState;
  readonly preStrokeSnapshot: LayerStackSnapshot;
  readonly ledger: StrokeInkLedger;
  readonly baseLayerGrid: SparseTileGrid;
  lastEmittedSample: PointerSample | null;
  lastVelocityPxMs: number | null;
  dabsCount: number;
  accumulatedProcessingMs: number;
  accumulatedDamage: Rect | null;
  unrecompositedDamage?: Rect | null;
}

export function isDirectCloneScratchSession(preset: BrushPreset, alphaLock: boolean): boolean {
  if (preset.isEraser || preset.engineType === 'eraser' || alphaLock || preset.wetMix > 0.01) {
    return true;
  }
  const t = preset.engineType;
  return (
    t === 'standard' ||
    t === 'marker' ||
    t === 'watercolor' ||
    t === 'oil_impasto' ||
    t === 'smudge' ||
    t === 'blur'
  );
}

export interface CreateDocumentSpec {
  readonly name?: string;
  readonly width: number;
  readonly height: number;
  readonly dpi?: number;
  readonly paperColor?: ColorRGBA;
  readonly paperVisible?: boolean;
  readonly paperTextureId?: string;
  readonly paperTextureStrength?: number;
  readonly colorSpace?: ColorSpaceMode;
  readonly iccProfile?: ICCProfileId;
  readonly seedStarterArtwork?: boolean;
}

export interface ExportRenderOptions {
  readonly includePaper?: boolean;
  readonly onlyActiveLayer?: boolean;
  readonly scale?: number;
}

export class EngineDocumentContext {
  public documentName: string = 'Ilustração Estúdio';
  public width: number;
  public height: number;
  public dpi: number = 300;
  public hasOpenDocument: boolean = true;
  public readonly pixelFormat: PixelFormat = PixelFormat.RGBA8;
  public colorSpace: ColorSpaceMode = ColorSpaceMode.LINEAR_LIGHT;
  public iccProfile: ICCProfileId = ICCProfileId.SRGB_IEC61966;
  public symmetryMode: SymmetryMode = SymmetryMode.NONE;

  public readonly layerStack: LayerStackEngine;
  public readonly presetEngine: BrushPresetEngine;
  public readonly selection: SelectionMask;
  public readonly history: HistoryEngine;

  public activePresetId: string = 'g-pen-ink';
  public activeColor: ColorRGBA = { r: 30, g: 41, b: 59, a: 255 };
  public secondaryColor: ColorRGBA = { r: 226, g: 109, b: 92, a: 255 };
  public activeHsv: ColorHSV;
  public pressureCalibration: PressureCalibration = new PressureCalibration();

  public activeStroke: ActiveStrokeSession | null = null;
  public compositedBuffer: Uint8ClampedArray;
  public lastDamageRect: Rect | null = null;
  public pendingBlitRect: Rect | null = null;

  constructor(width: number = 1024, height: number = 768) {
    this.width = width;
    this.height = height;
    this.layerStack = new LayerStackEngine();
    this.presetEngine = new BrushPresetEngine();
    this.selection = new SelectionMask();
    this.history = new HistoryEngine(50);
    this.activeHsv = ColorEngine.rgbToHsv(this.activeColor);
    this.compositedBuffer = new Uint8ClampedArray(width * height * 4);
  }
}

export class AladynPaintingEngineFacade {
  private _ctx: EngineDocumentContext;
  private _globalPressureCalibration: PressureCalibration = new PressureCalibration();

  constructor(
    width: number = 1024,
    height: number = 768,
    seedStarterArtwork: boolean = true,
    startWithOpenDocument: boolean = true
  ) {
    this._ctx = new EngineDocumentContext(width, height);
    this._ctx.pressureCalibration = this._globalPressureCalibration;
    if (startWithOpenDocument) {
      this._ctx.hasOpenDocument = true;
      if (seedStarterArtwork) {
        this.seedStarterStudioIllustration();
      }
      this.recompositeFullDocument();
    } else {
      this.closeDocument();
    }
  }

  public get context(): EngineDocumentContext {
    return this._ctx;
  }

  /**
   * Creates and initializes a new document with full studio parameters
   * (dimensions, DPI, paper color, paper texture & strength, color space, ICC profile, starter artwork).
   */
  public createDocument(spec: CreateDocumentSpec): void {
    const w = Math.max(64, Math.min(4096, Math.round(spec.width)));
    const h = Math.max(64, Math.min(4096, Math.round(spec.height)));
    this._ctx = new EngineDocumentContext(w, h);
    this._ctx.pressureCalibration = this._globalPressureCalibration;
    this._ctx.hasOpenDocument = true;
    this._ctx.documentName =
      spec.name && spec.name.trim().length > 0 ? spec.name.trim() : 'Sem Título';
    this._ctx.dpi = Math.max(72, Math.min(1200, Math.round(spec.dpi ?? 300)));

    if (spec.paperColor) {
      this._ctx.layerStack.paperColor = { ...spec.paperColor };
    }
    if (spec.paperVisible !== undefined) {
      this._ctx.layerStack.paperVisible = spec.paperVisible;
    }
    if (spec.paperTextureId !== undefined) {
      this._ctx.layerStack.paperTextureId = spec.paperTextureId;
    }
    if (spec.paperTextureStrength !== undefined) {
      this._ctx.layerStack.paperTextureStrength = Math.max(
        0,
        Math.min(1, spec.paperTextureStrength)
      );
    }
    if (spec.colorSpace) {
      this._ctx.colorSpace = spec.colorSpace;
    }
    if (spec.iccProfile) {
      this._ctx.iccProfile = spec.iccProfile;
    }

    if (spec.seedStarterArtwork) {
      this.seedStarterStudioIllustration();
    }
    this.recompositeFullDocument();
  }

  /**
   * Truly closes the active document in the backend:
   * cancels any active stroke, frees all sparse tiles across layers, clears Undo/Redo history,
   * clears selection mask, zeroes the composited buffer, and marks hasOpenDocument = false.
   */
  public closeDocument(): void {
    this._ctx.activeStroke = null;
    for (const layer of this._ctx.layerStack.layers) {
      layer.grid.clear();
    }
    this._ctx.history.clear();
    this._ctx.selection.clear();
    this._ctx.compositedBuffer.fill(0);
    this._ctx.lastDamageRect = null;
    this._ctx.pendingBlitRect = null;
    this._ctx.hasOpenDocument = false;
    EngineTelemetryCollector.updateTileMemory(0, 0);
  }

  /**
   * Seeds an initial multi-layer studio illustration on the sparse tile grid
   * so artists and reviewers immediately see layers, shading, and sparse tiles in action.
   */
  public seedStarterStudioIllustration(): void {
    if (this._ctx.layerStack.layers.length < 2) {
      this._ctx.layerStack.addLayer('Layer 2');
    }
    const layers = this._ctx.layerStack.layers;
    const colorLayer = layers[0];
    const inkLayer = layers[1];

    const cx = this._ctx.width * 0.5;
    const cy = this._ctx.height * 0.5;

    const airbrush = this._ctx.presetEngine.getPreset('soft-airbrush');
    const watercolor = this._ctx.presetEngine.getPreset('watercolor-wash');
    const gPen = this._ctx.presetEngine.getPreset('g-pen-ink');

    // Paint soft atmospheric sun/orb on Base Colors layer
    this._ctx.layerStack.activeLayerUid = colorLayer.uid;
    const warmCoral: ColorRGBA = { r: 234, g: 112, b: 91, a: 255 };
    const tealAccent: ColorRGBA = { r: 56, g: 148, b: 163, a: 255 };
    const goldHighlight: ColorRGBA = { r: 244, g: 192, b: 95, a: 255 };

    for (let i = 0; i < 24; i++) {
      const angle = (i / 24) * Math.PI * 2;
      const rx = cx + Math.cos(angle) * 95;
      const ry = cy - 20 + Math.sin(angle) * 95;
      BrushEngine.rasterizeDab(
        colorLayer.grid,
        {
          x: rx,
          y: ry,
          radius: 46,
          opacity: 0.25,
          hardness: watercolor.hardness,
          angleRad: angle,
          roundness: 0.9,
          color: warmCoral,
          erase: false,
          textureId: 'cold-press',
          textureStrength: 0.5,
          wetMix: 0,
        },
        this._ctx.width,
        this._ctx.height,
        false
      );
    }

    for (let i = 0; i < 18; i++) {
      const t = i / 17;
      const rx = cx - 140 + t * 280;
      const ry = cy + 65 + Math.sin(t * Math.PI * 2) * 28;
      BrushEngine.rasterizeDab(
        colorLayer.grid,
        {
          x: rx,
          y: ry,
          radius: 38,
          opacity: 0.32,
          hardness: airbrush.hardness,
          angleRad: 0,
          roundness: 1.0,
          color: tealAccent,
          erase: false,
          textureId: 'canvas-weave',
          textureStrength: 0.45,
          wetMix: 0,
        },
        this._ctx.width,
        this._ctx.height,
        false
      );
    }

    BrushEngine.rasterizeDab(
      colorLayer.grid,
      {
        x: cx,
        y: cy - 25,
        radius: 52,
        opacity: 0.45,
        hardness: 0.3,
        angleRad: 0,
        roundness: 1.0,
        color: goldHighlight,
        erase: false,
        textureId: 'cold-press',
        textureStrength: 0.35,
        wetMix: 0,
      },
      this._ctx.width,
      this._ctx.height,
      false
    );

    // Paint crisp botanical/geometric ink lineart on Lineart & Ink layer
    this._ctx.layerStack.activeLayerUid = inkLayer.uid;
    const inkColor: ColorRGBA = { r: 28, g: 35, b: 49, a: 255 };
    const steps = 90;
    for (let i = 0; i <= steps; i++) {
      const t = i / steps;
      const theta = t * Math.PI * 2;
      const r = 105 + Math.sin(theta * 3) * 14;
      const px = cx + Math.cos(theta) * r;
      const py = cy - 20 + Math.sin(theta) * r;
      const pressure = 0.4 + 0.55 * Math.sin(t * Math.PI);
      BrushEngine.rasterizeDab(
        inkLayer.grid,
        {
          x: px,
          y: py,
          radius: Math.max(1.5, (gPen.sizePx * pressure) * 0.45),
          opacity: 0.95,
          hardness: gPen.hardness,
          angleRad: theta,
          roundness: 1.0,
          color: inkColor,
          erase: false,
          textureId: 'none',
          textureStrength: 0,
          wetMix: 0,
        },
        this._ctx.width,
        this._ctx.height,
        false
      );
    }
  }

  public beginStroke(sample: PointerSample): void {
    if (!this._ctx.hasOpenDocument) return;
    const activeLayer = this._ctx.layerStack.getActiveLayer();
    if (!activeLayer.visible || activeLayer.locked || activeLayer.isGroup()) {
      return;
    }

    // Hold Copy-on-Write snapshot inside the active stroke session.
    // We ONLY push it to HistoryEngine on endStroke(), so pressing Esc during a stroke
    // cleanly discards the session without polluting Undo or wiping Redo!
    const preStrokeSnapshot = this._ctx.layerStack.cloneStackCow();

    const t0 = performance.now();
    const preset = this._ctx.presetEngine.getPreset(this._ctx.activePresetId);
    const stabilizer = StrokeEngine.createState();
    const calSample: PointerSample = {
      ...sample,
      pressure: this._ctx.pressureCalibration.apply(sample.pressure),
    };
    const effectiveStabilizer = preset.stabilizerEnabled ? preset.stabilizer : 0.0;
    const smoothed = StrokeEngine.stabilizeSample(stabilizer, calSample, effectiveStabilizer);
    stabilizer.knotHistory = [smoothed];

    // Determine scratch mode and initialize StrokeInkLedger & baseLayerGrid snapshot
    const useDirectCloneScratch = isDirectCloneScratchSession(preset, activeLayer.alphaLock);
    const baseLayerGrid = activeLayer.grid.cloneCow();
    const scratchGrid = useDirectCloneScratch
      ? activeLayer.grid.cloneCow()
      : new SparseTileGrid(this._ctx.pixelFormat);
    const ledger = new StrokeInkLedger();

    const session: ActiveStrokeSession = {
      targetLayerUid: activeLayer.uid,
      preset,
      color: { ...this._ctx.activeColor },
      scratchGrid,
      stabilizer,
      preStrokeSnapshot,
      ledger,
      baseLayerGrid,
      lastEmittedSample: smoothed,
      lastVelocityPxMs: null,
      dabsCount: 0,
      accumulatedProcessingMs: 0,
      accumulatedDamage: null,
      unrecompositedDamage: null,
    };

    this._ctx.activeStroke = session;

    // Trigger material-specific onBeginStroke hook (e.g. smudge carried pigment reset)
    const effectivePaperColor = this._ctx.layerStack.paperVisible ? this._ctx.layerStack.paperColor : undefined;
    const material = BrushMaterialFactory.getEngine(preset.engineType);
    material.onBeginStroke?.(preset, {
      grid: session.scratchGrid,
      canvasWidth: this._ctx.width,
      canvasHeight: this._ctx.height,
      alphaLock: activeLayer.alphaLock,
      selection: this._ctx.selection,
      ledger: session.ledger,
      scratchGrid: session.scratchGrid,
      baseGrid: session.baseLayerGrid,
      paperColor: effectivePaperColor,
    });

    const dabs = BrushEngine.buildDabsForSample(
      smoothed,
      0,
      preset,
      session.color,
      this._ctx.width,
      this._ctx.height,
      this._ctx.symmetryMode
    );

    let stepDamage: Rect | null = null;
    for (const dab of dabs) {
      const dmg = BrushEngine.rasterizeDab(
        session.scratchGrid,
        dab,
        this._ctx.width,
        this._ctx.height,
        activeLayer.alphaLock,
        this._ctx.selection,
        preset,
        session.ledger,
        session.scratchGrid,
        session.baseLayerGrid,
        effectivePaperColor
      );
      stepDamage = unionRect(stepDamage, dmg);
      session.dabsCount++;
    }

    session.accumulatedDamage = unionRect(session.accumulatedDamage, stepDamage);
    session.accumulatedProcessingMs += performance.now() - t0;

    if (stepDamage) {
      this.recompositeRegion(stepDamage, false);
    }
  }

  public moveStroke(sample: PointerSample, deferRecomposite: boolean = false): void {
    const session = this._ctx.activeStroke;
    if (!session) return;

    const activeLayer = this._ctx.layerStack.getLayerByUid(session.targetLayerUid);
    if (!activeLayer) return;

    const t0 = performance.now();
    const calSample: PointerSample = {
      ...sample,
      pressure: this._ctx.pressureCalibration.apply(sample.pressure),
    };
    const effectiveStabilizer = session.preset.stabilizerEnabled ? session.preset.stabilizer : 0.0;
    const smoothed = StrokeEngine.stabilizeSample(
      session.stabilizer,
      calSample,
      effectiveStabilizer
    );

    const lastSample = session.lastEmittedSample;
    const segmentLength = lastSample
      ? Math.hypot(smoothed.x - lastSample.x, smoothed.y - lastSample.y)
      : 0;
    const segmentDurationMs = lastSample
      ? Math.max(1, smoothed.timestampMs - lastSample.timestampMs)
      : 16;
    const velocityPxMs = segmentLength / segmentDurationMs;
    session.lastVelocityPxMs = velocityPxMs;

    const currentSizeFactor = BrushEngine.calculateSizeFactor(
      smoothed.pressure,
      velocityPxMs,
      session.preset,
    );
    const currentRadius = (session.preset.sizePx * currentSizeFactor) * 0.5;

    const spacingRatio = Math.max(0.04, session.preset.spacingRatio);
    const effectiveDiameter = Math.max(0.5, currentRadius * 2.0);
    let stepPx: number;
    if (session.preset.engineType === 'inker') {
      stepPx = Math.max(0.25, effectiveDiameter * spacingRatio);
    } else {
      const LARGE_BRUSH_RADIUS_THRESHOLD = 48.0;
      const MAX_REASONABLE_RADIUS = 250.0;
      const MAX_SPACING_RATIO = 0.35; // overlap >= 65%

      const baseStep = Math.max(0.35, effectiveDiameter * spacingRatio);
      if (currentRadius <= LARGE_BRUSH_RADIUS_THRESHOLD) {
        stepPx = baseStep;
      } else {
        const t = Math.min(1.0, (currentRadius - LARGE_BRUSH_RADIUS_THRESHOLD) / (MAX_REASONABLE_RADIUS - LARGE_BRUSH_RADIUS_THRESHOLD));
        const smoothT = t * t * (3.0 - 2.0 * t);
        const targetRatio = 0.18; // 18% of diameter
        const baseRatio = baseStep / effectiveDiameter;
        const effectiveRatio = Math.min(MAX_SPACING_RATIO, baseRatio + (targetRatio - baseRatio) * smoothT);
        stepPx = Math.max(baseStep, effectiveRatio * effectiveDiameter);
      }
    }

    // Continuous 1-knot lookahead spline is ALWAYS active to guarantee true C^1 tangent continuity and zero angular kinks
    const useLookahead = true;
    const { samples, angles } = StrokeEngine.emitSpacedSamples(
      session.stabilizer,
      session.lastEmittedSample,
      smoothed,
      stepPx,
      useLookahead
    );

    if (samples.length === 0) return;

    // Rigid Dab Cap (LargeBrushOptimizer::getMaxDabsPerSegment):
    // Prevents mouse flick spikes or delayed input events from bursting 80+ giant dabs at once
    const maxDabs = currentRadius >= 250 ? 32 : (currentRadius >= 100 ? 64 : 128);
    let effectiveSamples = samples;
    let effectiveAngles = angles;
    if (samples.length > maxDabs) {
      const stride = samples.length / maxDabs;
      effectiveSamples = [];
      effectiveAngles = [];
      for (let k = 0; k < maxDabs; k++) {
        const idx = Math.min(samples.length - 1, Math.floor(k * stride));
        effectiveSamples.push(samples[idx]);
        effectiveAngles.push(angles[idx]);
      }
    }

    const effectivePaperColor = this._ctx.layerStack.paperVisible ? this._ctx.layerStack.paperColor : undefined;
    let stepDamage: Rect | null = null;
    for (let i = 0; i < effectiveSamples.length; i++) {
      const dabs = BrushEngine.buildDabsForSample(
        effectiveSamples[i],
        effectiveAngles[i],
        session.preset,
        session.color,
        this._ctx.width,
        this._ctx.height,
        this._ctx.symmetryMode,
        velocityPxMs
      );
      for (const dab of dabs) {
        const dmg = BrushEngine.rasterizeDab(
          session.scratchGrid,
          dab,
          this._ctx.width,
          this._ctx.height,
          activeLayer.alphaLock,
          this._ctx.selection,
          session.preset,
          session.ledger,
          session.scratchGrid,
          session.baseLayerGrid,
          effectivePaperColor
        );
        stepDamage = unionRect(stepDamage, dmg);
        session.dabsCount++;
      }
      session.lastEmittedSample = effectiveSamples[i];
    }

    if (stepDamage) {
      session.accumulatedDamage = unionRect(session.accumulatedDamage, stepDamage);
      session.accumulatedProcessingMs += performance.now() - t0;
    }

    if (!deferRecomposite) {
      // Union only accumulated deferred damage from earlier coalesced events in this active stroke
      // without contaminating with viewport-level pendingBlitRect (eliminating full-canvas poisoning)!
      const dirtyToRecomposite = unionRect(session.unrecompositedDamage ?? null, stepDamage);
      session.unrecompositedDamage = null;
      if (dirtyToRecomposite) {
        this.recompositeRegion(dirtyToRecomposite, false);
      }
    } else if (stepDamage) {
      session.unrecompositedDamage = unionRect(session.unrecompositedDamage ?? null, stepDamage);
    }
  }

  public flushPendingRecomposite(): void {
    const session = this._ctx.activeStroke;
    if (session && session.unrecompositedDamage) {
      const dirty = session.unrecompositedDamage;
      session.unrecompositedDamage = null;
      this.recompositeRegion(dirty, false);
    }
  }

  /**
   * Advances the stabilized tip towards the stationary pen during a stroke pause.
   * Called by the CanvasViewport RAF loop to eliminate event-driven freeze.
   */
  public tickStrokeCatchup(currentTimeMs: number): boolean {
    const session = this._ctx.activeStroke;
    if (!session) return false;
    const effectiveStabilizer = session.preset.stabilizerEnabled ? session.preset.stabilizer : 0.0;
    if (effectiveStabilizer <= 0.01) return false;

    const activeLayer = this._ctx.layerStack.getLayerByUid(session.targetLayerUid);
    if (!activeLayer) return false;

    const rawHistory = session.stabilizer.rawHistory;
    if (rawHistory.length === 0) return false;
    const lastRaw = rawHistory[rawHistory.length - 1];
    const smoothed = session.stabilizer.smoothedSample;
    if (!smoothed) return false;

    const dist = Math.hypot(lastRaw.x - smoothed.x, lastRaw.y - smoothed.y);
    if (dist < 0.4) return false;

    const t0 = performance.now();
    const nextSmoothed = StrokeEngine.catchupSample(
      session.stabilizer,
      lastRaw,
      currentTimeMs,
      effectiveStabilizer
    );

    const spacingRatio = Math.max(0.04, session.preset.spacingRatio);
    const catchupSizeFactor = BrushEngine.calculateSizeFactor(
      nextSmoothed.pressure,
      session.lastVelocityPxMs ?? undefined,
      session.preset,
    );
    const catchupDiameter = Math.max(0.5, session.preset.sizePx * catchupSizeFactor);
    let stepPx: number;
    if (session.preset.engineType === 'inker') {
      stepPx = Math.max(0.75, catchupDiameter * spacingRatio);
    } else {
      stepPx = Math.max(0.40, catchupDiameter * spacingRatio);
    }

    const { samples, angles } = StrokeEngine.emitSpacedSamples(
      session.stabilizer,
      session.lastEmittedSample,
      nextSmoothed,
      stepPx,
      true
    );

    if (samples.length === 0) return false;

    const effectivePaperColor = this._ctx.layerStack.paperVisible ? this._ctx.layerStack.paperColor : undefined;
    let stepDamage: Rect | null = null;
    for (let i = 0; i < samples.length; i++) {
      const dabs = BrushEngine.buildDabsForSample(
        samples[i],
        angles[i],
        session.preset,
        session.color,
        this._ctx.width,
        this._ctx.height,
        this._ctx.symmetryMode,
        session.lastVelocityPxMs ?? undefined
      );
      for (const dab of dabs) {
        const dmg = BrushEngine.rasterizeDab(
          session.scratchGrid,
          dab,
          this._ctx.width,
          this._ctx.height,
          activeLayer.alphaLock,
          this._ctx.selection,
          session.preset,
          session.ledger,
          session.scratchGrid,
          session.baseLayerGrid,
          effectivePaperColor
        );
        stepDamage = unionRect(stepDamage, dmg);
        session.dabsCount++;
      }
      session.lastEmittedSample = samples[i];
    }

    session.accumulatedDamage = unionRect(session.accumulatedDamage, stepDamage);
    session.accumulatedProcessingMs += performance.now() - t0;

    if (stepDamage) {
      this.recompositeRegion(stepDamage, false);
      return true;
    }
    return false;
  }

  /**
   * Returns current stabilized deposit point of the active stroke,
   * or null if no stroke is active or stabilization is disabled.
   */
  public getActiveStrokeTipPos(): Point2D | null {
    const session = this._ctx.activeStroke;
    if (!session || !session.stabilizer.smoothedSample) return null;
    const effectiveStabilizer = session.preset.stabilizerEnabled ? session.preset.stabilizer : 0.0;
    if (effectiveStabilizer <= 0.01) return null;
    return {
      x: session.stabilizer.smoothedSample.x,
      y: session.stabilizer.smoothedSample.y,
    };
  }

  public endStroke(): void {
    const session = this._ctx.activeStroke;
    if (!session) return;

    const t0 = performance.now();
    const activeLayer = this._ctx.layerStack.getLayerByUid(session.targetLayerUid);
    let liftoffDamage: Rect | null = session.unrecompositedDamage ?? null;
    session.unrecompositedDamage = null;

    if (activeLayer && session.dabsCount > 0) {
      const effectiveStabilizer = session.preset.stabilizerEnabled ? session.preset.stabilizer : 0.0;

      // 1. Flush remaining buffered lookahead segment with adaptive spacing
      const spacingRatio = Math.max(0.04, session.preset.spacingRatio);
      const pLastPressure = session.lastEmittedSample ? session.lastEmittedSample.pressure : 1.0;
      const lastSizeFactor = BrushEngine.calculateSizeFactor(
        pLastPressure,
        session.lastVelocityPxMs ?? undefined,
        session.preset,
      );
      const lastEffSize = Math.max(0.5, session.preset.sizePx * lastSizeFactor);
      const stepPx = session.preset.engineType === 'inker'
        ? Math.max(0.25, lastEffSize * spacingRatio)
        : Math.max(0.35, lastEffSize * spacingRatio);
      const flush = StrokeEngine.flushLookaheadRemaining(session.stabilizer, stepPx);
      if (flush.samples.length > 0) {
        let flushDamage: Rect | null = null;
        for (let i = 0; i < flush.samples.length; i++) {
          const dabs = BrushEngine.buildDabsForSample(
            flush.samples[i],
            flush.angles[i],
            session.preset,
            session.color,
            this._ctx.width,
            this._ctx.height,
            this._ctx.symmetryMode,
            session.lastVelocityPxMs ?? undefined
          );
          const effectivePaperColor = this._ctx.layerStack.paperVisible ? this._ctx.layerStack.paperColor : undefined;
          for (const dab of dabs) {
            const dmg = BrushEngine.rasterizeDab(
              session.scratchGrid,
              dab,
              this._ctx.width,
              this._ctx.height,
              activeLayer.alphaLock,
              this._ctx.selection,
              session.preset,
              session.ledger,
              session.scratchGrid,
              session.baseLayerGrid,
              effectivePaperColor
            );
            flushDamage = unionRect(flushDamage, dmg);
            session.dabsCount++;
          }
          session.lastEmittedSample = flush.samples[i];
        }
        session.accumulatedDamage = unionRect(session.accumulatedDamage, flushDamage);
        liftoffDamage = unionRect(liftoffDamage, flushDamage);
      }

      // 2. Natural Subpixel Needle Micro-Taper on Pen/Mouse Liftoff
      // Emits a smooth Hermite decaying feathering along the exit tangent decaying pressure & radius to true subpixel zero (<= 0.25px).
      // Eliminates blunt / squared cutoff completely!
      if (session.lastEmittedSample && session.lastEmittedSample.pressure > 0.02) {
        const pLast = session.lastEmittedSample;
        const knots = session.stabilizer.knotHistory;
        let exitAngle = 0;
        if (knots.length >= 2) {
          const kPrev = knots[knots.length - 2];
          exitAngle = Math.atan2(pLast.y - kPrev.y, pLast.x - kPrev.x);
        }
        const currentRadius = session.preset.sizePx * 0.5;
        // Natural taper length scaled with brush size (8px minimum, up to 45px for large brushes)
        const microDist = Math.max(8.0, Math.min(45.0, currentRadius * 0.45));
        const numMicroSteps = Math.max(6, Math.min(16, Math.ceil(microDist / 3.0)));
        const microStepPx = microDist / numMicroSteps;
        let microDamage: Rect | null = null;
        let curX = pLast.x;
        let curY = pLast.y;
        const startP = pLast.pressure;

        for (let i = 1; i <= numMicroSteps; i++) {
          const t = i / numMicroSteps;
          curX += microStepPx * Math.cos(exitAngle);
          curY += microStepPx * Math.sin(exitAngle);
          // Quadratic decay factor
          const decayFactor = Math.pow(1.0 - t, 2.0);
          const decP = startP * decayFactor;

          const microSample: PointerSample = {
            x: curX,
            y: curY,
            pressure: Math.max(0.005, decP),
            tiltX: pLast.tiltX,
            tiltY: pLast.tiltY,
            timestampMs: pLast.timestampMs + i * 2,
          };

          const dabs = BrushEngine.buildDabsForSample(
            microSample,
            exitAngle,
            session.preset,
            session.color,
            this._ctx.width,
            this._ctx.height,
            this._ctx.symmetryMode,
            session.lastVelocityPxMs ?? undefined
          );
          const effectivePaperColor = this._ctx.layerStack.paperVisible ? this._ctx.layerStack.paperColor : undefined;
          for (const rawDab of dabs) {
            const dab = {
              ...rawDab,
              // Taper radius continuously down to subpixel needle tip <= 0.25px
              radius: Math.max(0.25, rawDab.radius * decayFactor),
              opacity: rawDab.opacity * (1.0 - t),
            };
            const dmg = BrushEngine.rasterizeDab(
              session.scratchGrid,
              dab,
              this._ctx.width,
              this._ctx.height,
              activeLayer.alphaLock,
              this._ctx.selection,
              session.preset,
              session.ledger,
              session.scratchGrid,
              session.baseLayerGrid,
              effectivePaperColor
            );
            microDamage = unionRect(microDamage, dmg);
            session.dabsCount++;
          }
        }
        session.accumulatedDamage = unionRect(session.accumulatedDamage, microDamage);
        liftoffDamage = unionRect(liftoffDamage, microDamage);
      }

      // 3. Drain remaining stabilizer lag according to endTaperMode (if explicitly enabled)
      const taperMode = session.preset.endTaperMode ?? 'none';
      if (taperMode !== 'none' && effectiveStabilizer > 0.05) {
        const stepPx = session.preset.engineType === 'inker'
          ? 0.35
          : Math.max(0.35, session.preset.sizePx * session.preset.spacingRatio);
        const drainSamples = StrokeEngine.drainStabilizer(
          session.stabilizer,
          stepPx,
          taperMode,
          session.preset.endTaperLength
        );
        if (drainSamples.length > 0) {
          let drainDamage: Rect | null = null;
          for (let i = 0; i < drainSamples.length; i++) {
            const dabs = BrushEngine.buildDabsForSample(
              drainSamples[i],
              0,
              session.preset,
              session.color,
              this._ctx.width,
              this._ctx.height,
              this._ctx.symmetryMode,
              session.lastVelocityPxMs ?? undefined
            );
            const effectivePaperColor = this._ctx.layerStack.paperVisible ? this._ctx.layerStack.paperColor : undefined;
            for (const dab of dabs) {
              const dmg = BrushEngine.rasterizeDab(
                session.scratchGrid,
                dab,
                this._ctx.width,
                this._ctx.height,
                activeLayer.alphaLock,
                this._ctx.selection,
                session.preset,
                session.ledger,
                session.scratchGrid,
                session.baseLayerGrid,
                effectivePaperColor
              );
              drainDamage = unionRect(drainDamage, dmg);
              session.dabsCount++;
            }
          }
          if (drainDamage) {
            session.accumulatedDamage = unionRect(session.accumulatedDamage, drainDamage);
            liftoffDamage = unionRect(liftoffDamage, drainDamage);
          }
        }
      }

      // Commit pre-stroke snapshot to HistoryEngine only when the stroke is finalized
      this._ctx.history.pushSnapshot(
        `Stroke (${session.preset.defaultName})`,
        session.preStrokeSnapshot
      );

      // Notify material engine of stroke completion and clear transient StrokeInkLedger
      const material = BrushMaterialFactory.getEngine(session.preset.engineType);
      material.onEndStroke?.(session.preset, {
        grid: session.scratchGrid,
        canvasWidth: this._ctx.width,
        canvasHeight: this._ctx.height,
        alphaLock: activeLayer.alphaLock,
        selection: this._ctx.selection,
        ledger: session.ledger,
        scratchGrid: session.scratchGrid,
        baseGrid: session.baseLayerGrid,
      });
      session.ledger.clear();

      const useDirectCloneScratch = isDirectCloneScratchSession(session.preset, activeLayer.alphaLock);

      if (useDirectCloneScratch) {
        session.scratchGrid.pruneEmptyTiles();
        activeLayer.grid = session.scratchGrid;
      } else {
        // Merge scratchGrid onto activeLayer.grid with zero-copy COW fast-path for new tiles
        for (const [, sTile] of session.scratchGrid.entries()) {
          const existingTargetTile = activeLayer.grid.getTile(sTile.tx, sTile.ty);
          if (!existingTargetTile) {
            activeLayer.grid.setTileDirect(sTile.tx, sTile.ty, sTile.view());
            continue;
          }
          const dTileBytes = activeLayer.grid.getOrCreateMutableTile(sTile.tx, sTile.ty);
          const sBytes = sTile.view();
          for (let i = 0; i < sBytes.length; i += 4) {
            const sA = sBytes[i + 3];
            if (sA === 0) continue;
            if (sA === 255) {
              dTileBytes[i] = sBytes[i];
              dTileBytes[i + 1] = sBytes[i + 1];
              dTileBytes[i + 2] = sBytes[i + 2];
              dTileBytes[i + 3] = 255;
              continue;
            }
            const sAf = sA / 255.0;
            const dAf = dTileBytes[i + 3] / 255.0;
            const outA = sAf + dAf * (1.0 - sAf);
            if (outA > 0.0001) {
              const invOutA = 1.0 / outA;
              dTileBytes[i] = Math.round((sBytes[i] * sAf + dTileBytes[i] * dAf * (1.0 - sAf)) * invOutA);
              dTileBytes[i + 1] = Math.round((sBytes[i + 1] * sAf + dTileBytes[i + 1] * dAf * (1.0 - sAf)) * invOutA);
              dTileBytes[i + 2] = Math.round((sBytes[i + 2] * sAf + dTileBytes[i + 2] * dAf * (1.0 - sAf)) * invOutA);
              dTileBytes[i + 3] = Math.round(outA * 255);
            }
          }
        }
      }
    }

    const totalStrokeProcessingMs = Math.max(0, session.accumulatedProcessingMs + (performance.now() - t0));
    const dmg = session.accumulatedDamage;
    this._ctx.lastDamageRect = dmg;
    this._ctx.activeStroke = null;

    EngineTelemetryCollector.recordStroke(session.dabsCount, totalStrokeProcessingMs);
    if (liftoffDamage) {
      this.recompositeRegion(liftoffDamage, true);
    }
  }

  /**
   * Manifesto Section 8: Cancels the stroke in progress (Esc key) atomically
   * without touching the active layer or polluting Undo/Redo stacks!
   */
  public cancelStroke(): void {
    const session = this._ctx.activeStroke;
    if (!session) return;
    const dmg = session.accumulatedDamage;
    this._ctx.activeStroke = null;
    this._ctx.layerStack.restoreStackCow(session.preStrokeSnapshot);
    this.recompositeRegion(dmg, true);
  }

  public executeFloodFill(x: number, y: number, tolerance: number = 28): void {
    if (!this._ctx.hasOpenDocument) return;
    const activeLayer = this._ctx.layerStack.getActiveLayer();
    if (!activeLayer.visible || activeLayer.locked) return;
    this._ctx.history.pushSnapshot('Flood Fill', this._ctx.layerStack.cloneStackCow());
    const dmg = BrushEngine.floodFill(
      activeLayer.grid,
      x,
      y,
      this._ctx.activeColor,
      tolerance,
      this._ctx.width,
      this._ctx.height,
      activeLayer.alphaLock,
      this._ctx.selection
    );
    this._ctx.lastDamageRect = dmg;
    this.recompositeRegion(dmg, true);
  }

  public sampleEyedropperColor(x: number, y: number): ColorRGBA {
    if (!this._ctx.hasOpenDocument) {
      return { r: 255, g: 255, b: 255, a: 255 };
    }
    const ix = Math.max(0, Math.min(this._ctx.width - 1, Math.floor(x)));
    const iy = Math.max(0, Math.min(this._ctx.height - 1, Math.floor(y)));
    const off = (iy * this._ctx.width + ix) * 4;
    const color: ColorRGBA = {
      r: this._ctx.compositedBuffer[off],
      g: this._ctx.compositedBuffer[off + 1],
      b: this._ctx.compositedBuffer[off + 2],
      a: 255,
    };
    this._ctx.activeColor = color;
    return color;
  }

  public recompositeRegion(dirtyRect: Rect | null, computeHash: boolean = true): void {
    const t0 = performance.now();
    // Snap dirty damage rect to 128x128 sparse tile boundaries to ensure integer tile compositing and eliminate fractional seam tears
    const snappedDirtyRect = dirtyRect
      ? {
          x: Math.max(0, Math.floor(dirtyRect.x / 128) * 128),
          y: Math.max(0, Math.floor(dirtyRect.y / 128) * 128),
          width:
            Math.min(this._ctx.width, Math.ceil((dirtyRect.x + dirtyRect.width) / 128) * 128) -
            Math.max(0, Math.floor(dirtyRect.x / 128) * 128),
          height:
            Math.min(this._ctx.height, Math.ceil((dirtyRect.y + dirtyRect.height) / 128) * 128) -
            Math.max(0, Math.floor(dirtyRect.y / 128) * 128),
        }
      : null;

    this._ctx.lastDamageRect = snappedDirtyRect;
    this._ctx.pendingBlitRect = unionRect(
      this._ctx.pendingBlitRect,
      snappedDirtyRect ?? { x: 0, y: 0, width: this._ctx.width, height: this._ctx.height }
    );
    const session = this._ctx.activeStroke;
    const targetLayer = session ? this._ctx.layerStack.getLayerByUid(session.targetLayerUid) : null;
    const useDirectCloneScratch =
      session && isDirectCloneScratchSession(session.preset, !!targetLayer?.alphaLock);

    const layersForDisplay =
      session && useDirectCloneScratch
        ? this._ctx.layerStack.layers.map((l) => {
            if (l.uid === session.targetLayerUid) {
              const proxy = new RasterLayerNode(l.uid, l.name, l.grid.format, session.scratchGrid);
              proxy.visible = l.visible;
              proxy.locked = l.locked;
              proxy.alphaLock = l.alphaLock;
              proxy.clippingMask = l.clippingMask;
              proxy.opacity = l.opacity;
              proxy.blendMode = l.blendMode;
              return proxy;
            }
            return l;
          })
        : this._ctx.layerStack.layers;

    LayerStackEngine.compositeLayersToBuffer(
      layersForDisplay,
      session && !useDirectCloneScratch ? session.scratchGrid : null,
      session ? session.targetLayerUid : -1,
      this._ctx.layerStack.paperColor,
      this._ctx.layerStack.paperVisible,
      this._ctx.width,
      this._ctx.height,
      this._ctx.colorSpace,
      this._ctx.compositedBuffer,
      snappedDirtyRect,
      this._ctx.layerStack.paperTextureId,
      this._ctx.layerStack.paperTextureStrength
    );

    const compMs = Math.max(0, performance.now() - t0);
    let totalTiles = 0;
    let totalBytes = 0;
    for (const l of this._ctx.layerStack.layers) {
      totalTiles += l.grid.activeTileCount;
      totalBytes += l.grid.allocatedBytes;
    }

    EngineTelemetryCollector.updateTileMemory(totalTiles, totalBytes);
    if (computeHash) {
      EngineTelemetryCollector.recordCompositing(
        compMs,
        fnv1aHashBytes(this._ctx.compositedBuffer)
      );
    }
  }

  public recompositeFullDocument(): void {
    if (!this._ctx.hasOpenDocument) return;
    this.recompositeRegion(null, true);
  }

  public setPaperTexture(textureId: string, strength: number): void {
    this._ctx.layerStack.paperTextureId = textureId;
    this._ctx.layerStack.paperTextureStrength = Math.max(0, Math.min(1, strength));
    this.recompositeFullDocument();
  }

  public undo(): boolean {
    if (!this._ctx.hasOpenDocument) return false;
    const entry = this._ctx.history.undo(this._ctx.layerStack.cloneStackCow());
    if (!entry) return false;
    this._ctx.layerStack.restoreStackCow(entry.snapshot);
    this.recompositeFullDocument();
    return true;
  }

  public redo(): boolean {
    if (!this._ctx.hasOpenDocument) return false;
    const entry = this._ctx.history.redo(this._ctx.layerStack.cloneStackCow());
    if (!entry) return false;
    this._ctx.layerStack.restoreStackCow(entry.snapshot);
    this.recompositeFullDocument();
    return true;
  }

  public clearActiveLayer(): void {
    if (!this._ctx.hasOpenDocument) return;
    const active = this._ctx.layerStack.getActiveLayer();
    if (!active.visible || active.locked) return;
    this._ctx.history.pushSnapshot('Clear Layer', this._ctx.layerStack.cloneStackCow());
    if (!this._ctx.selection.hasSelection) {
      active.grid.clear();
      this.recompositeFullDocument();
    } else {
      for (const [, tile] of active.grid.entries()) {
        const originX = tile.tx * TILE_SIZE;
        const originY = tile.ty * TILE_SIZE;
        const bytes = active.grid.getOrCreateMutableTile(tile.tx, tile.ty);
        for (let ly = 0; ly < TILE_SIZE; ly++) {
          const py = originY + ly;
          for (let lx = 0; lx < TILE_SIZE; lx++) {
            const px = originX + lx;
            if (this._ctx.selection.isSelected(px, py)) {
              const off = (ly * TILE_SIZE + lx) * 4;
              bytes[off] = 0;
              bytes[off + 1] = 0;
              bytes[off + 2] = 0;
              bytes[off + 3] = 0;
            }
          }
        }
      }
      active.grid.pruneEmptyTiles();
      this.recompositeFullDocument();
    }
  }

  /**
   * Edit Menu: Fills the active layer (or active selection region, respecting alphaLock)
   * with the current primary color.
   */
  public fillActiveLayerOrSelection(): void {
    if (!this._ctx.hasOpenDocument) return;
    const active = this._ctx.layerStack.getActiveLayer();
    if (!active.visible || active.locked) return;
    this._ctx.history.pushSnapshot('Fill Layer', this._ctx.layerStack.cloneStackCow());
    const c = this._ctx.activeColor;
    const sel = this._ctx.selection;

    const r = sel.activeRect && !sel.isInverted
      ? sel.activeRect
      : { x: 0, y: 0, width: this._ctx.width, height: this._ctx.height };

    const x0 = Math.max(0, Math.floor(r.x));
    const y0 = Math.max(0, Math.floor(r.y));
    const x1 = Math.min(this._ctx.width - 1, Math.ceil(r.x + r.width - 1));
    const y1 = Math.min(this._ctx.height - 1, Math.ceil(r.y + r.height - 1));

    for (let py = y0; py <= y1; py++) {
      for (let px = x0; px <= x1; px++) {
        if (!sel.isSelected(px, py)) continue;
        if (active.alphaLock) {
          const existing = active.grid.readPixel(px, py);
          if (existing.a === 0) continue;
          active.grid.writePixel(px, py, { r: c.r, g: c.g, b: c.b, a: existing.a });
        } else {
          active.grid.writePixel(px, py, { r: c.r, g: c.g, b: c.b, a: c.a });
        }
      }
    }
    this.recompositeRegion({ x: x0, y: y0, width: x1 - x0 + 1, height: y1 - y0 + 1 }, true);
  }

  /**
   * Edit Menu: Inverts RGB channels (255 - R, 255 - G, 255 - B) of non-transparent pixels
   * on the active layer (confined to the active selection if present).
   */
  public invertActiveLayerColors(): void {
    if (!this._ctx.hasOpenDocument) return;
    const active = this._ctx.layerStack.getActiveLayer();
    if (!active.visible || active.locked) return;
    this._ctx.history.pushSnapshot('Invert Colors', this._ctx.layerStack.cloneStackCow());
    const sel = this._ctx.selection;

    for (const [, tile] of active.grid.entries()) {
      const originX = tile.tx * TILE_SIZE;
      const originY = tile.ty * TILE_SIZE;
      const bytes = active.grid.getOrCreateMutableTile(tile.tx, tile.ty);
      for (let ly = 0; ly < TILE_SIZE; ly++) {
        const py = originY + ly;
        for (let lx = 0; lx < TILE_SIZE; lx++) {
          const px = originX + lx;
          if (!sel.isSelected(px, py)) continue;
          const off = (ly * TILE_SIZE + lx) * 4;
          if (bytes[off + 3] > 0) {
            bytes[off] = 255 - bytes[off];
            bytes[off + 1] = 255 - bytes[off + 1];
            bytes[off + 2] = 255 - bytes[off + 2];
          }
        }
      }
    }
    this.recompositeFullDocument();
  }

  /**
   * Image Menu: Flips all layers in the document horizontally (or vertically) at the pixel level.
   */
  public flipDocumentPixels(axis: 'horizontal' | 'vertical'): void {
    if (!this._ctx.hasOpenDocument) return;
    this._ctx.history.pushSnapshot(
      axis === 'horizontal' ? 'Flip Canvas Horizontal' : 'Flip Canvas Vertical',
      this._ctx.layerStack.cloneStackCow()
    );
    const w = this._ctx.width;
    const h = this._ctx.height;

    for (const layer of this._ctx.layerStack.layers) {
      if (layer.grid.activeTileCount === 0) continue;
      const nextGrid = new SparseTileGrid(layer.grid.format);
      for (const [, tile] of layer.grid.entries()) {
        const originX = tile.tx * TILE_SIZE;
        const originY = tile.ty * TILE_SIZE;
        const bytes = tile.view();
        for (let ly = 0; ly < TILE_SIZE; ly++) {
          const py = originY + ly;
          if (py >= h) continue;
          for (let lx = 0; lx < TILE_SIZE; lx++) {
            const px = originX + lx;
            if (px >= w) continue;
            const off = (ly * TILE_SIZE + lx) * 4;
            const a = bytes[off + 3];
            if (a === 0) continue;
            const tx = axis === 'horizontal' ? w - 1 - px : px;
            const ty = axis === 'vertical' ? h - 1 - py : py;
            nextGrid.writePixel(tx, ty, {
              r: bytes[off],
              g: bytes[off + 1],
              b: bytes[off + 2],
              a,
            });
          }
        }
      }
      layer.grid = nextGrid;
    }
    this.recompositeFullDocument();
  }

  /**
   * Image Menu: Rotates all layers in the document 180 degrees at the pixel level.
   */
  public rotateDocument180(): void {
    if (!this._ctx.hasOpenDocument) return;
    this._ctx.history.pushSnapshot('Rotate Canvas 180°', this._ctx.layerStack.cloneStackCow());
    const w = this._ctx.width;
    const h = this._ctx.height;

    for (const layer of this._ctx.layerStack.layers) {
      if (layer.grid.activeTileCount === 0) continue;
      const nextGrid = new SparseTileGrid(layer.grid.format);
      for (const [, tile] of layer.grid.entries()) {
        const originX = tile.tx * TILE_SIZE;
        const originY = tile.ty * TILE_SIZE;
        const bytes = tile.view();
        for (let ly = 0; ly < TILE_SIZE; ly++) {
          const py = originY + ly;
          if (py >= h) continue;
          for (let lx = 0; lx < TILE_SIZE; lx++) {
            const px = originX + lx;
            if (px >= w) continue;
            const off = (ly * TILE_SIZE + lx) * 4;
            const a = bytes[off + 3];
            if (a === 0) continue;
            nextGrid.writePixel(w - 1 - px, h - 1 - py, {
              r: bytes[off],
              g: bytes[off + 1],
              b: bytes[off + 2],
              a,
            });
          }
        }
      }
      layer.grid = nextGrid;
    }
    this.recompositeFullDocument();
  }

  /**
   * Image Menu: Resizes the canvas bounds while preserving existing layer pixels within the new dimensions.
   */
  public resizeCanvasDimensions(newWidth: number, newHeight: number): void {
    if (!this._ctx.hasOpenDocument) return;
    const w = Math.max(128, Math.min(4096, Math.round(newWidth)));
    const h = Math.max(128, Math.min(4096, Math.round(newHeight)));
    if (w === this._ctx.width && h === this._ctx.height) return;

    this._ctx.width = w;
    this._ctx.height = h;
    this._ctx.compositedBuffer = new Uint8ClampedArray(w * h * 4);
    this._ctx.selection.clear();

    for (const layer of this._ctx.layerStack.layers) {
      for (const [, tile] of layer.grid.entries()) {
        const originX = tile.tx * TILE_SIZE;
        const originY = tile.ty * TILE_SIZE;
        if (originX >= w || originY >= h) {
          const bytes = layer.grid.getOrCreateMutableTile(tile.tx, tile.ty);
          bytes.fill(0);
          continue;
        }
        if (originX + TILE_SIZE > w || originY + TILE_SIZE > h) {
          const bytes = layer.grid.getOrCreateMutableTile(tile.tx, tile.ty);
          for (let ly = 0; ly < TILE_SIZE; ly++) {
            for (let lx = 0; lx < TILE_SIZE; lx++) {
              if (originX + lx >= w || originY + ly >= h) {
                const off = (ly * TILE_SIZE + lx) * 4;
                bytes[off] = 0;
                bytes[off + 1] = 0;
                bytes[off + 2] = 0;
                bytes[off + 3] = 0;
              }
            }
          }
        }
      }
      layer.grid.pruneEmptyTiles();
    }
    this._ctx.history.clear();
    this.recompositeFullDocument();
  }

  /**
   * Layer Menu: Flattens all visible layers into a single base layer.
   */
  public flattenVisibleLayers(): void {
    if (!this._ctx.hasOpenDocument) return;
    if (this._ctx.layerStack.layers.length <= 1) return;
    this._ctx.history.pushSnapshot('Flatten Image', this._ctx.layerStack.cloneStackCow());

    const w = this._ctx.width;
    const h = this._ctx.height;
    const flatBuf = new Uint8ClampedArray(w * h * 4);
    LayerStackEngine.compositeLayersToBuffer(
      this._ctx.layerStack.layers,
      null,
      -1,
      this._ctx.layerStack.paperColor,
      false,
      w,
      h,
      this._ctx.colorSpace,
      flatBuf,
      null,
      this._ctx.layerStack.paperTextureId,
      this._ctx.layerStack.paperTextureStrength
    );

    const flatLayer = new RasterLayerNode(1, 'Flattened Illustration', this._ctx.pixelFormat);
    for (let py = 0; py < h; py++) {
      for (let px = 0; px < w; px++) {
        const off = (py * w + px) * 4;
        const a = flatBuf[off + 3];
        if (a > 0) {
          flatLayer.grid.writePixel(px, py, {
            r: flatBuf[off],
            g: flatBuf[off + 1],
            b: flatBuf[off + 2],
            a,
          });
        }
      }
    }

    this._ctx.layerStack.restoreStackCow({
      layers: [flatLayer],
      activeUid: flatLayer.uid,
      paperColor: this._ctx.layerStack.paperColor,
      paperTextureId: this._ctx.layerStack.paperTextureId,
      paperTextureStrength: this._ctx.layerStack.paperTextureStrength,
    });
    this.recompositeFullDocument();
  }

  public getLayersMetadata(): LayerMetadata[] {
    if (!this._ctx.hasOpenDocument) return [];
    return this._ctx.layerStack.layers.map((l) => l.toMetadata());
  }

  public getAllActiveTiles(): TileCoord[] {
    if (!this._ctx.hasOpenDocument) return [];
    const result: TileCoord[] = [];
    for (const l of this._ctx.layerStack.layers) {
      if (!l.visible) continue;
      for (const tc of l.grid.listTileCoords()) {
        result.push(tc);
      }
    }
    return result;
  }

  public getLastDamageRect(): Rect | null {
    return this._ctx.lastDamageRect;
  }

  public consumePendingDamageRect(): Rect | null {
    const r = this._ctx.pendingBlitRect;
    this._ctx.pendingBlitRect = null;
    return r;
  }

  public getTelemetrySnapshot(): EngineTelemetrySnapshot {
    return EngineTelemetryCollector.snapshot();
  }

  public exportLumenPackage(): string {
    return IoEngine.serializeDocument({
      documentName: this._ctx.documentName,
      dpi: this._ctx.dpi,
      width: this._ctx.width,
      height: this._ctx.height,
      pixelFormat: this._ctx.pixelFormat,
      colorSpace: this._ctx.colorSpace,
      iccProfile: this._ctx.iccProfile,
      paperColor: this._ctx.layerStack.paperColor,
      paperVisible: this._ctx.layerStack.paperVisible,
      paperTextureId: this._ctx.layerStack.paperTextureId,
      paperTextureStrength: this._ctx.layerStack.paperTextureStrength,
      activeLayerUid: this._ctx.layerStack.activeLayerUid,
      layers: this._ctx.layerStack.layers,
    });
  }

  public importLumenPackage(jsonString: string): void {
    const loaded = IoEngine.deserializeDocument(jsonString);
    this._ctx.hasOpenDocument = true;
    this._ctx.documentName = loaded.documentName;
    this._ctx.dpi = loaded.dpi;
    this._ctx.width = loaded.width;
    this._ctx.height = loaded.height;
    this._ctx.colorSpace = loaded.colorSpace;
    this._ctx.iccProfile = loaded.iccProfile;
    this._ctx.compositedBuffer = new Uint8ClampedArray(loaded.width * loaded.height * 4);
    this._ctx.layerStack.restoreStackCow({
      layers: loaded.layers,
      activeUid: loaded.activeLayerUid,
      paperColor: loaded.paperColor,
      paperTextureId: loaded.paperTextureId,
      paperTextureStrength: loaded.paperTextureStrength,
    });
    this._ctx.layerStack.paperVisible = loaded.paperVisible;
    this._ctx.selection.clear();
    this._ctx.history.clear();
    this.recompositeFullDocument();
  }

  /**
   * Unified File -> Open: Imports decoded RGBA8 raster pixels (from a PNG or image file)
   * into a new document's 128x128 SparseTileGrid, with a clean ink layer above it.
   */
  public importRasterImageRgba(
    width: number,
    height: number,
    rgbaBytes: Uint8Array | Uint8ClampedArray,
    documentName: string = 'Imagem Importada'
  ): void {
    const w = Math.max(16, Math.min(4096, Math.round(width)));
    const h = Math.max(16, Math.min(4096, Math.round(height)));
    this._ctx = new EngineDocumentContext(w, h);
    this._ctx.pressureCalibration = this._globalPressureCalibration;
    this._ctx.hasOpenDocument = true;
    this._ctx.documentName = documentName.replace(/\.(png|lumen|jpg|jpeg|webp)$/i, '') || 'Imagem Importada';
    this._ctx.dpi = 300;

    const baseLayer = this._ctx.layerStack.layers[0];
    baseLayer.name = 'Imagem Importada';

    const maxPx = Math.min(w * h, Math.floor(rgbaBytes.length / 4));
    for (let i = 0; i < maxPx; i++) {
      const off = i * 4;
      const a = rgbaBytes[off + 3];
      if (a === 0) continue;
      const px = i % w;
      const py = Math.floor(i / w);
      baseLayer.grid.writePixel(px, py, {
        r: rgbaBytes[off],
        g: rgbaBytes[off + 1],
        b: rgbaBytes[off + 2],
        a,
      });
    }

    this._ctx.history.clear();
    this.recompositeFullDocument();
  }

  /**
   * Renders an RGBA8 buffer tailored to export options (include/exclude Paper Layer 0,
   * export all visible layers vs only active layer, and scale 0.5x / 1x / 2x).
   */
  public renderExportBuffer(options?: ExportRenderOptions): {
    width: number;
    height: number;
    buffer: Uint8ClampedArray;
  } {
    const includePaper = options?.includePaper ?? this._ctx.layerStack.paperVisible;
    const onlyActiveLayer = options?.onlyActiveLayer ?? false;
    const scale = Math.max(0.25, Math.min(4, options?.scale ?? 1));

    const srcW = this._ctx.width;
    const srcH = this._ctx.height;
    const rawBuffer = new Uint8ClampedArray(srcW * srcH * 4);

    const layersToRender = onlyActiveLayer
      ? [this._ctx.layerStack.getActiveLayer()]
      : this._ctx.layerStack.layers;

    LayerStackEngine.compositeLayersToBuffer(
      layersToRender,
      null,
      -1,
      this._ctx.layerStack.paperColor,
      includePaper,
      srcW,
      srcH,
      this._ctx.colorSpace,
      rawBuffer,
      null,
      this._ctx.layerStack.paperTextureId,
      this._ctx.layerStack.paperTextureStrength
    );

    if (Math.abs(scale - 1) < 0.001) {
      return { width: srcW, height: srcH, buffer: rawBuffer };
    }

    const dstW = Math.max(1, Math.round(srcW * scale));
    const dstH = Math.max(1, Math.round(srcH * scale));
    const scaledBuffer = new Uint8ClampedArray(dstW * dstH * 4);

    for (let dy = 0; dy < dstH; dy++) {
      const sy = Math.min(srcH - 1, Math.floor(dy / scale));
      for (let dx = 0; dx < dstW; dx++) {
        const sx = Math.min(srcW - 1, Math.floor(dx / scale));
        const sOff = (sy * srcW + sx) * 4;
        const dOff = (dy * dstW + dx) * 4;
        scaledBuffer[dOff] = rawBuffer[sOff];
        scaledBuffer[dOff + 1] = rawBuffer[sOff + 1];
        scaledBuffer[dOff + 2] = rawBuffer[sOff + 2];
        scaledBuffer[dOff + 3] = rawBuffer[sOff + 3];
      }
    }

    return { width: dstW, height: dstH, buffer: scaledBuffer };
  }

  public getPressureCalibration(): PressureCalibrationSpec {
    return this._globalPressureCalibration.toSpec();
  }

  public setPressureCalibration(floor: number, ceiling: number, gamma: number): void {
    this._globalPressureCalibration = new PressureCalibration(floor, ceiling, gamma);
    if (this._ctx) {
      this._ctx.pressureCalibration = this._globalPressureCalibration;
    }
  }

  public static getBuiltinTextures() {
    return BUILTIN_TEXTURES;
  }

  public static getColorEngine() {
    return ColorEngine;
  }
}
