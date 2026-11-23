/**
 * ARCcC Pillar 1 - Core Level 8: Stroke Ink Ledger
 * Per-stroke, per-tile bookkeeping for physical pigment glazing (Marker, Watercolor, Oil).
 *
 * Manifesto & Physical Ink Law:
 * Naive digital brush engines compose dab-over-dab using standard alpha blending:
 *   alpha_new = alpha_prev + alpha_dab * (1 - alpha_prev)
 * Within a single 10-pixel brush stroke with 0.1 spacing, dozens of dabs overlap,
 * compounding translucent color (e.g. 40% blue) into 100% black mud.
 *
 * The StrokeInkLedger remembers the canvas state before the stroke touched each pixel (`base`),
 * and tracks the accumulated physical `coverage` of the active stroke.
 * Repeated dabs in the SAME stroke glaze up to the stroke's configured flow cap without turning black.
 * When the stylus lifts (pointerUp), the ledger is cleared. Subsequent strokes see the previous
 * stroke as their `base`, enabling true physical watercolor washes and Copic marker glazing!
 */

import { TILE_SIZE } from '../../canvas';

export class LedgerTilePlane {
  public readonly tx: number;
  public readonly ty: number;
  // Canvas RGBA before this stroke touched the pixel (128 * 128 = 16,384 bytes per channel)
  public readonly baseR: Uint8Array;
  public readonly baseG: Uint8Array;
  public readonly baseB: Uint8Array;
  public readonly baseA: Uint8Array;
  // Accumulated coverage fraction in [0.0, 1.0] deposited by this stroke
  public readonly coverage: Float32Array;
  // Relief shade factor for 3D impasto lighting
  public readonly shade: Float32Array;

  constructor(tx: number, ty: number) {
    this.tx = tx;
    this.ty = ty;
    const count = TILE_SIZE * TILE_SIZE;
    this.baseR = new Uint8Array(count);
    this.baseG = new Uint8Array(count);
    this.baseB = new Uint8Array(count);
    this.baseA = new Uint8Array(count);
    this.coverage = new Float32Array(count);
    this.shade = new Float32Array(count);
  }
}

export class StrokeInkLedger {
  private _planes: Map<string, LedgerTilePlane> = new Map<string, LedgerTilePlane>();

  public clear(): void {
    this._planes.clear();
  }

  public getOrCreatePlane(tx: number, ty: number): LedgerTilePlane {
    const key = `${tx},${ty}`;
    let plane = this._planes.get(key);
    if (!plane) {
      plane = new LedgerTilePlane(tx, ty);
      this._planes.set(key, plane);
    }
    return plane;
  }

  public getPlane(tx: number, ty: number): LedgerTilePlane | undefined {
    return this._planes.get(`${tx},${ty}`);
  }

  public get activePlanesCount(): number {
    return this._planes.size;
  }

  public get allocatedBytes(): number {
    // 16,384 * 4 (RGBA) + 16,384 * 4 (coverage float) + 16,384 * 4 (shade float) = 196,608 bytes (192 KiB) per plane
    return this._planes.size * 196608;
  }
}
