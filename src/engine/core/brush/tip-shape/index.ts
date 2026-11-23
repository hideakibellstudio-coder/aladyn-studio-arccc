/**
 * ARCcC Pillar 1 - Core Level 8: Tip Shape Engine
 * Sovereign brush tip geometry & procedural alpha mask matrices.
 * Separates the physical matrix (stamp silhouette) from ink material physics.
 *
 * Laws:
 * 1. Zero-GC Invariant: Static pre-allocated 128x128 8-bit alpha buffers (16 KiB per mask).
 * 2. C1 Continuous Bilinear Sampling: Eliminates pixelation on large brush sizes.
 * 3. Affine Dab Projection: Supports arbitrary ellipse squashing (roundness) and rotation (angle).
 */

import { clamp } from '../../../utils';

export type TipShapeId =
  // Parametric SDF Shapes
  | 'round'
  | 'chisel'
  | 'flat'
  // Organic & Abstract Stamp Masks
  | 'ink-splatter'
  | 'organic-stain'
  | 'rough-bristle'
  | 'sponge-pore'
  | 'charcoal-grain'
  | 'rake-comb'
  | 'grunge-blot';

export interface TipShapeDescriptor {
  readonly id: TipShapeId;
  readonly name: string;
  readonly category: 'parametric' | 'organic';
  readonly description: string;
}

export const BUILTIN_TIP_SHAPES: readonly TipShapeDescriptor[] = [
  {
    id: 'round',
    name: 'Redondo Universal',
    category: 'parametric',
    description: 'Ponta circular analítica com gradiente radial suave e anti-aliasing',
  },
  {
    id: 'chisel',
    name: 'Chanfro Feltro (Copic)',
    category: 'parametric',
    description: 'Ponta chanfrada chanfro-retangular baseada em superelipse L4',
  },
  {
    id: 'flat',
    name: 'Espátula Reta (Faca)',
    category: 'parametric',
    description: 'Ponta plana quase quadrada para facas de pintura e blocagem L8',
  },
  {
    id: 'ink-splatter',
    name: 'Respingos & Gotas',
    category: 'organic',
    description: 'Gotículas estocásticas e micro-manchas de tinta espalhadas',
  },
  {
    id: 'organic-stain',
    name: 'Mancha de Tinta Viva',
    category: 'organic',
    description: 'Borda viva denteada com sangria fluida orgânica e ramificações',
  },
  {
    id: 'rough-bristle',
    name: 'Cerdas Desfiadas',
    category: 'organic',
    description: 'Feixe de filamentos ásperos paralelos de pincel chato de pelos',
  },
  {
    id: 'sponge-pore',
    name: 'Esponja Porosa',
    category: 'organic',
    description: 'Textura celular alveolar aberta para efeitos e texturas naturais',
  },
  {
    id: 'charcoal-grain',
    name: 'Carvão Fraturado',
    category: 'organic',
    description: 'Lascas cristalinas secas e micro-fraturas de bastão de carvão',
  },
  {
    id: 'rake-comb',
    name: 'Pente Rake (5 Dentes)',
    category: 'organic',
    description: 'Pente com 5 dentes finos paralelos para mechas, pelos e grama',
  },
  {
    id: 'grunge-blot',
    name: 'Mancha Desgastada',
    category: 'organic',
    description: 'Atrito rústico irregular de tinta raspada com quebras de arrasto',
  },
];

export const TIP_MASK_DIM = 128;
const MASK_COUNT = TIP_MASK_DIM * TIP_MASK_DIM;

export class TipShapeEngine {
  private static _masks: Map<TipShapeId, Uint8Array> = new Map();

  static {
    TipShapeEngine._initMasks();
  }

  /**
   * Initializes static 128x128 alpha matrices for all organic shapes deterministically.
   */
  private static _initMasks(): void {
    TipShapeEngine._masks.set('ink-splatter', TipShapeEngine._buildInkSplatter());
    TipShapeEngine._masks.set('organic-stain', TipShapeEngine._buildOrganicStain());
    TipShapeEngine._masks.set('rough-bristle', TipShapeEngine._buildRoughBristle());
    TipShapeEngine._masks.set('sponge-pore', TipShapeEngine._buildSpongePore());
    TipShapeEngine._masks.set('charcoal-grain', TipShapeEngine._buildCharcoalGrain());
    TipShapeEngine._masks.set('rake-comb', TipShapeEngine._buildRakeComb());
    TipShapeEngine._masks.set('grunge-blot', TipShapeEngine._buildGrungeBlot());
  }

  /**
   * Samples the tip shape factor in [0.0 .. 1.0] given normalized tip-local coordinates (rx, ry)
   * where rx, ry in [-1.0, 1.0]. Returns 0.0 outside the footprint.
   * Completely allocation-free (0-GC).
   */
  public static sampleTip(
    shapeId: TipShapeId | undefined,
    rx: number,
    ry: number,
    hardness: number = 0.8
  ): number {
    if (!shapeId || shapeId === 'round') {
      const d2 = rx * rx + ry * ry;
      if (d2 >= 1.0) return 0.0;
      return 1.0;
    }

    if (shapeId === 'chisel') {
      // L4 Superellipse: (rx^4 + ry^4)^(1/4)
      const rx2 = rx * rx;
      const ry2 = ry * ry;
      const normDist = Math.sqrt(Math.sqrt(rx2 * rx2 + ry2 * ry2));
      if (normDist >= 1.0) return 0.0;
      if (normDist <= hardness) return 1.0;
      const t = (normDist - hardness) / Math.max(0.01, 1.0 - hardness);
      return 1.0 - t * t * (3.0 - 2.0 * t);
    }

    if (shapeId === 'flat') {
      // L8 Superellipse: (rx^8 + ry^8)^(1/8)
      const rx4 = rx * rx * rx * rx;
      const ry4 = ry * ry * ry * ry;
      const normDist = Math.pow(rx4 * rx4 + ry4 * ry4, 0.125);
      if (normDist >= 1.0) return 0.0;
      if (normDist <= hardness) return 1.0;
      const t = (normDist - hardness) / Math.max(0.01, 1.0 - hardness);
      return 1.0 - t * t * (3.0 - 2.0 * t);
    }

    // Organic Alpha Mask Sampling via continuous Bilinear Interpolation
    const mask = TipShapeEngine._masks.get(shapeId);
    if (!mask) {
      const d2 = rx * rx + ry * ry;
      return d2 < 1.0 ? 1.0 : 0.0;
    }

    // Map rx, ry in [-1.0, 1.0] to u, v in [0.0, 1.0]
    const u = 0.5 + 0.5 * rx;
    const v = 0.5 + 0.5 * ry;

    if (u < 0.0 || u > 1.0 || v < 0.0 || v > 1.0) {
      return 0.0;
    }

    const fx = u * (TIP_MASK_DIM - 1);
    const fy = v * (TIP_MASK_DIM - 1);
    const x0 = Math.floor(fx);
    const y0 = Math.floor(fy);
    const x1 = Math.min(TIP_MASK_DIM - 1, x0 + 1);
    const y1 = Math.min(TIP_MASK_DIM - 1, y0 + 1);
    const tx = fx - x0;
    const ty = fy - y0;

    const v00 = mask[y0 * TIP_MASK_DIM + x0];
    const v10 = mask[y0 * TIP_MASK_DIM + x1];
    const v01 = mask[y1 * TIP_MASK_DIM + x0];
    const v11 = mask[y1 * TIP_MASK_DIM + x1];

    const top = v00 + (v10 - v00) * tx;
    const bottom = v01 + (v11 - v01) * tx;
    const interpolated = top + (bottom - top) * ty;

    return interpolated / 255.0;
  }

  /**
   * Retrieves the pre-calculated raw 128x128 alpha buffer for UI thumbnail rendering.
   */
  public static getMaskBuffer(shapeId: TipShapeId): Uint8Array | null {
    return TipShapeEngine._masks.get(shapeId) ?? null;
  }

  // --- Procedural Matrix Generators ---

  private static _buildInkSplatter(): Uint8Array {
    const buf = new Uint8Array(MASK_COUNT);
    // Center cluster of main droplet
    const drops = [
      { cx: 64, cy: 64, r: 24, weight: 255 },
      { cx: 44, cy: 50, r: 9, weight: 240 },
      { cx: 86, cy: 72, r: 7, weight: 230 },
      { cx: 80, cy: 42, r: 11, weight: 245 },
      { cx: 48, cy: 82, r: 8, weight: 220 },
      { cx: 96, cy: 30, r: 5, weight: 200 },
      { cx: 28, cy: 36, r: 4, weight: 190 },
      { cx: 32, cy: 92, r: 6, weight: 210 },
      { cx: 102, cy: 88, r: 4, weight: 180 },
      { cx: 64, cy: 104, r: 6, weight: 195 },
      { cx: 64, cy: 20, r: 5, weight: 200 },
      { cx: 20, cy: 64, r: 4, weight: 185 },
      { cx: 108, cy: 60, r: 4, weight: 180 },
    ];

    for (let y = 0; y < TIP_MASK_DIM; y++) {
      for (let x = 0; x < TIP_MASK_DIM; x++) {
        let maxVal = 0;
        for (let i = 0; i < drops.length; i++) {
          const d = drops[i];
          const dist = Math.hypot(x - d.cx, y - d.cy);
          if (dist < d.r) {
            const t = dist / d.r;
            // Crisp droplet core with subpixel edge
            const falloff = 1.0 - t * t * (3.0 - 2.0 * t);
            const val = Math.round(d.weight * falloff);
            if (val > maxVal) maxVal = val;
          }
        }
        buf[y * TIP_MASK_DIM + x] = clamp(maxVal, 0, 255);
      }
    }
    return buf;
  }

  private static _buildOrganicStain(): Uint8Array {
    const buf = new Uint8Array(MASK_COUNT);
    for (let y = 0; y < TIP_MASK_DIM; y++) {
      const ny = (y - 64) / 56.0;
      for (let x = 0; x < TIP_MASK_DIM; x++) {
        const nx = (x - 64) / 56.0;
        const dist = Math.hypot(nx, ny);
        if (dist >= 1.0) {
          buf[y * TIP_MASK_DIM + x] = 0;
          continue;
        }

        const angle = Math.atan2(ny, nx);
        // Harmonic organic boundary perturbation
        const petal =
          0.18 * Math.sin(angle * 5) +
          0.12 * Math.cos(angle * 8 + 1.2) +
          0.08 * Math.sin(angle * 13 - 0.7);
        const radiusLimit = 0.82 + petal;

        if (dist <= radiusLimit) {
          const t = dist / radiusLimit;
          const core = 1.0 - Math.pow(t, 4);
          // Darker capillary rim edge
          const rim = Math.sin(t * Math.PI) * 0.2;
          buf[y * TIP_MASK_DIM + x] = clamp(Math.round((core + rim) * 255), 0, 255);
        } else {
          buf[y * TIP_MASK_DIM + x] = 0;
        }
      }
    }
    return buf;
  }

  private static _buildRoughBristle(): Uint8Array {
    const buf = new Uint8Array(MASK_COUNT);
    for (let y = 0; y < TIP_MASK_DIM; y++) {
      const ny = (y - 64) / 56.0;
      for (let x = 0; x < TIP_MASK_DIM; x++) {
        const nx = (x - 64) / 56.0;
        const dist = Math.hypot(nx, ny);
        if (dist >= 1.0) {
          buf[y * TIP_MASK_DIM + x] = 0;
          continue;
        }

        // Longitudinal coarse bristle striations along X
        const bristle = Math.sin(ny * 24.0) * 0.5 + 0.5;
        const micro = Math.cos(ny * 64.0 + nx * 4.0) * 0.25;
        const envelope = Math.cos(dist * (Math.PI * 0.5));
        const val = clamp((bristle * 0.75 + micro + 0.25) * envelope * 255, 0, 255);
        buf[y * TIP_MASK_DIM + x] = Math.round(val);
      }
    }
    return buf;
  }

  private static _buildSpongePore(): Uint8Array {
    const buf = new Uint8Array(MASK_COUNT);
    for (let y = 0; y < TIP_MASK_DIM; y++) {
      const ny = (y - 64) / 56.0;
      for (let x = 0; x < TIP_MASK_DIM; x++) {
        const nx = (x - 64) / 56.0;
        const dist = Math.hypot(nx, ny);
        if (dist >= 1.0) {
          buf[y * TIP_MASK_DIM + x] = 0;
          continue;
        }

        // Cellular honeycomb voids
        const cx1 = (x % 14) - 7;
        const cy1 = (y % 14) - 7;
        const d1 = Math.hypot(cx1, cy1) / 7.0;

        const cx2 = ((x + 7) % 18) - 9;
        const cy2 = ((y + 7) % 18) - 9;
        const d2 = Math.hypot(cx2, cy2) / 9.0;

        const pore = Math.min(d1, d2);
        const envelope = 1.0 - dist * dist;
        const val = clamp(pore * envelope * 255, 0, 255);
        buf[y * TIP_MASK_DIM + x] = Math.round(val);
      }
    }
    return buf;
  }

  private static _buildCharcoalGrain(): Uint8Array {
    const buf = new Uint8Array(MASK_COUNT);
    for (let y = 0; y < TIP_MASK_DIM; y++) {
      const ny = (y - 64) / 56.0;
      for (let x = 0; x < TIP_MASK_DIM; x++) {
        const nx = (x - 64) / 56.0;
        const dist = Math.hypot(nx, ny);
        if (dist >= 1.0) {
          buf[y * TIP_MASK_DIM + x] = 0;
          continue;
        }

        // Pseudo-random dry charcoal grit fractures
        const seed = (x * 12.9898 + y * 78.233) % 1000;
        const noise = (Math.sin(seed) * 43758.5453) % 1;
        const grit = Math.abs(noise);
        const envelope = 1.0 - Math.pow(dist, 1.5);
        const val = clamp((0.4 + grit * 0.6) * envelope * 255, 0, 255);
        buf[y * TIP_MASK_DIM + x] = Math.round(val);
      }
    }
    return buf;
  }

  private static _buildRakeComb(): Uint8Array {
    const buf = new Uint8Array(MASK_COUNT);
    // 5 distinct tines spaced evenly across the tip
    const tines = [-0.64, -0.32, 0.0, 0.32, 0.64];
    for (let y = 0; y < TIP_MASK_DIM; y++) {
      const ny = (y - 64) / 56.0;
      for (let x = 0; x < TIP_MASK_DIM; x++) {
        const nx = (x - 64) / 56.0;
        const dist = Math.hypot(nx, ny);
        if (dist >= 1.0) {
          buf[y * TIP_MASK_DIM + x] = 0;
          continue;
        }

        let maxTine = 0;
        for (let i = 0; i < tines.length; i++) {
          const dy = ny - tines[i];
          const tineDist = Math.abs(dy) / 0.12;
          if (tineDist < 1.0) {
            const h = 1.0 - tineDist * tineDist;
            if (h > maxTine) maxTine = h;
          }
        }

        const envelopeX = Math.cos(nx * (Math.PI * 0.5));
        const val = clamp(maxTine * envelopeX * 255, 0, 255);
        buf[y * TIP_MASK_DIM + x] = Math.round(val);
      }
    }
    return buf;
  }

  private static _buildGrungeBlot(): Uint8Array {
    const buf = new Uint8Array(MASK_COUNT);
    for (let y = 0; y < TIP_MASK_DIM; y++) {
      const ny = (y - 64) / 56.0;
      for (let x = 0; x < TIP_MASK_DIM; x++) {
        const nx = (x - 64) / 56.0;
        const dist = Math.hypot(nx, ny);
        if (dist >= 1.0) {
          buf[y * TIP_MASK_DIM + x] = 0;
          continue;
        }

        const streaks = Math.sin(ny * 16.0 + nx * 5.0) * 0.5 + 0.5;
        const cross = Math.cos(nx * 18.0) * 0.5 + 0.5;
        const grunge = Math.max(0.1, streaks * cross);
        const envelope = 1.0 - Math.pow(dist, 2.5);
        const val = clamp(grunge * envelope * 255, 0, 255);
        buf[y * TIP_MASK_DIM + x] = Math.round(val);
      }
    }
    return buf;
  }
}
