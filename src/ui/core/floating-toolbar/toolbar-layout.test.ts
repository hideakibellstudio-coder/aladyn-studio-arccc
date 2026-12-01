import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { calculateFloatingToolbarLayout } from "./toolbar-layout";

describe("Floating toolbar layout", () => {
  it("keeps the complete toolbar inside dock insets", () => {
    const layout = calculateFloatingToolbarLayout({
      viewportWidth: 1440,
      viewportHeight: 900,
      leftInset: 284,
      rightInset: 284,
      toolbarWidth: 520,
      toolbarHeight: 44,
      requestedCenterX: 720,
      requestedBottom: 42,
    });

    assert.equal(layout.centerX, 720);
    assert.equal(layout.toolbarMaxWidth, 848);
    assert.ok(layout.centerX - 260 >= 296);
    assert.ok(layout.centerX + 260 <= 1144);
  });

  it("clamps an offset toolbar away from the open drawers", () => {
    const layout = calculateFloatingToolbarLayout({
      viewportWidth: 1200,
      viewportHeight: 800,
      leftInset: 284,
      rightInset: 0,
      toolbarWidth: 500,
      toolbarHeight: 44,
      requestedCenterX: 30,
      requestedBottom: 30,
    });

    assert.equal(layout.centerX, 546);
    assert.equal(layout.bottom, 34);
  });

  it("shrinks the toolbar and advanced panel to a narrow usable workspace", () => {
    const layout = calculateFloatingToolbarLayout({
      viewportWidth: 680,
      viewportHeight: 720,
      leftInset: 284,
      rightInset: 284,
      toolbarWidth: 520,
      toolbarHeight: 48,
      requestedCenterX: 340,
      requestedBottom: 40,
    });

    assert.equal(layout.toolbarMaxWidth, 88);
    assert.equal(layout.centerX, 340);
    assert.equal(layout.panelWidth, 88);
    assert.equal(layout.advancedColumns, 1);
    assert.equal(layout.panelCenterX, 340);
  });

  it("opens advanced controls above a toolbar near the bottom and below one near the top", () => {
    const common = {
      viewportWidth: 1400,
      viewportHeight: 900,
      leftInset: 0,
      rightInset: 0,
      toolbarWidth: 540,
      toolbarHeight: 44,
      requestedCenterX: 700,
    };

    assert.equal(
      calculateFloatingToolbarLayout({ ...common, requestedBottom: 42 }).opensAbove,
      true,
    );
    assert.equal(
      calculateFloatingToolbarLayout({ ...common, requestedBottom: 800 }).opensAbove,
      false,
    );
  });

  it("bounds the advanced panel independently when the toolbar is near an edge", () => {
    const layout = calculateFloatingToolbarLayout({
      viewportWidth: 1200,
      viewportHeight: 800,
      leftInset: 180,
      rightInset: 240,
      toolbarWidth: 420,
      toolbarHeight: 44,
      requestedCenterX: 190,
      requestedBottom: 42,
      preferredPanelWidth: 660,
    });

    assert.equal(layout.panelWidth, 660);
    assert.equal(layout.advancedColumns, 2);
    assert.ok(layout.panelCenterX - layout.panelWidth * 0.5 >= 192);
    assert.ok(layout.panelCenterX + layout.panelWidth * 0.5 <= 948);
  });

  it("limits the advanced panel to the vertical space on its selected side", () => {
    const layout = calculateFloatingToolbarLayout({
      viewportWidth: 1200,
      viewportHeight: 500,
      leftInset: 0,
      rightInset: 0,
      toolbarWidth: 520,
      toolbarHeight: 44,
      requestedCenterX: 600,
      requestedBottom: 250,
      preferredPanelHeight: 440,
    });

    assert.equal(layout.opensAbove, false);
    assert.equal(layout.panelMaxHeight, 228);
  });

  it("sanitizes non-finite dimensions and positions", () => {
    const layout = calculateFloatingToolbarLayout({
      viewportWidth: Number.NaN,
      viewportHeight: Number.POSITIVE_INFINITY,
      leftInset: Number.NaN,
      rightInset: Number.NaN,
      toolbarWidth: Number.NaN,
      toolbarHeight: Number.NaN,
      requestedCenterX: Number.NaN,
      requestedBottom: Number.NaN,
    });

    assert.equal(layout.centerX, 12);
    assert.equal(layout.bottom, 12);
    assert.equal(layout.toolbarMaxWidth, 0);
    assert.equal(layout.panelWidth, 0);
    assert.equal(layout.panelMaxHeight, 0);
  });
});
