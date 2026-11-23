/**
 * ARCcC Pillar 1 - Core Level 8: Premium Artistic Eraser Engine
 * Subtractive alpha eraser respecting Layer Alpha Lock, Manifesto §16.9 and Law 12.
 *
 * Characteristics:
 * 1. Razor-Sharp Subpixel Anti-Aliasing: Continuous Hermite falloff band eliminates
 *    staircase / jagged stepping artifacts even at 100% hardness.
 * 2. RGB Pigment Preservation: Pure alpha subtraction without black fringing;
 *    prevents dark halo artifacts during subsequent blurring, blending or repainting.
 * 3. Law 12 Sparse Tile Pruning: Automatically prunes completely cleared tiles on stroke end,
 *    reclaiming RAM and optimizing layer compositing throughput.
 * 4. Paper Tooth Grain Interplay: Textured erasers preferentially lift pigment off paper peaks.
 * 5. Elliptical & Rotational Dynamics: Full support for angled, non-circular eraser geometry.
 */

import { DabInstance, Rect, clamp } from '../../../utils';
import { TILE_SIZE } from '../../canvas';
import { TextureEngine } from '../../texture';
import { BrushPreset } from '../../brush-preset';
import { TipShapeEngine } from '../tip-shape';
import { IBrushMaterialEngine, MaterialRenderContext } from './types';

export class EraserMaterial implements IBrushMaterialEngine {
  public readonly engineType = 'eraser' as const;

  public renderDab(
    dab: DabInstance,
    _preset: BrushPreset,
    ctx: MaterialRenderContext
  ): Rect | null {
    const { grid, canvasWidth, canvasHeight, alphaLock, selection } = ctx;

    // Manifesto §16.9: An eraser does nothing on an Alpha Locked layer
    if (alphaLock) {
      return null;
    }

    const r = dab.radius;
    if (r <= 0.1) {
      return null;
    }

    const pad = Math.ceil(r + 1);
    const minX = clamp(Math.floor(dab.x - pad), 0, canvasWidth - 1);
    const maxX = clamp(Math.ceil(dab.x + pad), 0, canvasWidth - 1);
    const minY = clamp(Math.floor(dab.y - pad), 0, canvasHeight - 1);
    const maxY = clamp(Math.ceil(dab.y + pad), 0, canvasHeight - 1);

    if (maxX < minX || maxY < minY) {
      return null;
    }

    const cosA = Math.cos(dab.angleRad);
    const sinA = Math.sin(dab.angleRad);
    const roundness = Math.max(0.01, dab.roundness);

    // Continuous Subpixel Hermite Falloff (zero-stepping guarantee)
    const hardness = clamp(dab.hardness, 0.0, 0.98);
    const subpixelBand = r > 1.0 ? Math.max(1.0, (1.0 - hardness) * r + 1.0) : r;
    const hardSpan = Math.max(0.0, r - subpixelBand);
    const hardSpanSq = hardSpan * hardSpan;
    const invSoftSpan = 1.0 / Math.max(0.1, subpixelBand);

    const hasTexture = dab.textureId !== 'none' && dab.textureStrength > 0.001;

    const startTx = Math.floor(minX / TILE_SIZE);
    const endTx = Math.floor(maxX / TILE_SIZE);
    const startTy = Math.floor(minY / TILE_SIZE);
    const endTy = Math.floor(maxY / TILE_SIZE);

    for (let ty = startTy; ty <= endTy; ty++) {
      for (let tx = startTx; tx <= endTx; tx++) {
        const existingTile = grid.getTile(tx, ty);
        if (!existingTile) {
          // Erasing an unallocated tile is a no-op (Law 12)
          continue;
        }

        const tileOriginX = tx * TILE_SIZE;
        const tileOriginY = ty * TILE_SIZE;
        const x0 = Math.max(minX, tileOriginX);
        const x1 = Math.min(maxX, tileOriginX + TILE_SIZE - 1);
        const y0 = Math.max(minY, tileOriginY);
        const y1 = Math.min(maxY, tileOriginY + TILE_SIZE - 1);

        let tileData: Uint8Array | null = null;
        const isCircular = roundness >= 0.99;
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

          for (let px = rowX0; px <= rowX1; px++) {
            if (selection && !selection.isSelected(px, py)) {
              continue;
            }

            const dx = px + 0.5 - dab.x;

            // Elliptical & rotational distance check
            let distSq: number;
            let rotX = 0;
            let rotY = 0;
            if (isCircular) {
              distSq = dx * dx + dySq;
              if (distSq >= rSq) continue;
              if (dab.tipShapeId && dab.tipShapeId !== 'round') {
                rotX = dx;
                rotY = dy;
              }
            } else {
              rotX = dx * cosA + dy * sinA;
              rotY = (-dx * sinA + dy * cosA) / roundness;
              distSq = rotX * rotX + rotY * rotY;
              if (distSq >= rSq) continue;
            }

            let falloff = 1.0;
            if (distSq > hardSpanSq) {
              const dist = Math.sqrt(distSq);
              const t = (dist - hardSpan) * invSoftSpan;
              falloff = 1.0 - t * t * (3.0 - 2.0 * t);
            }

            if (dab.tipShapeId && dab.tipShapeId !== 'round') {
              const tipFactor = TipShapeEngine.sampleTip(dab.tipShapeId as any, rotX / r, rotY / r, hardness);
              if (tipFactor <= 0.001) continue;
              falloff *= tipFactor;
            }

            const grain = hasTexture
              ? TextureEngine.samplePaperGrain(px, py, dab.textureId, dab.textureStrength)
              : 1.0;

            const erasePower = clamp(dab.opacity * falloff * grain, 0.0, 1.0);
            if (erasePower <= 0.002) {
              continue;
            }

            if (!tileData) {
              tileData = grid.getOrCreateMutableTile(tx, ty);
            }

            const lx = px - tileOriginX;
            const ly = py - tileOriginY;
            const idx = (ly * TILE_SIZE + lx) * 4;

            const dstA = tileData[idx + 3];
            if (dstA === 0) {
              continue;
            }

            // Pure subtractive alpha reduction
            const outA = Math.round(dstA * (1.0 - erasePower));
            tileData[idx + 3] = clamp(outA, 0, 255);
            // RGB is preserved to prevent dark/black fringing on anti-aliased boundaries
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

  public onEndStroke(_preset: BrushPreset, ctx: MaterialRenderContext): void {
    // Law 12: Automatically prune tiles where all pixels were erased to alpha 0
    ctx.grid.pruneEmptyTiles();
  }
}
