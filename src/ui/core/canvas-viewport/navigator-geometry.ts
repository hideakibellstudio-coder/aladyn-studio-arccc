export interface NavigatorPoint {
  readonly x: number;
  readonly y: number;
}

export interface NavigatorPreviewRect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

/** Fit the document inside the preview without distorting its aspect ratio. */
export function calculateNavigatorPreviewRect(
  documentWidth: number,
  documentHeight: number,
  previewWidth: number,
  previewHeight: number,
  margin = 8,
): NavigatorPreviewRect {
  if (
    !Number.isFinite(documentWidth) || documentWidth <= 0 ||
    !Number.isFinite(documentHeight) || documentHeight <= 0 ||
    !Number.isFinite(previewWidth) || previewWidth <= 0 ||
    !Number.isFinite(previewHeight) || previewHeight <= 0
  ) {
    return { x: 0, y: 0, width: 0, height: 0 };
  }

  const safeMargin = Number.isFinite(margin) ? Math.max(0, margin) : 0;
  const availableWidth = Math.max(1, previewWidth - safeMargin * 2);
  const availableHeight = Math.max(1, previewHeight - safeMargin * 2);
  const scale = Math.min(
    availableWidth / documentWidth,
    availableHeight / documentHeight,
  );
  const width = documentWidth * scale;
  const height = documentHeight * scale;

  return {
    x: (previewWidth - width) * 0.5,
    y: (previewHeight - height) * 0.5,
    width,
    height,
  };
}

export function mapDocumentPointToNavigatorPreview(
  point: NavigatorPoint,
  documentWidth: number,
  documentHeight: number,
  previewRect: NavigatorPreviewRect,
): NavigatorPoint {
  return {
    x: previewRect.x + (point.x / documentWidth) * previewRect.width,
    y: previewRect.y + (point.y / documentHeight) * previewRect.height,
  };
}

/**
 * Convert a preview-canvas coordinate to document space. Coordinates in the
 * letterboxed margin intentionally clamp to the nearest document edge.
 */
export function mapNavigatorPreviewPointToDocument(
  point: NavigatorPoint,
  documentWidth: number,
  documentHeight: number,
  previewRect: NavigatorPreviewRect,
): NavigatorPoint {
  if (previewRect.width <= 0 || previewRect.height <= 0) {
    return { x: 0, y: 0 };
  }

  const normalizedX = Math.max(
    0,
    Math.min(1, (point.x - previewRect.x) / previewRect.width),
  );
  const normalizedY = Math.max(
    0,
    Math.min(1, (point.y - previewRect.y) / previewRect.height),
  );

  return {
    x: normalizedX * documentWidth,
    y: normalizedY * documentHeight,
  };
}

type PolygonBoundary = {
  readonly isInside: (point: NavigatorPoint) => boolean;
  readonly intersect: (start: NavigatorPoint, end: NavigatorPoint) => NavigatorPoint;
};

/** Clip a viewport quadrilateral to the document rectangle (Sutherland-Hodgman). */
export function clipPolygonToDocumentBounds(
  polygon: readonly NavigatorPoint[],
  documentWidth: number,
  documentHeight: number,
): NavigatorPoint[] {
  if (
    polygon.length < 3 ||
    !Number.isFinite(documentWidth) || documentWidth <= 0 ||
    !Number.isFinite(documentHeight) || documentHeight <= 0
  ) {
    return [];
  }

  const boundaries: PolygonBoundary[] = [
    {
      isInside: (point) => point.x >= 0,
      intersect: (start, end) => {
        const denominator = end.x - start.x;
        const t = denominator === 0 ? 0 : (0 - start.x) / denominator;
        return { x: 0, y: start.y + (end.y - start.y) * t };
      },
    },
    {
      isInside: (point) => point.x <= documentWidth,
      intersect: (start, end) => {
        const denominator = end.x - start.x;
        const t = denominator === 0 ? 0 : (documentWidth - start.x) / denominator;
        return { x: documentWidth, y: start.y + (end.y - start.y) * t };
      },
    },
    {
      isInside: (point) => point.y >= 0,
      intersect: (start, end) => {
        const denominator = end.y - start.y;
        const t = denominator === 0 ? 0 : (0 - start.y) / denominator;
        return { x: start.x + (end.x - start.x) * t, y: 0 };
      },
    },
    {
      isInside: (point) => point.y <= documentHeight,
      intersect: (start, end) => {
        const denominator = end.y - start.y;
        const t = denominator === 0 ? 0 : (documentHeight - start.y) / denominator;
        return { x: start.x + (end.x - start.x) * t, y: documentHeight };
      },
    },
  ];

  let result = polygon.map((point) => ({ x: point.x, y: point.y }));

  for (const boundary of boundaries) {
    if (result.length === 0) break;
    const input = result;
    result = [];
    let previous = input[input.length - 1];
    let previousInside = boundary.isInside(previous);

    for (const current of input) {
      const currentInside = boundary.isInside(current);
      if (currentInside) {
        if (!previousInside) result.push(boundary.intersect(previous, current));
        result.push(current);
      } else if (previousInside) {
        result.push(boundary.intersect(previous, current));
      }
      previous = current;
      previousInside = currentInside;
    }
  }

  return result;
}
