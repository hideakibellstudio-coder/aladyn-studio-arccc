/**
 * ARCcC Pillar 1 - Core Level 8: Physical Material Engine Types
 * Unified polymorphic interface for artistic materials (Inker, Pencil, Marker, Watercolor,
 * Oil Impasto, Eraser, Smudge, Blur, Standard).
 */

import { ColorRGBA, DabInstance, Rect } from '../../../utils';
import { SparseTileGrid } from '../../canvas';
import { SelectionMask } from '../../selection';
import { BrushPreset } from '../../brush-preset';
import { StrokeInkLedger } from './stroke-ink-ledger';

export type EngineType =
  | 'standard'
  | 'pencil'
  | 'inker'
  | 'marker'
  | 'watercolor'
  | 'oil_impasto'
  | 'eraser'
  | 'smudge'
  | 'blur';

export interface PencilParams {
  readonly graphiteHardness: number;    // 0.0 (6B soft dark) .. 1.0 (2H hard light metallic)
  readonly tiltShadingEnabled?: boolean;
}

export interface MarkerParams {
  readonly solventWetness: number;     // 0.0 .. 1.0 (alcohol solvent penetration)
  readonly edgeDarkening: number;      // 0.0 .. 1.0 (capillary rim concentration)
}

export interface WatercolorParams {
  readonly waterLevel: number;         // 0.0 .. 1.0 (dilution & transparency)
  readonly pigmentBleed: number;       // 0.0 .. 1.0 (wet-on-wet capillary spread)
  readonly fringeIntensity: number;    // 0.0 .. 1.0 (coffee ring edge drying)
  readonly granulation: number;        // 0.0 .. 1.0 (pigment settling in paper tooth valleys)
}

export interface OilImpastoParams {
  readonly impastoDepth: number;       // 0.0 .. 1.0 (3D ridge volume)
  readonly bristleGrooves: number;     // 0.0 .. 1.0 (bristle striations)
  readonly specularBrilliance: number; // 0.0 .. 1.0 (wet specular highlight)
  readonly viscosity: number;          // 0.0 .. 1.0 (paste resistance)
  /** Stroke-distance pigment depletion strength: 0 keeps an infinite load; 1 depletes fastest. */
  readonly paintDepletion: number;
}

export interface SmudgeParams {
  readonly mixRatio: number;           // 0.0 .. 1.0 (blend rate with canvas)
  readonly colorPickup: number;        // 0.0 .. 1.0 (carried color pickup)
  readonly smudgeStretch: number;      // 0.0 .. 1.0 (drag distance decay)
}

export interface BlurParams {
  readonly blurRadius: number;         // 1 .. 5 (kernel radius scale)
  readonly blurStrength: number;       // 0.0 .. 1.0 (gaussian sigma & mix)
}

export interface MaterialRenderContext {
  readonly grid: SparseTileGrid;
  readonly canvasWidth: number;
  readonly canvasHeight: number;
  readonly alphaLock: boolean;
  readonly selection?: SelectionMask;
  readonly ledger?: StrokeInkLedger;
  readonly scratchGrid?: SparseTileGrid;
  readonly baseGrid?: SparseTileGrid;  // Isolated frozen pre-stroke layer snapshot for smudge & blur
  readonly paperColor?: ColorRGBA;     // Paper background color for natural artistic blending (Layer 0)
  /** Cumulative stabilized pointer travel from the beginning of the current stroke. */
  readonly strokeDistancePx?: number;
}

export interface IBrushMaterialEngine {
  readonly engineType: EngineType;
  onBeginStroke?(preset: BrushPreset, context: MaterialRenderContext): void;
  renderDab(
    dab: DabInstance,
    preset: BrushPreset,
    ctx: MaterialRenderContext
  ): Rect | null;
  onEndStroke?(preset: BrushPreset, context: MaterialRenderContext): void;
  reachScale?(preset: BrushPreset): number;
}
