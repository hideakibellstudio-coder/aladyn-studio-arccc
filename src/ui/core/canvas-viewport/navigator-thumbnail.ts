import {
  calculateNavigatorPreviewRect,
  type NavigatorPreviewRect,
} from "./navigator-geometry";

export function calculateNavigatorThumbnailLayout(
  documentWidth: number,
  documentHeight: number,
  previewWidth: number,
  previewHeight: number,
  margin = 8,
): NavigatorPreviewRect {
  const fitted = calculateNavigatorPreviewRect(
    documentWidth,
    documentHeight,
    previewWidth,
    previewHeight,
    margin,
  );

  return {
    x: Math.round(fitted.x),
    y: Math.round(fitted.y),
    width: Math.max(1, Math.round(fitted.width)),
    height: Math.max(1, Math.round(fitted.height)),
  };
}

/**
 * Downsample the accepted native RGBA cache into a small checker-composited
 * thumbnail. The caller decides when to invoke this; the Navigator subscribes
 * to bridge damage so camera-only changes never regenerate document pixels.
 */
export function createNavigatorThumbnailPixels(
  source: Uint8ClampedArray,
  documentWidth: number,
  documentHeight: number,
  layout: Pick<NavigatorPreviewRect, "width" | "height">,
  checkerSize = 8,
): Uint8ClampedArray {
  if (
    !Number.isInteger(documentWidth) || documentWidth <= 0 ||
    !Number.isInteger(documentHeight) || documentHeight <= 0 ||
    !Number.isInteger(layout.width) || layout.width <= 0 ||
    !Number.isInteger(layout.height) || layout.height <= 0 ||
    !Number.isInteger(checkerSize) || checkerSize <= 0
  ) {
    throw new RangeError("Navigator thumbnail dimensions must be positive integers.");
  }

  const requiredBytes = documentWidth * documentHeight * 4;
  if (source.byteLength < requiredBytes) {
    throw new RangeError(
      `Navigator source cache is incomplete: expected ${requiredBytes} bytes, received ${source.byteLength}.`,
    );
  }

  const output = new Uint8ClampedArray(layout.width * layout.height * 4);

  for (let y = 0; y < layout.height; y++) {
    const sourceY = Math.min(
      documentHeight - 1,
      Math.floor((y / layout.height) * documentHeight),
    );

    for (let x = 0; x < layout.width; x++) {
      const sourceX = Math.min(
        documentWidth - 1,
        Math.floor((x / layout.width) * documentWidth),
      );
      const sourceOffset = (sourceY * documentWidth + sourceX) * 4;
      const targetOffset = (y * layout.width + x) * 4;
      const alpha = source[sourceOffset + 3] / 255;
      const checker = (
        (Math.floor(x / checkerSize) + Math.floor(y / checkerSize)) % 2
      ) === 0 ? 232 : 194;

      output[targetOffset] = Math.round(
        source[sourceOffset] * alpha + checker * (1 - alpha),
      );
      output[targetOffset + 1] = Math.round(
        source[sourceOffset + 1] * alpha + checker * (1 - alpha),
      );
      output[targetOffset + 2] = Math.round(
        source[sourceOffset + 2] * alpha + checker * (1 - alpha),
      );
      output[targetOffset + 3] = 255;
    }
  }

  return output;
}
