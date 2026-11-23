/**
 * ARCcC Pillar 1 - Core Level 1: Math Engine
 * Bezier curves, Catmull-Rom splines, symmetry axes, and affine 2D viewport transformations.
 * Law 4: One algorithm, one place (viewport coordinate math lives in the engine, never improvised in UI).
 */

import { Point2D, PointerSample, SymmetryMode, lerp } from '../../utils';

export interface ViewportTransform {
  readonly zoom: number;        // 0.1 to 16.0
  readonly panX: number;        // screen px offset
  readonly panY: number;        // screen px offset
  readonly rotationDeg: number; // -180 to 180
  readonly flipX: boolean;
}

export function distance2D(a: Point2D, b: Point2D): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  return Math.hypot(dx, dy);
}

export function angleBetween2D(a: Point2D, b: Point2D): number {
  return Math.atan2(b.y - a.y, b.x - a.x);
}

export function catmullRomPoint(p0: Point2D, p1: Point2D, p2: Point2D, p3: Point2D, t: number): Point2D {
  const t2 = t * t;
  const t3 = t2 * t;
  const x =
    0.5 *
    (2 * p1.x +
      (-p0.x + p2.x) * t +
      (2 * p0.x - 5 * p1.x + 4 * p2.x - p3.x) * t2 +
      (-p0.x + 3 * p1.x - 3 * p2.x + p3.x) * t3);
  const y =
    0.5 *
    (2 * p1.y +
      (-p0.y + p2.y) * t +
      (2 * p0.y - 5 * p1.y + 4 * p2.y - p3.y) * t2 +
      (-p0.y + 3 * p1.y - 3 * p2.y + p3.y) * t3);
  return { x, y };
}

export function interpolatePointerSample(a: PointerSample, b: PointerSample, t: number): PointerSample {
  return {
    x: lerp(a.x, b.x, t),
    y: lerp(a.y, b.y, t),
    pressure: lerp(a.pressure, b.pressure, t),
    tiltX: lerp(a.tiltX, b.tiltX, t),
    tiltY: lerp(a.tiltY, b.tiltY, t),
    timestampMs: lerp(a.timestampMs, b.timestampMs, t),
  };
}

/**
 * Forward 2D affine transformation from Document Space (0..canvasWidth, 0..canvasHeight)
 * to Viewport Container Screen Space, matching CSS transform:
 * `translate(panX, panY) scale(flipX ? -zoom : zoom, zoom) rotate(rotationDeg)`
 * around the document center.
 */
export function documentToScreenPoint(
  docPt: Point2D,
  canvasWidth: number,
  canvasHeight: number,
  viewportCenterScreen: Point2D,
  viewport: ViewportTransform
): Point2D {
  const cx = canvasWidth * 0.5;
  const cy = canvasHeight * 0.5;
  const dx = docPt.x - cx;
  const dy = docPt.y - cy;

  const rad = (viewport.rotationDeg * Math.PI) / 180;
  const cos = Math.cos(rad);
  const sin = Math.sin(rad);

  // 1. Rotate by +rotationDeg
  const rx = dx * cos - dy * sin;
  const ry = dx * sin + dy * cos;

  // 2. Scale by (flipX ? -zoom : zoom, zoom)
  const sx = rx * (viewport.flipX ? -viewport.zoom : viewport.zoom);
  const sy = ry * viewport.zoom;

  // 3. Translate by panX, panY relative to viewport center
  return {
    x: viewportCenterScreen.x + viewport.panX + sx,
    y: viewportCenterScreen.y + viewport.panY + sy,
  };
}

/**
 * Inverse 2D affine transformation from Viewport Container Screen Space
 * back to exact Document Coordinates (0..canvasWidth, 0..canvasHeight).
 * Fixes stroke drift when the canvas is rotated or horizontally mirrored (flipX).
 */
export function screenToDocumentPoint(
  screenPt: Point2D,
  canvasWidth: number,
  canvasHeight: number,
  viewportCenterScreen: Point2D,
  viewport: ViewportTransform
): Point2D {
  const safeZoom = Math.max(0.05, viewport.zoom);
  // 1. Undo translation relative to viewport center + pan
  const tx = screenPt.x - (viewportCenterScreen.x + viewport.panX);
  const ty = screenPt.y - (viewportCenterScreen.y + viewport.panY);

  // 2. Undo scale and horizontal mirror
  const ux = tx / (viewport.flipX ? -safeZoom : safeZoom);
  const uy = ty / safeZoom;

  // 3. Undo rotation (-rotationDeg)
  const rad = (-viewport.rotationDeg * Math.PI) / 180;
  const cos = Math.cos(rad);
  const sin = Math.sin(rad);
  const dx = ux * cos - uy * sin;
  const dy = ux * sin + uy * cos;

  return {
    x: canvasWidth * 0.5 + dx,
    y: canvasHeight * 0.5 + dy,
  };
}

/**
 * Generates symmetry points around the document center.
 * Law 4: Symmetry math lives strictly in the engine, never reimplemented in UI.
 */
export function computeSymmetryPoints(
  pt: Point2D,
  canvasWidth: number,
  canvasHeight: number,
  mode: SymmetryMode
): Point2D[] {
  const cx = canvasWidth * 0.5;
  const cy = canvasHeight * 0.5;

  switch (mode) {
    case SymmetryMode.NONE:
      return [pt];
    case SymmetryMode.VERTICAL:
      return [pt, { x: 2 * cx - pt.x, y: pt.y }];
    case SymmetryMode.HORIZONTAL:
      return [pt, { x: pt.x, y: 2 * cy - pt.y }];
    case SymmetryMode.QUAD:
      return [
        pt,
        { x: 2 * cx - pt.x, y: pt.y },
        { x: pt.x, y: 2 * cy - pt.y },
        { x: 2 * cx - pt.x, y: 2 * cy - pt.y },
      ];
    case SymmetryMode.RADIAL_6: {
      const result: Point2D[] = [];
      const dx = pt.x - cx;
      const dy = pt.y - cy;
      for (let i = 0; i < 6; i++) {
        const theta = (i * Math.PI) / 3;
        const cos = Math.cos(theta);
        const sin = Math.sin(theta);
        result.push({
          x: cx + dx * cos - dy * sin,
          y: cy + dx * sin + dy * cos,
        });
      }
      return result;
    }
  }
}
