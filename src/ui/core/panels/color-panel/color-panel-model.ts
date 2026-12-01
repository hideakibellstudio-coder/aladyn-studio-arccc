import { ColorEngine } from "../../../../engine/core/color";
import type { ColorHSV, ColorRGBA } from "../../../../engine/utils";

export const COLOR_WHEEL_SIZE = 152;
export const COLOR_WHEEL_OUTER_RADIUS = 72;
export const COLOR_WHEEL_INNER_RADIUS = 54;
export const COLOR_WHEEL_SQUARE_HALF = 36;

export type ColorWheelDragMode = "hue" | "sv";

/** Strictly accepts the panel's documented #RRGGBB format (with optional #). */
export function parseHexColorDraft(
  value: string,
  alpha = 255,
): ColorRGBA | null {
  const normalized = value.trim().startsWith("#")
    ? value.trim()
    : `#${value.trim()}`;
  if (!/^#[0-9a-fA-F]{6}$/.test(normalized)) return null;

  const parsedAlpha = Number.isFinite(alpha)
    ? Math.max(0, Math.min(255, Math.round(alpha)))
    : 255;

  return {
    r: Number.parseInt(normalized.slice(1, 3), 16),
    g: Number.parseInt(normalized.slice(3, 5), 16),
    b: Number.parseInt(normalized.slice(5, 7), 16),
    a: parsedAlpha,
  };
}

export function colorRgbaKey(color: ColorRGBA): string {
  return `${color.r},${color.g},${color.b},${color.a}`;
}

export function sameColorRgba(a: ColorRGBA, b: ColorRGBA): boolean {
  return colorRgbaKey(a) === colorRgbaKey(b);
}

/** Mirrors native-session HSV memory rules for achromatic and black colors. */
export function preserveHsvContext(
  color: ColorRGBA,
  previous: ColorHSV,
): ColorHSV {
  const converted = ColorEngine.rgbToHsv(color);
  const isBlack = converted.v === 0;
  return {
    h: converted.s === 0 || isBlack ? previous.h : converted.h,
    s: isBlack ? previous.s : converted.s,
    v: converted.v,
  };
}

/** Classify a pointer-down using the same priority as the visible wheel geometry. */
export function classifyColorWheelPoint(
  x: number,
  y: number,
): ColorWheelDragMode {
  const center = COLOR_WHEEL_SIZE * 0.5;
  const dx = x - center;
  const dy = y - center;
  const distance = Math.hypot(dx, dy);
  const squareX = center - COLOR_WHEEL_SQUARE_HALF;
  const squareY = center - COLOR_WHEEL_SQUARE_HALF;
  const squareSize = COLOR_WHEEL_SQUARE_HALF * 2;

  const insideSquare =
    x >= squareX - 2 &&
    x <= squareX + squareSize + 2 &&
    y >= squareY - 2 &&
    y <= squareY + squareSize + 2;

  if (insideSquare) return "sv";
  if (
    distance >= COLOR_WHEEL_INNER_RADIUS &&
    distance <= COLOR_WHEEL_OUTER_RADIUS + 6
  ) {
    return "hue";
  }
  if (distance < COLOR_WHEEL_INNER_RADIUS) return "sv";
  return "hue";
}

/** Convert a wheel-local pointer position into HSV without losing the other axes. */
export function sampleColorWheelPoint(
  x: number,
  y: number,
  current: ColorHSV,
  mode: ColorWheelDragMode,
): ColorHSV {
  const center = COLOR_WHEEL_SIZE * 0.5;
  const dx = x - center;
  const dy = y - center;

  if (mode === "hue") {
    let degrees = (Math.atan2(dy, dx) * 180) / Math.PI;
    if (degrees < 0) degrees += 360;
    return { ...current, h: Math.round(degrees) % 360 };
  }

  const squareX = center - COLOR_WHEEL_SQUARE_HALF;
  const squareY = center - COLOR_WHEEL_SQUARE_HALF;
  const squareSize = COLOR_WHEEL_SQUARE_HALF * 2;
  const saturation = Math.max(
    0,
    Math.min(100, Math.round(((x - squareX) / squareSize) * 100)),
  );
  const value = Math.max(
    0,
    Math.min(100, Math.round((1 - (y - squareY) / squareSize) * 100)),
  );
  return { ...current, s: saturation, v: value };
}
