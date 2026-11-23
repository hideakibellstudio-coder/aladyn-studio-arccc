/**
 * ARCcC Pillar 1 - Core Level 8: Inker Material (Nanquim / G-Pen / Maru-Pen)
 * Pure, rich Japanese ink / manga lineart physics.
 * Crisp subpixel anti-aliased edge, continuous saturation, and natural needle-point
 * tip thinning governed strictly by stylus pressure release (Paint Tool SAI / CSP standard).
 * Zero artificial taper artifacts (no lag, no whip, perfectly closing contours).
 */

import { DabInstance, Rect, clamp } from '../../../utils';
import { TILE_SIZE } from '../../canvas';
import { BrushPreset } from '../../brush-preset';
import { TipShapeEngine } from '../tip-shape';
import { IBrushMaterialEngine, MaterialRenderContext } from './types';

export class InkerMaterial implements IBrushMaterialEngine {
  public readonly engineType = 'inker' as const;

  public renderDab(
    dab: DabInstance,
    _preset: BrushPreset,
    ctx: MaterialRenderContext
  ): Rect | null {
    const { grid, canvasWidth, canvasHeight, alphaLock, selection } = ctx;
    const cosA = Math.cos(-dab.angleRad);
    const sinA = Math.sin(-dab.angleRad);
    const invRoundness = 1.0 / clamp(dab.roundness, 0.1, 1.0);

    // Arte-Final subpixel anti-aliasing (Clip Studio Paint / Paint Tool SAI standard):
    // The core is solid opaque ink, while the outer rim has an exact 1.0px subpixel transition band
    // evaluated via distance field. Any pixel touched by the boundary receives smooth cubic Hermite
    // coverage, completely eliminating staircase aliasing without blurring the lineart.
    const r = dab.radius;
    const pad = Math.ceil(r + 1.0);
    const minX = clamp(Math.floor(dab.x - pad), 0, canvasWidth - 1);
    const maxX = clamp(Math.ceil(dab.x + pad), 0, canvasWidth - 1);
    const minY = clamp(Math.floor(dab.y - pad), 0, canvasHeight - 1);
    const maxY = clamp(Math.ceil(dab.y + pad), 0, canvasHeight - 1);

    if (maxX < minX || maxY < minY) {
      return null;
    }

    let paintColor = dab.color;
    if (!dab.erase && dab.wetMix > 0.01) {
      const under = (ctx.baseGrid ?? grid).readPixel(Math.round(dab.x), Math.round(dab.y));
      if (under.a > 16) {
        // Optical wet pigment mixing
        paintColor = {
          r: clamp(Math.round(dab.color.r * (1.0 - dab.wetMix * 0.45) + under.r * (dab.wetMix * 0.45)), 0, 255),
          g: clamp(Math.round(dab.color.g * (1.0 - dab.wetMix * 0.45) + under.g * (dab.wetMix * 0.45)), 0, 255),
          b: clamp(Math.round(dab.color.b * (1.0 - dab.wetMix * 0.45) + under.b * (dab.wetMix * 0.45)), 0, 255),
          a: dab.color.a,
        };
      }
    }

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
        const isCircular = dab.roundness >= 0.99;
        const rOuter = r + 0.5;
        const rOuterSq = rOuter * rOuter;
        const rInner = Math.max(0, r - 0.5);
        const rInnerSq = rInner * rInner;

        for (let py = y0; py <= y1; py++) {
          const dy = py + 0.5 - dab.y;
          const dySq = dy * dy;

          if (isCircular && dySq >= rOuterSq) {
            continue;
          }

          let rowX0 = x0;
          let rowX1 = x1;
          if (isCircular) {
            const dxSpan = Math.sqrt(rOuterSq - dySq);
            rowX0 = Math.max(x0, Math.floor(dab.x + 0.5 - dxSpan));
            rowX1 = Math.min(x1, Math.ceil(dab.x - 0.5 + dxSpan));
            if (rowX0 > rowX1) continue;
          }

          const dySinA = isCircular ? 0 : dy * sinA;
          const dyCosA = isCircular ? dy : dy * cosA;

          for (let px = rowX0; px <= rowX1; px++) {
            if (selection && !selection.isSelected(px, py)) {
              continue;
            }

            let coverage = 1.0;
            let rx = 0;
            let ry = 0;

            if (isCircular) {
              const dx = px + 0.5 - dab.x;
              const distSq = dx * dx + dySq;
              if (distSq >= rOuterSq) {
                continue;
              }

              // Fast-path for solid core: 98% of pixels in large brushes skip Math.sqrt entirely!
              if (distSq <= rInnerSq) {
                coverage = 1.0;
              } else {
                const dist = Math.sqrt(distSq);
                const t = r + 0.5 - dist;
                coverage = t * t * (3.0 - 2.0 * t);
              }

              if (dab.tipShapeId && dab.tipShapeId !== 'round') {
                rx = dx;
                ry = dy;
              }
            } else {
              const dx = px + 0.5 - dab.x;
              rx = dx * cosA - dySinA;
              ry = (dx * sinA + dyCosA) * invRoundness;
              const dist = Math.sqrt(rx * rx + ry * ry);

              // Subpixel Signed Distance Field (SDF):
              // Outer geometric boundary with anti-aliasing window of 0.5px on each side
              if (dist >= r + 0.5) {
                continue;
              }

              if (dist > r - 0.5) {
                const t = r + 0.5 - dist; // in (0, 1]
                coverage = t * t * (3.0 - 2.0 * t); // smooth cubic Hermite
              }
            }

            // Subpixel needle scaling: when radius < 0.5px, scale down peak coverage proportionally
            if (r < 0.5) {
              coverage *= Math.max(0.0, r * 2.0);
            }

            if (dab.tipShapeId && dab.tipShapeId !== 'round') {
              const tipFactor = TipShapeEngine.sampleTip(dab.tipShapeId as any, rx / Math.max(0.5, r), ry / Math.max(0.5, r), dab.hardness);
              if (tipFactor <= 0.001) continue;
              coverage *= tipFactor;
            }

            const srcAlpha = clamp(dab.opacity * coverage, 0.0, 1.0);
            if (srcAlpha <= 0.002) {
              continue;
            }

            if (!tileData) {
              tileData = grid.getOrCreateMutableTile(tx, ty);
            }

            const lx = px - tileOriginX;
            const ly = py - tileOriginY;
            const idx = (ly * TILE_SIZE + lx) * 4;

            const dstR = tileData[idx];
            const dstG = tileData[idx + 1];
            const dstB = tileData[idx + 2];
            const dstA = tileData[idx + 3] / 255.0;

            if (alphaLock) {
              if (dstA <= 0.001) continue;
              tileData[idx] = clamp(Math.round(dstR + (paintColor.r - dstR) * srcAlpha), 0, 255);
              tileData[idx + 1] = clamp(Math.round(dstG + (paintColor.g - dstG) * srcAlpha), 0, 255);
              tileData[idx + 2] = clamp(Math.round(dstB + (paintColor.b - dstB) * srcAlpha), 0, 255);
            } else if (dstA <= 0.001) {
              // Empty pixel: stamp solid ink color with subpixel Hermite coverage
              tileData[idx] = paintColor.r;
              tileData[idx + 1] = paintColor.g;
              tileData[idx + 2] = paintColor.b;
              tileData[idx + 3] = clamp(Math.round(srcAlpha * 255), 0, 255);
            } else if (dstR === paintColor.r && dstG === paintColor.g && dstB === paintColor.b) {
              // Manga / Comic Lineart: Within a single inking stroke, boundary subpixels take the MAX coverage.
              // This preserves the exact 1-pixel anti-aliasing profile along the stroke silhouette without
              // compounding overlapping dabs into harsh jagged staircases (Clip Studio Paint / SAI standard).
              if (srcAlpha > dstA) {
                tileData[idx + 3] = clamp(Math.round(srcAlpha * 255), 0, 255);
              }
            } else {
              // Drawing ink over an existing background / different color: Porter-Duff Over composite
              const outA = srcAlpha + dstA * (1.0 - srcAlpha);
              if (outA > 0.0001) {
                const invOutA = 1.0 / outA;
                const outR = (paintColor.r * srcAlpha + dstR * dstA * (1.0 - srcAlpha)) * invOutA;
                const outG = (paintColor.g * srcAlpha + dstG * dstA * (1.0 - srcAlpha)) * invOutA;
                const outB = (paintColor.b * srcAlpha + dstB * dstA * (1.0 - srcAlpha)) * invOutA;
                tileData[idx] = clamp(Math.round(outR), 0, 255);
                tileData[idx + 1] = clamp(Math.round(outG), 0, 255);
                tileData[idx + 2] = clamp(Math.round(outB), 0, 255);
                tileData[idx + 3] = clamp(Math.round(outA * 255), 0, 255);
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
