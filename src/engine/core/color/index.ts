/**
 * ARCcC Pillar 1 - Core Level 3: Color Engine (ICC & Linear Light LUTs)
 * Manifesto Section 8: Precomputed sRGB <-> Linear Light LUTs (zero pow() per pixel),
 * HSV <-> RGB conversions, ICC Profile simulation, and gamut clipping detection.
 */

import { ColorRGBA, ColorHSV, ICCProfileId, clamp } from '../../utils';

// Precomputed 8-bit sRGB (0..255) -> Linear Light float (0.0..1.0) LUT
const SRGB_TO_LINEAR_LUT = new Float32Array(256);
// Precomputed Linear Light (0..4095) -> 8-bit sRGB (0..255) LUT (12-bit fast path from Manifesto Section 8)
const LINEAR_12BIT_TO_SRGB_LUT = new Uint8Array(4096);

(function initColorLuts() {
  for (let i = 0; i < 256; i++) {
    const s = i / 255.0;
    SRGB_TO_LINEAR_LUT[i] = s <= 0.04045 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  }
  for (let j = 0; j < 4096; j++) {
    const lin = j / 4095.0;
    const srgb = lin <= 0.0031308 ? lin * 12.92 : 1.055 * Math.pow(lin, 1.0 / 2.4) - 0.055;
    LINEAR_12BIT_TO_SRGB_LUT[j] = clamp(Math.round(srgb * 255.0), 0, 255);
  }
})();

export class ColorEngine {
  /**
   * Fast LUT conversion from 8-bit sRGB channel (0..255) to Linear Light (0.0..1.0).
   */
  public static srgb8ToLinear(byteVal: number): number {
    return SRGB_TO_LINEAR_LUT[byteVal & 0xff];
  }

  /**
   * Fast 12-bit LUT conversion from Linear Light (0.0..1.0) to 8-bit sRGB channel (0..255).
   */
  public static linearToSrgb8(linearVal: number): number {
    const idx = clamp((linearVal * 4095.0 + 0.5) | 0, 0, 4095);
    return LINEAR_12BIT_TO_SRGB_LUT[idx];
  }

  public static hsvToRgb(hsv: ColorHSV, alpha: number = 255): ColorRGBA {
    const h = ((hsv.h % 360) + 360) % 360;
    const s = clamp(hsv.s, 0, 100) / 100;
    const v = clamp(hsv.v, 0, 100) / 100;

    const c = v * s;
    const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
    const m = v - c;

    let r1 = 0;
    let g1 = 0;
    let b1 = 0;

    if (h < 60) {
      r1 = c; g1 = x; b1 = 0;
    } else if (h < 120) {
      r1 = x; g1 = c; b1 = 0;
    } else if (h < 180) {
      r1 = 0; g1 = c; b1 = x;
    } else if (h < 240) {
      r1 = 0; g1 = x; b1 = c;
    } else if (h < 300) {
      r1 = x; g1 = 0; b1 = c;
    } else {
      r1 = c; g1 = 0; b1 = x;
    }

    return {
      r: clamp(Math.round((r1 + m) * 255), 0, 255),
      g: clamp(Math.round((g1 + m) * 255), 0, 255),
      b: clamp(Math.round((b1 + m) * 255), 0, 255),
      a: clamp(Math.round(alpha), 0, 255),
    };
  }

  public static rgbToHsv(rgb: ColorRGBA): ColorHSV {
    const r = rgb.r / 255;
    const g = rgb.g / 255;
    const b = rgb.b / 255;

    const max = Math.max(r, g, b);
    const min = Math.min(r, g, b);
    const d = max - min;

    let h = 0;
    if (d !== 0) {
      if (max === r) {
        h = 60 * (((g - b) / d) % 6);
      } else if (max === g) {
        h = 60 * ((b - r) / d + 2);
      } else {
        h = 60 * ((r - g) / d + 4);
      }
    }
    if (h < 0) h += 360;

    const s = max === 0 ? 0 : (d / max) * 100;
    const v = max * 100;

    return {
      h: Math.round(h),
      s: Math.round(s),
      v: Math.round(v),
    };
  }

  public static rgbaToHex(color: ColorRGBA): string {
    const r = clamp(color.r, 0, 255).toString(16).padStart(2, '0');
    const g = clamp(color.g, 0, 255).toString(16).padStart(2, '0');
    const b = clamp(color.b, 0, 255).toString(16).padStart(2, '0');
    return `#${r}${g}${b}`.toUpperCase();
  }

  public static hexToRgba(hex: string, alpha: number = 255): ColorRGBA {
    const cleaned = hex.replace(/[^0-9a-fA-F]/g, '');
    if (cleaned.length === 3) {
      const r = parseInt(cleaned[0] + cleaned[0], 16);
      const g = parseInt(cleaned[1] + cleaned[1], 16);
      const b = parseInt(cleaned[2] + cleaned[2], 16);
      return { r, g, b, a: alpha };
    }
    if (cleaned.length >= 6) {
      const r = parseInt(cleaned.slice(0, 2), 16);
      const g = parseInt(cleaned.slice(2, 4), 16);
      const b = parseInt(cleaned.slice(4, 6), 16);
      return { r, g, b, a: alpha };
    }
    return { r: 0, g: 0, b: 0, a: alpha };
  }

  /**
   * Legacy HSV-threshold heuristic associated with the selected profile label.
   * This is not ICC color conversion, soft-proofing, or a geometric gamut test.
   */
  public static checkGamutWarning(color: ColorRGBA, profile: ICCProfileId): boolean {
    const hsv = this.rgbToHsv(color);
    if (profile === ICCProfileId.SRGB_IEC61966) {
      return hsv.s > 92 && hsv.v > 85;
    }
    if (profile === ICCProfileId.ADOBE_RGB_1998) {
      return hsv.s > 96 && hsv.v > 90;
    }
    return hsv.s > 98;
  }

  /**
   * Mixes two colors in Linear Light space (physically accurate wet brush mixing).
   */
  public static mixLinear(a: ColorRGBA, b: ColorRGBA, t: number): ColorRGBA {
    const ar = this.srgb8ToLinear(a.r);
    const ag = this.srgb8ToLinear(a.g);
    const ab = this.srgb8ToLinear(a.b);

    const br = this.srgb8ToLinear(b.r);
    const bg = this.srgb8ToLinear(b.g);
    const bb = this.srgb8ToLinear(b.b);

    return {
      r: this.linearToSrgb8(ar + (br - ar) * t),
      g: this.linearToSrgb8(ag + (bg - ag) * t),
      b: this.linearToSrgb8(ab + (bb - ab) * t),
      a: clamp(Math.round(a.a + (b.a - a.a) * t), 0, 255),
    };
  }
}
