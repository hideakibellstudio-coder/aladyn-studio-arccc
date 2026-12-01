import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  calculateNavigatorPreviewRect,
  clipPolygonToDocumentBounds,
  mapDocumentPointToNavigatorPreview,
  mapNavigatorPreviewPointToDocument,
} from "./navigator-geometry";

describe("Navigator preview geometry", () => {
  it("fits landscape and portrait documents without stretching", () => {
    const landscape = calculateNavigatorPreviewRect(2000, 1000, 236, 132, 8);
    assert.deepEqual(landscape, {
      x: 8,
      y: 11,
      width: 220,
      height: 110,
    });

    const portrait = calculateNavigatorPreviewRect(1000, 2000, 236, 132, 8);
    assert.deepEqual(portrait, {
      x: 89,
      y: 8,
      width: 58,
      height: 116,
    });
  });

  it("maps document points into preview coordinates and back", () => {
    const rect = calculateNavigatorPreviewRect(1600, 900, 236, 132, 8);
    const documentPoint = { x: 1200, y: 225 };
    const previewPoint = mapDocumentPointToNavigatorPreview(
      documentPoint,
      1600,
      900,
      rect,
    );
    const restored = mapNavigatorPreviewPointToDocument(
      previewPoint,
      1600,
      900,
      rect,
    );

    assert.ok(Math.abs(restored.x - documentPoint.x) < 1e-9);
    assert.ok(Math.abs(restored.y - documentPoint.y) < 1e-9);
  });

  it("clamps clicks in letterboxed margins to the nearest document edge", () => {
    const rect = calculateNavigatorPreviewRect(1000, 2000, 236, 132, 8);
    const topMarginClick = mapNavigatorPreviewPointToDocument(
      { x: 5, y: 0 },
      1000,
      2000,
      rect,
    );

    assert.deepEqual(topMarginClick, { x: 0, y: 0 });
  });

  it("clips a viewport that extends beyond all four document edges", () => {
    const clipped = clipPolygonToDocumentBounds(
      [
        { x: -20, y: -10 },
        { x: 120, y: -10 },
        { x: 120, y: 110 },
        { x: -20, y: 110 },
      ],
      100,
      100,
    );

    const normalized = clipped
      .map(({ x, y }) => [x, y] as const)
      .sort(([ax, ay], [bx, by]) => ax - bx || ay - by);
    assert.deepEqual(normalized, [
      [0, 0],
      [0, 100],
      [100, 0],
      [100, 100],
    ]);
  });

  it("preserves an interior rotated viewport polygon", () => {
    const polygon = [
      { x: 40, y: 10 },
      { x: 90, y: 50 },
      { x: 60, y: 90 },
      { x: 10, y: 50 },
    ];
    assert.deepEqual(clipPolygonToDocumentBounds(polygon, 100, 100), polygon);
  });

  it("returns no visible polygon when the viewport is outside the document", () => {
    assert.deepEqual(
      clipPolygonToDocumentBounds(
        [
          { x: 120, y: 120 },
          { x: 160, y: 120 },
          { x: 160, y: 160 },
          { x: 120, y: 160 },
        ],
        100,
        100,
      ),
      [],
    );
  });
});
