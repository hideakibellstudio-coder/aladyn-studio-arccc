/**
 * ARCcC Pillar 1 - Core Level 6: Selection & Morphology Engine
 * Rectangular selection, inversion, expansion/contraction, and pixel inclusion check.
 */

import { Rect, clamp, intersectRect } from '../../utils';

export class SelectionMask {
  private _activeRect: Rect | null = null;
  private _inverted: boolean = false;

  public setRectSelection(rect: Rect | null, canvasWidth: number, canvasHeight: number): void {
    if (!rect || rect.width <= 1 || rect.height <= 1) {
      this._activeRect = null;
      this._inverted = false;
      return;
    }
    const clamped = intersectRect(rect, { x: 0, y: 0, width: canvasWidth, height: canvasHeight });
    this._activeRect = clamped;
    this._inverted = false;
  }

  public clear(): void {
    this._activeRect = null;
    this._inverted = false;
  }

  public invert(): void {
    if (this._activeRect) {
      this._inverted = !this._inverted;
    }
  }

  public expand(pixels: number, canvasWidth: number, canvasHeight: number): void {
    if (!this._activeRect) return;
    const nx = clamp(this._activeRect.x - pixels, 0, canvasWidth);
    const ny = clamp(this._activeRect.y - pixels, 0, canvasHeight);
    const nw = clamp(this._activeRect.width + pixels * 2, 1, canvasWidth - nx);
    const nh = clamp(this._activeRect.height + pixels * 2, 1, canvasHeight - ny);
    this._activeRect = { x: nx, y: ny, width: nw, height: nh };
  }

  public isSelected(px: number, py: number): boolean {
    if (!this._activeRect) return true;
    const inside =
      px >= this._activeRect.x &&
      px < this._activeRect.x + this._activeRect.width &&
      py >= this._activeRect.y &&
      py < this._activeRect.y + this._activeRect.height;
    return this._inverted ? !inside : inside;
  }

  public get hasSelection(): boolean {
    return this._activeRect !== null;
  }

  public get activeRect(): Rect | null {
    return this._activeRect ? { ...this._activeRect } : null;
  }

  public get isInverted(): boolean {
    return this._inverted;
  }

  public clone(): SelectionMask {
    const copy = new SelectionMask();
    copy._activeRect = this._activeRect ? { ...this._activeRect } : null;
    copy._inverted = this._inverted;
    return copy;
  }
}
