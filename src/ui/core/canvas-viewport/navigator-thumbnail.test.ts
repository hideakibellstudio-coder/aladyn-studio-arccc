import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  calculateNavigatorThumbnailLayout,
  createNavigatorThumbnailPixels,
} from "./navigator-thumbnail";

describe("Navigator thumbnail rasterization", () => {
  it("uses the same aspect-preserving, letterboxed fit as the viewport overlay", () => {
    assert.deepEqual(
      calculateNavigatorThumbnailLayout(2000, 1000, 236, 132, 8),
      { x: 8, y: 11, width: 220, height: 110 },
    );
    assert.deepEqual(
      calculateNavigatorThumbnailLayout(1000, 2000, 236, 132, 8),
      { x: 89, y: 8, width: 58, height: 116 },
    );
  });

  it("samples nearest source pixels without changing opaque source colors", () => {
    const source = new Uint8ClampedArray([
      255, 0, 0, 255,
      0, 0, 255, 255,
    ]);
    const pixels = createNavigatorThumbnailPixels(
      source,
      2,
      1,
      { width: 2, height: 1 },
      1,
    );

    assert.deepEqual(Array.from(pixels), [
      255, 0, 0, 255,
      0, 0, 255, 255,
    ]);
  });

  it("composites transparent pixels over the deterministic checkerboard", () => {
    const source = new Uint8ClampedArray([200, 100, 50, 128]);
    const pixels = createNavigatorThumbnailPixels(
      source,
      1,
      1,
      { width: 1, height: 1 },
      8,
    );

    assert.deepEqual(Array.from(pixels), [216, 166, 141, 255]);
  });

  it("rejects a truncated native pixel cache instead of showing a partial thumbnail", () => {
    assert.throws(
      () => createNavigatorThumbnailPixels(
        new Uint8ClampedArray([1, 2, 3, 4]),
        2,
        1,
        { width: 2, height: 1 },
      ),
      /cache is incomplete/,
    );
  });

  it("rejects invalid raster dimensions", () => {
    assert.throws(
      () => createNavigatorThumbnailPixels(
        new Uint8ClampedArray(4),
        1,
        1,
        { width: 0, height: 1 },
      ),
      /positive integers/,
    );
  });
});
