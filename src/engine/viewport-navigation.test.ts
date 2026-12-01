import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  calculateViewportFitZoom,
  clampViewportZoom,
  documentToScreenPoint,
  panViewportToCenterDocumentPoint,
  panViewportToPlaceDocumentPointAtScreenPoint,
  screenToDocumentPoint,
  zoomViewportAtScreenPoint,
  type ViewportTransform,
} from "./core/math";
import type { Point2D } from "./utils";

function closeTo(actual: number, expected: number, epsilon = 1e-8): void {
  assert.ok(
    Math.abs(actual - expected) <= epsilon,
    `Expected ${actual} to be within ${epsilon} of ${expected}`,
  );
}

describe("Viewport navigation math", () => {
  it("fits the full document with the requested screen-space margin", () => {
    closeTo(calculateViewportFitZoom(1024, 768, 1440, 836, 0, 32), 772 / 768);
  });

  it("fits the rotated document using its rotated bounding box", () => {
    closeTo(calculateViewportFitZoom(200, 100, 300, 180, 0, 20), 1.3);
    closeTo(calculateViewportFitZoom(200, 100, 300, 180, 90, 20), 0.7);
  });

  it("clamps zoom interactions to one supported interval", () => {
    assert.equal(clampViewportZoom(-10), 0.1);
    assert.equal(clampViewportZoom(100), 16);
    assert.equal(clampViewportZoom(Number.NaN), 0.1);
  });

  it("keeps the document point under the pointer fixed during zoom", () => {
    const viewport: ViewportTransform = {
      zoom: 1.4,
      panX: 73,
      panY: -42,
      rotationDeg: 31,
      flipX: true,
    };
    const center = { x: 640, y: 360 };
    const anchor = { x: 281, y: 492 };
    const before = screenToDocumentPoint(anchor, 1800, 1200, center, viewport);
    const zoomed = zoomViewportAtScreenPoint(
      anchor,
      1800,
      1200,
      center,
      viewport,
      3.25,
    );
    const after = screenToDocumentPoint(anchor, 1800, 1200, center, zoomed);

    closeTo(after.x, before.x);
    closeTo(after.y, before.y);
    assert.equal(zoomed.zoom, 3.25);
    assert.equal(zoomed.rotationDeg, viewport.rotationDeg);
    assert.equal(zoomed.flipX, viewport.flipX);
  });

  it("keeps a gesture anchor under a moving screen point during zoom and rotation", () => {
    const initialViewport: ViewportTransform = {
      zoom: 1.8,
      panX: -92,
      panY: 47,
      rotationDeg: 23,
      flipX: true,
    };
    const center: Point2D = { x: 800, y: 450 };
    const initialScreenPoint: Point2D = { x: 620, y: 380 };
    const anchorDocumentPoint = screenToDocumentPoint(
      initialScreenPoint,
      2200,
      1400,
      center,
      initialViewport,
    );
    const targetScreenPoint: Point2D = { x: 740, y: 510 };
    const nextCamera: ViewportTransform = {
      zoom: 3.6,
      panX: 0,
      panY: 0,
      rotationDeg: -58,
      flipX: true,
    };
    const pan = panViewportToPlaceDocumentPointAtScreenPoint(
      anchorDocumentPoint,
      targetScreenPoint,
      2200,
      1400,
      center,
      nextCamera,
    );
    const projected = documentToScreenPoint(
      anchorDocumentPoint,
      2200,
      1400,
      center,
      { ...nextCamera, ...pan },
    );

    closeTo(projected.x, targetScreenPoint.x);
    closeTo(projected.y, targetScreenPoint.y);
  });

  it("centers a navigator-selected document point with rotation and mirroring", () => {
    const viewport: ViewportTransform = {
      zoom: 2.2,
      panX: -120,
      panY: 80,
      rotationDeg: -47,
      flipX: true,
    };
    const center: Point2D = { x: 700, y: 420 };
    const target: Point2D = { x: 1320, y: 284 };
    const pan = panViewportToCenterDocumentPoint(
      target,
      2400,
      1600,
      center,
      viewport,
    );
    const centered = documentToScreenPoint(
      target,
      2400,
      1600,
      center,
      { ...viewport, ...pan },
    );

    closeTo(centered.x, center.x);
    closeTo(centered.y, center.y);
  });
});
