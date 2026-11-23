/**
 * ARCcC Pillar 1 - Core Level 7: Brush Preset Engine
 * Curated beginner-friendly and pro-grade brush presets with pressure dynamics,
 * stabilizer settings, texture grain, and wet pigment mixing.
 */

export type BrushCategory = 'sketch' | 'ink' | 'paint' | 'airbrush' | 'eraser' | 'pixel';

export interface BrushPreset {
  readonly id: string;
  readonly nameKey: string;
  readonly defaultName: string;
  readonly category: BrushCategory;
  readonly sizePx: number;          // 1..300
  readonly minSizeRatio: number;    // 0..1 (pressure sensitivity for size)
  readonly opacity: number;         // 0.01..1.0
  readonly flow: number;            // 0.05..1.0
  readonly hardness: number;        // 0.0..1.0
  readonly spacingRatio: number;    // 0.04..1.0 (% of diameter)
  readonly stabilizer: number;      // 0.0..0.95
  readonly roundness: number;       // 0.1..1.0
  readonly angleDeg: number;        // 0..360
  readonly followTrajectory: boolean;
  readonly pressureSize: boolean;
  readonly pressureOpacity: boolean;
  readonly textureId: string;
  readonly textureStrength: number; // 0..1
  readonly wetMix: number;          // 0..1
  readonly isEraser: boolean;
}

export const DEFAULT_BRUSH_PRESETS: readonly BrushPreset[] = [
  {
    id: 'g-pen-ink',
    nameKey: 'brush.gPenInk',
    defaultName: 'G-Pen Lineart',
    category: 'ink',
    sizePx: 12,
    minSizeRatio: 0.25,
    opacity: 1.0,
    flow: 1.0,
    hardness: 0.92,
    spacingRatio: 0.08,
    stabilizer: 0.45,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: true,
    pressureOpacity: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: false,
  },
  {
    id: 'hb-pencil-sketch',
    nameKey: 'brush.hbPencil',
    defaultName: '2B Graphite Pencil',
    category: 'sketch',
    sizePx: 8,
    minSizeRatio: 0.5,
    opacity: 0.85,
    flow: 0.65,
    hardness: 0.7,
    spacingRatio: 0.1,
    stabilizer: 0.2,
    roundness: 0.75,
    angleDeg: 35,
    followTrajectory: true,
    pressureSize: true,
    pressureOpacity: true,
    textureId: 'charcoal-tooth',
    textureStrength: 0.65,
    wetMix: 0,
    isEraser: false,
  },
  {
    id: 'soft-airbrush',
    nameKey: 'brush.softAirbrush',
    defaultName: 'Soft Studio Airbrush',
    category: 'airbrush',
    sizePx: 48,
    minSizeRatio: 0.6,
    opacity: 0.45,
    flow: 0.35,
    hardness: 0.15,
    spacingRatio: 0.12,
    stabilizer: 0.15,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: false,
    pressureOpacity: true,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: false,
  },
  {
    id: 'oil-impasto',
    nameKey: 'brush.oilImpasto',
    defaultName: 'Flat Oil Bristle',
    category: 'paint',
    sizePx: 28,
    minSizeRatio: 0.7,
    opacity: 0.92,
    flow: 0.85,
    hardness: 0.78,
    spacingRatio: 0.09,
    stabilizer: 0.25,
    roundness: 0.55,
    angleDeg: 20,
    followTrajectory: true,
    pressureSize: true,
    pressureOpacity: true,
    textureId: 'canvas-weave',
    textureStrength: 0.5,
    wetMix: 0.45,
    isEraser: false,
  },
  {
    id: 'watercolor-wash',
    nameKey: 'brush.watercolorWash',
    defaultName: 'Watercolor Cold-Press',
    category: 'paint',
    sizePx: 36,
    minSizeRatio: 0.55,
    opacity: 0.55,
    flow: 0.45,
    hardness: 0.35,
    spacingRatio: 0.12,
    stabilizer: 0.2,
    roundness: 0.9,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: true,
    pressureOpacity: true,
    textureId: 'cold-press',
    textureStrength: 0.6,
    wetMix: 0.6,
    isEraser: false,
  },
  {
    id: 'manga-halftone',
    nameKey: 'brush.mangaHalftone',
    defaultName: 'Screentone Shader',
    category: 'ink',
    sizePx: 32,
    minSizeRatio: 0.8,
    opacity: 0.9,
    flow: 0.9,
    hardness: 0.85,
    spacingRatio: 0.14,
    stabilizer: 0.15,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: false,
    pressureOpacity: false,
    textureId: 'halftone-grid',
    textureStrength: 0.85,
    wetMix: 0,
    isEraser: false,
  },
  {
    id: 'hard-eraser',
    nameKey: 'brush.hardEraser',
    defaultName: 'Hard Vinyl Eraser',
    category: 'eraser',
    sizePx: 24,
    minSizeRatio: 0.5,
    opacity: 1.0,
    flow: 1.0,
    hardness: 0.9,
    spacingRatio: 0.08,
    stabilizer: 0.15,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: true,
    pressureOpacity: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: true,
  },
  {
    id: 'soft-eraser',
    nameKey: 'brush.softEraser',
    defaultName: 'Kneaded Soft Eraser',
    category: 'eraser',
    sizePx: 40,
    minSizeRatio: 0.6,
    opacity: 0.5,
    flow: 0.45,
    hardness: 0.2,
    spacingRatio: 0.12,
    stabilizer: 0.15,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: false,
    pressureOpacity: true,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: true,
  },
];

export class BrushPresetEngine {
  private _presets: Map<string, BrushPreset> = new Map();

  constructor() {
    for (const p of DEFAULT_BRUSH_PRESETS) {
      this._presets.set(p.id, { ...p });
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
