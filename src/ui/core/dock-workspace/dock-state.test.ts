import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  createInitialDockWorkspaceState,
  dockWorkspaceReducer,
} from './dock-state';

describe('Dock workspace state', () => {
  it('opens the requested panel without changing the opposite drawer', () => {
    const initial = createInitialDockWorkspaceState();
    const next = dockWorkspaceReducer(initial, {
      type: 'toggle-panel',
      side: 'left',
      panelId: 'brush',
    });

    assert.equal(next.drawersOpen.left, true);
    assert.equal(next.drawersOpen.right, false);
    assert.equal(next.openPanels.brush, true);
    assert.equal(next.openPanels.color, true);
  });

  it('closes an unpinned drawer when its last active panel is toggled off', () => {
    const initial = createInitialDockWorkspaceState();
    const opened = dockWorkspaceReducer(initial, {
      type: 'toggle-panel',
      side: 'left',
      panelId: 'color',
    });
    const closed = dockWorkspaceReducer(opened, {
      type: 'toggle-panel',
      side: 'left',
      panelId: 'color',
    });

    assert.equal(closed.openPanels.color, false);
    assert.equal(closed.drawersOpen.left, false);
  });

  it('keeps a stacked drawer open until its final active panel is removed', () => {
    const initial = createInitialDockWorkspaceState();
    const first = dockWorkspaceReducer(initial, {
      type: 'toggle-panel',
      side: 'left',
      panelId: 'brush',
    });
    const second = dockWorkspaceReducer(first, {
      type: 'toggle-panel',
      side: 'left',
      panelId: 'color',
    });

    assert.equal(second.drawersOpen.left, true);
    assert.equal(second.openPanels.brush, true);
    assert.equal(second.openPanels.color, false);

    const closed = dockWorkspaceReducer(second, {
      type: 'toggle-panel',
      side: 'left',
      panelId: 'brush',
    });
    assert.equal(closed.drawersOpen.left, false);
  });

  it('transfers the final active panel and closes the emptied source drawer', () => {
    const initial = createInitialDockWorkspaceState();
    const opened = {
      ...initial,
      drawersOpen: { left: true, right: false },
    };
    const moved = dockWorkspaceReducer(opened, {
      type: 'move-panel',
      panelId: 'color',
      targetSide: 'right',
    });

    assert.deepEqual(moved.assignment.left, ['brush']);
    assert.deepEqual(moved.assignment.right, ['navigator', 'layers', 'color']);
    assert.equal(moved.openPanels.color, true);
    assert.equal(moved.drawersOpen.left, false);
    assert.equal(moved.drawersOpen.right, true);
  });

  it('moves an inactive panel without activating it or opening the target drawer', () => {
    const initial = createInitialDockWorkspaceState();
    const moved = dockWorkspaceReducer(initial, {
      type: 'move-panel',
      panelId: 'brush',
      targetSide: 'right',
    });

    assert.equal(moved.openPanels.brush, false);
    assert.equal(moved.drawersOpen.right, false);
    assert.deepEqual(moved.assignment.left, ['color']);
    assert.deepEqual(moved.assignment.right, ['navigator', 'layers', 'brush']);
  });

  it('does not change state or open a drawer when dropped on the same side', () => {
    const initial = createInitialDockWorkspaceState();
    const moved = dockWorkspaceReducer(initial, {
      type: 'move-panel',
      panelId: 'color',
      targetSide: 'left',
    });

    assert.equal(moved, initial);
  });

  it('keeps the source drawer open when other active panels remain', () => {
    const initial = createInitialDockWorkspaceState();
    const opened = dockWorkspaceReducer(initial, {
      type: 'toggle-panel',
      side: 'left',
      panelId: 'brush',
    });
    const moved = dockWorkspaceReducer(opened, {
      type: 'move-panel',
      panelId: 'color',
      targetSide: 'right',
    });

    assert.equal(moved.drawersOpen.left, true);
    assert.equal(moved.openPanels.brush, true);
    assert.equal(moved.drawersOpen.right, true);
  });

  it('collapses only unpinned drawers and preserves their panel selection', () => {
    const initial = createInitialDockWorkspaceState();
    const opened = dockWorkspaceReducer(initial, {
      type: 'toggle-pin',
      side: 'right',
    });
    const collapsed = dockWorkspaceReducer(opened, {
      type: 'collapse-unpinned',
    });

    assert.equal(collapsed.drawersOpen.left, false);
    assert.equal(collapsed.drawersOpen.right, true);
    assert.equal(collapsed.drawersPinned.right, true);
    assert.equal(collapsed.openPanels.navigator, true);
    assert.equal(collapsed.openPanels.layers, true);
  });

  it('keeps pin state when the final panel closes', () => {
    const initial = createInitialDockWorkspaceState();
    const pinned = dockWorkspaceReducer(initial, {
      type: 'toggle-pin',
      side: 'left',
    });
    const closed = dockWorkspaceReducer(pinned, {
      type: 'toggle-panel',
      side: 'left',
      panelId: 'color',
    });

    assert.equal(closed.drawersOpen.left, false);
    assert.equal(closed.drawersPinned.left, true);
  });

  it('reorders panels within their side and ignores moves beyond its bounds', () => {
    const initial = createInitialDockWorkspaceState();
    const reordered = dockWorkspaceReducer(initial, {
      type: 'reorder-panel',
      panelId: 'brush',
      direction: 'up',
    });
    const atBoundary = dockWorkspaceReducer(reordered, {
      type: 'reorder-panel',
      panelId: 'brush',
      direction: 'up',
    });

    assert.deepEqual(reordered.assignment.left, ['brush', 'color']);
    assert.equal(atBoundary, reordered);
  });

  it('ignores panel commands for an id not assigned to the requested drawer', () => {
    const initial = createInitialDockWorkspaceState();
    const unchanged = dockWorkspaceReducer(initial, {
      type: 'toggle-panel',
      side: 'right',
      panelId: 'brush',
    });

    assert.equal(unchanged, initial);
  });
});
