/**
 * ARCcC Pillar 2 - UI Boundary Orchestrator
 * Coordinates:
 * - Empty Startup State & Full Document Lifecycle (Create Document Dialog, Unified Open .lumen/.PNG,
 *   Save As / Export Dialog, True Close Document)
 * - Desktop Dropdown Menu Bar (8 menus, no left brand label, no redundant Undo/Redo buttons)
 * - Workspace Modes: Floating Panels ('floating') vs Dock Mode ('dock') with Left/Right Dock Bars,
 *   accumulating Drawers, symmetric Pin button, smooth Dock Bar collapse, top Hover Pill, Drag & Drop,
 *   and outside-click auto-collapse
 * - Interactive Canvas Viewport, Artist Status Bar, and Real-Time Developer Inspector.
 */

import React, { useCallback, useEffect, useRef, useState } from 'react';
import { FilePlus2, FolderOpen, Layers, Sparkles } from 'lucide-react';
import {
  ExportRenderOptions,
  Point2D,
  ViewportTransform,
  useStudioBridge,
} from '../infrastructure/bridge-client';
import { LocaleId, TRANSLATIONS } from '../utils/i18n';
import {
  FloatingPanelGeometry,
  FloatingPanelId,
  STUDIO_THEMES,
  StudioThemeId,
  createDefaultPanelLayout,
} from '../utils/theme';
import { TopBar, WorkspaceLayoutMode } from '../core/top-bar';
import { ColorPanel } from '../core/panels/color-panel';
import { BrushPanel } from '../core/panels/brush-panel';
import { NavigatorPanel } from '../core/panels/navigator-panel';
import { LayersPanel } from '../core/panels/layers-panel';
import { CanvasViewport } from '../core/canvas-viewport';
import { DeveloperInspector } from '../core/developer-inspector';
import type { NativeTabletDevice } from '../../bridge/tauri';
import {
  PenInputDiagnosticsController,
  type PenInputSampleBatch,
} from '../core/canvas-viewport/pen-input-diagnostics';
import { StatusBar } from '../core/status-bar';
import {
  BrushStudioDialog,
  DockAssignmentState,
  DockLayoutManagerDialog,
  ExportDocumentDialog,
  NewDocumentDialog,
  PenCalibrationDialog,
  CurveLutDialog,
} from '../core/dialogs';
import { DockPanelRenderItem, DockWorkspaceSystem } from '../core/dock-workspace';
import { CanvasFloatingToolbar } from '../core/floating-toolbar';

export const AladynStudioApp: React.FC = () => {
  const { snapshot, bridge } = useStudioBridge();
  const [locale, setLocale] = useState<LocaleId>('pt-BR');
  const [themeId, setThemeId] = useState<StudioThemeId>('graphite');
  const [workspaceMode, setWorkspaceMode] = useState<WorkspaceLayoutMode>('dock');

  const [panels, setPanels] = useState<Record<FloatingPanelId, FloatingPanelGeometry>>(() =>
    createDefaultPanelLayout(
      typeof window !== 'undefined' ? window.innerWidth : 1440,
      typeof window !== 'undefined' ? window.innerHeight : 900
    )
  );

  // Dock Mode State
  const [dockAssignment, setDockAssignment] = useState<DockAssignmentState>({
    left: ['color', 'brush'],
    right: ['navigator', 'layers'],
  });
  const [openPanelsInDrawer, setOpenPanelsInDrawer] = useState<Record<FloatingPanelId, boolean>>({
    color: true,
    brush: false,
    navigator: true,
    layers: true,
  });
  const [leftDrawerOpen, setLeftDrawerOpen] = useState<boolean>(false);
  const [rightDrawerOpen, setRightDrawerOpen] = useState<boolean>(true);
  const [leftDrawerPinned, setLeftDrawerPinned] = useState<boolean>(false);
  const [rightDrawerPinned, setRightDrawerPinned] = useState<boolean>(false);

  // Modal Dialogs State
  const [newDocDialogOpen, setNewDocDialogOpen] = useState<boolean>(false);
  const [exportDialogOpen, setExportDialogOpen] = useState<boolean>(false);
  const [dockManagerOpen, setDockManagerOpen] = useState<boolean>(false);
  const [brushStudioOpen, setBrushStudioOpen] = useState<boolean>(false);
  const [penCalibrationOpen, setPenCalibrationOpen] = useState<boolean>(false);
  const [curveLutOpen, setCurveLutOpen] = useState<boolean>(false);

  const [viewport, setViewport] = useState<ViewportTransform>({
    zoom: 0.85,
    panX: 0,
    panY: 0,
    rotationDeg: 0,
    flipX: false,
  });
  const handleChangeViewport = useCallback((patch: Partial<ViewportTransform>) => {
    setViewport((prev) => ({ ...prev, ...patch }));
  }, []);
  const [cursorDocPos, setCursorDocPos] = useState<Point2D | null>(null);
  const [devModeOpen, setDevModeOpen] = useState<boolean>(false);
  const [penDiagnosticsActive, setPenDiagnosticsActive] = useState(false);
  const penDiagnosticsControllerRef = useRef<PenInputDiagnosticsController | null>(null);

  if (penDiagnosticsControllerRef.current === null) {
    penDiagnosticsControllerRef.current = new PenInputDiagnosticsController(4096, 100);
  }

  const handlePenInputBatch = useCallback((batch: PenInputSampleBatch) => {
    penDiagnosticsControllerRef.current?.recordBatch(batch);
  }, []);

  useEffect(() => {
    const subscribe = bridge.subscribePointerDelivery;
    if (!subscribe) return;
    return subscribe.call(bridge, (event) => {
      penDiagnosticsControllerRef.current?.recordDelivery(event);
    });
  }, [bridge]);

  const startPenDiagnosticsCapture = useCallback(() => {
    penDiagnosticsControllerRef.current?.start();
    setPenDiagnosticsActive(true);
  }, []);

  const stopPenDiagnosticsCapture = useCallback(() => {
    penDiagnosticsControllerRef.current?.stop();
    setPenDiagnosticsActive(false);
  }, []);

  const clearPenDiagnosticsCapture = useCallback(() => {
    penDiagnosticsControllerRef.current?.clear();
    setPenDiagnosticsActive(false);
  }, []);

  const exportPenDiagnosticsCapture = useCallback((
    nativeInventory: NativeTabletDevice[] | null,
    inventoryQueryError: string | null,
  ) => {
    const controller = penDiagnosticsControllerRef.current;
    if (!controller) return;

    const report = {
      ...controller.exportReport(),
      windowsPenInventory: nativeInventory,
      windowsPenInventoryQueryError: inventoryQueryError,
    };
    const blob = new Blob([JSON.stringify(report, null, 2)], {
      type: 'application/json',
    });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement('a');
    const timestamp = new Date().toISOString().replace(/[:.]/g, '-');
    anchor.href = url;
    anchor.download = `aladyn-pen-input-${timestamp}.json`;
    anchor.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  }, []);

  useEffect(() => {
    if (!devModeOpen && penDiagnosticsActive) {
      stopPenDiagnosticsCapture();
    }
  }, [devModeOpen, penDiagnosticsActive, stopPenDiagnosticsCapture]);
  const [wireframeMode, setWireframeMode] = useState<boolean>(false);
  const [showTileGridOverlay, setShowTileGridOverlay] = useState<boolean>(false);

  const canvasRefOut = useRef<HTMLCanvasElement | null>(null);
  const unifiedFileInputRef = useRef<HTMLInputElement | null>(null);

  const t = TRANSLATIONS[locale];
  const theme = STUDIO_THEMES[themeId];

  // Keep right-side floating panels anchored inside viewport on resize
  useEffect(() => {
    const handleResize = () => {
      setPanels((prev) => {
        const rightX = Math.max(300, window.innerWidth - 284);
        return {
          ...prev,
          navigator: { ...prev.navigator, x: rightX },
          layers: { ...prev.layers, x: rightX },
        };
      });
    };
    window.addEventListener('resize', handleResize);
    return () => window.removeEventListener('resize', handleResize);
  }, []);

  // Desktop studio keyboard shortcuts (Manifesto Section 8: Esc cancels active stroke)
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (
        document.activeElement instanceof HTMLInputElement ||
        document.activeElement instanceof HTMLSelectElement
      ) {
        return;
      }

      if (e.key === 'Escape') {
        bridge.cancelActiveStroke();
        return;
      }

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'n') {
        e.preventDefault();
        setNewDocDialogOpen(true);
        return;
      }

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'w') {
        if (snapshot.hasOpenDocument) {
          e.preventDefault();
          bridge.closeDocument();
        }
        return;
      }

      if (!snapshot.hasOpenDocument) return;

      if (e.key === 'Delete' || e.key === 'Backspace') {
        if (e.altKey) {
          e.preventDefault();
          bridge.fillActiveLayerOrSelection();
        } else {
          bridge.clearActiveLayer();
        }
        return;
      }

      if (e.key === 'Tab') {
        e.preventDefault();
        setPanels((prev) => {
          const anyVisible = Object.values(prev).some((p) => p.visible);
          return {
            color: { ...prev.color, visible: !anyVisible },
            brush: { ...prev.brush, visible: !anyVisible },
            navigator: { ...prev.navigator, visible: !anyVisible },
            layers: { ...prev.layers, visible: !anyVisible },
          };
        });
        return;
      }

      if (e.ctrlKey || e.metaKey) {
        const k = e.key.toLowerCase();
        if (k === 'z') {
          e.preventDefault();
          if (e.shiftKey) {
            bridge.redo();
          } else {
            bridge.undo();
          }
          return;
        }
        if (k === 'y') {
          e.preventDefault();
          bridge.redo();
          return;
        }
        if (k === 'a') {
          e.preventDefault();
          bridge.selectAll();
          return;
        }
        if (k === 'd') {
          e.preventDefault();
          bridge.setSelectionRect(null);
          return;
        }
        if (k === 'e') {
          e.preventDefault();
          bridge.mergeLayerDown(snapshot.activeLayerUid);
          return;
        }
        if (k === 'i') {
          e.preventDefault();
          bridge.invertActiveLayerColors();
          return;
        }
      }

      switch (e.key.toLowerCase()) {
        case 'b':
          bridge.setTool('brush');
          break;
        case 'e':
          bridge.setTool('eraser');
          break;
        case 'g':
          bridge.setTool('fill');
          break;
        case 'i':
          bridge.setTool('eyedropper');
          break;
        case 'm':
          bridge.setTool('selection');
          break;
        case 'x':
          bridge.swapPrimarySecondaryColors();
          break;
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [bridge, snapshot.activeLayerUid, snapshot.hasOpenDocument]);

  const handleMovePanel = (id: FloatingPanelId, x: number, y: number) => {
    setPanels((prev) => ({
      ...prev,
      [id]: { ...prev[id], x, y },
    }));
  };

  const handleToggleAdvanced = (id: FloatingPanelId) => {
    setPanels((prev) => ({
      ...prev,
      [id]: { ...prev[id], advancedOpen: !prev[id].advancedOpen },
    }));
  };

  const handleUpdatePanelGeometry = (
    id: FloatingPanelId,
    patch: Partial<FloatingPanelGeometry>
  ) => {
    setPanels((prev) => ({
      ...prev,
      [id]: { ...prev[id], ...patch },
    }));
  };

  const handleResetPanels = () => {
    setPanels(createDefaultPanelLayout(window.innerWidth, window.innerHeight));
  };

  const handleResetViewport = () => {
    setViewport({ zoom: 0.85, panX: 0, panY: 0, rotationDeg: 0, flipX: false });
  };

  // Unified File -> Open handler (.lumen JSON packages AND .PNG / raster images)
  const handleUnifiedFileChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;

    const lower = file.name.toLowerCase();
    if (lower.endsWith('.lumen') || lower.endsWith('.json')) {
      const reader = new FileReader();
      reader.onload = async () => {
        if (typeof reader.result === 'string') {
          try {
            await bridge.importLumenJson(reader.result);
            handleResetViewport();
          } catch (err) {
            console.error('Failed to import .lumen package:', err);
          }
        }
      };
      reader.readAsText(file);
    } else {
      // Decode raster image (.png, .jpg, .webp, etc.) into RGBA8 bytes and import into SparseTileGrid
      const reader = new FileReader();
      reader.onload = () => {
        if (typeof reader.result !== 'string') return;
        const img = new Image();
        img.onload = async () => {
          const w = Math.max(16, Math.min(4096, img.naturalWidth || img.width || 1024));
          const h = Math.max(16, Math.min(4096, img.naturalHeight || img.height || 768));
          const offCanvas = document.createElement('canvas');
          offCanvas.width = w;
          offCanvas.height = h;
          const ctx = offCanvas.getContext('2d');
          if (!ctx) return;
          ctx.drawImage(img, 0, 0, w, h);
          const imgData = ctx.getImageData(0, 0, w, h);
          try {
            await bridge.importRasterImageRgba(w, h, imgData.data, file.name);
            handleResetViewport();
          } catch (err) {
            console.error('Failed to import raster image:', err);
          }
        };
        img.src = reader.result;
      };
      reader.readAsDataURL(file);
    }
  };

  // Unified Save As / Export execution (.lumen and .png with backend renderExportBuffer)
  const handleConfirmExport = async (
    format: 'lumen' | 'png',
    filename: string,
    options: ExportRenderOptions
  ) => {
    try {
      if (format === 'lumen') {
      const json = await bridge.exportLumenJson();
      const blob = new Blob([json], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `${filename}.lumen`;
      a.click();
      URL.revokeObjectURL(url);
      } else {
      const rendered = await bridge.renderExportBuffer(options);
      const offCanvas = document.createElement('canvas');
      offCanvas.width = rendered.width;
      offCanvas.height = rendered.height;
      const ctx = offCanvas.getContext('2d');
      if (!ctx) return;
      const imgData = ctx.createImageData(rendered.width, rendered.height);
      imgData.data.set(rendered.buffer);
      ctx.putImageData(imgData, 0, 0);
      const dataUrl = offCanvas.toDataURL('image/png');
      const a = document.createElement('a');
      a.href = dataUrl;
      a.download = `${filename}.png`;
      a.click();
      }
    } catch (error) {
      console.error('[StudioIO] Native export failed:', error);
    }
  };

  // Dock Mode Handlers
  const handleTogglePanelInDrawer = useCallback(
    (side: 'left' | 'right', panelId: FloatingPanelId) => {
      const isDrawerOpen = side === 'left' ? leftDrawerOpen : rightDrawerOpen;
      const setDrawerOpen = side === 'left' ? setLeftDrawerOpen : setRightDrawerOpen;
      const isPinned = side === 'left' ? leftDrawerPinned : rightDrawerPinned;
      const sidePanels = side === 'left' ? dockAssignment.left : dockAssignment.right;

      if (!isDrawerOpen) {
        setDrawerOpen(true);
        setOpenPanelsInDrawer((prev) => ({ ...prev, [panelId]: true }));
        return;
      }

      setOpenPanelsInDrawer((prev) => {
        const nextVal = !prev[panelId];
        const nextState = { ...prev, [panelId]: nextVal };
        const remainingOpenOnSide = sidePanels.some((pid) => nextState[pid]);
        if (!remainingOpenOnSide && !isPinned) {
          setDrawerOpen(false);
        }
        return nextState;
      });
    },
    [leftDrawerOpen, rightDrawerOpen, leftDrawerPinned, rightDrawerPinned, dockAssignment]
  );

  const handleTogglePinDrawer = useCallback((side: 'left' | 'right') => {
    if (side === 'left') {
      setLeftDrawerOpen(true);
      setLeftDrawerPinned((p) => !p);
    } else {
      setRightDrawerOpen(true);
      setRightDrawerPinned((p) => !p);
    }
  }, []);

  const handleCollapseUnpinnedDrawers = useCallback(() => {
    if (!leftDrawerPinned) setLeftDrawerOpen(false);
    if (!rightDrawerPinned) setRightDrawerOpen(false);
  }, [leftDrawerPinned, rightDrawerPinned]);

  const handleMovePanelSide = useCallback(
    (panelId: FloatingPanelId, targetSide: 'left' | 'right') => {
      setDockAssignment((prev) => {
        const currentSide = prev.left.includes(panelId) ? 'left' : 'right';
        if (currentSide === targetSide) return prev;
        const nextLeft =
          targetSide === 'left'
            ? [...prev.left, panelId]
            : prev.left.filter((id) => id !== panelId);
        const nextRight =
          targetSide === 'right'
            ? [...prev.right, panelId]
            : prev.right.filter((id) => id !== panelId);
        return { left: nextLeft, right: nextRight };
      });
      setOpenPanelsInDrawer((prev) => ({ ...prev, [panelId]: true }));
      if (targetSide === 'left') {
        setLeftDrawerOpen(true);
      } else {
        setRightDrawerOpen(true);
      }
    },
    []
  );

  const handleReorderPanelInSide = useCallback(
    (panelId: FloatingPanelId, direction: 'up' | 'down') => {
      setDockAssignment((prev) => {
        const side: 'left' | 'right' = prev.left.includes(panelId) ? 'left' : 'right';
        const list = [...prev[side]];
        const idx = list.indexOf(panelId);
        if (idx === -1) return prev;
        const swapIdx = direction === 'up' ? idx - 1 : idx + 1;
        if (swapIdx < 0 || swapIdx >= list.length) return prev;
        const tmp = list[idx];
        list[idx] = list[swapIdx];
        list[swapIdx] = tmp;
        return {
          ...prev,
          [side]: list,
        };
      });
    },
    []
  );

  const dockPanelsMap: Record<FloatingPanelId, DockPanelRenderItem> = {
    color: {
      id: 'color',
      title: t.panels.colorTitle,
      advancedLabel: t.panels.colorAdvBtn,
      isAdvancedOpen: panels.color.advancedOpen,
      onToggleAdvanced: () => handleToggleAdvanced('color'),
      content: (
        <ColorPanel
          snapshot={snapshot}
          bridge={bridge}
          geometry={panels.color}
          theme={theme}
          t={t}
          wireframeMode={wireframeMode}
          onMovePanel={handleMovePanel}
          onToggleAdvanced={handleToggleAdvanced}
        />
      ),
    },
    brush: {
      id: 'brush',
      title: t.panels.brushTitle,
      content: (
        <BrushPanel
          snapshot={snapshot}
          bridge={bridge}
          geometry={panels.brush}
          theme={theme}
          t={t}
          wireframeMode={wireframeMode}
          onMovePanel={handleMovePanel}
          onToggleAdvanced={handleToggleAdvanced}
          onOpenBrushStudio={() => setBrushStudioOpen(true)}
        />
      ),
    },
    navigator: {
      id: 'navigator',
      title: t.panels.navigatorTitle,
      content: (
        <NavigatorPanel
          snapshot={snapshot}
          bridge={bridge}
          viewport={viewport}
          onChangeViewport={(patch) => setViewport((prev) => ({ ...prev, ...patch }))}
          onResetViewport={handleResetViewport}
          geometry={panels.navigator}
          theme={theme}
          t={t}
          wireframeMode={wireframeMode}
          onMovePanel={handleMovePanel}
        />
      ),
    },
    layers: {
      id: 'layers',
      title: t.panels.layersTitle,
      advancedLabel: t.panels.layersAdvBtn,
      isAdvancedOpen: panels.layers.advancedOpen,
      onToggleAdvanced: () => handleToggleAdvanced('layers'),
      content: (
        <LayersPanel
          snapshot={snapshot}
          bridge={bridge}
          geometry={panels.layers}
          theme={theme}
          t={t}
          wireframeMode={wireframeMode}
          onMovePanel={handleMovePanel}
          onToggleAdvanced={handleToggleAdvanced}
        />
      ),
    },
  };

  const effectiveLeftOffset =
    workspaceMode === 'dock'
      ? leftDrawerOpen && leftDrawerPinned
        ? 284
        : leftDrawerOpen
        ? 54 + 284
        : 54
      : 0;

  const effectiveRightOffset =
    workspaceMode === 'dock'
      ? rightDrawerOpen && rightDrawerPinned
        ? 284
        : rightDrawerOpen
        ? 54 + 284
        : 54
      : 0;

  return (
    <div
      data-theme={themeId}
      data-locale={locale}
      data-workspace-mode={workspaceMode}
      className={`fixed inset-0 overflow-hidden ${theme.workspaceBg} ${theme.textPrimary}`}
    >
      {/* Hidden Unified File Input (.lumen & .png / raster images) */}
      <input
        ref={unifiedFileInputRef}
        data-testid="unified-file-input"
        type="file"
        accept=".lumen,.json,.png,.jpg,.jpeg,.webp,image/*"
        onChange={handleUnifiedFileChange}
        className="hidden"
      />

      {/* Top Desktop Dropdown Menu Bar (8 Menus, No Left Brand Label, No Undo/Redo Buttons) */}
      <TopBar
        snapshot={snapshot}
        bridge={bridge}
        viewport={viewport}
        onChangeViewport={(patch) => setViewport((prev) => ({ ...prev, ...patch }))}
        onResetViewport={handleResetViewport}
        panels={panels}
        onUpdatePanelGeometry={handleUpdatePanelGeometry}
        onResetPanels={handleResetPanels}
        workspaceMode={workspaceMode}
        onChangeWorkspaceMode={setWorkspaceMode}
        onOpenDockManager={() => setDockManagerOpen(true)}
        onOpenNewDocumentDialog={() => setNewDocDialogOpen(true)}
        onOpenExportDialog={() => setExportDialogOpen(true)}
        onTriggerUnifiedOpenFile={() => unifiedFileInputRef.current?.click()}
        locale={locale}
        onChangeLocale={setLocale}
        themeId={themeId}
        onChangeTheme={setThemeId}
        theme={theme}
        t={t}
        devModeOpen={devModeOpen}
        onToggleDevMode={() => setDevModeOpen((v) => !v)}
        wireframeMode={wireframeMode}
        onToggleWireframe={() => setWireframeMode((w) => !w)}
        showTileGridOverlay={showTileGridOverlay}
        onToggleTileGridOverlay={() => setShowTileGridOverlay((g) => !g)}
        onOpenPenCalibration={() => setPenCalibrationOpen(true)}
        onOpenCurveLut={() => setCurveLutOpen(true)}
      />

      {/* Central Workspace: Empty Startup Screen OR Interactive Painting Viewport */}
      {!snapshot.hasOpenDocument ? (
        <main
          data-testid="empty-workspace-state"
          className="fixed inset-0 top-9 bottom-7 flex items-center justify-center p-6 select-none"
        >
          <div className="w-full max-w-[460px] flex flex-col items-center text-center space-y-5">
            <div className="space-y-1.5">
              <h1 className={`text-sm font-bold tracking-wide ${theme.textSecondary}`}>
                {t.dialogs.emptyTitle}
              </h1>
              <p className={`text-xs font-medium ${theme.textMuted}`}>
                Pressione Ctrl+N ou Arquivo &gt; Novo Documento
              </p>
            </div>

            <div
              className={`w-full p-4 rounded-[10px] ${theme.panelBg} border ${theme.borderSolid} space-y-2 text-left shadow-xl`}
            >
              <button
                data-testid="empty-workspace-new-doc-btn"
                type="button"
                onClick={() => setNewDocDialogOpen(true)}
                className="w-full h-9 px-3.5 rounded-[6px] bg-amber-500 text-zinc-950 font-semibold text-xs hover:bg-amber-400 transition-colors flex items-center justify-between"
              >
                <span className="flex items-center gap-2">
                  <FilePlus2 className="w-4 h-4" />
                  <span>{t.dialogs.emptyBtnNew}</span>
                </span>
                <span className="font-mono text-[10px] opacity-80">Ctrl+N</span>
              </button>

              <button
                data-testid="empty-workspace-open-file-btn"
                type="button"
                onClick={() => unifiedFileInputRef.current?.click()}
                className={`w-full h-9 px-3.5 rounded-[6px] ${theme.surfaceSubtle} border ${theme.borderSolid} ${theme.textPrimary} hover:border-amber-400 text-xs transition-colors flex items-center justify-between`}
              >
                <span className="flex items-center gap-2">
                  <FolderOpen className="w-4 h-4 text-amber-400" />
                  <span>{t.dialogs.emptyBtnOpen}</span>
                </span>
                <span className={`font-mono text-[10px] ${theme.textMuted}`}>.lumen / .PNG</span>
              </button>

              <button
                data-testid="empty-workspace-starter-btn"
                type="button"
                onClick={() => {
                  bridge.resetNewDocument(1024, 768, true);
                  handleResetViewport();
                }}
                className={`w-full h-9 px-3.5 rounded-[6px] ${theme.surfaceSubtle} border ${theme.borderSolid} ${theme.textSecondary} hover:${theme.textPrimary} text-xs transition-colors flex items-center justify-between`}
              >
                <span className="flex items-center gap-2">
                  <Sparkles className="w-4 h-4 text-amber-400" />
                  <span>{t.dialogs.emptyBtnStarter}</span>
                </span>
                <span className={`font-mono text-[10px] ${theme.textMuted}`}>1024 × 768</span>
              </button>
            </div>
          </div>
        </main>
      ) : (
        <CanvasViewport
          snapshot={snapshot}
          bridge={bridge}
          viewport={viewport}
          onChangeViewport={handleChangeViewport}
          onCursorDocPosChange={setCursorDocPos}
          onPenInputBatch={
            devModeOpen && penDiagnosticsActive ? handlePenInputBatch : undefined
          }
          theme={theme}
          showTileGridOverlay={showTileGridOverlay}
          showDamageOverlay={showTileGridOverlay}
          canvasRefOut={canvasRefOut}
        />
      )}

      {/* Viewport Floating Quick-Tools & Actions Toolbar */}
      {snapshot.hasOpenDocument && (
        <CanvasFloatingToolbar
          snapshot={snapshot}
          bridge={bridge}
          viewport={viewport}
          leftOffset={effectiveLeftOffset}
          rightOffset={effectiveRightOffset}
          theme={theme}
          t={t}
          onResetViewport={handleResetViewport}
          onToggleFlipHorizontal={() => setViewport((prev) => ({ ...prev, flipX: !prev.flipX }))}
        />
      )}

      {/* WORKSPACE PANELS: FLOATING MODE vs DOCK MODE */}
      {snapshot.hasOpenDocument && workspaceMode === 'floating' && (
        <>
          <ColorPanel
            snapshot={snapshot}
            bridge={bridge}
            geometry={panels.color}
            theme={theme}
            t={t}
            wireframeMode={wireframeMode}
            onMovePanel={handleMovePanel}
            onToggleAdvanced={handleToggleAdvanced}
          />

          <BrushPanel
            snapshot={snapshot}
            bridge={bridge}
            geometry={panels.brush}
            theme={theme}
            t={t}
            wireframeMode={wireframeMode}
            onMovePanel={handleMovePanel}
            onToggleAdvanced={handleToggleAdvanced}
            onOpenBrushStudio={() => setBrushStudioOpen(true)}
          />

          <NavigatorPanel
            snapshot={snapshot}
            bridge={bridge}
            viewport={viewport}
            onChangeViewport={(patch) => setViewport((prev) => ({ ...prev, ...patch }))}
            onResetViewport={handleResetViewport}
            geometry={panels.navigator}
            theme={theme}
            t={t}
            wireframeMode={wireframeMode}
            onMovePanel={handleMovePanel}
          />

          <LayersPanel
            snapshot={snapshot}
            bridge={bridge}
            geometry={panels.layers}
            theme={theme}
            t={t}
            wireframeMode={wireframeMode}
            onMovePanel={handleMovePanel}
            onToggleAdvanced={handleToggleAdvanced}
          />
        </>
      )}

      {workspaceMode === 'dock' && (
        <DockWorkspaceSystem
          dockAssignment={dockAssignment}
          panelsMap={dockPanelsMap}
          openPanelsInDrawer={openPanelsInDrawer}
          leftDrawerOpen={leftDrawerOpen}
          rightDrawerOpen={rightDrawerOpen}
          leftDrawerPinned={leftDrawerPinned}
          rightDrawerPinned={rightDrawerPinned}
          wireframeMode={wireframeMode}
          theme={theme}
          t={t}
          onTogglePanelInDrawer={handleTogglePanelInDrawer}
          onTogglePinDrawer={handleTogglePinDrawer}
          onCollapseUnpinnedDrawers={handleCollapseUnpinnedDrawers}
          onMovePanelSide={handleMovePanelSide}
          onOpenDockManager={() => setDockManagerOpen(true)}
        />
      )}

      {/* Modal 1: New Document Dialog */}
      <NewDocumentDialog
        isOpen={newDocDialogOpen}
        textures={snapshot.textures}
        theme={theme}
        t={t}
        onClose={() => setNewDocDialogOpen(false)}
        onCreateDocument={(spec) => {
          bridge.createDocument(spec);
          handleResetViewport();
        }}
      />

      {/* Modal 2: Save As / Export Dialog (.lumen & .png) */}
      <ExportDocumentDialog
        isOpen={exportDialogOpen}
        defaultName={snapshot.documentName}
        canvasWidth={snapshot.canvasWidth}
        canvasHeight={snapshot.canvasHeight}
        defaultPaperVisible={snapshot.paperVisible}
        theme={theme}
        t={t}
        onClose={() => setExportDialogOpen(false)}
        onConfirmExport={handleConfirmExport}
      />

      {/* Modal 3: Dock Layout Manager Dialog */}
      <DockLayoutManagerDialog
        isOpen={dockManagerOpen}
        dockAssignment={dockAssignment}
        theme={theme}
        t={t}
        onClose={() => setDockManagerOpen(false)}
        onMovePanelSide={handleMovePanelSide}
        onReorderPanelInSide={handleReorderPanelInSide}
      />

      {/* Modal 4: Advanced Brush Studio Dialog */}
      <BrushStudioDialog
        isOpen={brushStudioOpen}
        snapshot={snapshot}
        bridge={bridge}
        leftOffset={effectiveLeftOffset}
        rightOffset={effectiveRightOffset}
        theme={theme}
        t={t}
        onClose={() => setBrushStudioOpen(false)}
      />

      {/* Modal 5: Hardware Pen Calibration Dialog */}
      <PenCalibrationDialog
        isOpen={penCalibrationOpen}
        theme={theme}
        t={t}
        bridge={bridge}
        onClose={() => setPenCalibrationOpen(false)}
      />

      {/* Modal 6: Interactive 2D Bezier Dynamics & LUT Curves Dialog */}
      <CurveLutDialog
        isOpen={curveLutOpen}
        snapshot={snapshot}
        theme={theme}
        t={t}
        bridge={bridge}
        onClose={() => setCurveLutOpen(false)}
      />

      {/* Real-Time Developer Mode & ARCcC Inspector */}
      <DeveloperInspector
        open={devModeOpen}
        onClose={() => setDevModeOpen(false)}
        snapshot={snapshot}
        bridge={bridge}
        penDiagnosticsController={penDiagnosticsControllerRef.current!}
        penDiagnosticsActive={penDiagnosticsActive}
        onStartPenDiagnostics={startPenDiagnosticsCapture}
        onStopPenDiagnostics={stopPenDiagnosticsCapture}
        onClearPenDiagnostics={clearPenDiagnosticsCapture}
        onExportPenDiagnostics={exportPenDiagnosticsCapture}
        panels={panels}
        onUpdatePanelGeometry={handleUpdatePanelGeometry}
        onResetPanels={handleResetPanels}
        wireframeMode={wireframeMode}
        onToggleWireframe={() => setWireframeMode((w) => !w)}
        showTileGridOverlay={showTileGridOverlay}
        onToggleTileGridOverlay={() => setShowTileGridOverlay((g) => !g)}
        theme={theme}
        t={t}
      />

      {/* Bottom Artist Status Bar */}
      <StatusBar
        snapshot={snapshot}
        viewport={viewport}
        cursorDocPos={cursorDocPos}
        theme={theme}
        t={t}
        wireframeMode={wireframeMode}
      />
    </div>
  );
};
