import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  classifyColorWheelPoint,
  colorRgbaKey,
  parseHexColorDraft,
  preserveHsvContext,
  sampleColorWheelPoint,
} from "../ui/core/panels/color-panel/color-panel-model";

describe("Color panel input and wheel model", () => {
  it("accepts only complete six-digit RGB hex values and preserves alpha", () => {
    assert.deepEqual(parseHexColorDraft("#aB00Ef", 73), {
      r: 171,
      g: 0,
      b: 239,
      a: 73,
    });
    assert.deepEqual(parseHexColorDraft("FF8040"), {
      r: 255,
      g: 128,
      b: 64,
      a: 255,
    });
    assert.equal(parseHexColorDraft("#FFF"), null);
    assert.equal(parseHexColorDraft("#12345"), null);
    assert.equal(parseHexColorDraft("#1234567"), null);
    assert.equal(parseHexColorDraft("#12GG56"), null);
    assert.equal(parseHexColorDraft(""), null);
  });

  it("compares complete RGBA values rather than only RGB display hex", () => {
    assert.equal(colorRgbaKey({ r: 1, g: 2, b: 3, a: 4 }), "1,2,3,4");
    assert.notEqual(
      colorRgbaKey({ r: 1, g: 2, b: 3, a: 4 }),
      colorRgbaKey({ r: 1, g: 2, b: 3, a: 5 }),
    );
  });

  it("preserves hue for gray and hue plus saturation for black", () => {
    const previous = { h: 241, s: 83, v: 62 };
    assert.deepEqual(
      preserveHsvContext({ r: 128, g: 128, b: 128, a: 255 }, previous),
      { h: 241, s: 0, v: 50 },
    );
    assert.deepEqual(
      preserveHsvContext({ r: 0, g: 0, b: 0, a: 255 }, previous),
      { h: 241, s: 83, v: 0 },
    );
    assert.deepEqual(
      preserveHsvContext({ r: 255, g: 0, b: 0, a: 255 }, previous),
      { h: 0, s: 100, v: 100 },
    );
  });

  it("classifies the wheel's central square and hue ring independently", () => {
    assert.equal(classifyColorWheelPoint(76, 76), "sv");
    assert.equal(classifyColorWheelPoint(40, 40), "sv");
    assert.equal(classifyColorWheelPoint(146, 76), "hue");
    assert.equal(classifyColorWheelPoint(10, 76), "hue");
  });

  it("maps the hue ring in screen-coordinate quadrants and retains S/V", () => {
    const initial = { h: 25, s: 67, v: 81 };
    assert.equal(sampleColorWheelPoint(146, 76, initial, "hue").h, 0);
    assert.equal(sampleColorWheelPoint(76, 146, initial, "hue").h, 90);
    assert.equal(sampleColorWheelPoint(6, 76, initial, "hue").h, 180);
    assert.equal(sampleColorWheelPoint(76, 6, initial, "hue").h, 270);
    assert.deepEqual(
      sampleColorWheelPoint(146, 76, initial, "hue"),
      { h: 0, s: 67, v: 81 },
    );
  });

  it("maps SV-square corners to the expected saturation and value bounds", () => {
    const initial = { h: 205, s: 50, v: 50 };
    assert.deepEqual(
      sampleColorWheelPoint(40, 40, initial, "sv"),
      { h: 205, s: 0, v: 100 },
    );
    assert.deepEqual(
      sampleColorWheelPoint(112, 112, initial, "sv"),
      { h: 205, s: 100, v: 0 },
    );
    assert.deepEqual(
      sampleColorWheelPoint(76, 76, initial, "sv"),
      { h: 205, s: 50, v: 50 },
    );
  });
});
