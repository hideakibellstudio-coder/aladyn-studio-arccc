/**
 * ARCcC Pillar 2 - UI Core: Dock Workspace System (Lumenia V2 AdvancedDockSystem)
 * Aligned with `ui/plugins/system/workspace_core/workspace/dock/dock_system.py`:
 * - Left & Right `SidebarWidget` (`54px` wide) with `44×44px` `SidebarButton`s (`rounded-[8px]`)
 * - Drag & Drop of panel buttons between Left and Right dock bars
 * - `DrawerContentContainer` (`280px` wide) with `34px` `DrawerHeader` (showing single panel name or
 *   "PAINÉIS EMPILHADOS" when multiple panels are open) and `PanelCardBox` framing
 * - Symmetric top-right Pin button: when pinned, the `54px` SidebarWidget smoothly collapses
 *   and the Drawer slides to take its space (`0px` offset)
 * - Top `PillHandle` (`36×8px` capsule) that reveals the `SidebarWidget` on mouse hover while pinned
 * - Automatic click-outside collapse when unpinned
 */

import React, { useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import {
  Brush,
  Compass,
  GripVertical,
  Layers,
  Minus,
  Palette,
  Pin,
  PinOff,
  Sliders,
} from 'lucide-react';
import { TranslationDictionary } from '../../utils/i18n';
import { FloatingPanelId, StudioThemeTokens } from '../../utils/theme';
import { DockAssignmentState } from '../dialogs';
import { DockEmbeddedContext } from '../panels/floating-panel-frame';

export interface DockPanelRenderItem {
  readonly id: FloatingPanelId;
  readonly title: string;
  readonly advancedLabel?: string;
  readonly isAdvancedOpen?: boolean;
  readonly onToggleAdvanced?: () => void;
  readonly content: React.ReactNode;
}

interface DockWorkspaceSystemProps {
  readonly dockAssignment: DockAssignmentState;
  readonly panelsMap: Record<FloatingPanelId, DockPanelRenderItem>;
  readonly openPanelsInDrawer: Readonly<Record<FloatingPanelId, boolean>>;
  readonly leftDrawerOpen: boolean;
  readonly rightDrawerOpen: boolean;
  readonly leftDrawerPinned: boolean;
  readonly rightDrawerPinned: boolean;
  readonly wireframeMode: boolean;
  readonly theme: StudioThemeTokens;
  readonly t: TranslationDictionary;
  readonly onTogglePanelInDrawer: (side: 'left' | 'right', panelId: FloatingPanelId) => void;
  readonly onTogglePinDrawer: (side: 'left' | 'right') => void;
  readonly onCollapseUnpinnedDrawers: () => void;
  readonly onMovePanelSide: (panelId: FloatingPanelId, targetSide: 'left' | 'right') => void;
  readonly onOpenDockManager: () => void;
}

const SIDEBAR_WIDTH = 54;
const DRAWER_WIDTH = 284;

export const DockWorkspaceSystem: React.FC<DockWorkspaceSystemProps> = ({
  dockAssignment,
  panelsMap,
  openPanelsInDrawer,
  leftDrawerOpen,
  rightDrawerOpen,
  leftDrawerPinned,
  rightDrawerPinned,
  wireframeMode,
  theme,
  t,
  onTogglePanelInDrawer,
  onTogglePinDrawer,
  onCollapseUnpinnedDrawers,
  onMovePanelSide,
  onOpenDockManager,
}) => {
  const [leftHoverRevealBar, setLeftHoverRevealBar] = useState<boolean>(false);
  const [rightHoverRevealBar, setRightHoverRevealBar] = useState<boolean>(false);
  const [dragOverSide, setDragOverSide] = useState<'left' | 'right' | null>(null);

  const leftHoverTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const rightHoverTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const leftContainerRef = useRef<HTMLDivElement>(null);
  const rightContainerRef = useRef<HTMLDivElement>(null);

  // Clear pending timers on unmount
  useEffect(() => {
    return () => {
      if (leftHoverTimerRef.current) clearTimeout(leftHoverTimerRef.current);
      if (rightHoverTimerRef.current) clearTimeout(rightHoverTimerRef.current);
    };
  }, []);

  // Reset hover reveal when unpinned
  useEffect(() => {
    if (!leftDrawerPinned) setLeftHoverRevealBar(false);
  }, [leftDrawerPinned]);

  useEffect(() => {
    if (!rightDrawerPinned) setRightHoverRevealBar(false);
  }, [rightDrawerPinned]);

  // Click-outside auto-collapse for unpinned open drawers
  useEffect(() => {
    const handlePointerDownOutside = (e: MouseEvent) => {
      const target = e.target as Node | null;
      if (!target) return;

      const clickedInsideLeft = leftContainerRef.current?.contains(target) ?? false;
      const clickedInsideRight = rightContainerRef.current?.contains(target) ?? false;

      if (!clickedInsideLeft && !clickedInsideRight) {
        if ((leftDrawerOpen && !leftDrawerPinned) || (rightDrawerOpen && !rightDrawerPinned)) {
          onCollapseUnpinnedDrawers();
        }
      }
    };

    window.addEventListener('pointerdown', handlePointerDownOutside, true);
    return () => {
      window.removeEventListener('pointerdown', handlePointerDownOutside, true);
    };
  }, [
    leftDrawerOpen,
    leftDrawerPinned,
    rightDrawerOpen,
    rightDrawerPinned,
    onCollapseUnpinnedDrawers,
  ]);

  const getPanelIcon = (id: FloatingPanelId) => {
    switch (id) {
      case 'color':
        return <Palette className="w-[20px] h-[20px]" />;
      case 'brush':
        return <Brush className="w-[20px] h-[20px]" />;
      case 'navigator':
        return <Compass className="w-[20px] h-[20px]" />;
      case 'layers':
        return <Layers className="w-[20px] h-[20px]" />;
    }
  };

  const handleDragStart = (e: React.DragEvent<HTMLButtonElement>, panelId: FloatingPanelId) => {
    e.dataTransfer.setData('text/plain', panelId);
    e.dataTransfer.effectAllowed = 'move';
  };

  const handleDragOver = (e: React.DragEvent<HTMLDivElement>, side: 'left' | 'right') => {
    e.preventDefault();
    e.dataTransfer.dropEffect = 'move';
    if (dragOverSide !== side) {
      setDragOverSide(side);
    }
  };

  const handleDrop = (e: React.DragEvent<HTMLDivElement>, side: 'left' | 'right') => {
    e.preventDefault();
    setDragOverSide(null);
    const rawId = e.dataTransfer.getData('text/plain') as FloatingPanelId;
    if (rawId === 'color' || rawId === 'brush' || rawId === 'navigator' || rawId === 'layers') {
      onMovePanelSide(rawId, side);
    }
  };

  // Determine whether the 54px SidebarWidget is collapsed (when drawer is open & pinned & not hover-revealed)
  const isLeftBarCollapsed = leftDrawerOpen && leftDrawerPinned && !leftHoverRevealBar;
  const isRightBarCollapsed = rightDrawerOpen && rightDrawerPinned && !rightHoverRevealBar;

  // Determine drawer horizontal offset (0px when pinned & bar collapsed, 54px otherwise)
  const leftDrawerOffsetPx = isLeftBarCollapsed ? 0 : SIDEBAR_WIDTH;
  const rightDrawerOffsetPx = isRightBarCollapsed ? 0 : SIDEBAR_WIDTH;

  const leftAccumulatedPanels = dockAssignment.left.filter((id) => openPanelsInDrawer[id]);
  const rightAccumulatedPanels = dockAssignment.right.filter((id) => openPanelsInDrawer[id]);

  return (
    <DockEmbeddedContext.Provider value={true}>
      {/* LEFT DOCK BAR & LEFT DRAWER */}
      <div
        ref={leftContainerRef}
        data-testid="dock-left-region"
        className="fixed top-9 bottom-7 left-0 z-30 pointer-events-none flex"
      >
        {/* Left SidebarWidget (54px wide, 44x44px SidebarButtons, collapses smoothly when pinned) */}
        <div
          data-testid="dock-bar-left"
          onMouseEnter={() => {
            if (leftHoverTimerRef.current) clearTimeout(leftHoverTimerRef.current);
            if (leftDrawerPinned) setLeftHoverRevealBar(true);
          }}
          onMouseLeave={() => {
            if (leftDrawerPinned) setLeftHoverRevealBar(false);
          }}
          onDragOver={(e) => handleDragOver(e, 'left')}
          onDragLeave={() => setDragOverSide(null)}
          onDrop={(e) => handleDrop(e, 'left')}
          style={{
            width: SIDEBAR_WIDTH,
            transform: isLeftBarCollapsed
              ? `translateX(-${SIDEBAR_WIDTH}px)`
              : 'translateX(0px)',
          }}
          className={`pointer-events-auto h-full ${theme.panelHeaderBg} border-r ${
            dragOverSide === 'left' ? 'border-amber-400 bg-amber-500/10' : theme.borderSolid
          } flex flex-col items-center py-2 px-[5px] gap-1.5 transition-transform duration-300 ease-out select-none`}
        >
          {dockAssignment.left.map((pid) => {
            const item = panelsMap[pid];
            const isActive = leftDrawerOpen && openPanelsInDrawer[pid];
            return (
              <button
                key={pid}
                data-testid={`dock-btn-${pid}`}
                type="button"
                draggable
                onDragStart={(e) => handleDragStart(e, pid)}
                onClick={() => onTogglePanelInDrawer('left', pid)}
                aria-pressed={isActive}
                title={`${item.title} (${t.dock.dragPanelHint})`}
                className={`w-[44px] h-[44px] rounded-[8px] flex items-center justify-center border transition-colors cursor-grab active:cursor-grabbing ${
                  isActive
                    ? `${theme.accentBg} text-white border-transparent shadow-sm`
                    : `${theme.panelBg} ${theme.borderSolid} ${theme.textSecondary} hover:border-amber-400 hover:${theme.textPrimary}`
                }`}
              >
                {getPanelIcon(pid)}
              </button>
            );
          })}

        </div>

        {/* Left Drawer (Gaveta Esquerda — 284px wide) */}
        <AnimatePresence initial={false}>
          {leftDrawerOpen && (
            <motion.div
              key="left-drawer"
              data-testid="dock-drawer-left"
              role="region"
              aria-label={leftAccumulatedPanels.map((id) => panelsMap[id].title).join(', ')}
              initial={{ opacity: 0, x: -14 }}
              animate={{ opacity: 1, x: 0, left: leftDrawerOffsetPx }}
              exit={{ opacity: 0, x: -14 }}
              transition={{ duration: 0.18, ease: 'easeOut' }}
              style={{
                left: leftDrawerOffsetPx,
                width: DRAWER_WIDTH,
              }}
              className={`pointer-events-auto absolute top-0 bottom-0 ${theme.panelBg} border-r ${
                wireframeMode ? 'border-dashed border-amber-400' : theme.borderSolid
              } shadow-2xl flex flex-col select-none`}
            >
            {/* DrawerHeader (34px tall) with Top PillHandle on outer edge (when pinned) and Symmetric Pin Button */}
            <div
              className={`h-[34px] px-2.5 flex items-center justify-between border-b ${theme.borderSolid} ${theme.panelHeaderBg} shrink-0`}
            >
              <div className="flex items-center min-w-0">
                {/* Lumenia V2 PillHandle (36x8px capsule on outer left corner when pinned) */}
                {leftDrawerPinned && (
                  <div
                    data-testid="dock-hover-pill-left"
                    onMouseEnter={() => {
                      if (leftHoverTimerRef.current) clearTimeout(leftHoverTimerRef.current);
                      setLeftHoverRevealBar(true);
                    }}
                    onMouseLeave={() => {
                      leftHoverTimerRef.current = setTimeout(() => {
                        if (leftDrawerPinned) setLeftHoverRevealBar(false);
                      }, 250);
                    }}
                    title={t.dock.hoverPillHint}
                    className="w-[36px] h-[8px] rounded-[3px] bg-[rgba(200,200,200,0.55)] hover:bg-[rgba(255,255,255,0.95)] cursor-pointer shadow-sm transition-colors shrink-0"
                  />
                )}
              </div>

              {/* Symmetric Pin Button (Icon-Only, 24x24px) */}
              <button
                data-testid="dock-pin-btn-left"
                type="button"
                onClick={() => onTogglePinDrawer('left')}
                title={leftDrawerPinned ? t.dock.unpinDrawer : t.dock.pinDrawer}
                aria-label={leftDrawerPinned ? t.dock.unpinDrawer : t.dock.pinDrawer}
                className={`w-6 h-6 rounded-[4px] flex items-center justify-center border transition-colors shrink-0 ${
                  leftDrawerPinned
                    ? 'bg-indigo-500/30 border-indigo-400 text-white'
                    : `border-transparent ${theme.textSecondary} hover:bg-white/10 hover:${theme.textPrimary}`
                }`}
              >
                {leftDrawerPinned ? <PinOff className="w-3.5 h-3.5" /> : <Pin className="w-3.5 h-3.5" />}
              </button>
            </div>

            {/* Accumulated Panels Stack wrapped in PanelCardBox frames */}
            <div className="flex-1 overflow-y-auto py-1 space-y-1">
              {leftAccumulatedPanels.length === 0 ? (
                <div className={`p-6 text-center text-xs ${theme.textMuted}`}>
                  {t.dock.emptyDrawerHint}
                </div>
              ) : (
                leftAccumulatedPanels.map((pid) => {
                  const item = panelsMap[pid];
                  return (
                    <div
                      key={pid}
                      data-testid={`dock-stacked-panel-${pid}`}
                      className={`mx-1.5 my-1 rounded-[8px] border ${theme.borderSolid} ${theme.surfaceSubtle} overflow-hidden flex flex-col`}
                    >
                      {/* Compact Card Header */}
                      <div
                        className={`h-6 px-2 flex items-center justify-between gap-2 border-b ${theme.borderSolid} ${theme.panelHeaderBg}`}
                      >
                        <span className={`text-[10px] font-bold uppercase tracking-wider ${theme.textSecondary} truncate whitespace-nowrap`}>
                          {item.title}
                        </span>
                        <div className="flex items-center gap-1 shrink-0">
                          {item.onToggleAdvanced && (
                            <button
                              data-testid={`panel-${pid}-advanced-btn`}
                              type="button"
                              onClick={item.onToggleAdvanced}
                              className={`h-4 px-1.5 rounded-[3px] flex items-center gap-1 text-[9px] border whitespace-nowrap shrink-0 transition-colors ${
                                item.isAdvancedOpen
                                  ? `${theme.accentBg} text-white border-transparent`
                                  : `border-transparent ${theme.textSecondary} hover:${theme.textPrimary}`
                              }`}
                            >
                              <Sliders className="w-2.5 h-2.5 shrink-0" />
                              <span>{item.advancedLabel}</span>
                            </button>
                          )}
                          <button
                            type="button"
                            onClick={() => onTogglePanelInDrawer('left', pid)}
                            title="Recolher painel da gaveta"
                            className={`p-0.5 ${theme.textMuted} hover:${theme.textPrimary}`}
                          >
                            <Minus className="w-3 h-3" />
                          </button>
                        </div>
                      </div>
                      <div className="p-2">{item.content}</div>
                    </div>
                  );
                })
              )}
            </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      {/* RIGHT DOCK BAR & RIGHT DRAWER */}
      <div
        ref={rightContainerRef}
        data-testid="dock-right-region"
        className="fixed top-9 bottom-7 right-0 z-30 pointer-events-none flex flex-row-reverse"
      >
        {/* Right SidebarWidget (54px wide, 44x44px SidebarButtons, collapses smoothly when pinned) */}
        <div
          data-testid="dock-bar-right"
          onMouseEnter={() => {
            if (rightHoverTimerRef.current) clearTimeout(rightHoverTimerRef.current);
            if (rightDrawerPinned) setRightHoverRevealBar(true);
          }}
          onMouseLeave={() => {
            if (rightDrawerPinned) setRightHoverRevealBar(false);
          }}
          onDragOver={(e) => handleDragOver(e, 'right')}
          onDragLeave={() => setDragOverSide(null)}
          onDrop={(e) => handleDrop(e, 'right')}
          style={{
            width: SIDEBAR_WIDTH,
            transform: isRightBarCollapsed
              ? `translateX(${SIDEBAR_WIDTH}px)`
              : 'translateX(0px)',
          }}
          className={`pointer-events-auto h-full ${theme.panelHeaderBg} border-l ${
            dragOverSide === 'right' ? 'border-amber-400 bg-amber-500/10' : theme.borderSolid
          } flex flex-col items-center py-2 px-[5px] gap-1.5 transition-transform duration-300 ease-out select-none`}
        >
          {dockAssignment.right.map((pid) => {
            const item = panelsMap[pid];
            const isActive = rightDrawerOpen && openPanelsInDrawer[pid];
            return (
              <button
                key={pid}
                data-testid={`dock-btn-${pid}`}
                type="button"
                draggable
                onDragStart={(e) => handleDragStart(e, pid)}
                onClick={() => onTogglePanelInDrawer('right', pid)}
                aria-pressed={isActive}
                title={`${item.title} (${t.dock.dragPanelHint})`}
                className={`w-[44px] h-[44px] rounded-[8px] flex items-center justify-center border transition-colors cursor-grab active:cursor-grabbing ${
                  isActive
                    ? `${theme.accentBg} text-white border-transparent shadow-sm`
                    : `${theme.panelBg} ${theme.borderSolid} ${theme.textSecondary} hover:border-amber-400 hover:${theme.textPrimary}`
                }`}
              >
                {getPanelIcon(pid)}
              </button>
            );
          })}

        </div>

        {/* Right Drawer (Gaveta Direita — 284px wide) */}
        <AnimatePresence initial={false}>
          {rightDrawerOpen && (
            <motion.div
              key="right-drawer"
              data-testid="dock-drawer-right"
              role="region"
              aria-label={rightAccumulatedPanels.map((id) => panelsMap[id].title).join(', ')}
              initial={{ opacity: 0, x: 14 }}
              animate={{ opacity: 1, x: 0, right: rightDrawerOffsetPx }}
              exit={{ opacity: 0, x: 14 }}
              transition={{ duration: 0.18, ease: 'easeOut' }}
              style={{
                right: rightDrawerOffsetPx,
                width: DRAWER_WIDTH,
              }}
              className={`pointer-events-auto absolute top-0 bottom-0 ${theme.panelBg} border-l ${
                wireframeMode ? 'border-dashed border-amber-400' : theme.borderSolid
              } shadow-2xl flex flex-col select-none`}
            >
            {/* DrawerHeader (34px tall) with Symmetric Left Pin Button and Right PillHandle (when pinned) */}
            <div
              className={`h-[34px] px-2.5 flex items-center justify-between border-b ${theme.borderSolid} ${theme.panelHeaderBg} shrink-0`}
            >
              {/* Symmetric Pin Button on the inner side (left) */}
              <button
                data-testid="dock-pin-btn-right"
                type="button"
                onClick={() => onTogglePinDrawer('right')}
                title={rightDrawerPinned ? t.dock.unpinDrawer : t.dock.pinDrawer}
                aria-label={rightDrawerPinned ? t.dock.unpinDrawer : t.dock.pinDrawer}
                className={`w-6 h-6 rounded-[4px] flex items-center justify-center border transition-colors shrink-0 ${
                  rightDrawerPinned
                    ? 'bg-indigo-500/30 border-indigo-400 text-white'
                    : `border-transparent ${theme.textSecondary} hover:bg-white/10 hover:${theme.textPrimary}`
                }`}
              >
                {rightDrawerPinned ? <PinOff className="w-3.5 h-3.5" /> : <Pin className="w-3.5 h-3.5" />}
              </button>

              {/* PillHandle on the outer side (right, near right dock bar) */}
              <div className="flex items-center min-w-0">
                {rightDrawerPinned && (
                  <div
                    data-testid="dock-hover-pill-right"
                    onMouseEnter={() => {
                      if (rightHoverTimerRef.current) clearTimeout(rightHoverTimerRef.current);
                      setRightHoverRevealBar(true);
                    }}
                    onMouseLeave={() => {
                      rightHoverTimerRef.current = setTimeout(() => {
                        if (rightDrawerPinned) setRightHoverRevealBar(false);
                      }, 250);
                    }}
                    title={t.dock.hoverPillHint}
                    className="w-[36px] h-[8px] rounded-[3px] bg-[rgba(200,200,200,0.55)] hover:bg-[rgba(255,255,255,0.95)] cursor-pointer shadow-sm transition-colors shrink-0"
                  />
                )}
              </div>
            </div>

            {/* Accumulated Panels Stack wrapped in PanelCardBox frames */}
            <div className="flex-1 overflow-y-auto py-1 space-y-1">
              {rightAccumulatedPanels.length === 0 ? (
                <div className={`p-6 text-center text-xs ${theme.textMuted}`}>
                  {t.dock.emptyDrawerHint}
                </div>
              ) : (
                rightAccumulatedPanels.map((pid) => {
                  const item = panelsMap[pid];
                  return (
                    <div
                      key={pid}
                      data-testid={`dock-stacked-panel-${pid}`}
                      className={`mx-1.5 my-1 rounded-[8px] border ${theme.borderSolid} ${theme.surfaceSubtle} overflow-hidden flex flex-col`}
                    >
                      <div
                        className={`h-6 px-2 flex items-center justify-between gap-2 border-b ${theme.borderSolid} ${theme.panelHeaderBg}`}
                      >
                        <span className={`text-[10px] font-bold uppercase tracking-wider ${theme.textSecondary} truncate whitespace-nowrap`}>
                          {item.title}
                        </span>
                        <div className="flex items-center gap-1 shrink-0">
                          {item.onToggleAdvanced && (
                            <button
                              data-testid={`panel-${pid}-advanced-btn`}
                              type="button"
                              onClick={item.onToggleAdvanced}
                              className={`h-4 px-1.5 rounded-[3px] flex items-center gap-1 text-[9px] border whitespace-nowrap shrink-0 transition-colors ${
                                item.isAdvancedOpen
                                  ? `${theme.accentBg} text-white border-transparent`
                                  : `border-transparent ${theme.textSecondary} hover:${theme.textPrimary}`
                              }`}
                            >
                              <Sliders className="w-2.5 h-2.5 shrink-0" />
                              <span>{item.advancedLabel}</span>
                            </button>
                          )}
                          <button
                            type="button"
                            onClick={() => onTogglePanelInDrawer('right', pid)}
                            title="Recolher painel da gaveta"
                            className={`p-0.5 ${theme.textMuted} hover:${theme.textPrimary}`}
                          >
                            <Minus className="w-3 h-3" />
                          </button>
                        </div>
                      </div>
                      <div className="p-2">{item.content}</div>
                    </div>
                  );
                })
              )}
            </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </DockEmbeddedContext.Provider>
  );
};
