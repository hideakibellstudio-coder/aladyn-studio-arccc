import type { DockAssignmentState } from '../dialogs';
import type { FloatingPanelId } from '../../utils/theme';

export type DockSide = 'left' | 'right';

export interface DockWorkspaceState {
  readonly assignment: DockAssignmentState;
  readonly openPanels: Readonly<Record<FloatingPanelId, boolean>>;
  readonly drawersOpen: Readonly<Record<DockSide, boolean>>;
  readonly drawersPinned: Readonly<Record<DockSide, boolean>>;
}

export type DockWorkspaceAction =
  | { readonly type: 'toggle-panel'; readonly side: DockSide; readonly panelId: FloatingPanelId }
  | { readonly type: 'toggle-pin'; readonly side: DockSide }
  | { readonly type: 'collapse-unpinned' }
  | { readonly type: 'move-panel'; readonly panelId: FloatingPanelId; readonly targetSide: DockSide }
  | { readonly type: 'reorder-panel'; readonly panelId: FloatingPanelId; readonly direction: 'up' | 'down' };

export function createInitialDockWorkspaceState(): DockWorkspaceState {
  return {
    assignment: {
      left: ['color', 'brush'],
      right: ['navigator', 'layers'],
    },
    openPanels: {
      color: true,
      brush: false,
      navigator: true,
      layers: true,
    },
    drawersOpen: {
      left: false,
      right: false,
    },
    drawersPinned: {
      left: false,
      right: false,
    },
  };
}

export function dockWorkspaceReducer(
  state: DockWorkspaceState,
  action: DockWorkspaceAction,
): DockWorkspaceState {
  switch (action.type) {
    case 'toggle-panel': {
      if (!state.assignment[action.side].includes(action.panelId)) return state;

      if (!state.drawersOpen[action.side]) {
        return {
          ...state,
          drawersOpen: { ...state.drawersOpen, [action.side]: true },
          openPanels: { ...state.openPanels, [action.panelId]: true },
        };
      }

      const openPanels = {
        ...state.openPanels,
        [action.panelId]: !state.openPanels[action.panelId],
      };
      const hasVisiblePanel = state.assignment[action.side].some((id) => openPanels[id]);

      return {
        ...state,
        openPanels,
        drawersOpen: {
          ...state.drawersOpen,
          [action.side]: hasVisiblePanel,
        },
      };
    }

    case 'toggle-pin':
      return {
        ...state,
        drawersOpen: { ...state.drawersOpen, [action.side]: true },
        drawersPinned: {
          ...state.drawersPinned,
          [action.side]: !state.drawersPinned[action.side],
        },
      };

    case 'collapse-unpinned': {
      const drawersOpen = {
        left: state.drawersPinned.left ? state.drawersOpen.left : false,
        right: state.drawersPinned.right ? state.drawersOpen.right : false,
      };
      if (
        drawersOpen.left === state.drawersOpen.left &&
        drawersOpen.right === state.drawersOpen.right
      ) {
        return state;
      }
      return { ...state, drawersOpen };
    }

    case 'move-panel': {
      const sourceSide: DockSide | null = state.assignment.left.includes(action.panelId)
        ? 'left'
        : state.assignment.right.includes(action.panelId)
          ? 'right'
          : null;
      if (sourceSide === null || sourceSide === action.targetSide) return state;

      const wasOpen = state.openPanels[action.panelId];
      const sourcePanels = state.assignment[sourceSide].filter((id) => id !== action.panelId);
      const targetPanels = [...state.assignment[action.targetSide], action.panelId];
      const assignment: DockAssignmentState = {
        ...state.assignment,
        [sourceSide]: sourcePanels,
        [action.targetSide]: targetPanels,
      };
      const sourceHasVisiblePanel = sourcePanels.some((id) => state.openPanels[id]);

      return {
        ...state,
        assignment,
        drawersOpen: {
          ...state.drawersOpen,
          [sourceSide]: sourceHasVisiblePanel ? state.drawersOpen[sourceSide] : false,
          [action.targetSide]: wasOpen || state.drawersOpen[action.targetSide],
        },
      };
    }

    case 'reorder-panel': {
      const side: DockSide = state.assignment.left.includes(action.panelId)
        ? 'left'
        : 'right';
      const panels = [...state.assignment[side]];
      const index = panels.indexOf(action.panelId);
      if (index < 0) return state;

      const nextIndex = action.direction === 'up' ? index - 1 : index + 1;
      if (nextIndex < 0 || nextIndex >= panels.length) return state;

      [panels[index], panels[nextIndex]] = [panels[nextIndex], panels[index]];
      return {
        ...state,
        assignment: {
          ...state.assignment,
          [side]: panels,
        },
      };
    }
  }
}
