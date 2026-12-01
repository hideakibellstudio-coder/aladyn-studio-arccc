/** Normalize camera rotation into the canonical [-180°, 180°) interval. */
export function normalizeViewportRotation(rotationDegrees: number): number {
  if (!Number.isFinite(rotationDegrees)) {
    throw new RangeError('Viewport rotation must be finite.');
  }
  return ((rotationDegrees + 180) % 360 + 360) % 360 - 180;
}

/**
 * Convert a short horizontal drag near the rotation pivot into a camera rotation.
 * Using the horizontal delta avoids the unstable angle produced by atan2(0, 0).
 */
export function calculateViewportRotationFromHorizontalDrag(
  startPointerX: number,
  currentPointerX: number,
  initialRotationDegrees: number,
  degreesPerPixel = 0.5,
): number {
  if (
    !Number.isFinite(startPointerX) ||
    !Number.isFinite(currentPointerX) ||
    !Number.isFinite(initialRotationDegrees) ||
    !Number.isFinite(degreesPerPixel) ||
    degreesPerPixel <= 0
  ) {
    throw new RangeError('Viewport horizontal rotation gesture values must be finite.');
  }
  return normalizeViewportRotation(
    initialRotationDegrees + (currentPointerX - startPointerX) * degreesPerPixel,
  );
}

/**
 * Convert a pointer drag around the viewport center into a camera rotation.
 * atan2(sin, cos) picks the shortest signed angular delta across the ±π seam.
 */
export function calculateViewportRotationFromDrag(
  initialPointerAngleRad: number,
  currentPointerAngleRad: number,
  initialRotationDegrees: number,
): number {
  if (
    !Number.isFinite(initialPointerAngleRad) ||
    !Number.isFinite(currentPointerAngleRad) ||
    !Number.isFinite(initialRotationDegrees)
  ) {
    throw new RangeError('Viewport rotation gesture values must be finite.');
  }

  const angleDelta = Math.atan2(
    Math.sin(currentPointerAngleRad - initialPointerAngleRad),
    Math.cos(currentPointerAngleRad - initialPointerAngleRad),
  );
  return normalizeViewportRotation(
    initialRotationDegrees + (angleDelta * 180) / Math.PI,
  );
}
