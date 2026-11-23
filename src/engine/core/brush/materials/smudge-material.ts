/**
 * ARCcC Pillar 1 - Core Level 8: Smudge Material
 * Semi-Lagrangian 2D spatial pigment transport and conveyor-belt color blending.
 *
 * Physical Model:
 * 1. 2D Spatial Tip Reservoir: Maintains a normalized (u, v) ∈ [-1, 1] pigment buffer
 *    retaining spatial 2D patterns (hair strands, textures, color gradients) along the stroke.
 * 2. Resolution & Pressure Independence: Normalized tip coordinates ensure stylus pressure
 *    changes dynamically resize the dab footprint without wiping or resetting carried pigment.
 * 3. Continuous Bilinear Interpolation (Anti-Aliasing): Subpixel C^1 smooth reservoir sampling
 *    completely eliminates discrete nearest-neighbor quantization, stepping and 2D moiré checkerboard artifacts.
 * 4. Two-Pass Sequential Advection: Pass 1 stamps onto canvas reading immutably from the reservoir;
 *    Pass 2 sequentially dilutes canvas paint back into the reservoir without in-loop mutation feedback.
 * 5. Conveyor-Belt Dilution (colorPickup): New canvas paint encountered along the stroke path
 *    is progressively absorbed back into the tip reservoir modulated by dab shape falloff.
 * 6. Smudge Stretch (smudgeStretch): Governs the drag decay distance before carried paint dissolves.
 * 7. Premultiplied Alpha Math: Prevents dark or grayish halos when blending across transparent boundaries.
 * 8. Zero GC Overhead: Pre-allocated typed arrays eliminate per-dab allocations.
 */

import { ColorRGBA, DabInstance, Rect, clamp, lerp } from '../../../utils';
import { SparseTileGrid, TILE_SIZE } from '../../canvas';
import { BrushPreset } from '../../brush-preset';
import { TipShapeEngine } from '../tip-shape';
import { IBrushMaterialEngine, MaterialRenderContext } from './types';

const RESERVOIR_RES = 64;

export class SmudgeMaterial implements IBrushMaterialEngine {
  public readonly engineType = 'smudge' as const;

  // Pre-allocated normalized tip reservoir (64x64 RGBA float buffer = 16k floats = 64 KiB, zero GC)
  private readonly _tipBuffer = new Float32Array(RESERVOIR_RES * RESERVOIR_RES * 4);
  private _hasCarried = false;
  private _globalAlpha = 1.0;

  private _lastX = 0;
  private _lastY = 0;
  private _hasLastPos = false;

  // Zero-GC fast canvas sampling registers
  private _readGridPixelR = 0;
  private _readGridPixelG = 0;
  private _readGridPixelB = 0;
  private _readGridPixelA = 0;

  private _readRawPixel(grid: SparseTileGrid, px: number, py: number): void {
    const ix = Math.floor(px);
    const iy = Math.floor(py);
    const tx = Math.floor(ix / TILE_SIZE);
    const ty = Math.floor(iy / TILE_SIZE);
    const lx = ((ix % TILE_SIZE) + TILE_SIZE) % TILE_SIZE;
    const ly = ((iy % TILE_SIZE) + TILE_SIZE) % TILE_SIZE;
    const tile = grid.getTile(tx, ty);
    if (!tile) {
      this._readGridPixelR = 0;
      this._readGridPixelG = 0;
      this._readGridPixelB = 0;
      this._readGridPixelA = 0;
      return;
    }
    const data = tile.view();
    const offset = (ly * TILE_SIZE + lx) * 4;
    this._readGridPixelR = data[offset];
    this._readGridPixelG = data[offset + 1];
    this._readGridPixelB = data[offset + 2];
    this._readGridPixelA = data[offset + 3];
  }

  public onBeginStroke(_preset: BrushPreset, _context: MaterialRenderContext): void {
    this._hasCarried = false;
    this._hasLastPos = false;
    this._globalAlpha = 1.0;
    this._tipBuffer.fill(0);
  }

  public onEndStroke(_preset: BrushPreset, _context: MaterialRenderContext): void {
    this._hasCarried = false;
    this._hasLastPos = false;
    this._globalAlpha = 1.0;
  }

  public renderDab(
    dab: DabInstance,
    preset: BrushPreset,
    ctx: MaterialRenderContext
  ): Rect | null {
    const { grid, canvasWidth, canvasHeight, alphaLock, selection, baseGrid } = ctx;
    const r = dab.radius;
    if (r <= 0.1) return null;

    const pad = Math.ceil(r + 1);
    const minX = clamp(Math.floor(dab.x - pad), 0, canvasWidth - 1);
    const maxX = clamp(Math.ceil(dab.x + pad), 0, canvasWidth - 1);
    const minY = clamp(Math.floor(dab.y - pad), 0, canvasHeight - 1);
    const maxY = clamp(Math.ceil(dab.y + pad), 0, canvasHeight - 1);

    if (maxX < minX || maxY < minY) {
      return null;
    }

    const mixRatio = clamp(preset.smudgeParams?.mixRatio ?? 0.65, 0.0, 1.0);
    const pickup = clamp(preset.smudgeParams?.colorPickup ?? 0.7, 0.0, 1.0);
    const stretch = clamp(preset.smudgeParams?.smudgeStretch ?? 0.5, 0.0, 1.0);

    const isCircular = dab.roundness >= 0.99 && Math.abs(dab.angleRad) < 0.01;
    const cosA = isCircular ? 1.0 : Math.cos(-dab.angleRad);
    const sinA = isCircular ? 0.0 : Math.sin(-dab.angleRad);
    const invRadius = 1.0 / Math.max(0.5, r);
    const invRoundness = isCircular ? 1.0 : 1.0 / clamp(dab.roundness, 0.1, 1.0);

    const hardness = clamp(dab.hardness, 0.0, 0.95);
    const subpixelBand = r > 1.0 ? Math.max(1.0, (1.0 - hardness) * r + 1.0) : r;
    const hardSpan = Math.max(0.0, r - subpixelBand);
    const invSoftSpan = 1.0 / Math.max(0.1, subpixelBand);

    const sourceGrid = baseGrid ?? grid;
    const paperColor = ctx.paperColor;

    // Seed 2D spatial tip reservoir on stroke start (or if empty)
    if (!this._hasCarried) {
      for (let iv = 0; iv < RESERVOIR_RES; iv++) {
        const eta = (iv / (RESERVOIR_RES - 1)) * 2.0 - 1.0;
        for (let iu = 0; iu < RESERVOIR_RES; iu++) {
          const xi = (iu / (RESERVOIR_RES - 1)) * 2.0 - 1.0;
          const distSq = xi * xi + eta * eta;
          const rIdx = (iv * RESERVOIR_RES + iu) * 4;

          if (distSq <= 1.0) {
            let tipFactor = 1.0;
            if (dab.tipShapeId && dab.tipShapeId !== 'round') {
              tipFactor = TipShapeEngine.sampleTip(dab.tipShapeId as any, xi, eta, dab.hardness);
            }
            if (tipFactor <= 0.001) {
              this._tipBuffer[rIdx] = 0;
              this._tipBuffer[rIdx + 1] = 0;
              this._tipBuffer[rIdx + 2] = 0;
              this._tipBuffer[rIdx + 3] = 0;
              continue;
            }

            let cx: number;
            let cy: number;
            if (isCircular) {
              cx = dab.x + xi * r;
              cy = dab.y + eta * r;
            } else {
              const rotX = (xi * cosA - eta * dab.roundness * sinA) * r;
              const rotY = (xi * sinA + eta * dab.roundness * cosA) * r;
              cx = dab.x + rotX;
              cy = dab.y + rotY;
            }

            const sample = sourceGrid.readPixel(Math.floor(cx), Math.floor(cy));
            let sR = sample.r;
            let sG = sample.g;
            let sB = sample.b;
            let sA = sample.a;

            // When paper background is visible, composite transparent pixels over paper color
            if (paperColor && sA < 255) {
              const normA = sA / 255.0;
              sR = Math.round(sR * normA + paperColor.r * (1.0 - normA));
              sG = Math.round(sG * normA + paperColor.g * (1.0 - normA));
              sB = Math.round(sB * normA + paperColor.b * (1.0 - normA));
              sA = 255;
            }

            this._tipBuffer[rIdx] = sR;
            this._tipBuffer[rIdx + 1] = sG;
            this._tipBuffer[rIdx + 2] = sB;
            this._tipBuffer[rIdx + 3] = sA;
          } else {
            this._tipBuffer[rIdx] = 0;
            this._tipBuffer[rIdx + 1] = 0;
            this._tipBuffer[rIdx + 2] = 0;
            this._tipBuffer[rIdx + 3] = 0;
          }
        }
      }
      this._hasCarried = true;
      this._globalAlpha = 1.0;
      this._lastX = dab.x;
      this._lastY = dab.y;
      this._hasLastPos = true;
    } else {
      // Distance decay based on smudgeStretch
      if (this._hasLastPos) {
        const moved = Math.hypot(dab.x - this._lastX, dab.y - this._lastY);
        const carryLength = Math.max(16, r * 4.0 * (1.0 + stretch * 4.0));
        const decay = clamp(moved / carryLength, 0.0, 0.15);
        this._globalAlpha = clamp(this._globalAlpha * (1.0 - decay), 0.0, 1.0);
      }
      this._lastX = dab.x;
      this._lastY = dab.y;
      this._hasLastPos = true;
    }

    const startTx = Math.floor(minX / TILE_SIZE);
    const endTx = Math.floor(maxX / TILE_SIZE);
    const startTy = Math.floor(minY / TILE_SIZE);
    const endTy = Math.floor(maxY / TILE_SIZE);

    const resScale = (RESERVOIR_RES - 1) * 0.5;

    // PASS 1: Canvas Stamping (Bilinear sampling of tip reservoir, immutable reading)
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

        for (let py = y0; py <= y1; py++) {
          const dy = py + 0.5 - dab.y;
          const dySinA = isCircular ? 0.0 : dy * sinA;
          const dyCosA = isCircular ? dy : dy * cosA;

          for (let px = x0; px <= x1; px++) {
            if (selection && !selection.isSelected(px, py)) {
              continue;
            }

            const dx = px + 0.5 - dab.x;
            let xi: number;
            let eta: number;
            let normDistSq: number;
            let dist: number;

            if (isCircular) {
              xi = dx * invRadius;
              eta = dy * invRadius;
              normDistSq = xi * xi + eta * eta;
              if (normDistSq >= 1.0) continue;
              dist = Math.sqrt(normDistSq) * r;
            } else {
              xi = (dx * cosA - dySinA) * invRadius;
              eta = (dx * sinA + dyCosA) * invRadius * invRoundness;
              normDistSq = xi * xi + eta * eta;
              if (normDistSq >= 1.0) continue;
              dist = Math.sqrt(normDistSq) * r;
            }

            let shape = 1.0;
            if (dist > hardSpan) {
              const t = (dist - hardSpan) * invSoftSpan;
              shape = 1.0 - t * t * (3.0 - 2.0 * t);
            }

            if (dab.tipShapeId && dab.tipShapeId !== 'round') {
              const tipFactor = TipShapeEngine.sampleTip(dab.tipShapeId as any, xi, eta, dab.hardness);
              if (tipFactor <= 0.001) continue;
              shape *= tipFactor;
            }

            // Bilinear subpixel sampling from tip reservoir (smooth anti-aliased reconstruction)
            const u = clamp((xi + 1.0) * resScale, 0.0, RESERVOIR_RES - 1.0001);
            const v = clamp((eta + 1.0) * resScale, 0.0, RESERVOIR_RES - 1.0001);
            const u0 = Math.floor(u);
            const v0 = Math.floor(v);
            const u1 = u0 + 1;
            const v1 = v0 + 1;
            const fu = u - u0;
            const fv = v - v0;

            const w00 = (1.0 - fu) * (1.0 - fv);
            const w10 = fu * (1.0 - fv);
            const w01 = (1.0 - fu) * fv;
            const w11 = fu * fv;

            const idx00 = (v0 * RESERVOIR_RES + u0) * 4;
            const idx10 = (v0 * RESERVOIR_RES + u1) * 4;
            const idx01 = (v1 * RESERVOIR_RES + u0) * 4;
            const idx11 = (v1 * RESERVOIR_RES + u1) * 4;

            const tipR = w00 * this._tipBuffer[idx00] + w10 * this._tipBuffer[idx10] + w01 * this._tipBuffer[idx01] + w11 * this._tipBuffer[idx11];
            const tipG = w00 * this._tipBuffer[idx00 + 1] + w10 * this._tipBuffer[idx10 + 1] + w01 * this._tipBuffer[idx01 + 1] + w11 * this._tipBuffer[idx11 + 1];
            const tipB = w00 * this._tipBuffer[idx00 + 2] + w10 * this._tipBuffer[idx10 + 2] + w01 * this._tipBuffer[idx01 + 2] + w11 * this._tipBuffer[idx11 + 2];
            const tipRawA = w00 * this._tipBuffer[idx00 + 3] + w10 * this._tipBuffer[idx10 + 3] + w01 * this._tipBuffer[idx01 + 3] + w11 * this._tipBuffer[idx11 + 3];
            const tipA = (tipRawA / 255.0) * this._globalAlpha;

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

            if (alphaLock && dstA <= 0.001) {
              continue;
            }

            // Effective blend weight
            const blendWeight = clamp(dab.opacity * shape * mixRatio, 0.0, 1.0);

            if (paperColor) {
              // Composite transparent layer pixel over paper to prevent black unassigned contamination
              const curA = dstA;
              const curR = curA > 0.001 ? dstR : paperColor.r;
              const curG = curA > 0.001 ? dstG : paperColor.g;
              const curB = curA > 0.001 ? dstB : paperColor.b;

              const pR = lerp(curR, tipR, blendWeight);
              const pG = lerp(curG, tipG, blendWeight);
              const pB = lerp(curB, tipB, blendWeight);
              const outA = alphaLock ? curA : Math.min(1.0, curA + blendWeight * 1.5);

              tileData[idx] = clamp(Math.round(pR), 0, 255);
              tileData[idx + 1] = clamp(Math.round(pG), 0, 255);
              tileData[idx + 2] = clamp(Math.round(pB), 0, 255);
              if (!alphaLock) {
                tileData[idx + 3] = clamp(Math.round(outA * 255.0), 0, 255);
              }
            } else {
              // Isolated layer with anti-darkening protection
              const effTipA = tipA * blendWeight;
              const outA = alphaLock ? dstA : clamp(dstA + effTipA * (1.0 - dstA), 0.0, 1.0);

              if (outA > 0.001) {
                const invOutA = 1.0 / outA;
                const pR = tipR * effTipA + dstR * dstA * (1.0 - effTipA);
                const pG = tipG * effTipA + dstG * dstA * (1.0 - effTipA);
                const pB = tipB * effTipA + dstB * dstA * (1.0 - effTipA);
                tileData[idx] = clamp(Math.round(pR * invOutA), 0, 255);
                tileData[idx + 1] = clamp(Math.round(pG * invOutA), 0, 255);
                tileData[idx + 2] = clamp(Math.round(pB * invOutA), 0, 255);
                if (!alphaLock) {
                  tileData[idx + 3] = clamp(Math.round(outA * 255), 0, 255);
                }
              }
            }
          }
        }
      }
    }

    // PASS 2: Conveyor Dilution (Sequential update of tip reservoir from canvas)
    for (let iv = 0; iv < RESERVOIR_RES; iv++) {
      const eta = (iv / (RESERVOIR_RES - 1)) * 2.0 - 1.0;
      for (let iu = 0; iu < RESERVOIR_RES; iu++) {
        const xi = (iu / (RESERVOIR_RES - 1)) * 2.0 - 1.0;
        const normDistSq = xi * xi + eta * eta;
        if (normDistSq > 1.0) continue;

        const dist = Math.sqrt(normDistSq) * r;
        let shape = 1.0;
        if (dist > hardSpan) {
          const t = (dist - hardSpan) * invSoftSpan;
          shape = 1.0 - t * t * (3.0 - 2.0 * t);
        }

        if (dab.tipShapeId && dab.tipShapeId !== 'round') {
          const tipFactor = TipShapeEngine.sampleTip(dab.tipShapeId as any, xi, eta, dab.hardness);
          shape *= tipFactor;
        }

        let cx: number;
        let cy: number;
        if (isCircular) {
          cx = dab.x + xi * r;
          cy = dab.y + eta * r;
        } else {
          const rotX = (xi * cosA - eta * dab.roundness * sinA) * r;
          const rotY = (xi * sinA + eta * dab.roundness * cosA) * r;
          cx = dab.x + rotX;
          cy = dab.y + rotY;
        }

        this._readRawPixel(grid, Math.floor(cx), Math.floor(cy));
        let subR = this._readGridPixelR;
        let subG = this._readGridPixelG;
        let subB = this._readGridPixelB;
        let subA = this._readGridPixelA;

        if (paperColor && subA < 255) {
          const normA = subA / 255.0;
          subR = Math.round(subR * normA + paperColor.r * (1.0 - normA));
          subG = Math.round(subG * normA + paperColor.g * (1.0 - normA));
          subB = Math.round(subB * normA + paperColor.b * (1.0 - normA));
          subA = 255;
        }

        // When dragging across empty transparent space on an isolated layer,
        // preserve carried pigment. Only dilute when paint is present or over paper.
        if (paperColor || subA > 5) {
          const pickupRate = clamp(pickup * shape, 0.0, 0.95);
          const rIdx = (iv * RESERVOIR_RES + iu) * 4;

          this._tipBuffer[rIdx] = lerp(this._tipBuffer[rIdx], subR, pickupRate);
          this._tipBuffer[rIdx + 1] = lerp(this._tipBuffer[rIdx + 1], subG, pickupRate);
          this._tipBuffer[rIdx + 2] = lerp(this._tipBuffer[rIdx + 2], subB, pickupRate);
          if (paperColor) {
            this._tipBuffer[rIdx + 3] = 255;
          } else {
            this._tipBuffer[rIdx + 3] = lerp(this._tipBuffer[rIdx + 3], subA, pickupRate);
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
