/**
 * ARCcC Pillar 1 - Core Level 8: Standard & Airbrush Material Engine
 * Reference standard rasterizer with Asymptotic Opacity Ceiling, continuous atomized
 * quintic spray profile, subpixel Hermite edge for hard tips, paper texture grain,
 * and zero-contrast-pocket StrokeInkLedger glazing.
 *
 * Physical & Mathematical Laws:
 * 1. Asymptotic Opacity Ceiling (Airbrush Equilibrium):
 *    Within a single continuous stroke, overlapping dabs deposit ink towards the stroke's
 *    opacity ceiling:
 *      ceiling = clamp(dab.opacity, 0.01, 1.0)
 *      flow = clamp(preset.flow ?? 1.0, 0.01, 1.0)
 *      headroom = ceiling - prevCoverage
 *      deltaCoverage = headroom * flow * falloff * grain
 *      newCoverage = prevCoverage + deltaCoverage
 *    This mathematical saturation guarantees that 50+ overlapping dabs never exceed the ceiling,
 *    completely eliminating ugly dark contrast blotches and overlapping crescent artifacts.
 *
 * 2. Continuous Quintic Spray Profile (No Flat Disc Core for Soft Airbrush):
 *    For hardness < 0.5 (Soft Airbrush), the spray follows a smooth quintic atomization cone:
 *      S(d) = (1 - d^2)^p where p = 3.0 * (1.0 - 2.0 * hardness)
 *    Zero flat core, zero slope discontinuities, smooth asymptotic fade to 0 at perimeter.
 *    For hardness >= 0.5 (Standard Round / Manga Ink), solid crisp core with subpixel
 *    cubic Hermite anti-aliasing band.
 *
 * 3. Base Layer Preservation & Multi-Pass Glazing:
 *    When painting over existing pixels, the ledger remembers the pre-stroke state (baseRGBA).
 *    During the active stroke, newCoverage composites smoothly over baseRGBA.
 *    Lifting the stylus commits the stroke; subsequent strokes glaze over the previous state.
 *
 * 4. Zero-GC Invariant:
 *    Zero allocations inside per-pixel inner loops.
 */

import { DabInstance, Rect, clamp } from '../../../utils';
import { TILE_SIZE } from '../../canvas';
import { ColorEngine } from '../../color';
import { TextureEngine } from '../../texture';
import { BrushPreset } from '../../brush-preset';
import { TipShapeEngine } from '../tip-shape';
import { IBrushMaterialEngine, MaterialRenderContext } from './types';

export class StandardMaterial implements IBrushMaterialEngine {
  public readonly engineType = 'standard' as const;
  private static readonly _falloffLut = new Float32Array(512);

  public onEndStroke(_preset: BrushPreset, ctx: MaterialRenderContext): void {
    ctx.ledger?.clear();
  }

  public renderDab(
    dab: DabInstance,
    preset: BrushPreset,
    ctx: MaterialRenderContext
  ): Rect | null {
    if (dab.opacity <= 0.0 || preset.flow <= 0.0) return null;
    const { grid, canvasWidth, canvasHeight, alphaLock, selection, ledger } = ctx;
    const r = dab.radius;
    const pad = Math.ceil(r + 1.0);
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
    const hardness = clamp(dab.hardness, 0.0, 0.99);

    // Profile parameters
    const isSoftAirbrush = hardness < 0.5;
    const quinticPower = isSoftAirbrush ? Math.max(0.5, 3.0 * (1.0 - 2.0 * hardness)) : 1.0;
    const subpixelBand = !isSoftAirbrush
      ? (r > 1.0 ? Math.max(1.0, (1.0 - hardness) * 2.0 * r) : r)
      : 0.0;
    const hardSpan = Math.max(0.0, r - subpixelBand);
    const invSoftSpan = 1.0 / Math.max(0.01, subpixelBand);

    // Precompute 512-entry falloff LUT to eliminate Math.pow and Math.sqrt from the per-pixel inner loop
    const lut = StandardMaterial._falloffLut;
    const invLutSteps = 1.0 / 511.0;
    for (let i = 0; i < 512; i++) {
      const normD2 = i * invLutSteps;
      if (isSoftAirbrush) {
        const oneMinusD2 = Math.max(0.0, 1.0 - normD2);
        lut[i] = Math.pow(oneMinusD2, quinticPower);
      } else {
        const dist = Math.sqrt(normD2) * r;
        if (dist <= hardSpan) {
          lut[i] = 1.0;
        } else {
          const t = Math.min(1.0, (dist - hardSpan) * invSoftSpan);
          lut[i] = Math.max(0.0, 1.0 - t * t * (3.0 - 2.0 * t));
        }
      }
    }

    // Asymptotic stroke ceiling & flow deposit rate
    const ceiling = clamp(dab.opacity, 0.0, 1.0);
    const flow = clamp(preset.flow, 0.0, 1.0);

    // Wet pigment mixing with underlying canvas if enabled
    let paintColor = dab.color;
    if (!dab.erase && dab.wetMix > 0.01) {
      const under = (ctx.baseGrid ?? grid).readPixel(Math.round(dab.x), Math.round(dab.y));
      if (under.a > 16) {
        paintColor = ColorEngine.mixLinear(dab.color, under, dab.wetMix * 0.45);
      }
    }

    const pR = paintColor.r;
    const pG = paintColor.g;
    const pB = paintColor.b;

    const startTx = Math.floor(minX / TILE_SIZE);
    const endTx = Math.floor(maxX / TILE_SIZE);
    const startTy = Math.floor(minY / TILE_SIZE);
    const endTy = Math.floor(maxY / TILE_SIZE);

    const hasTexture = dab.textureId !== 'none' && dab.textureStrength > 0.001;

    for (let ty = startTy; ty <= endTy; ty++) {
      for (let tx = startTx; tx <= endTx; tx++) {
        const tileOriginX = tx * TILE_SIZE;
        const tileOriginY = ty * TILE_SIZE;
        const x0 = Math.max(minX, tileOriginX);
        const x1 = Math.min(maxX, tileOriginX + TILE_SIZE - 1);
        const y0 = Math.max(minY, tileOriginY);
        const y1 = Math.min(maxY, tileOriginY + TILE_SIZE - 1);

        const existingTile = grid.getTile(tx, ty);
        if ((dab.erase || alphaLock) && !existingTile) {
          continue;
        }

        let tileData: Uint8Array | null = null;
        const plane = ledger ? ledger.getOrCreatePlane(tx, ty) : null;
        const isCircular = dab.roundness >= 0.99;
        const rSq = r * r;

        for (let py = y0; py <= y1; py++) {
          const dy = py + 0.5 - dab.y;
          const dySq = dy * dy;

          if (isCircular && dySq >= rSq) {
            continue;
          }

          let rowX0 = x0;
          let rowX1 = x1;
          if (isCircular) {
            const dxSpan = Math.sqrt(rSq - dySq);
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

            let normDistSq: number;
            let rx = 0;
            let ry = 0;
            if (isCircular) {
              const dx = px + 0.5 - dab.x;
              normDistSq = (dx * dx + dySq) * (invRadius * invRadius);
              if (normDistSq >= 1.0) continue;
              if (dab.tipShapeId && dab.tipShapeId !== 'round') {
                rx = dx * invRadius;
                ry = dy * invRadius;
              }
            } else {
              const dx = px + 0.5 - dab.x;
              rx = (dx * cosA - dySinA) * invRadius;
              ry = (dx * sinA + dyCosA) * invRadius * invRoundness;
              normDistSq = rx * rx + ry * ry;
              if (normDistSq >= 1.0) continue;
            }

            const lutIdx = (normDistSq * 511) | 0;
            let falloff = lut[lutIdx];

            if (dab.tipShapeId && dab.tipShapeId !== 'round') {
              const tipFactor = TipShapeEngine.sampleTip(dab.tipShapeId as any, rx, ry, hardness);
              if (tipFactor <= 0.001) continue;
              falloff *= tipFactor;
            }

            const grain = hasTexture
              ? TextureEngine.samplePaperGrain(px, py, dab.textureId, dab.textureStrength)
              : 1.0;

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
              const headroom = ceiling - prevCov;
              if (headroom <= 0.0005) {
                continue; // Already at or above stroke ceiling
              }

              const delta = headroom * flow * falloff * grain;
              if (delta <= 0.0005) {
                continue;
              }

              const newCov = Math.min(ceiling, prevCov + delta);
              plane.coverage[pIdx] = newCov;

              const baseAlpha = plane.baseA[pIdx] / 255.0;
              const baseR = plane.baseR[pIdx];
              const baseG = plane.baseG[pIdx];
              const baseB = plane.baseB[pIdx];

              if (dab.erase) {
                const targetA = baseAlpha * (1.0 - newCov);
                tileData[bIdx + 3] = clamp(Math.round(targetA * 255), 0, 255);
                if (tileData[bIdx + 3] === 0) {
                  tileData[bIdx] = 0;
                  tileData[bIdx + 1] = 0;
                  tileData[bIdx + 2] = 0;
                }
              } else if (alphaLock) {
                tileData[bIdx] = clamp(Math.round(baseR + (pR - baseR) * newCov), 0, 255);
                tileData[bIdx + 1] = clamp(Math.round(baseG + (pG - baseG) * newCov), 0, 255);
                tileData[bIdx + 2] = clamp(Math.round(baseB + (pB - baseB) * newCov), 0, 255);
              } else {
                if (baseAlpha <= 0.001) {
                  // Pure airbrush deposit on fresh/transparent surface
                  tileData[bIdx] = pR;
                  tileData[bIdx + 1] = pG;
                  tileData[bIdx + 2] = pB;
                  tileData[bIdx + 3] = clamp(Math.round(newCov * 255), 0, 255);
                } else {
                  // Optical compositing over dried pre-stroke base layer
                  const outA = newCov + baseAlpha * (1.0 - newCov);
                  if (outA > 0.0001) {
                    const invOutA = 1.0 / outA;
                    const outR = (pR * newCov + baseR * baseAlpha * (1.0 - newCov)) * invOutA;
                    const outG = (pG * newCov + baseG * baseAlpha * (1.0 - newCov)) * invOutA;
                    const outB = (pB * newCov + baseB * baseAlpha * (1.0 - newCov)) * invOutA;
                    tileData[bIdx] = clamp(Math.round(outR), 0, 255);
                    tileData[bIdx + 1] = clamp(Math.round(outG), 0, 255);
                    tileData[bIdx + 2] = clamp(Math.round(outB), 0, 255);
                    tileData[bIdx + 3] = clamp(Math.round(outA * 255), 0, 255);
                  }
                }
              }
            } else {
              // Direct fallback mode (e.g. standalone test invocation without ledger)
              const srcAlpha = clamp(ceiling * falloff * grain, 0.0, 1.0);
              if (srcAlpha <= 0.002) {
                continue;
              }

              if (dab.erase) {
                const outA = dstA * (1.0 - srcAlpha);
                tileData[bIdx + 3] = clamp(Math.round(outA * 255), 0, 255);
                if (tileData[bIdx + 3] === 0) {
                  tileData[bIdx] = 0;
                  tileData[bIdx + 1] = 0;
                  tileData[bIdx + 2] = 0;
                }
              } else if (alphaLock) {
                tileData[bIdx] = clamp(Math.round(dstR + (pR - dstR) * srcAlpha), 0, 255);
                tileData[bIdx + 1] = clamp(Math.round(dstG + (pG - dstG) * srcAlpha), 0, 255);
                tileData[bIdx + 2] = clamp(Math.round(dstB + (pB - dstB) * srcAlpha), 0, 255);
              } else {
                const outA = srcAlpha + dstA * (1.0 - srcAlpha);
                if (outA > 0.0001) {
                  const invOutA = 1.0 / outA;
                  const outR = (pR * srcAlpha + dstR * dstA * (1.0 - srcAlpha)) * invOutA;
                  const outG = (pG * srcAlpha + dstG * dstA * (1.0 - srcAlpha)) * invOutA;
                  const outB = (pB * srcAlpha + dstB * dstA * (1.0 - srcAlpha)) * invOutA;
                  tileData[bIdx] = clamp(Math.round(outR), 0, 255);
                  tileData[bIdx + 1] = clamp(Math.round(outG), 0, 255);
                  tileData[bIdx + 2] = clamp(Math.round(outB), 0, 255);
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
