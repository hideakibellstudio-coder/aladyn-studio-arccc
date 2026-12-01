import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  calculateViewportRotationFromDrag,
  calculateViewportRotationFromHorizontalDrag,
  normalizeViewportRotation,
} from './viewport-gesture';

describe('Viewport rotation gestures', () => {
  it('normalizes positive and negative rotations into [-180, 180)', () => {
    assert.equal(normalizeViewportRotation(0), 0);
    assert.equal(normalizeViewportRotation(180), -180);
    assert.equal(normalizeViewportRotation(540), -180);
    assert.equal(normalizeViewportRotation(-181), 179);
    assert.equal(normalizeViewportRotation(725), 5);
  });

  it('uses the shortest angular delta when the pointer crosses the angle seam', () => {
    const start = (179 * Math.PI) / 180;
    const current = (-179 * Math.PI) / 180;
    assert.ok(Math.abs(calculateViewportRotationFromDrag(start, current, 10) - 12) < 1e-9);
  });

  it('supports reverse rotation across the angle seam', () => {
    const start = (-179 * Math.PI) / 180;
    const current = (179 * Math.PI) / 180;
    assert.ok(Math.abs(calculateViewportRotationFromDrag(start, current, -10) + 12) < 1e-9);
  });

  it('does not change the camera when the pointer returns to its start angle', () => {
    const angle = 1.234;
    assert.equal(calculateViewportRotationFromDrag(angle, angle, 47), 47);
  });

  it('supports precise horizontal rotation when dragging near the camera pivot', () => {
    assert.equal(calculateViewportRotationFromHorizontalDrag(100, 120, 15), 25);
    assert.equal(calculateViewportRotationFromHorizontalDrag(120, 100, 15), 5);
    assert.equal(calculateViewportRotationFromHorizontalDrag(100, 100, 179), 179);
  });

  it('rejects non-finite gesture coordinates instead of corrupting the camera', () => {
    assert.throws(() => normalizeViewportRotation(Number.NaN), RangeError);
    assert.throws(
      () => calculateViewportRotationFromDrag(0, Number.POSITIVE_INFINITY, 0),
      RangeError,
    );
  });
});
