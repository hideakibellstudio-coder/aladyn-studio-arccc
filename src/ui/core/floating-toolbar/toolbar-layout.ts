export interface FloatingToolbarLayoutInput {
  viewportWidth: number;
  viewportHeight: number;
  leftInset: number;
  rightInset: number;
  toolbarWidth: number;
  toolbarHeight: number;
  requestedCenterX: number;
  requestedBottom: number;
  preferredPanelWidth?: number;
  preferredPanelHeight?: number;
  edgeMargin?: number;
  minBottom?: number;
  panelGap?: number;
}

export interface FloatingToolbarLayout {
  centerX: number;
  bottom: number;
  toolbarMaxWidth: number;
  panelCenterX: number;
  panelOffsetX: number;
  panelWidth: number;
  panelMaxHeight: number;
  advancedColumns: 1 | 2;
  opensAbove: boolean;
}

function finiteOr(value: number, fallback: number): number {
  return Number.isFinite(value) ? value : fallback;
}

function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

/**
 * Keep the toolbar and its advanced panel inside the actual unobstructed
 * workspace, accounting for both dock insets and the measured toolbar size.
 *
 * requestedBottom uses CSS bottom-origin coordinates.
 */
export function calculateFloatingToolbarLayout(
  input: FloatingToolbarLayoutInput,
): FloatingToolbarLayout {
  const viewportWidth = Math.max(0, finiteOr(input.viewportWidth, 0));
  const viewportHeight = Math.max(0, finiteOr(input.viewportHeight, 0));
  const edgeMargin = Math.max(0, finiteOr(input.edgeMargin ?? 12, 12));
  const panelGap = Math.max(0, finiteOr(input.panelGap ?? 10, 10));
  const leftInset = clamp(finiteOr(input.leftInset, 0), 0, viewportWidth);
  const rightInset = clamp(finiteOr(input.rightInset, 0), 0, viewportWidth - leftInset);
  const usableLeft = leftInset + edgeMargin;
  const usableRight = Math.max(usableLeft, viewportWidth - rightInset - edgeMargin);
  const availableWidth = Math.max(0, usableRight - usableLeft);

  const toolbarMaxWidth = availableWidth;
  const toolbarWidth = clamp(
    finiteOr(input.toolbarWidth, availableWidth),
    0,
    toolbarMaxWidth,
  );
  const toolbarHalf = toolbarWidth * 0.5;
  const minCenterX = usableLeft + toolbarHalf;
  const maxCenterX = Math.max(minCenterX, usableRight - toolbarHalf);
  const centerX = clamp(
    finiteOr(input.requestedCenterX, (usableLeft + usableRight) * 0.5),
    minCenterX,
    maxCenterX,
  );

  const toolbarHeight = Math.max(0, finiteOr(input.toolbarHeight, 0));
  const maxBottom = Math.max(edgeMargin, viewportHeight - toolbarHeight - edgeMargin);
  const minBottom = Math.min(
    maxBottom,
    Math.max(edgeMargin, finiteOr(input.minBottom ?? 34, 34)),
  );
  const bottom = clamp(
    finiteOr(input.requestedBottom, minBottom),
    minBottom,
    maxBottom,
  );

  const panelWidth = Math.min(
    Math.max(0, finiteOr(input.preferredPanelWidth ?? 660, 660)),
    availableWidth,
  );
  const panelHalf = panelWidth * 0.5;
  const panelMinCenterX = usableLeft + panelHalf;
  const panelMaxCenterX = Math.max(panelMinCenterX, usableRight - panelHalf);
  const panelCenterX = clamp(centerX, panelMinCenterX, panelMaxCenterX);
  const spaceAbove = Math.max(
    0,
    viewportHeight - bottom - toolbarHeight - panelGap - edgeMargin,
  );
  const spaceBelow = Math.max(0, bottom - panelGap - edgeMargin);
  const opensAbove = spaceAbove >= spaceBelow;
  const availablePanelHeight = opensAbove ? spaceAbove : spaceBelow;
  const panelMaxHeight = Math.min(
    Math.max(0, finiteOr(input.preferredPanelHeight ?? 440, 440)),
    availablePanelHeight,
  );

  return {
    centerX,
    bottom,
    toolbarMaxWidth,
    panelCenterX,
    panelOffsetX: panelCenterX - centerX,
    panelWidth,
    panelMaxHeight,
    advancedColumns: panelWidth >= 520 ? 2 : 1,
    opensAbove,
  };
}
