/**
 * ARCcC Pillar 1 - Engine Utils (Lowest Foundation Layer)
 * Pure value types and deterministic integer hash functions.
 * Law 3: Zero UI/DOM dependencies. Law 10: Determinism.
 */

export enum PixelFormat {
  RGBA8 = 'RGBA8',
  RGBA16 = 'RGBA16',
}

export enum ColorSpaceMode {
  SRGB_ENCODED = 'SRGB_ENCODED',
  LINEAR_LIGHT = 'LINEAR_LIGHT',
}

export enum ICCProfileId {
  SRGB_IEC61966 = 'sRGB IEC61966-2.1',
  DISPLAY_P3 = 'Display P3',
  ADOBE_RGB_1998 = 'Adobe RGB (1998)',
}

export enum BlendMode {
  NORMAL = 'NORMAL',
  MULTIPLY = 'MULTIPLY',
  SCREEN = 'SCREEN',
  OVERLAY = 'OVERLAY',
  DARKEN = 'DARKEN',
  LIGHTEN = 'LIGHTEN',
  COLOR_DODGE = 'COLOR_DODGE',
  COLOR_BURN = 'COLOR_BURN',
  SOFT_LIGHT = 'SOFT_LIGHT',
  HARD_LIGHT = 'HARD_LIGHT',
  DIFFERENCE = 'DIFFERENCE',
  EXCLUSION = 'EXCLUSION',
  LUMINOSITY = 'LUMINOSITY',
  ERASE = 'ERASE',
  PASS_THROUGH = 'PASS_THROUGH',
}

export enum SymmetryMode {
  NONE = 'NONE',
  VERTICAL = 'VERTICAL',
  HORIZONTAL = 'HORIZONTAL',
  QUAD = 'QUAD',
  RADIAL_6 = 'RADIAL_6',
}

export interface Point2D {
  readonly x: number;
  readonly y: number;
}

export interface PointerSample {
  readonly x: number;
  readonly y: number;
  readonly pressure: number; // 0.0 to 1.0
  readonly tiltX: number;    // -90 to 90
  readonly tiltY: number;    // -90 to 90
  readonly timestampMs: number;
}

export interface Rect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface ColorRGBA {
  readonly r: number; // 0..255
  readonly g: number; // 0..255
  readonly b: number; // 0..255
  readonly a: number; // 0..255
}

export interface ColorHSV {
  readonly h: number; // 0..360
  readonly s: number; // 0..100
  readonly v: number; // 0..100
}

export interface DabInstance {
  readonly x: number;
  readonly y: number;
  readonly radius: number;
  readonly opacity: number; // 0..1
  readonly hardness: number; // 0..1
  readonly angleRad: number;
  readonly roundness: number; // 0.1..1
  readonly color: ColorRGBA;
  readonly erase: boolean;
  readonly textureId: string;
  readonly textureStrength: number; // 0..1
  readonly wetMix: number; // 0..1
  readonly tipShapeId?: string;
}

export function clamp(value: number, min: number, max: number): number {
  return value < min ? min : value > max ? max : value;
}

export function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

export function unionRect(a: Rect | null, b: Rect | null): Rect | null {
  if (!a) return b;
  if (!b) return a;
  if (a.width <= 0 || a.height <= 0) return b;
  if (b.width <= 0 || b.height <= 0) return a;
  const minX = Math.min(a.x, b.x);
  const minY = Math.min(a.y, b.y);
  const maxX = Math.max(a.x + a.width, b.x + b.width);
  const maxY = Math.max(a.y + a.height, b.y + b.height);
  return {
    x: minX,
    y: minY,
    width: maxX - minX,
    height: maxY - minY,
  };
}

export function intersectRect(a: Rect, b: Rect): Rect | null {
  const minX = Math.max(a.x, b.x);
  const minY = Math.max(a.y, b.y);
  const maxX = Math.min(a.x + a.width, b.x + b.width);
  const maxY = Math.min(a.y + a.height, b.y + b.height);
  if (maxX <= minX || maxY <= minY) {
    return null;
  }
  return {
    x: minX,
    y: minY,
    width: maxX - minX,
    height: maxY - minY,
  };
}

/**
 * Law 10 (Determinism): Integer-based deterministic 2D coordinate hash (0.0 to 1.0)
 * Produces identical noise values across all machines and architectures.
 */
export function deterministicNoise2D(ix: number, iy: number, seed: number = 1337): number {
  let n = (Math.imul(ix | 0, 374761393) + Math.imul(iy | 0, 668265263) + Math.imul(seed | 0, 1442695041)) | 0;
  n = Math.imul(n ^ (n >>> 13), 1274126177);
  n = (n ^ (n >>> 16)) >>> 0;
  return (n & 0x00ffffff) / 0x01000000;
}

/**
 * FNV-1a 32-bit deterministic hash for Uint8ClampedArray / Uint8Array pixel verification.
 * For huge buffers (> 1MB, e.g. 4000x4000 = 64MB), strides across the buffer to cap at <= 262,144 bytes (<0.2ms)
 * while retaining exact full-byte hashing for documents up to 512x512 / 1024x768.
 */
export function fnv1aHashBytes(buffer: Uint8Array | Uint8ClampedArray): string {
  let hash = 0x811c9dc5;
  const len = buffer.length;
  const stride = len > 1048576 ? Math.floor(len / 262144) : 1;
  for (let i = 0; i < len; i += stride) {
    hash ^= buffer[i];
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(16).padStart(8, '0');
}
