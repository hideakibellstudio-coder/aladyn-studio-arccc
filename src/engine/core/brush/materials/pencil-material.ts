/**
 * ARCcC Pillar 1 - Core Level 8: Pencil Material (Graphite 9H to 9B)
 * Authentic crystalline graphite physics on microscopic paper fibers (CSP / SAI 2 / Rebelle standard).
 *
 * Physical Model & Tooth Retention Guarantees:
 * 1. Micro-Tooth Contact Shearing: Graphite only shears off when paper fiber peaks exceed the pressure
 *    penetration threshold. Valleys remain pristine paper white under light sketching pressure.
 * 2. Graphite Contact Equilibrium Law: Within a single continuous stroke, overlapping dabs fuse via
 *    MAX(prevCov, targetCov) in the StrokeInkLedger. This completely prevents slow, steady strokes
 *    from turning into opaque black blobs, preserving 100% of the organic Fabriano/Canson paper tooth.
 * 3. Hardness Tone Modulation: Hard pencils (2H..6H) cap maximum darkness at silver-gray metallic sheen;
 *    soft pencils (2B..6B) deposit velvety, deep carbon black.
 * 4. Micro-Crystalline Flake Perimeter: Subtle deterministic flake dispersion along the outer rim gives
 *    strokes crisp, natural hand-drawn sketch perimeters without artificial airbrush blur.
 * 5. Multi-Pass Cross-Hatching: Subsequent strokes (after stylus lift) deposit additional graphite onto
 *    the paper fibers subtractively, enabling authentic tone shading and cross-hatching.
 */

import { DabInstance, Rect, clamp, deterministicNoise2D } from '../../../utils';
import { TILE_SIZE } from '../../canvas';
import { TextureEngine } from '../../texture';
import { BrushPreset } from '../../brush-preset';
import { TipShapeEngine } from '../tip-shape';
import { IBrushMaterialEngine, MaterialRenderContext } from './types';

export class PencilMaterial implements IBrushMaterialEngine {
  public readonly engineType = 'pencil' as const;

  public renderDab(
    dab: DabInstance,
    preset: BrushPreset,
    ctx: MaterialRenderContext
  ): Rect | null {
    const { grid, canvasWidth, canvasHeight, alphaLock, selection, ledger } = ctx;
    const r = dab.radius;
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

    const hardness = clamp(preset.pencilParams?.graphiteHardness ?? 0.5, 0.0, 1.0);
    // Hard pencil (2H..6H) caps darkness around 55% silver-gray; soft (6B) deposits velvety 100% black
    const darknessCap = 1.0 - clamp(hardness - 0.4, 0.0, 0.6) * 0.70;

    // Contact threshold: light pressure only grazes fiber peaks; heavy pressure crushes into valleys
    const pressure = clamp(dab.opacity, 0.0, 1.0);
    const threshold = 1.0 - pressure * (0.72 + (1.0 - hardness) * 0.22);
    const toothSpan = 0.32;

    const hardThreshold = clamp(dab.hardness, 0.0, 0.95);
    const invSoftSpan = 1.0 / Math.max(0.01, 1.0 - hardThreshold);
    const hardThresholdSq = hardThreshold * hardThreshold;
    const paintColor = dab.color;
    const textureId = dab.textureId !== 'none' ? dab.textureId : 'charcoal-tooth';
    const textureStrength = Math.max(0.35, dab.textureStrength);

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

            let shape = 1.0;
            if (normDistSq > hardThresholdSq) {
              const normDist = Math.sqrt(normDistSq);
              const t = (normDist - hardThreshold) * invSoftSpan;
              shape = 1.0 - t * t * (3.0 - 2.0 * t);
            }

            if (dab.tipShapeId && dab.tipShapeId !== 'round') {
              const tipFactor = TipShapeEngine.sampleTip(dab.tipShapeId as any, rx, ry, dab.hardness);
              if (tipFactor <= 0.001) continue;
              shape *= tipFactor;
            }

            // Micro-crystalline graphite flake dispersion at the outer perimeter
            let flakeMod = 1.0;
            if (normDistSq > 0.60) {
              const flakeNoise = deterministicNoise2D(px, py, 719);
              flakeMod = 0.82 + flakeNoise * 0.36;
            }

            // Sample microscopic paper tooth elevation
            const paperHeight = TextureEngine.samplePaperGrain(px, py, textureId, textureStrength);

            // Non-linear contact: graphite shears off when fiber elevation meets threshold
            const penetration = clamp((paperHeight - threshold) / toothSpan, 0.0, 1.0);
            const toothShear = penetration * penetration * (3.0 - 2.0 * penetration);

            // Target deposit coverage for this dab
            const targetCov = clamp(pressure * shape * flakeMod * toothShear * darknessCap, 0.0, 1.0);
            if (targetCov <= 0.002) {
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
              // Graphite Contact Equilibrium Law: MAX coverage prevents overlapping dabs from obliterating tooth!
              const newCov = Math.max(prevCov, targetCov);
              plane.coverage[pIdx] = newCov;

              const baseA = plane.baseA[pIdx] / 255.0;
              const baseR = plane.baseR[pIdx];
              const baseG = plane.baseG[pIdx];
              const baseB = plane.baseB[pIdx];

              const outA = baseA <= 0.001 ? newCov : baseA + (1.0 - baseA) * newCov;
              const outR = baseR + (paintColor.r - baseR) * newCov;
              const outG = baseG + (paintColor.g - baseG) * newCov;
              const outB = baseB + (paintColor.b - baseB) * newCov;

              tileData[bIdx] = clamp(Math.round(outR), 0, 255);
              tileData[bIdx + 1] = clamp(Math.round(outG), 0, 255);
              tileData[bIdx + 2] = clamp(Math.round(outB), 0, 255);
              if (!alphaLock) {
                tileData[bIdx + 3] = clamp(Math.round(outA * 255), 0, 255);
              }
            } else {
              // Direct fallback without ledger (e.g. single-dab alpha blend)
              const outA = targetCov + dstA * (1.0 - targetCov);
              if (outA > 0.0001) {
                const invOutA = 1.0 / outA;
                const outR = (paintColor.r * targetCov + dstR * dstA * (1.0 - targetCov)) * invOutA;
                const outG = (paintColor.g * targetCov + dstG * dstA * (1.0 - targetCov)) * invOutA;
                const outB = (paintColor.b * targetCov + dstB * dstA * (1.0 - targetCov)) * invOutA;
                tileData[bIdx] = clamp(Math.round(outR), 0, 255);
                tileData[bIdx + 1] = clamp(Math.round(outG), 0, 255);
                tileData[bIdx + 2] = clamp(Math.round(outB), 0, 255);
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
