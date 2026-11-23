/**
 * ARCcC Pillar 1 - Core Level 2: Texture Engine
 * Procedural paper grain, canvas weave, and brush tip masks.
 * Law 10: Deterministic integer noise textures.
 */

import { deterministicNoise2D, clamp } from '../../utils';

export interface TextureDescriptor {
  readonly id: string;
  readonly name: string;
  readonly scale: number;
  readonly contrast: number;
}

export const BUILTIN_TEXTURES: readonly TextureDescriptor[] = [
  { id: 'none', name: 'Smooth (None)', scale: 1, contrast: 0 },
  { id: 'cold-press', name: 'Cold Press Watercolor Paper', scale: 6, contrast: 0.65 },
  { id: 'canvas-weave', name: 'Fine Linen Canvas Weave', scale: 4, contrast: 0.75 },
  { id: 'charcoal-tooth', name: 'Rough Charcoal Tooth', scale: 3, contrast: 0.85 },
  { id: 'halftone-grid', name: 'Manga Halftone Screen', scale: 5, contrast: 0.9 },
];

export class TextureEngine {
  /**
   * Returns a deterministic modulation factor [0.0 .. 1.0] at document coordinates (x, y).
   */
  public static samplePaperGrain(
    x: number,
    y: number,
    textureId: string,
    strength: number
  ): number {
    if (textureId === 'none' || strength <= 0.001) {
      return 1.0;
    }

    const ix = Math.floor(x);
    const iy = Math.floor(y);
    let raw = 1.0;

    switch (textureId) {
      case 'cold-press': {
        const n1 = deterministicNoise2D(ix >> 1, iy >> 1, 101);
        const n2 = deterministicNoise2D(ix >> 2, iy >> 2, 202);
        raw = 0.55 * n1 + 0.45 * n2;
        break;
      }
      case 'canvas-weave': {
        const warp = Math.sin((ix * Math.PI) / 4) * 0.5 + 0.5;
        const weft = Math.cos((iy * Math.PI) / 4) * 0.5 + 0.5;
        const micro = deterministicNoise2D(ix, iy, 303) * 0.2;
        raw = clamp(warp * 0.4 + weft * 0.4 + micro, 0, 1);
        break;
      }
      case 'charcoal-tooth': {
        const coarse = deterministicNoise2D(ix >> 1, iy >> 1, 404);
        const fine = deterministicNoise2D(ix, iy, 505);
        raw = coarse * 0.7 + fine * 0.3;
        break;
      }
      case 'halftone-grid': {
        const cellX = (ix % 6) - 2.5;
        const cellY = (iy % 6) - 2.5;
        const dist = Math.hypot(cellX, cellY) / 3.5;
        raw = clamp(1.0 - dist, 0.15, 1.0);
        break;
      }
      default:
        return 1.0;
    }

    const grain = clamp(0.35 + raw * 0.65, 0.1, 1.0);
    return 1.0 - strength * (1.0 - grain);
  }
}
