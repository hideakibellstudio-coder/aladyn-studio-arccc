/**
 * ARCcC Pillar 1 - Core Level 8: Brush Engine & Rasterizer
 * Converts PointerSamples + BrushPreset into DabInstances and rasterizes them
 * directly into the 128x128 SparseTileGrid.
 * Law 1: The stroke is sacred. Law 2: Every document pixel lives in the SparseTileGrid.
 */

import {
  ColorRGBA,
  DabInstance,
  PointerSample,
  Rect,
  SymmetryMode,
  clamp,
} from '../../utils';
import { computeSymmetryPoints } from '../math';
import { TextureEngine } from '../texture';
import { ColorEngine } from '../color';
import { SparseTileGrid, TILE_SIZE } from '../canvas';
import { SelectionMask } from '../selection';
import { BrushPreset } from '../brush-preset';

export class BrushEngine {
  /**
   * Builds one or more symmetrical DabInstances from a stabilized PointerSample.
   */
  public static buildDabsForSample(
    sample: PointerSample,
    trajectoryAngleRad: number,
    preset: BrushPreset,
    activeColor: ColorRGBA,
    canvasWidth: number,
    canvasHeight: number,
    symmetry: SymmetryMode
  ): DabInstance[] {
    const pressure = clamp(sample.pressure, 0.05, 1.0);
    const sizeFactor = preset.pressureSize
      ? preset.minSizeRatio + (1.0 - preset.minSizeRatio) * pressure
      : 1.0;
    const radius = Math.max(0.5, (preset.sizePx * sizeFactor) * 0.5);

    const opacityFactor = preset.pressureOpacity ? pressure : 1.0;
    const dabOpacity = clamp(preset.opacity * preset.flow * opacityFactor, 0.01, 1.0);

    const baseAngleRad = (preset.angleDeg * Math.PI) / 180;
    const finalAngleRad = preset.followTrajectory ? trajectoryAngleRad + baseAngleRad : baseAngleRad;

    const symPoints = computeSymmetryPoints(
      { x: sample.x, y: sample.y },
      canvasWidth,
      canvasHeight,
      symmetry
    );

    return symPoints.map((pt) => ({
      x: pt.x,
      y: pt.y,
      radius,
      opacity: dabOpacity,
      hardness: preset.hardness,
      angleRad: finalAngleRad,
      roundness: preset.roundness,
      color: activeColor,
      erase: preset.isEraser,
      textureId: preset.textureId,
      textureStrength: preset.textureStrength,
      wetMix: preset.wetMix,
    }));
  }

  /**
   * Rasterizes a single DabInstance onto a target SparseTileGrid.
   * Respects canvas bounds, SelectionMask, and Alpha Lock.
   */
  public static rasterizeDab(
    grid: SparseTileGrid,
    dab: DabInstance,
    canvasWidth: number,
    canvasHeight: number,
    alphaLock: boolean,
    selection?: SelectionMask
  ): Rect | null {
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
    const hardThreshold = clamp(dab.hardness, 0.0, 0.99);
    const invSoftSpan = 1.0 / (1.0 - hardThreshold);

    // Optional wet pickup color at dab center
    let paintColor = dab.color;
    if (!dab.erase && dab.wetMix > 0.01) {
      const under = grid.readPixel(Math.round(dab.x), Math.round(dab.y));
      if (under.a > 16) {
        paintColor = ColorEngine.mixLinear(dab.color, under, dab.wetMix * 0.45);
      }
    }

    // Iterate tile-by-tile for cache locality and minimal ensureUnique calls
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

        // If erasing or alpha-locked, skip unallocated tiles (Law 12)
        const existingTile = grid.getTile(tx, ty);
        if ((dab.erase || alphaLock) && !existingTile) {
          continue;
        }

        let tileData: Uint8Array | null = null;
        const hasTexture = dab.textureId !== 'none' && dab.textureStrength > 0.001;
        const hardThresholdSq = hardThreshold * hardThreshold;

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

            let falloff = 1.0;
            if (normDistSq > hardThresholdSq) {
              const normDist = Math.sqrt(normDistSq);
              const t = (normDist - hardThreshold) * invSoftSpan;
              // Smooth hermite falloff
              falloff = 1.0 - t * t * (3.0 - 2.0 * t);
            }

            const grain = hasTexture
              ? TextureEngine.samplePaperGrain(px, py, dab.textureId, dab.textureStrength)
              : 1.0;

            const srcAlpha = clamp(dab.opacity * falloff * grain, 0.0, 1.0);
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

            if (dab.erase) {
              // True alpha erase (Manifesto Section 16.9: never paint white for eraser)
              const outA = dstA * (1.0 - srcAlpha);
              tileData[idx + 3] = clamp(Math.round(outA * 255), 0, 255);
              if (tileData[idx + 3] === 0) {
                tileData[idx] = 0;
                tileData[idx + 1] = 0;
                tileData[idx + 2] = 0;
              }
            } else if (alphaLock) {
              if (dstA <= 0.001) continue;
              tileData[idx] = clamp(Math.round(dstR + (paintColor.r - dstR) * srcAlpha), 0, 255);
              tileData[idx + 1] = clamp(Math.round(dstG + (paintColor.g - dstG) * srcAlpha), 0, 255);
              tileData[idx + 2] = clamp(Math.round(dstB + (paintColor.b - dstB) * srcAlpha), 0, 255);
            } else {
              // Straight-alpha storage with premultiplied math to avoid dark halos (Manifesto Section 6)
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

  /**
   * Contiguous Flood Fill (Bucket Tool) directly into the SparseTileGrid.
   * Respects SelectionMask bounds and layer Alpha Lock (Law 5 & Law 12).
   */
  public static floodFill(
    grid: SparseTileGrid,
    startX: number,
    startY: number,
    fillColor: ColorRGBA,
    tolerance: number,
    canvasWidth: number,
    canvasHeight: number,
    alphaLock: boolean = false,
    selection?: SelectionMask
  ): Rect | null {
    const sx = clamp(Math.floor(startX), 0, canvasWidth - 1);
    const sy = clamp(Math.floor(startY), 0, canvasHeight - 1);

    if (selection && !selection.isSelected(sx, sy)) {
      return null;
    }

    const target = grid.readPixel(sx, sy);
    if (alphaLock && target.a === 0) {
      return null;
    }

    if (
      Math.abs(target.r - fillColor.r) <= 1 &&
      Math.abs(target.g - fillColor.g) <= 1 &&
      Math.abs(target.b - fillColor.b) <= 1 &&
      (alphaLock || Math.abs(target.a - fillColor.a) <= 1)
    ) {
      return null;
    }

    // Constrain BFS bounding box to active non-inverted SelectionMask when present
    const selRect =
      selection && selection.activeRect && !selection.isInverted
        ? selection.activeRect
        : { x: 0, y: 0, width: canvasWidth, height: canvasHeight };

    const boundMinX = clamp(selRect.x, 0, canvasWidth - 1);
    const boundMinY = clamp(selRect.y, 0, canvasHeight - 1);
    const boundMaxX = clamp(selRect.x + selRect.width - 1, 0, canvasWidth - 1);
    const boundMaxY = clamp(selRect.y + selRect.height - 1, 0, canvasHeight - 1);

    const boxW = boundMaxX - boundMinX + 1;
    const boxH = boundMaxY - boundMinY + 1;
    if (boxW <= 0 || boxH <= 0) return null;

    const visited = new Uint8Array(boxW * boxH);
    const queue = new Int32Array(boxW * boxH);
    let head = 0;
    let tail = 0;

    const localStartIdx = (sy - boundMinY) * boxW + (sx - boundMinX);
    visited[localStartIdx] = 1;
    queue[tail++] = localStartIdx;

    let minX = sx;
    let maxX = sx;
    let minY = sy;
    let maxY = sy;

    const tol = clamp(tolerance, 0, 255);
    const fr = clamp(fillColor.r, 0, 255);
    const fg = clamp(fillColor.g, 0, 255);
    const fb = clamp(fillColor.b, 0, 255);
    const fa = clamp(fillColor.a, 0, 255);

    while (head < tail) {
      const curr = queue[head++];
      const lxBox = curr % boxW;
      const lyBox = (curr / boxW) | 0;
      const cx = boundMinX + lxBox;
      const cy = boundMinY + lyBox;

      const { tx, ty, lx, ly } = SparseTileGrid.pixelToTileCoord(cx, cy);
      const tileData = grid.getOrCreateMutableTile(tx, ty);
      const tOff = (ly * TILE_SIZE + lx) * 4;

      tileData[tOff] = fr;
      tileData[tOff + 1] = fg;
      tileData[tOff + 2] = fb;
      if (!alphaLock) {
        tileData[tOff + 3] = fa;
      }

      if (cx < minX) minX = cx;
      if (cx > maxX) maxX = cx;
      if (cy < minY) minY = cy;
      if (cy > maxY) maxY = cy;

      const nCoords = [
        cx > boundMinX ? [cx - 1, cy, curr - 1] : null,
        cx < boundMaxX ? [cx + 1, cy, curr + 1] : null,
        cy > boundMinY ? [cx, cy - 1, curr - boxW] : null,
        cy < boundMaxY ? [cx, cy + 1, curr + boxW] : null,
      ];

      for (let i = 0; i < 4; i++) {
        const n = nCoords[i];
        if (!n) continue;
        const [nx, ny, nIdx] = n;
        if (visited[nIdx]) continue;
        if (selection && !selection.isSelected(nx, ny)) {
          visited[nIdx] = 1;
          continue;
        }
        const px = grid.readPixel(nx, ny);
        if (alphaLock && px.a === 0) {
          visited[nIdx] = 1;
          continue;
        }
        const diff = Math.max(
          Math.abs(px.r - target.r),
          Math.abs(px.g - target.g),
          Math.abs(px.b - target.b),
          alphaLock ? 0 : Math.abs(px.a - target.a)
        );
        if (diff <= tol) {
          visited[nIdx] = 1;
          queue[tail++] = nIdx;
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
