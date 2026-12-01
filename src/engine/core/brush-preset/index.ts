/**
 * ARCcC Pillar 1 - Core Level 7: Brush Preset Engine
 * Curated beginner-friendly and pro-grade brush presets with pressure dynamics,
 * stabilizer settings, texture grain, physical material engines, and wet pigment mixing.
 */

import { BezierLutCurve } from '../math';
import { TipShapeId } from '../brush/tip-shape';
import {
  EngineType,
  PencilParams,
  MarkerParams,
  WatercolorParams,
  OilImpastoParams,
  SmudgeParams,
  BlurParams,
} from '../brush/materials';

export type BrushCategory = 'sketch' | 'ink' | 'paint' | 'airbrush' | 'eraser' | 'pixel';

export interface BrushPreset {
  readonly id: string;
  readonly nameKey: string;
  readonly defaultName: string;
  readonly category: BrushCategory;
  readonly engineType?: EngineType; // Physical material engine (Standard, Inker, Pencil, Marker, Watercolor, Oil, Eraser, Smudge, Blur)
  readonly tipShapeId?: TipShapeId; // Matrix geometry (Round, Chisel, Flat, Splatter, Stain, Bristle, Sponge, etc.)
  readonly sizePx: number;          // 1..300
  readonly minSizeRatio: number;    // 0..1 (universal SAI/CSP min size; 0.0 = needle point)
  readonly minOpacityRatio?: number;// 0..1 (universal SAI/CSP min opacity)
  readonly opacity: number;         // 0.0..1.0 (stroke-wide opacity ceiling)
  readonly flow: number;            // 0.0..1.0 (per-dab deposition rate)
  readonly hardness: number;        // 0.0..1.0
  readonly spacingRatio: number;    // 0.04..1.0 (% of diameter)
  readonly stabilizer: number;      // 0.0..0.95 (nominal strength; default 0.20)
  readonly stabilizerEnabled?: boolean; // When false, stabilizer is bypassed (effective stabilizer = 0.0, raw instant 1:1 input)
  readonly roundness: number;       // 0.1..1.0
  readonly angleDeg: number;        // 0..360
  readonly followTrajectory: boolean;
  readonly pressureSize: boolean;
  readonly pressureOpacity: boolean;
  readonly textureId: string;
  readonly textureStrength: number; // 0..1
  readonly wetMix: number;          // 0..1
  readonly isEraser: boolean;
  readonly pressureSizeCurve?: BezierLutCurve;
  readonly pressureFlowCurve?: BezierLutCurve;
  readonly velocitySizeCurve?: BezierLutCurve;
  readonly minVelocitySizeRatio?: number; // 0..1, independent lower size bound for velocity dynamics

  // Secondary advanced dynamics
  readonly velocityToFlow?: number;  // 0.0 .. 1.0 (velocity attenuation of flow for dry oriental brush stroke)
  readonly scatterCount?: number;    // 1 .. 16 (number of scattered particles emitted per step)
  readonly scatterRadius?: number;   // 0.0 .. 2.0 (relative scatter spread radius)

  // Stroke lift & end taper dynamics
  readonly endTaperMode?: 'natural' | 'curved' | 'direct' | 'none'; // 'natural' = PaintTool SAI standard (no straight whip); 'curved' = C1 tangent arremate; 'none' = abrupt cut
  readonly endTaperLength?: number;                                 // 5 .. 100 px (length of curved taper)

  // Material-specific parameter blocks
  readonly pencilParams?: PencilParams;
  readonly markerParams?: MarkerParams;
  readonly watercolorParams?: WatercolorParams;
  readonly oilParams?: OilImpastoParams;
  readonly smudgeParams?: SmudgeParams;
  readonly blurParams?: BlurParams;
}

export const DEFAULT_BRUSH_PRESETS: readonly BrushPreset[] = [
  {
    id: 'g-pen-ink',
    nameKey: 'brush.gPenInk',
    defaultName: 'G-Pen Lineart',
    category: 'ink',
    engineType: 'inker',
    sizePx: 12,
    minSizeRatio: 0.0, // Universal Paint Tool SAI / CSP standard: needle tip down to zero
    minOpacityRatio: 1.0, // Pure opaque Japanese manga ink
    opacity: 1.0,
    flow: 1.0,
    hardness: 0.98,
    spacingRatio: 0.05,
    stabilizer: 0.20,
    stabilizerEnabled: true,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: true,
    pressureOpacity: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: false,
    endTaperMode: 'none',
  },
  {
    id: 'hb-pencil-sketch',
    nameKey: 'brush.hbPencil',
    defaultName: '2B Graphite Pencil',
    category: 'sketch',
    engineType: 'pencil',
    sizePx: 8,
    minSizeRatio: 0.25,
    minOpacityRatio: 0.2,
    opacity: 0.85,
    flow: 0.65,
    hardness: 0.7,
    spacingRatio: 0.1,
    stabilizer: 0.20,
    stabilizerEnabled: true,
    roundness: 0.75,
    angleDeg: 35,
    followTrajectory: true,
    pressureSize: true,
    pressureOpacity: true,
    textureId: 'charcoal-tooth',
    textureStrength: 0.65,
    wetMix: 0,
    isEraser: false,
    endTaperMode: 'none',
    pencilParams: {
      graphiteHardness: 0.5,
      tiltShadingEnabled: true,
    },
  },
  {
    id: 'soft-airbrush',
    nameKey: 'brush.softAirbrush',
    defaultName: 'Soft Studio Airbrush',
    category: 'airbrush',
    engineType: 'standard',
    sizePx: 48,
    minSizeRatio: 0.5,
    minOpacityRatio: 0.05,
    opacity: 0.45,
    flow: 0.35,
    hardness: 0.15,
    spacingRatio: 0.12,
    stabilizer: 0.20,
    stabilizerEnabled: true,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: false,
    pressureOpacity: true,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: false,
    endTaperMode: 'none',
  },
  {
    id: 'oil-impasto',
    nameKey: 'brush.oilImpasto',
    defaultName: 'Flat Oil Bristle',
    category: 'paint',
    engineType: 'oil_impasto',
    sizePx: 28,
    minSizeRatio: 0.55,
    minOpacityRatio: 0.4,
    opacity: 0.92,
    flow: 0.85,
    hardness: 0.78,
    spacingRatio: 0.08,
    stabilizer: 0.20,
    stabilizerEnabled: true,
    roundness: 0.55,
    angleDeg: 20,
    followTrajectory: true,
    pressureSize: true,
    pressureOpacity: true,
    textureId: 'canvas-weave',
    textureStrength: 0.5,
    wetMix: 0.45,
    isEraser: false,
    endTaperMode: 'none',
    oilParams: {
      impastoDepth: 0.65,
      bristleGrooves: 0.55,
      specularBrilliance: 0.45,
      viscosity: 0.7,
      paintDepletion: 0.0,
    },
  },
  {
    id: 'watercolor-wash',
    nameKey: 'brush.watercolorWash',
    defaultName: 'Watercolor Cold-Press',
    category: 'paint',
    engineType: 'watercolor',
    sizePx: 36,
    minSizeRatio: 0.45,
    minOpacityRatio: 0.15,
    opacity: 0.55,
    flow: 0.45,
    hardness: 0.35,
    spacingRatio: 0.12,
    stabilizer: 0.20,
    stabilizerEnabled: true,
    roundness: 0.9,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: true,
    pressureOpacity: true,
    textureId: 'cold-press',
    textureStrength: 0.6,
    wetMix: 0.6,
    isEraser: false,
    endTaperMode: 'none',
    watercolorParams: {
      waterLevel: 0.7,
      pigmentBleed: 0.45,
      fringeIntensity: 0.65,
      granulation: 0.55,
    },
  },
  {
    id: 'copic-marker',
    nameKey: 'brush.copicMarker',
    defaultName: 'Copic Alcohol Marker',
    category: 'paint',
    engineType: 'marker',
    sizePx: 24,
    minSizeRatio: 0.6,
    minOpacityRatio: 0.35,
    opacity: 0.75,
    flow: 0.7,
    hardness: 0.85,
    spacingRatio: 0.08,
    stabilizer: 0.20,
    stabilizerEnabled: true,
    roundness: 0.65,
    angleDeg: 45,
    followTrajectory: false,
    pressureSize: true,
    pressureOpacity: true,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: false,
    endTaperMode: 'none',
    markerParams: {
      solventWetness: 0.4,
      edgeDarkening: 0.5,
    },
  },
  {
    id: 'studio-smudge',
    nameKey: 'brush.studioSmudge',
    defaultName: 'Pigment Smudge Tool',
    category: 'paint',
    engineType: 'smudge',
    sizePx: 32,
    minSizeRatio: 0.5,
    minOpacityRatio: 0.2,
    opacity: 0.8,
    flow: 0.8,
    hardness: 0.4,
    spacingRatio: 0.08,
    stabilizer: 0.20,
    stabilizerEnabled: true,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: true,
    pressureOpacity: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: false,
    endTaperMode: 'none',
    smudgeParams: {
      mixRatio: 0.7,
      colorPickup: 0.75,
      smudgeStretch: 0.6,
    },
  },
  {
    id: 'soft-blur',
    nameKey: 'brush.softBlur',
    defaultName: 'Optical Soft Blur',
    category: 'paint',
    engineType: 'blur',
    sizePx: 36,
    minSizeRatio: 0.5,
    minOpacityRatio: 0.2,
    opacity: 0.85,
    flow: 0.85,
    hardness: 0.25,
    spacingRatio: 0.1,
    stabilizer: 0.20,
    stabilizerEnabled: true,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: true,
    pressureOpacity: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: false,
    endTaperMode: 'none',
    blurParams: {
      blurRadius: 3,
      blurStrength: 0.75,
    },
  },
  {
    id: 'manga-halftone',
    nameKey: 'brush.mangaHalftone',
    defaultName: 'Screentone Shader',
    category: 'ink',
    engineType: 'standard',
    sizePx: 32,
    minSizeRatio: 0.8,
    minOpacityRatio: 0.5,
    opacity: 0.9,
    flow: 0.9,
    hardness: 0.85,
    spacingRatio: 0.14,
    stabilizer: 0.20,
    stabilizerEnabled: true,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: false,
    pressureOpacity: false,
    textureId: 'halftone-grid',
    textureStrength: 0.85,
    wetMix: 0,
    isEraser: false,
    endTaperMode: 'none',
  },
  {
    id: 'hard-eraser',
    nameKey: 'brush.hardEraser',
    defaultName: 'Hard Vinyl Eraser',
    category: 'eraser',
    engineType: 'eraser',
    sizePx: 24,
    minSizeRatio: 0.5,
    minOpacityRatio: 0.5,
    opacity: 1.0,
    flow: 1.0,
    hardness: 0.9,
    spacingRatio: 0.08,
    stabilizer: 0.20,
    stabilizerEnabled: true,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: true,
    pressureOpacity: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: true,
    endTaperMode: 'none',
  },
  {
    id: 'soft-eraser',
    nameKey: 'brush.softEraser',
    defaultName: 'Kneaded Soft Eraser',
    category: 'eraser',
    engineType: 'eraser',
    sizePx: 40,
    minSizeRatio: 0.6,
    minOpacityRatio: 0.1,
    opacity: 0.5,
    flow: 0.45,
    hardness: 0.2,
    spacingRatio: 0.12,
    stabilizer: 0.20,
    stabilizerEnabled: true,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: false,
    pressureOpacity: true,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: true,
    endTaperMode: 'none',
  },
];

export class BrushPresetEngine {
  private _presets: Map<string, BrushPreset> = new Map();

  constructor() {
    for (const p of DEFAULT_BRUSH_PRESETS) {
      this._presets.set(p.id, {
        ...p,
        pressureSizeCurve: new BezierLutCurve({ x: 0.33, y: 0.33 }, { x: 0.66, y: 0.66 }, true),
        pressureFlowCurve: new BezierLutCurve({ x: 0.33, y: 0.33 }, { x: 0.66, y: 0.66 }, true),
        velocitySizeCurve: new BezierLutCurve({ x: 0.33, y: 0.33 }, { x: 0.66, y: 0.66 }, false),
      });
    }
  }

  public listPresets(): BrushPreset[] {
    return Array.from(this._presets.values());
  }

  public getPreset(id: string): BrushPreset {
    return this._presets.get(id) ?? DEFAULT_BRUSH_PRESETS[0];
  }

  public updatePreset(id: string, patch: Partial<BrushPreset>): BrushPreset {
    const current = this.getPreset(id);
    const updated: BrushPreset = {
      ...current,
      ...patch,
      id: current.id,
    };
    this._presets.set(id, updated);
    return updated;
  }

  public exportPresetJson(id: string): string {
    return JSON.stringify(this.getPreset(id), null, 2);
  }
}
