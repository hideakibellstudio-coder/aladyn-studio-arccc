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

export type CurvePresetId = 'linear' | 'soft' | 'hard' | 's' | 'threshold';

export const BEZIER_CURVE_PRESETS: Record<CurvePresetId, { p1: Point2D; p2: Point2D }> = {
  linear: { p1: { x: 0.33, y: 0.33 }, p2: { x: 0.66, y: 0.66 } },
  soft: { p1: { x: 0.12, y: 0.52 }, p2: { x: 0.5, y: 0.88 } },
  hard: { p1: { x: 0.45, y: 0.1 }, p2: { x: 0.85, y: 0.45 } },
  s: { p1: { x: 0.18, y: 0.04 }, p2: { x: 0.82, y: 0.96 } },
  threshold: { p1: { x: 0.48, y: 0.0 }, p2: { x: 0.52, y: 1.0 } },
};

/**
 * 2D Cubic Bezier Curve with Canonical 256-Entry Lookup Table (LUT).
 * Resolves X(t) = input using Newton-Raphson + binary search to correctly preserve
 * 2D control point positions (fixing the reference engine's bug that discarded the X axis).
 * Evaluates in constant time O(1) during stroke rendering.
 */
export class BezierLutCurve {
  public static readonly LUT_SIZE = 256;
  public readonly p0: Point2D = { x: 0.0, y: 0.0 };
  public p1: Point2D;
  public p2: Point2D;
  public readonly p3: Point2D = { x: 1.0, y: 1.0 };
  public enabled: boolean = true;
  public inverted: boolean = false;
  private readonly _lut: Float32Array = new Float32Array(BezierLutCurve.LUT_SIZE);

  constructor(
    p1: Point2D = { x: 0.33, y: 0.33 },
    p2: Point2D = { x: 0.66, y: 0.66 },
    enabled: boolean = true,
    inverted: boolean = false
  ) {
    this.p1 = { ...p1 };
    this.p2 = { ...p2 };
    this.enabled = enabled;
    this.inverted = inverted;
    this.rebuildLut();
  }

  public setControlPoints(p1: Point2D, p2: Point2D): void {
    this.p1 = { x: Math.max(0.0, Math.min(1.0, p1.x)), y: Math.max(0.0, Math.min(1.0, p1.y)) };
    this.p2 = { x: Math.max(0.0, Math.min(1.0, p2.x)), y: Math.max(0.0, Math.min(1.0, p2.y)) };
    this.rebuildLut();
  }

  public setPreset(preset: CurvePresetId): void {
    const config = BEZIER_CURVE_PRESETS[preset];
    if (config) {
      this.setControlPoints(config.p1, config.p2);
    }
  }

  /** Reverse the sensor output while preserving the editable curve shape. */
  public invert(): void {
    this.inverted = !this.inverted;
  }

  public get lut(): Float32Array {
    return this._lut;
  }

  private _evalX(t: number): number {
    const oneMinusT = 1.0 - t;
    return (
      3.0 * oneMinusT * oneMinusT * t * this.p1.x +
      3.0 * oneMinusT * t * t * this.p2.x +
      t * t * t
    );
  }

  private _evalY(t: number): number {
    const oneMinusT = 1.0 - t;
    return (
      3.0 * oneMinusT * oneMinusT * t * this.p1.y +
      3.0 * oneMinusT * t * t * this.p2.y +
      t * t * t
    );
  }

  private _evalDerivativeX(t: number): number {
    const oneMinusT = 1.0 - t;
    return (
      3.0 * oneMinusT * oneMinusT * this.p1.x +
      6.0 * oneMinusT * t * (this.p2.x - this.p1.x) +
      3.0 * t * t * (1.0 - this.p2.x)
    );
  }

  private _solveTForX(targetX: number): number {
    if (targetX <= 0.0) return 0.0;
    if (targetX >= 1.0) return 1.0;

    let t = targetX;
    for (let i = 0; i < 8; i++) {
      const currentX = this._evalX(t) - targetX;
      if (Math.abs(currentX) < 1e-5) {
        return t;
      }
      const dx = this._evalDerivativeX(t);
      if (Math.abs(dx) < 1e-6) {
        break;
      }
      t = Math.max(0.0, Math.min(1.0, t - currentX / dx));
    }

    // Binary search fallback
    let low = 0.0;
    let high = 1.0;
    t = targetX;
    while (high - low > 1e-5) {
      const x = this._evalX(t);
      if (Math.abs(x - targetX) < 1e-5) {
        return t;
      }
      if (x < targetX) {
        low = t;
      } else {
        high = t;
      }
      t = (high + low) * 0.5;
    }
    return t;
  }

  public rebuildLut(): void {
    const size = BezierLutCurve.LUT_SIZE;
    for (let i = 0; i < size; i++) {
      const targetX = i / (size - 1);
      const t = this._solveTForX(targetX);
      const y = this._evalY(t);
      this._lut[i] = Math.max(0.0, Math.min(1.0, y));
    }
  }

  public sample(inputVal: number): number {
    const clamped = Math.max(0.0, Math.min(1.0, inputVal));
    if (!this.enabled) return clamped;

    // When both control points lie on y = x, the parametric Bezier has X(t) = Y(t)
    // for every t, so the curve is exactly the identity and needs no LUT approximation.
    if (this.p1.x === this.p1.y && this.p2.x === this.p2.y) {
      return this.inverted ? 1.0 - clamped : clamped;
    }

    const position = clamped * (BezierLutCurve.LUT_SIZE - 1);
    const lowerIndex = Math.floor(position);
    const upperIndex = Math.min(BezierLutCurve.LUT_SIZE - 1, lowerIndex + 1);
    const fraction = position - lowerIndex;

    // Interpolate between adjacent LUT entries instead of flooring to the previous
    // sample. Floor-only lookup quantizes pressure by 1/255 and breaks parity with
    // runtimes that evaluate the equivalent identity curve as raw pressure.
    const lowerValue = this._lut[lowerIndex];
    const upperValue = this._lut[upperIndex];
    const value = lowerValue + (upperValue - lowerValue) * fraction;
    return this.inverted ? 1.0 - value : value;
  }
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

/**
 * Centripetal Catmull-Rom Spline (alpha = 0.5) parameterized by Barry-Goldman algorithm.
 * Guarantees C^1 continuity without cusps, loops, or self-intersections during sharp turns.
 * @param p0 Previous knot
 * @param p1 Start of segment
 * @param p2 End of segment
 * @param p3 Next knot
 * @param t Curve parameter 0.0 .. 1.0 between p1 and p2
 */
export function evaluateCentripetalSpline(
  p0: Point2D,
  p1: Point2D,
  p2: Point2D,
  p3: Point2D,
  t: number
): Point2D {
  const d01 = Math.max(0.001, Math.hypot(p1.x - p0.x, p1.y - p0.y));
  const d12 = Math.max(0.001, Math.hypot(p2.x - p1.x, p2.y - p1.y));
  const d23 = Math.max(0.001, Math.hypot(p3.x - p2.x, p3.y - p2.y));

  const t0 = 0.0;
  const t1 = t0 + Math.sqrt(d01);
  const t2 = t1 + Math.sqrt(d12);
  const t3 = t2 + Math.sqrt(d23);

  const realT = t1 + t * (t2 - t1);

  const inv01 = 1.0 / (t1 - t0);
  const inv12 = 1.0 / (t2 - t1);
  const inv23 = 1.0 / (t3 - t2);
  const inv02 = 1.0 / (t2 - t0);
  const inv13 = 1.0 / (t3 - t1);

  const a1x = p0.x * ((t1 - realT) * inv01) + p1.x * ((realT - t0) * inv01);
  const a1y = p0.y * ((t1 - realT) * inv01) + p1.y * ((realT - t0) * inv01);

  const a2x = p1.x * ((t2 - realT) * inv12) + p2.x * ((realT - t1) * inv12);
  const a2y = p1.y * ((t2 - realT) * inv12) + p2.y * ((realT - t1) * inv12);

  const a3x = p2.x * ((t3 - realT) * inv23) + p3.x * ((realT - t2) * inv23);
  const a3y = p2.y * ((t3 - realT) * inv23) + p3.y * ((realT - t2) * inv23);

  const b1x = a1x * ((t2 - realT) * inv02) + a2x * ((realT - t0) * inv02);
  const b1y = a1y * ((t2 - realT) * inv02) + a2y * ((realT - t0) * inv02);

  const b2x = a2x * ((t3 - realT) * inv13) + a3x * ((realT - t1) * inv13);
  const b2y = a2y * ((t3 - realT) * inv13) + a3y * ((realT - t1) * inv13);

  const cx = b1x * ((t2 - realT) * inv12) + b2x * ((realT - t1) * inv12);
  const cy = b1y * ((t2 - realT) * inv12) + b2y * ((realT - t1) * inv12);

  return { x: cx, y: cy };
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

export const VIEWPORT_ZOOM_MIN = 0.1;
export const VIEWPORT_ZOOM_MAX = 16.0;

/** Clamp every viewport interaction to the same supported zoom interval. */
export function clampViewportZoom(zoom: number): number {
  if (!Number.isFinite(zoom)) return VIEWPORT_ZOOM_MIN;
  return Math.max(VIEWPORT_ZOOM_MIN, Math.min(VIEWPORT_ZOOM_MAX, zoom));
}

/**
 * Calculate the largest zoom that keeps the complete rotated document inside
 * the viewport with a predictable screen-space margin.
 */
export function calculateViewportFitZoom(
  canvasWidth: number,
  canvasHeight: number,
  viewportWidth: number,
  viewportHeight: number,
  rotationDeg = 0,
  marginPx = 32,
): number {
  if (
    !Number.isFinite(canvasWidth) || canvasWidth <= 0 ||
    !Number.isFinite(canvasHeight) || canvasHeight <= 0 ||
    !Number.isFinite(viewportWidth) || viewportWidth <= 0 ||
    !Number.isFinite(viewportHeight) || viewportHeight <= 0
  ) {
    return VIEWPORT_ZOOM_MIN;
  }

  const safeMargin = Number.isFinite(marginPx) ? Math.max(0, marginPx) : 0;
  const radians = ((Number.isFinite(rotationDeg) ? rotationDeg : 0) * Math.PI) / 180;
  const cos = Math.abs(Math.cos(radians));
  const sin = Math.abs(Math.sin(radians));
  const rotatedWidth = cos * canvasWidth + sin * canvasHeight;
  const rotatedHeight = sin * canvasWidth + cos * canvasHeight;
  const availableWidth = Math.max(1, viewportWidth - safeMargin * 2);
  const availableHeight = Math.max(1, viewportHeight - safeMargin * 2);

  return clampViewportZoom(Math.min(
    availableWidth / rotatedWidth,
    availableHeight / rotatedHeight,
  ));
}

/**
 * Change zoom while keeping the document point under a screen-space anchor
 * fixed. The calculation uses the same canonical forward/inverse transforms
 * as painting, including pan, rotation and horizontal mirroring.
 */
export function zoomViewportAtScreenPoint(
  screenAnchor: Point2D,
  canvasWidth: number,
  canvasHeight: number,
  viewportCenterScreen: Point2D,
  viewport: ViewportTransform,
  requestedZoom: number,
): ViewportTransform {
  const zoom = clampViewportZoom(requestedZoom);
  const documentAnchor = screenToDocumentPoint(
    screenAnchor,
    canvasWidth,
    canvasHeight,
    viewportCenterScreen,
    viewport,
  );
  const projectedWithoutPan = documentToScreenPoint(
    documentAnchor,
    canvasWidth,
    canvasHeight,
    viewportCenterScreen,
    { ...viewport, zoom, panX: 0, panY: 0 },
  );

  return {
    ...viewport,
    zoom,
    panX: screenAnchor.x - projectedWithoutPan.x,
    panY: screenAnchor.y - projectedWithoutPan.y,
  };
}

/**
 * Calculate the pan that places a chosen document point at an arbitrary
 * screen-space point. This is the canonical anchor-preserving camera operation
 * for navigator dragging and two-finger pan/zoom/rotation gestures.
 */
export function panViewportToPlaceDocumentPointAtScreenPoint(
  documentPoint: Point2D,
  screenPoint: Point2D,
  canvasWidth: number,
  canvasHeight: number,
  viewportCenterScreen: Point2D,
  viewport: ViewportTransform,
): Pick<ViewportTransform, 'panX' | 'panY'> {
  const projectedWithoutPan = documentToScreenPoint(
    documentPoint,
    canvasWidth,
    canvasHeight,
    viewportCenterScreen,
    { ...viewport, panX: 0, panY: 0 },
  );

  return {
    panX: screenPoint.x - projectedWithoutPan.x,
    panY: screenPoint.y - projectedWithoutPan.y,
  };
}

/** Calculate the pan that places a chosen document point at viewport center. */
export function panViewportToCenterDocumentPoint(
  documentPoint: Point2D,
  canvasWidth: number,
  canvasHeight: number,
  viewportCenterScreen: Point2D,
  viewport: ViewportTransform,
): Pick<ViewportTransform, 'panX' | 'panY'> {
  return panViewportToPlaceDocumentPointAtScreenPoint(
    documentPoint,
    viewportCenterScreen,
    canvasWidth,
    canvasHeight,
    viewportCenterScreen,
    viewport,
  );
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
