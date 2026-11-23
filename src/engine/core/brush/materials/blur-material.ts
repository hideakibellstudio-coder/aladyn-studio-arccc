/**
 * ARCcC Pillar 1 - Core Level 8: Dual-Filtering Pyramid Blur Engine
 * Inspired by reference pincel_simulator.py:
 * Downsample 4x (box/area filter) + Bilinear Upsample with C1 continuous interpolation.
 *
 * Performance & Visual Characteristics:
 * 1. Dual-Filtering Pyramid: Scales sub-ROI down by factor (0.25x for default radius)
 *    and upsamples back via continuous bilinear interpolation, producing a creamy,
 *    rich optical defocus without moiré artifacts.
 * 2. 0-GC Allocation Invariant: Uses flat static reusable Float32Array scratch buffers.
 * 3. Premultiplied Alpha Math: Prevents dark/black fringe halos around transparent boundaries.
 * 4. Paper Layer Integration: Seamlessly diffuses strokes over canvas/paper background.
 * 5. Cumulative Softening: Evaluates against active grid state, allowing artists to
 *    scrub back and forth to dissolve hard boundaries naturally.
 */

import { DabInstance, Rect, clamp } from '../../../utils';
import { TILE_SIZE, SparseTileGrid } from '../../canvas';
import { BrushPreset } from '../../brush-preset';
import { TipShapeEngine } from '../tip-shape';
import { IBrushMaterialEngine, MaterialRenderContext } from './types';

export class BlurMaterial implements IBrushMaterialEngine {
  public readonly engineType = 'blur' as const;

  // Reusable static scratch buffers to maintain strict 0-GC allocation invariant
  private static _scratchInR = new Float32Array(16384);
  private static _scratchInG = new Float32Array(16384);
  private static _scratchInB = new Float32Array(16384);
  private static _scratchInA = new Float32Array(16384);

  private static _scratchDownR = new Float32Array(4096);
  private static _scratchDownG = new Float32Array(4096);
  private static _scratchDownB = new Float32Array(4096);
  private static _scratchDownA = new Float32Array(4096);

  private static _ensureCapacity(subSize: number, downSize: number): void {
    if (this._scratchInR.length < subSize) {
      const nextSub = Math.max(subSize, this._scratchInR.length * 2);
      this._scratchInR = new Float32Array(nextSub);
      this._scratchInG = new Float32Array(nextSub);
      this._scratchInB = new Float32Array(nextSub);
      this._scratchInA = new Float32Array(nextSub);
    }
    if (this._scratchDownR.length < downSize) {
      const nextDown = Math.max(downSize, this._scratchDownR.length * 2);
      this._scratchDownR = new Float32Array(nextDown);
      this._scratchDownG = new Float32Array(nextDown);
      this._scratchDownB = new Float32Array(nextDown);
      this._scratchDownA = new Float32Array(nextDown);
    }
  }

  // Fast direct tile pixel reading cache
  private _cachedTileTx = -999999;
  private _cachedTileTy = -999999;
  private _cachedTileData: Uint8Array | null = null;
  private _readR = 0;
  private _readG = 0;
  private _readB = 0;
  private _readA = 0;

  private _readPixelFast(grid: SparseTileGrid, px: number, py: number): void {
    const ix = Math.floor(px);
    const iy = Math.floor(py);
    const tx = Math.floor(ix / TILE_SIZE);
    const ty = Math.floor(iy / TILE_SIZE);

    if (tx !== this._cachedTileTx || ty !== this._cachedTileTy) {
      this._cachedTileTx = tx;
      this._cachedTileTy = ty;
      const tile = grid.getTile(tx, ty);
      this._cachedTileData = tile ? tile.view() : null;
    }

    const tile = this._cachedTileData;
    if (!tile) {
      this._readR = 0;
      this._readG = 0;
      this._readB = 0;
      this._readA = 0;
      return;
    }

    const lx = ((ix % TILE_SIZE) + TILE_SIZE) % TILE_SIZE;
    const ly = ((iy % TILE_SIZE) + TILE_SIZE) % TILE_SIZE;
    const idx = (ly * TILE_SIZE + lx) * 4;
    this._readR = tile[idx];
    this._readG = tile[idx + 1];
    this._readB = tile[idx + 2];
    this._readA = tile[idx + 3];
  }

  public renderDab(
    dab: DabInstance,
    preset: BrushPreset,
    ctx: MaterialRenderContext
  ): Rect | null {
    const { grid, canvasWidth, canvasHeight, alphaLock, selection, paperColor } = ctx;
    const r = dab.radius;
    if (r <= 0.2) return null;

    const radiusSetting = clamp(preset.blurParams?.blurRadius ?? 2, 1, 5);
    const strength = clamp(preset.blurParams?.blurStrength ?? 0.75, 0.0, 1.0);

    const pad = Math.ceil(r + 1);
    const minX = clamp(Math.floor(dab.x - pad), 0, canvasWidth - 1);
    const maxX = clamp(Math.ceil(dab.x + pad), 0, canvasWidth - 1);
    const minY = clamp(Math.floor(dab.y - pad), 0, canvasHeight - 1);
    const maxY = clamp(Math.ceil(dab.y + pad), 0, canvasHeight - 1);

    const w = maxX - minX + 1;
    const h = maxY - minY + 1;
    if (w <= 2 || h <= 2) {
      return null;
    }

    // Pyramid Downsampling Scale:
    // radiusSetting 1: 0.50 (mild focus)
    // radiusSetting 2: 0.25 (reference blur, 4x downsample from pincel_simulator.py)
    // radiusSetting 3: 0.166 (deep creamy blend)
    // radiusSetting 4: 0.125 (painterly wash)
    // radiusSetting 5: 0.09 (heavy bokeh defocus)
    const scale = clamp(0.5 / radiusSetting, 0.08, 0.5);
    const downW = Math.max(2, Math.round(w * scale));
    const downH = Math.max(2, Math.round(h * scale));

    const subPixels = w * h;
    const downPixels = downW * downH;
    BlurMaterial._ensureCapacity(subPixels, downPixels);

    const inR = BlurMaterial._scratchInR;
    const inG = BlurMaterial._scratchInG;
    const inB = BlurMaterial._scratchInB;
    const inA = BlurMaterial._scratchInA;
    const downR = BlurMaterial._scratchDownR;
    const downG = BlurMaterial._scratchDownG;
    const downB = BlurMaterial._scratchDownB;
    const downA = BlurMaterial._scratchDownA;

    // Reset tile read cache
    this._cachedTileTx = -999999;
    this._cachedTileTy = -999999;
    this._cachedTileData = null;

    // 1. Extract sub-ROI pixels into premultiplied float plane
    for (let ry = 0; ry < h; ry++) {
      const gy = minY + ry;
      const rowOffset = ry * w;
      for (let rx = 0; rx < w; rx++) {
        const gx = minX + rx;
        this._readPixelFast(grid, gx, gy);

        const aNorm = this._readA / 255.0;
        const idx = rowOffset + rx;
        // Premultiplied alpha prevents black fringes
        inR[idx] = this._readR * aNorm;
        inG[idx] = this._readG * aNorm;
        inB[idx] = this._readB * aNorm;
        inA[idx] = this._readA;
      }
    }

    // 2. Pyramid Downsample (Area Box Averaging)
    for (let dy = 0; dy < downH; dy++) {
      const sy0 = Math.floor((dy * h) / downH);
      const sy1 = Math.min(h - 1, Math.floor(((dy + 1) * h) / downH));
      const dRow = dy * downW;

      for (let dx = 0; dx < downW; dx++) {
        const sx0 = Math.floor((dx * w) / downW);
        const sx1 = Math.min(w - 1, Math.floor(((dx + 1) * w) / downW));

        let sumR = 0.0;
        let sumG = 0.0;
        let sumB = 0.0;
        let sumA = 0.0;
        let count = 0;

        for (let sy = sy0; sy <= sy1; sy++) {
          const sRow = sy * w;
          for (let sx = sx0; sx <= sx1; sx++) {
            const sIdx = sRow + sx;
            sumR += inR[sIdx];
            sumG += inG[sIdx];
            sumB += inB[sIdx];
            sumA += inA[sIdx];
            count++;
          }
        }

        const invCount = count > 0 ? 1.0 / count : 1.0;
        const dIdx = dRow + dx;
        downR[dIdx] = sumR * invCount;
        downG[dIdx] = sumG * invCount;
        downB[dIdx] = sumB * invCount;
        downA[dIdx] = sumA * invCount;
      }
    }

    // 3. Bilinear Upsample on demand & Composite into active Sparse Tiles
    const invRadius = 1.0 / Math.max(0.5, r);
    const hardness = clamp(dab.hardness, 0.0, 0.95);
    const subpixelBand = r > 1.0 ? Math.max(1.0, (1.0 - hardness) * r + 1.0) : r;
    const hardSpan = Math.max(0.0, r - subpixelBand);
    const invSoftSpan = 1.0 / Math.max(0.1, subpixelBand);

    const cosA = Math.cos(dab.angleRad);
    const sinA = Math.sin(dab.angleRad);
    const roundness = Math.max(0.01, dab.roundness);

    const startTx = Math.floor(minX / TILE_SIZE);
    const endTx = Math.floor(maxX / TILE_SIZE);
    const startTy = Math.floor(minY / TILE_SIZE);
    const endTy = Math.floor(maxY / TILE_SIZE);

    for (let ty = startTy; ty <= endTy; ty++) {
      for (let tx = startTx; tx <= endTx; tx++) {
        const existingTile = grid.getTile(tx, ty);
        if (alphaLock && !existingTile) {
          continue;
        }

        const tileOriginX = tx * TILE_SIZE;
        const tileOriginY = ty * TILE_SIZE;
        const x0 = Math.max(minX, tileOriginX);
        const x1 = Math.min(maxX, tileOriginX + TILE_SIZE - 1);
        const y0 = Math.max(minY, tileOriginY);
        const y1 = Math.min(maxY, tileOriginY + TILE_SIZE - 1);

        let tileData: Uint8Array | null = null;

        for (let py = y0; py <= y1; py++) {
          const dy = py + 0.5 - dab.y;
          const ry = py - minY;

          for (let px = x0; px <= x1; px++) {
            if (selection && !selection.isSelected(px, py)) {
              continue;
            }

            const dx = px + 0.5 - dab.x;

            // Elliptical & rotational distance check
            const rotX = dx * cosA + dy * sinA;
            const rotY = (-dx * sinA + dy * cosA) / roundness;
            const distSq = rotX * rotX + rotY * rotY;
            const normDistSq = distSq * invRadius * invRadius;
            if (normDistSq >= 1.0) {
              continue;
            }

            // Continuous hermite shape falloff
            let shape = 1.0;
            const dist = Math.sqrt(distSq);
            if (dist > hardSpan) {
              const t = (dist - hardSpan) * invSoftSpan;
              shape = 1.0 - t * t * (3.0 - 2.0 * t);
            }

            if (dab.tipShapeId && dab.tipShapeId !== 'round') {
              const tipFactor = TipShapeEngine.sampleTip(dab.tipShapeId as any, rotX * invRadius, rotY * invRadius, hardness);
              if (tipFactor <= 0.001) continue;
              shape *= tipFactor;
            }

            const blurWeight = clamp(dab.opacity * shape * strength, 0.0, 1.0);
            if (blurWeight <= 0.002) {
              continue;
            }

            // Continuous Bilinear Upsampling from Low-Res Downsampled Grid
            const rx = px - minX;
            const gx = ((rx + 0.5) / w) * downW - 0.5;
            const gy = ((ry + 0.5) / h) * downH - 0.5;

            const bx0 = clamp(Math.floor(gx), 0, downW - 1);
            const by0 = clamp(Math.floor(gy), 0, downH - 1);
            const bx1 = Math.min(downW - 1, bx0 + 1);
            const by1 = Math.min(downH - 1, by0 + 1);
            const fx = clamp(gx - bx0, 0.0, 1.0);
            const fy = clamp(gy - by0, 0.0, 1.0);

            const w00 = (1.0 - fx) * (1.0 - fy);
            const w10 = fx * (1.0 - fy);
            const w01 = (1.0 - fx) * fy;
            const w11 = fx * fy;

            const idx00 = by0 * downW + bx0;
            const idx10 = by0 * downW + bx1;
            const idx01 = by1 * downW + bx0;
            const idx11 = by1 * downW + bx1;

            const bR = downR[idx00] * w00 + downR[idx10] * w10 + downR[idx01] * w01 + downR[idx11] * w11;
            const bG = downG[idx00] * w00 + downG[idx10] * w10 + downG[idx01] * w01 + downG[idx11] * w11;
            const bB = downB[idx00] * w00 + downB[idx10] * w10 + downB[idx01] * w01 + downB[idx11] * w11;
            const bA = downA[idx00] * w00 + downA[idx10] * w10 + downA[idx01] * w01 + downA[idx11] * w11;

            if (!tileData) {
              tileData = grid.getOrCreateMutableTile(tx, ty);
            }

            const lx = px - tileOriginX;
            const ly = py - tileOriginY;
            const idx = (ly * TILE_SIZE + lx) * 4;

            const dstR = tileData[idx];
            const dstG = tileData[idx + 1];
            const dstB = tileData[idx + 2];
            const dstA = tileData[idx + 3];

            if (alphaLock && dstA === 0) {
              continue;
            }

            // Un-premultiply alpha to recover pristine optical RGB
            const aNorm = bA / 255.0;
            let targetR: number;
            let targetG: number;
            let targetB: number;
            let targetA: number;

            if (aNorm > 0.002) {
              targetR = clamp(Math.round(bR / aNorm), 0, 255);
              targetG = clamp(Math.round(bG / aNorm), 0, 255);
              targetB = clamp(Math.round(bB / aNorm), 0, 255);
              targetA = clamp(Math.round(bA), 0, 255);
            } else {
              targetR = paperColor ? paperColor.r : dstR;
              targetG = paperColor ? paperColor.g : dstG;
              targetB = paperColor ? paperColor.b : dstB;
              targetA = 0;
            }

            tileData[idx] = clamp(Math.round(dstR + (targetR - dstR) * blurWeight), 0, 255);
            tileData[idx + 1] = clamp(Math.round(dstG + (targetG - dstG) * blurWeight), 0, 255);
            tileData[idx + 2] = clamp(Math.round(dstB + (targetB - dstB) * blurWeight), 0, 255);
            if (!alphaLock) {
              tileData[idx + 3] = clamp(Math.round(dstA + (targetA - dstA) * blurWeight), 0, 255);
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
