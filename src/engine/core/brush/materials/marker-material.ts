/**
 * ARCcC Pillar 1 - Core Level 8: Marker Material (Copic Alcohol Marker)
 * Authentic alcohol solvent marker physics with StrokeInkLedger glazing.
 *
 * Physical Laws:
 * 1. Glaze Floor: Alcohol dyes multiply underlying values but saturate at a 70% luminance floor;
 *    a red or vibrant blue marker NEVER turns into muddy black.
 * 2. Stroke Ink Ledger: Overlapping dabs within the SAME stroke do not compound exponentially.
 *    The core of the stroke remains clean and luminous; only a NEW stroke glazes over it.
 * 3. Capillary Edge Darkening: Fast solvent evaporation forms a subtle crisp darker ring at the outer rim.
 */

import { DabInstance, Rect, clamp } from '../../../utils';
import { TILE_SIZE } from '../../canvas';
import { BrushPreset } from '../../brush-preset';
import { TipShapeEngine } from '../tip-shape';
import { IBrushMaterialEngine, MaterialRenderContext } from './types';

const PI = Math.PI;
const BUILD_UP = 0.5;

export class MarkerMaterial implements IBrushMaterialEngine {
  public readonly engineType = 'marker' as const;

  public reachScale(preset: BrushPreset): number {
    const wetness = clamp(preset.markerParams?.solventWetness ?? 0.35, 0.0, 1.0);
    return 1.0 + wetness * 0.12;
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

    const edgeDarkening = clamp(preset.markerParams?.edgeDarkening ?? 0.45, 0.0, 1.0);
    const wetness = clamp(preset.markerParams?.solventWetness ?? 0.35, 0.0, 1.0);
    const hardness = clamp(dab.hardness, 0.0, 0.95);
    const hardThresholdSq = hardness * hardness;
    const invSoftSpan = 1.0 / Math.max(0.01, 1.0 - hardness);

    // Alcohol marker dye floor (prevents dark mud)
    const srcR = dab.color.r / 255.0;
    const srcG = dab.color.g / 255.0;
    const srcB = dab.color.b / 255.0;
    const minR = srcR * 0.70;
    const minG = srcG * 0.70;
    const minB = srcB * 0.70;

    const startTx = Math.floor(minX / TILE_SIZE);
    const endTx = Math.floor(maxX / TILE_SIZE);
    const startTy = Math.floor(minY / TILE_SIZE);
    const endTy = Math.floor(maxY / TILE_SIZE);

    const isChisel = dab.tipShapeId === 'chisel' || (preset.roundness ?? 1.0) < 0.88;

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

            let normDist: number;
            if (isChisel) {
              // Beveled Chisel Felt Nib (L4 Superellipse): rounded rectangular cross-section
              const rx2 = rx * rx;
              const ry2 = ry * ry;
              normDist = Math.sqrt(Math.sqrt(rx2 * rx2 + ry2 * ry2));
            } else {
              // Super Brush Nib (L2 Euclidean): elliptical felt tip
              normDist = Math.sqrt(rx * rx + ry * ry);
            }

            if (normDist >= 1.0) {
              continue;
            }

            // Felt nib absorption falloff: solid core with cubic Hermite subpixel edge
            let shape = 1.0;
            if (normDist > 0.85) {
              const t = (1.0 - normDist) / 0.15;
              shape = t * t * (3.0 - 2.0 * t);
            }

            // Capillary evaporation fringe at the outer drying perimeter
            let edge = 1.0;
            if (edgeDarkening > 0.001 && normDist > 0.82 && normDist < 0.98) {
              const ring = (normDist - 0.82) / 0.16;
              edge += Math.sin(ring * Math.PI) * edgeDarkening * 0.18;
            }

            let tipFactor = 1.0;
            if (dab.tipShapeId && dab.tipShapeId !== 'round' && dab.tipShapeId !== 'chisel') {
              tipFactor = TipShapeEngine.sampleTip(dab.tipShapeId as any, rx, ry, dab.hardness);
              if (tipFactor <= 0.001) continue;
            }

            const strength = clamp(dab.opacity * shape * edge * tipFactor, 0.0, 1.0);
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
              // Alcohol Solvent Puddle Law (Copic / CSP standard):
              // Overlapping dabs within the SAME continuous stroke fuse into a uniform liquid puddle.
              // Coverage reaches equilibrium via MAX(prevCov, strength) rather than additive compounding,
              // completely eliminating overlapping crescent moons and dark concentric halos!
              const newCov = Math.max(prevCov, strength);
              plane.coverage[pIdx] = newCov;

              const baseAlpha = plane.baseA[pIdx] / 255.0;
              let outAlphaByte = tileData[bIdx + 3];
              if (!alphaLock) {
                const targetA = baseAlpha <= 0.0 ? newCov : baseAlpha + newCov * (1.0 - baseAlpha);
                outAlphaByte = clamp(Math.round(targetA * 255), 0, 255);
              }

              // Marker physical glazing function (fully unrolled, zero closure allocation)
              if (baseAlpha <= 0.001) {
                // First pass on fresh canvas/paper: flat, luminous pure marker dye
                tileData[bIdx] = clamp(Math.round(srcR * 255), 0, 255);
                tileData[bIdx + 1] = clamp(Math.round(srcG * 255), 0, 255);
                tileData[bIdx + 2] = clamp(Math.round(srcB * 255), 0, 255);
              } else {
                // Multi-pass layering (Stroke 2+): subtractive glazing over dried base ink
                const underR = plane.baseR[pIdx] / 255.0;
                const glazeR = Math.max(minR, underR * srcR);
                const targetR = underR + (glazeR - underR) * newCov;
                tileData[bIdx] = clamp(Math.round(targetR * 255), 0, 255);

                const underG = plane.baseG[pIdx] / 255.0;
                const glazeG = Math.max(minG, underG * srcG);
                const targetG = underG + (glazeG - underG) * newCov;
                tileData[bIdx + 1] = clamp(Math.round(targetG * 255), 0, 255);

                const underB = plane.baseB[pIdx] / 255.0;
                const glazeB = Math.max(minB, underB * srcB);
                const targetB = underB + (glazeB - underB) * newCov;
                tileData[bIdx + 2] = clamp(Math.round(targetB * 255), 0, 255);
              }
              tileData[bIdx + 3] = outAlphaByte;
            } else {
              // Direct fallback without ledger (e.g. single-pass alpha blend)
              const outA = strength + dstA * (1.0 - strength);
              if (outA > 0.0001) {
                const invOutA = 1.0 / outA;
                tileData[bIdx] = clamp(Math.round((srcR * 255 * strength + dstR * dstA * (1.0 - strength)) * invOutA), 0, 255);
                tileData[bIdx + 1] = clamp(Math.round((srcG * 255 * strength + dstG * dstA * (1.0 - strength)) * invOutA), 0, 255);
                tileData[bIdx + 2] = clamp(Math.round((srcB * 255 * strength + dstB * dstA * (1.0 - strength)) * invOutA), 0, 255);
                if (!alphaLock) tileData[bIdx + 3] = clamp(Math.round(outA * 255), 0, 255);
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
