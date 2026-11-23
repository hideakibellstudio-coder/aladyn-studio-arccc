/**
 * ARCcC Pillar 1 - Core Level 8: Watercolor Material (Aquarela Wash)
 * Authentic fluid watercolor wash physics with StrokeInkLedger liquid pool equilibrium (CSP / Rebelle / SAI standard).
 *
 * Physical Behaviors:
 * 1. Liquid Puddle Equilibrium Law: Overlapping dabs within the SAME continuous stroke fuse into a single
 *    equipotential water pool via MAX(prevCov, strength), eliminating additive dark mud and crescent stamp rings.
 * 2. Authentic Coffee-Ring Meniscus: Pigment particles migrate by capillary flow to the drying outer boundary,
 *    forming a delicate darker fringe strictly along the outer perimeter (normDist 0.80..0.98), NOT in the pool center.
 * 3. Gravitational Pigment Granulation: Heavy mineral pigment grains naturally settle into the microscopic valleys
 *    of cold-press watercolor paper, creating organic tactile granulation.
 * 4. Transparent Subtractive Glazing: Passes after stylus lift glaze subtractively over dried underlying washes
 *    with an anti-mud floor (preserving stained-glass luminous depth).
 * 5. Wet Fluid Bleed: Expands the fluid footprint beyond nominal nib geometry based on water and bleed parameters.
 */

import { DabInstance, Rect, clamp } from '../../../utils';
import { TILE_SIZE } from '../../canvas';
import { TextureEngine } from '../../texture';
import { BrushPreset } from '../../brush-preset';
import { TipShapeEngine } from '../tip-shape';
import { IBrushMaterialEngine, MaterialRenderContext } from './types';

export class WatercolorMaterial implements IBrushMaterialEngine {
  public readonly engineType = 'watercolor' as const;

  public reachScale(preset: BrushPreset): number {
    const bleed = clamp(preset.watercolorParams?.pigmentBleed ?? 0.35, 0.0, 1.0);
    const water = clamp(preset.watercolorParams?.waterLevel ?? 0.65, 0.0, 1.0);
    return 1.0 + bleed * water * 0.12;
  }

  public renderDab(
    dab: DabInstance,
    preset: BrushPreset,
    ctx: MaterialRenderContext
  ): Rect | null {
    const { grid, canvasWidth, canvasHeight, alphaLock, selection, ledger } = ctx;
    const r = dab.radius * this.reachScale(preset);
    const pad = Math.ceil(r + 1);
    const minX = clamp(Math.floor(dab.x - pad), 0, canvasWidth - 1);
    const maxX = clamp(Math.ceil(dab.x + pad), 0, canvasWidth - 1);
    const minY = clamp(Math.floor(dab.y - pad), 0, canvasHeight - 1);
    const maxY = clamp(Math.ceil(dab.y + pad), 0, canvasHeight - 1);

    if (maxX < minX || maxY < minY) {
      return null;
    }

    const cosA = Math.cos(-dab.angleRad);
    const sinA = Math.sin(-dab.angleRad);
    const invRadius = 1.0 / Math.max(0.5, r);
    const invRoundness = 1.0 / clamp(dab.roundness, 0.1, 1.0);

    const fringe = clamp(preset.watercolorParams?.fringeIntensity ?? 0.6, 0.0, 1.0);
    const granulation = clamp(preset.watercolorParams?.granulation ?? 0.5, 0.0, 1.0);

    const srcR = dab.color.r / 255.0;
    const srcG = dab.color.g / 255.0;
    const srcB = dab.color.b / 255.0;
    const minR = srcR * 0.60;
    const minG = srcG * 0.60;
    const minB = srcB * 0.60;

    const textureId = dab.textureId !== 'none' ? dab.textureId : 'cold-press';
    const textureStrength = Math.max(0.4, dab.textureStrength);

    const startTx = Math.floor(minX / TILE_SIZE);
    const endTx = Math.floor(maxX / TILE_SIZE);
    const startTy = Math.floor(minY / TILE_SIZE);
    const endTy = Math.floor(maxY / TILE_SIZE);

    for (let ty = startTy; ty <= endTy; ty++) {
      for (let tx = startTx; tx <= endTx; tx++) {
        const tileOriginX = tx * TILE_SIZE;
        const tileOriginY = ty * TILE_SIZE;
        const x0 = Math.max(minX, tileOriginX);
        const x1 = Math.min(maxX, tileOriginX + TILE_SIZE - 1);
        const y0 = Math.max(minY, tileOriginY);
        const y1 = Math.min(maxY, tileOriginY + TILE_SIZE - 1);

        const existingTile = grid.getTile(tx, ty);
        if (alphaLock && !existingTile) {
          continue;
        }

        let tileData: Uint8Array | null = null;
        const plane = ledger ? ledger.getOrCreatePlane(tx, ty) : null;

        for (let py = y0; py <= y1; py++) {
          const dy = py + 0.5 - dab.y;
          const dySinA = dy * sinA;
          const dyCosA = dy * cosA;

          for (let px = x0; px <= x1; px++) {
            if (selection && !selection.isSelected(px, py)) {
              continue;
            }

            const dx = px + 0.5 - dab.x;
            const rx = (dx * cosA - dySinA) * invRadius;
            const ry = (dx * sinA + dyCosA) * invRadius * invRoundness;
            const normDistSq = rx * rx + ry * ry;

            if (normDistSq >= 1.0) {
              continue;
            }

            const normDist = Math.sqrt(normDistSq);

            // Liquid puddle envelope: smooth equipotential pool with cubic Hermite edge
            let shape = 1.0;
            if (normDist > 0.70) {
              const t = (1.0 - normDist) / 0.30;
              shape = t * t * (3.0 - 2.0 * t);
            }

            // Authentic coffee-ring drying fringe (peaks at outer drying meniscus 0.80..0.98)
            let fringeFactor = 1.0;
            if (fringe > 0.001 && normDist > 0.80 && normDist < 0.98) {
              const ring = (normDist - 0.80) / 0.18;
              fringeFactor += Math.sin(ring * Math.PI) * fringe * 0.40;
            }

            // Paper grain granulation: heavy mineral pigments settle into crevices
            let grainFactor = 1.0;
            if (granulation > 0.01 && textureStrength > 0.01 && textureId !== 'none') {
              const tooth = TextureEngine.samplePaperGrain(px, py, textureId, textureStrength);
              const crevice = 1.0 - tooth;
              grainFactor = 1.0 + (crevice - 0.5) * granulation * 0.45;
            }

            let tipFactor = 1.0;
            if (dab.tipShapeId && dab.tipShapeId !== 'round') {
              tipFactor = TipShapeEngine.sampleTip(dab.tipShapeId as any, rx, ry, dab.hardness);
              if (tipFactor <= 0.001) continue;
            }

            const strength = clamp(dab.opacity * shape * fringeFactor * grainFactor * tipFactor, 0.0, 1.0);
            if (strength <= 0.002) {
              continue;
            }

            if (!tileData) {
              tileData = grid.getOrCreateMutableTile(tx, ty);
            }

            const lx = px - tileOriginX;
            const ly = py - tileOriginY;
            const pIdx = ly * TILE_SIZE + lx;
            const bIdx = pIdx * 4;

            const dstR = tileData[bIdx];
            const dstG = tileData[bIdx + 1];
            const dstB = tileData[bIdx + 2];
            const dstA = tileData[bIdx + 3] / 255.0;

            if (alphaLock && dstA <= 0.001) {
              continue;
            }

            if (plane) {
              const firstTouch = plane.coverage[pIdx] <= 0.0;
              if (firstTouch) {
                plane.baseR[pIdx] = dstR;
                plane.baseG[pIdx] = dstG;
                plane.baseB[pIdx] = dstB;
                plane.baseA[pIdx] = tileData[bIdx + 3];
              }

              const prevCov = firstTouch ? 0.0 : plane.coverage[pIdx];
              // Liquid Puddle Equilibrium Law: MAX coverage prevents overlapping dabs from darkening into mud!
              const newCov = Math.max(prevCov, strength);
              plane.coverage[pIdx] = newCov;

              const baseAlpha = plane.baseA[pIdx] / 255.0;

              // Transparent subtractive watercolor wash glaze
              if (baseAlpha <= 0.001) {
                // First pass on clean paper: flat, luminous, pure watercolor pigment
                tileData[bIdx] = clamp(Math.round(srcR * 255), 0, 255);
                tileData[bIdx + 1] = clamp(Math.round(srcG * 255), 0, 255);
                tileData[bIdx + 2] = clamp(Math.round(srcB * 255), 0, 255);
                if (!alphaLock) {
                  tileData[bIdx + 3] = clamp(Math.round(newCov * 255), 0, 255);
                }
              } else {
                // Multi-pass glazing (Stroke 2+): subtractive glazing with anti-mud floor
                const underR = plane.baseR[pIdx] / 255.0;
                const glazeR = Math.max(minR, underR * srcR);
                const targetR = underR + (glazeR - underR) * newCov;

                const underG = plane.baseG[pIdx] / 255.0;
                const glazeG = Math.max(minG, underG * srcG);
                const targetG = underG + (glazeG - underG) * newCov;

                const underB = plane.baseB[pIdx] / 255.0;
                const glazeB = Math.max(minB, underB * srcB);
                const targetB = underB + (glazeB - underB) * newCov;

                tileData[bIdx] = clamp(Math.round(targetR * 255), 0, 255);
                tileData[bIdx + 1] = clamp(Math.round(targetG * 255), 0, 255);
                tileData[bIdx + 2] = clamp(Math.round(targetB * 255), 0, 255);
                if (!alphaLock) {
                  const targetA = baseAlpha + (1.0 - baseAlpha) * newCov;
                  tileData[bIdx + 3] = clamp(Math.round(targetA * 255), 0, 255);
                }
              }
            } else {
              // Direct fallback without ledger (e.g. single-pass alpha blend)
              const outA = strength + dstA * (1.0 - strength);
              if (outA > 0.0001) {
                const invOutA = 1.0 / outA;
                tileData[bIdx] = clamp(Math.round((srcR * 255 * strength + dstR * dstA * (1.0 - strength)) * invOutA), 0, 255);
                tileData[bIdx + 1] = clamp(Math.round((srcG * 255 * strength + dstG * dstA * (1.0 - strength)) * invOutA), 0, 255);
                tileData[bIdx + 2] = clamp(Math.round((srcB * 255 * strength + dstB * dstA * (1.0 - strength)) * invOutA), 0, 255);
                if (!alphaLock) {
                  tileData[bIdx + 3] = clamp(Math.round(outA * 255), 0, 255);
                }
              }
            }
          }
        }
      }
    }

    const damage: Rect = {
      x: minX,
      y: minY,
      width: maxX - minX + 1,
      height: maxY - minY + 1,
    };
    grid.recordDamage(damage);
    return damage;
  }
}
