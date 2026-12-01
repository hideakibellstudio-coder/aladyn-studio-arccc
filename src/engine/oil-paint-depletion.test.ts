import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { oilPaintLoadFactor } from "./core/brush/materials/oil-material";

describe("Oil paint depletion", () => {
  it("keeps an infinite reservoir when depletion is zero", () => {
    assert.equal(oilPaintLoadFactor(0, 40, 0), 1);
    assert.equal(oilPaintLoadFactor(10_000, 40, 0), 1);
  });

  it("starts full and reaches empty after eight brush diameters at full strength", () => {
    assert.equal(oilPaintLoadFactor(0, 40, 1), 1);
    assert.equal(oilPaintLoadFactor(320, 40, 1), 0);
  });

  it("uses a smooth, monotonic falloff over the stroke distance", () => {
    const values = [0, 80, 160, 240, 320].map((distance) =>
      oilPaintLoadFactor(distance, 40, 1),
    );

    assert.deepEqual(values, [1, 0.84375, 0.5, 0.15625, 0]);
    assert.ok(values.every((value, index) =>
      index === 0 || value <= (values[index - 1] ?? 1),
    ));
  });

  it("scales exhaustion distance by depletion strength", () => {
    assert.ok(oilPaintLoadFactor(160, 40, 0.5) > oilPaintLoadFactor(160, 40, 1));
    assert.equal(oilPaintLoadFactor(320, 40, 0.5), 0.5);
    assert.equal(oilPaintLoadFactor(640, 40, 0.5), 0);
  });

  it("clamps strength and ignores invalid distance inputs", () => {
    assert.equal(oilPaintLoadFactor(320, 40, 2), 0);
    assert.equal(oilPaintLoadFactor(320, 40, -1), 1);
    assert.equal(oilPaintLoadFactor(Number.NaN, 40, 1), 1);
    assert.equal(oilPaintLoadFactor(100, Number.POSITIVE_INFINITY, 1), 1);
    assert.equal(oilPaintLoadFactor(100, 40, Number.NaN), 1);
  });
});
