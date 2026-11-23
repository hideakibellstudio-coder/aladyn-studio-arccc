/**
 * ARCcC Pillar 2 - UI Core: Desktop Menu Bar (Dropdown Command System)
 * Implements a classic desktop menu bar without any left brand label and without
 * redundant Undo/Redo buttons on the right side:
 * 1. File (Arquivo: Novo Documento..., Abrir unificado .lumen/.PNG, Salvar Como / Exportar..., Fechar Documento)
 * 2. Edit (Edição)
 * 3. Image (Imagem)
 * 4. Layer (Camada)
 * 5. Selection (Seleção)
 * 6. Symmetry (Simetria)
 * 7. Window (Janela: Modos de Workspace Flutuante vs Dock, Gerenciar Dock, Fullscreen, Painéis)
 * 8. Settings (Configurações: Perfis ICC, Luz Linear vs sRGB, Temas, Idiomas e Modo Dev)
 */

import React, { useEffect, useRef, useState } from 'react';
import {
  Check,
  ChevronDown,
  Terminal,
} from 'lucide-react';
import {
  ColorSpaceMode,
  EngineBridgeClient,
  ICCProfileId,
  StudioStateSnapshot,
  SymmetryMode,
  ViewportTransform,
} from '../../infrastructure/bridge-client';
import { LocaleId, TranslationDictionary } from '../../utils/i18n';
import {
  FloatingPanelGeometry,
  FloatingPanelId,
  StudioThemeId,
  StudioThemeTokens,
} from '../../utils/theme';

export type TopMenuId =
  | 'file'
  | 'edit'
  | 'image'
  | 'layer'
  | 'selection'
  | 'symmetry'
  | 'window'
  | 'settings';

export type WorkspaceLayoutMode = 'floating' | 'dock';

interface TopBarProps {
  snapshot: StudioStateSnapshot;
  bridge: EngineBridgeClient;
  viewport: ViewportTransform;
  onChangeViewport: (patch: Partial<ViewportTransform>) => void;
  onResetViewport: () => void;
  panels: Record<FloatingPanelId, FloatingPanelGeometry>;
  onUpdatePanelGeometry: (id: FloatingPanelId, patch: Partial<FloatingPanelGeometry>) => void;
  onResetPanels: () => void;
  workspaceMode: WorkspaceLayoutMode;
  onChangeWorkspaceMode: (mode: WorkspaceLayoutMode) => void;
  onOpenDockManager: () => void;
  onOpenNewDocumentDialog: () => void;
  onOpenExportDialog: () => void;
  onTriggerUnifiedOpenFile: () => void;
  locale: LocaleId;
  onChangeLocale: (locale: LocaleId) => void;
  themeId: StudioThemeId;
  onChangeTheme: (theme: StudioThemeId) => void;
  theme: StudioThemeTokens;
  t: TranslationDictionary;
  devModeOpen: boolean;
  onToggleDevMode: () => void;
  wireframeMode: boolean;
  onToggleWireframe: () => void;
  showTileGridOverlay: boolean;
  onToggleTileGridOverlay: () => void;
  onOpenPenCalibration?: () => void;
  onOpenCurveLut?: () => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  snapshot,
  bridge,
  viewport,
  onChangeViewport,
  onResetViewport,
  panels,
  onUpdatePanelGeometry,
  onResetPanels,
  workspaceMode,
  onChangeWorkspaceMode,
  onOpenDockManager,
  onOpenNewDocumentDialog,
  onOpenExportDialog,
  onTriggerUnifiedOpenFile,
  locale,
  onChangeLocale,
  themeId,
  onChangeTheme,
  theme,
  t,
  devModeOpen,
  onToggleDevMode,
  wireframeMode,
  onToggleWireframe,
  showTileGridOverlay,
  onToggleTileGridOverlay,
  onOpenPenCalibration,
  onOpenCurveLut,
}) => {
  const [openMenu, setOpenMenu] = useState<TopMenuId | null>(null);
  const navRef = useRef<HTMLElement | null>(null);

  const hasDoc = snapshot.hasOpenDocument;
  const activeLayer =
    snapshot.layers.find((l) => l.uid === snapshot.activeLayerUid) ?? snapshot.layers[0];

  // Close open dropdown menu on outside click or Escape key
  useEffect(() => {
    if (!openMenu) return;
    const handlePointerDownOutside = (e: PointerEvent) => {
      if (navRef.current && !navRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setOpenMenu(null);
      }
    };
    window.addEventListener('pointerdown', handlePointerDownOutside);
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('pointerdown', handlePointerDownOutside);
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [openMenu]);

  const closeAndRun = (fn: () => void) => {
    setOpenMenu(null);
    fn();
  };

  const handleToggleFullscreen = () => {
    if (typeof document === 'undefined') return;
    if (!document.fullscreenElement) {
      document.documentElement.requestFullscreen?.().catch(() => {});
    } else {
      document.exitFullscreen?.().catch(() => {});
    }
  };

  const handleToggleAllPanels = () => {
    const anyVisible = Object.values(panels).some((p) => p.visible);
    (['color', 'brush', 'navigator', 'layers'] as FloatingPanelId[]).forEach((pid) => {
      onUpdatePanelGeometry(pid, { visible: !anyVisible });
    });
  };

  const menuDefinitions: { id: TopMenuId; label: string }[] = [
    { id: 'file', label: t.menus.file },
    { id: 'edit', label: t.menus.edit },
    { id: 'image', label: t.menus.image },
    { id: 'layer', label: t.menus.layer },
    { id: 'selection', label: t.menus.selection },
    { id: 'symmetry', label: t.menus.symmetry },
    { id: 'window', label: t.menus.window },
    { id: 'settings', label: t.menus.settings },
  ];

  const itemClass = `w-full flex items-center justify-between gap-4 px-3 py-1.5 text-xs text-left ${theme.textPrimary} hover:${theme.accentBg} hover:text-white disabled:opacity-40 disabled:pointer-events-none transition-colors`;
  const sectionHeaderClass = `px-3 py-1 text-[10px] font-mono uppercase tracking-wider ${theme.textMuted}`;
  const dividerClass = `my-1 border-t ${theme.borderSolid}`;

  return (
    <header
      ref={navRef}
      data-testid="studio-top-menubar"
      className={`fixed top-0 left-0 right-0 h-9 z-40 flex items-center justify-between px-2 border-b ${
        wireframeMode ? 'border-amber-400' : theme.borderSolid
      } ${theme.topBarBg} select-none`}
    >
      {/* Left: 8 Desktop Menu Bar Dropdowns (No left brand label) */}
      <div className="flex items-center gap-0.5" role="menubar">
        {menuDefinitions.map((m) => {
          const isOpen = openMenu === m.id;
          return (
            <div key={m.id} className="relative">
              <button
                type="button"
                role="menuitem"
                aria-haspopup="true"
                aria-expanded={isOpen}
                data-testid={`menu-trigger-${m.id}`}
                onClick={() => setOpenMenu(isOpen ? null : m.id)}
                onPointerEnter={() => {
                  if (openMenu !== null && openMenu !== m.id) {
                    setOpenMenu(m.id);
                  }
                }}
                className={`flex items-center gap-1 px-2.5 py-1 text-xs font-medium border transition-colors ${
                  isOpen
                    ? `${theme.accentBg} text-white border-transparent`
                    : `border-transparent ${theme.textPrimary} hover:${theme.surfaceSubtle}`
                }`}
              >
                <span>{m.label}</span>
                <ChevronDown className="w-3 h-3 opacity-70" />
              </button>

              {isOpen && (
                <div
                  role="menu"
                  data-testid={`menu-dropdown-${m.id}`}
                  className={`absolute left-0 top-full mt-0.5 w-80 py-1 border ${theme.borderSolid} ${theme.panelBg} z-50`}
                >
                  {/* 1. FILE MENU */}
                  {m.id === 'file' && (
                    <>
                      <button
                        type="button"
                        role="menuitem"
                        data-testid="menu-file-new-dialog"
                        onClick={() => closeAndRun(onOpenNewDocumentDialog)}
                        className={itemClass}
                      >
                        <span className="font-semibold text-amber-400">{t.menus.newDocumentDialog}</span>
                        <span className="font-mono text-[10px] opacity-70">Ctrl+N</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        data-testid="menu-file-open-unified"
                        onClick={() => closeAndRun(onTriggerUnifiedOpenFile)}
                        className={itemClass}
                      >
                        <span>{t.menus.openUnifiedFile}</span>
                        <span className="font-mono text-[10px] opacity-70">.lumen / .PNG</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        data-testid="menu-file-save-export-dialog"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(onOpenExportDialog)}
                        className={itemClass}
                      >
                        <span>{t.menus.saveExportDialog}</span>
                        <span className="font-mono text-[10px] opacity-70">.lumen / .PNG</span>
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        data-testid="menu-file-starter-demo"
                        onClick={() => closeAndRun(() => bridge.resetNewDocument(1024, 768, true))}
                        className={itemClass}
                      >
                        <span>{t.menus.newStarterIllustration}</span>
                        <span className="font-mono text-[10px] opacity-70">Demo</span>
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        data-testid="menu-file-close-document"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.closeDocument())}
                        className={itemClass}
                      >
                        <span className="text-rose-400">{t.menus.closeDocument}</span>
                        <span className="font-mono text-[10px] opacity-70">Ctrl+W</span>
                      </button>
                    </>
                  )}

                  {/* 2. EDIT MENU */}
                  {m.id === 'edit' && (
                    <>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || !snapshot.canUndo}
                        onClick={() => closeAndRun(() => bridge.undo())}
                        className={itemClass}
                      >
                        <span>
                          {t.menus.undo} ({snapshot.undoCount})
                        </span>
                        <span className="font-mono text-[10px] opacity-70">Ctrl+Z</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || !snapshot.canRedo}
                        onClick={() => closeAndRun(() => bridge.redo())}
                        className={itemClass}
                      >
                        <span>
                          {t.menus.redo} ({snapshot.redoCount})
                        </span>
                        <span className="font-mono text-[10px] opacity-70">Ctrl+Y</span>
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.clearActiveLayer())}
                        className={itemClass}
                      >
                        <span>{t.menus.clearLayer}</span>
                        <span className="font-mono text-[10px] opacity-70">Del</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.fillActiveLayerOrSelection())}
                        className={itemClass}
                      >
                        <span>{t.menus.fillWithPrimary}</span>
                        <span className="font-mono text-[10px] opacity-70">Alt+Del</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.invertActiveLayerColors())}
                        className={itemClass}
                      >
                        <span>{t.menus.invertColors}</span>
                        <span className="font-mono text-[10px] opacity-70">Ctrl+I</span>
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => closeAndRun(() => bridge.swapPrimarySecondaryColors())}
                        className={itemClass}
                      >
                        <span>{t.panels.swapColors}</span>
                        <span className="font-mono text-[10px] opacity-70">X</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.cancelActiveStroke())}
                        className={itemClass}
                      >
                        <span>{t.menus.cancelStroke}</span>
                        <span className="font-mono text-[10px] opacity-70">Esc</span>
                      </button>
                    </>
                  )}

                  {/* 3. IMAGE MENU */}
                  {m.id === 'image' && (
                    <>
                      <div className={sectionHeaderClass}>{t.menus.canvasSizeSection}</div>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.resizeCanvasDimensions(1024, 768))}
                        className={itemClass}
                      >
                        <span>{t.menus.size1024x768}</span>
                        {hasDoc && snapshot.canvasWidth === 1024 && snapshot.canvasHeight === 768 && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.resizeCanvasDimensions(1280, 720))}
                        className={itemClass}
                      >
                        <span>{t.menus.size1280x720}</span>
                        {hasDoc && snapshot.canvasWidth === 1280 && snapshot.canvasHeight === 720 && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.resizeCanvasDimensions(1024, 1024))}
                        className={itemClass}
                      >
                        <span>{t.menus.size1024x1024}</span>
                        {hasDoc && snapshot.canvasWidth === 1024 && snapshot.canvasHeight === 1024 && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.resizeCanvasDimensions(768, 1024))}
                        className={itemClass}
                      >
                        <span>{t.menus.size768x1024}</span>
                        {hasDoc && snapshot.canvasWidth === 768 && snapshot.canvasHeight === 1024 && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>

                      <div className={dividerClass} />
                      <div className={sectionHeaderClass}>{t.menus.canvasTransformSection}</div>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.rotateDocument180())}
                        className={itemClass}
                      >
                        <span>{t.menus.rotate180Pixels}</span>
                        <span className="font-mono text-[10px] opacity-70">180°</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.flipDocumentPixels('horizontal'))}
                        className={itemClass}
                      >
                        <span>{t.menus.flipHorizontalPixels}</span>
                        <span className="font-mono text-[10px] opacity-70">Flip X</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.flipDocumentPixels('vertical'))}
                        className={itemClass}
                      >
                        <span>{t.menus.flipVerticalPixels}</span>
                        <span className="font-mono text-[10px] opacity-70">Flip Y</span>
                      </button>

                      <div className={dividerClass} />
                      <div className={sectionHeaderClass}>{t.menus.viewTransformSection}</div>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() =>
                          closeAndRun(() =>
                            onChangeViewport({
                              rotationDeg: ((viewport.rotationDeg - 15 + 540) % 360) - 180,
                            })
                          )
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.rotateViewLeft15}</span>
                        <span className="font-mono text-[10px] opacity-70">-15°</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() =>
                          closeAndRun(() =>
                            onChangeViewport({
                              rotationDeg: ((viewport.rotationDeg + 15 + 540) % 360) - 180,
                            })
                          )
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.rotateViewRight15}</span>
                        <span className="font-mono text-[10px] opacity-70">+15°</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() =>
                          closeAndRun(() => onChangeViewport({ flipX: !viewport.flipX }))
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.flipViewHorizontal}</span>
                        {viewport.flipX && <Check className="w-3.5 h-3.5 text-emerald-400" />}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(onResetViewport)}
                        className={itemClass}
                      >
                        <span>{t.menus.resetView100}</span>
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() =>
                          closeAndRun(() => bridge.setPaperVisible(!snapshot.paperVisible))
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.togglePaperVisibility}</span>
                        {hasDoc && snapshot.paperVisible && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                    </>
                  )}

                  {/* 4. LAYER MENU */}
                  {m.id === 'layer' && (
                    <>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.addLayer())}
                        className={itemClass}
                      >
                        <span>{t.menus.newLayer}</span>
                        <span className="font-mono text-[10px] opacity-70">+</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() =>
                          closeAndRun(() => bridge.duplicateLayer(snapshot.activeLayerUid))
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.duplicateLayer}</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || snapshot.layers.length <= 1}
                        onClick={() =>
                          closeAndRun(() => bridge.mergeLayerDown(snapshot.activeLayerUid))
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.mergeDown}</span>
                        <span className="font-mono text-[10px] opacity-70">Ctrl+E</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || snapshot.layers.length <= 1}
                        onClick={() => closeAndRun(() => bridge.flattenVisibleLayers())}
                        className={itemClass}
                      >
                        <span>{t.menus.flattenImage}</span>
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() =>
                          closeAndRun(() => bridge.reorderLayer(snapshot.activeLayerUid, 'up'))
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.moveLayerUp}</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() =>
                          closeAndRun(() => bridge.reorderLayer(snapshot.activeLayerUid, 'down'))
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.moveLayerDown}</span>
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || !activeLayer}
                        onClick={() =>
                          closeAndRun(() =>
                            bridge.updateLayerProperties(snapshot.activeLayerUid, {
                              visible: !activeLayer.visible,
                            })
                          )
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.toggleLayerVisibility}</span>
                        {activeLayer?.visible && <Check className="w-3.5 h-3.5 text-emerald-400" />}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || !activeLayer}
                        onClick={() =>
                          closeAndRun(() =>
                            bridge.updateLayerProperties(snapshot.activeLayerUid, {
                              locked: !activeLayer.locked,
                            })
                          )
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.toggleLayerLock}</span>
                        {activeLayer?.locked && <Check className="w-3.5 h-3.5 text-emerald-400" />}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || !activeLayer}
                        onClick={() =>
                          closeAndRun(() =>
                            bridge.updateLayerProperties(snapshot.activeLayerUid, {
                              alphaLock: !activeLayer.alphaLock,
                            })
                          )
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.toggleAlphaLock}</span>
                        {activeLayer?.alphaLock && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || !activeLayer}
                        onClick={() =>
                          closeAndRun(() =>
                            bridge.updateLayerProperties(snapshot.activeLayerUid, {
                              clippingMask: !activeLayer.clippingMask,
                            })
                          )
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.toggleClippingMask}</span>
                        {activeLayer?.clippingMask && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || snapshot.layers.length <= 1}
                        onClick={() =>
                          closeAndRun(() => bridge.deleteLayer(snapshot.activeLayerUid))
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.deleteLayer}</span>
                      </button>
                    </>
                  )}

                  {/* 5. SELECTION MENU */}
                  {m.id === 'selection' && (
                    <>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.selectAll())}
                        className={itemClass}
                      >
                        <span>{t.menus.selectAll}</span>
                        <span className="font-mono text-[10px] opacity-70">Ctrl+A</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.selectCenterRegion())}
                        className={itemClass}
                      >
                        <span>{t.menus.selectCenter}</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || !snapshot.selectionRect}
                        onClick={() => closeAndRun(() => bridge.setSelectionRect(null))}
                        className={itemClass}
                      >
                        <span>{t.menus.deselect}</span>
                        <span className="font-mono text-[10px] opacity-70">Ctrl+D</span>
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || !snapshot.selectionRect}
                        onClick={() => closeAndRun(() => bridge.invertSelection())}
                        className={itemClass}
                      >
                        <span>{t.menus.invertSelection}</span>
                        {snapshot.selectionInverted && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || !snapshot.selectionRect}
                        onClick={() => closeAndRun(() => bridge.expandSelection(8))}
                        className={itemClass}
                      >
                        <span>{t.menus.expandSelection8}</span>
                        <span className="font-mono text-[10px] opacity-70">+8 px</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc || !snapshot.selectionRect}
                        onClick={() => closeAndRun(() => bridge.expandSelection(-8))}
                        className={itemClass}
                      >
                        <span>{t.menus.contractSelection8}</span>
                        <span className="font-mono text-[10px] opacity-70">-8 px</span>
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        disabled={!hasDoc}
                        onClick={() => closeAndRun(() => bridge.setTool('selection'))}
                        className={itemClass}
                      >
                        <span>{t.menus.rectSelectionTool}</span>
                        <span className="font-mono text-[10px] opacity-70">M</span>
                      </button>
                    </>
                  )}

                  {/* 6. SYMMETRY MENU */}
                  {m.id === 'symmetry' && (
                    <>
                      {(
                        [
                          [SymmetryMode.NONE, t.topBar.symNone],
                          [SymmetryMode.VERTICAL, t.topBar.symVertical],
                          [SymmetryMode.HORIZONTAL, t.topBar.symHorizontal],
                          [SymmetryMode.QUAD, t.topBar.symQuad],
                          [SymmetryMode.RADIAL_6, t.topBar.symRadial],
                        ] as const
                      ).map(([mode, label]) => (
                        <button
                          key={mode}
                          type="button"
                          role="menuitem"
                          onClick={() => closeAndRun(() => bridge.setSymmetryMode(mode))}
                          className={itemClass}
                        >
                          <span>{label}</span>
                          {snapshot.symmetryMode === mode && (
                            <Check className="w-3.5 h-3.5 text-emerald-400" />
                          )}
                        </button>
                      ))}
                    </>
                  )}

                  {/* 7. WINDOW MENU (Workspace Modes: Floating vs Dock, Manage Dock Layout, Panels) */}
                  {m.id === 'window' && (
                    <>
                      <div className={sectionHeaderClass}>{t.menus.workspaceModeSection}</div>
                      <button
                        type="button"
                        role="menuitem"
                        data-testid="menu-window-mode-floating"
                        onClick={() => closeAndRun(() => onChangeWorkspaceMode('floating'))}
                        className={itemClass}
                      >
                        <span>{t.menus.workspaceModeFloating}</span>
                        {workspaceMode === 'floating' && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        data-testid="menu-window-mode-dock"
                        onClick={() => closeAndRun(() => onChangeWorkspaceMode('dock'))}
                        className={itemClass}
                      >
                        <span>{t.menus.workspaceModeDock}</span>
                        {workspaceMode === 'dock' && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        data-testid="menu-window-manage-dock"
                        onClick={() => closeAndRun(onOpenDockManager)}
                        className={itemClass}
                      >
                        <span className="text-amber-400">{t.menus.manageDockLayout}</span>
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => closeAndRun(handleToggleFullscreen)}
                        className={itemClass}
                      >
                        <span>{t.menus.toggleFullscreen}</span>
                        <span className="font-mono text-[10px] opacity-70">F11</span>
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() =>
                          closeAndRun(() =>
                            onUpdatePanelGeometry('color', { visible: !panels.color.visible })
                          )
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.toggleColorPanel}</span>
                        {panels.color.visible && <Check className="w-3.5 h-3.5 text-emerald-400" />}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() =>
                          closeAndRun(() =>
                            onUpdatePanelGeometry('brush', { visible: !panels.brush.visible })
                          )
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.toggleBrushPanel}</span>
                        {panels.brush.visible && <Check className="w-3.5 h-3.5 text-emerald-400" />}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() =>
                          closeAndRun(() =>
                            onUpdatePanelGeometry('navigator', {
                              visible: !panels.navigator.visible,
                            })
                          )
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.toggleNavigatorPanel}</span>
                        {panels.navigator.visible && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() =>
                          closeAndRun(() =>
                            onUpdatePanelGeometry('layers', { visible: !panels.layers.visible })
                          )
                        }
                        className={itemClass}
                      >
                        <span>{t.menus.toggleLayersPanel}</span>
                        {panels.layers.visible && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                      <div className={dividerClass} />
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => closeAndRun(handleToggleAllPanels)}
                        className={itemClass}
                      >
                        <span>{t.menus.toggleAllPanels}</span>
                        <span className="font-mono text-[10px] opacity-70">Tab</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => closeAndRun(onResetPanels)}
                        className={itemClass}
                      >
                        <span>{t.menus.resetPanelsLayout}</span>
                      </button>
                    </>
                  )}

                  {/* 8. SETTINGS MENU */}
                  {m.id === 'settings' && (
                    <>
                      <div className={sectionHeaderClass}>{t.menus.iccProfileSection}</div>
                      {(
                        [
                          [ICCProfileId.SRGB_IEC61966, 'sRGB IEC61966-2.1 (Web/Standard)'],
                          [ICCProfileId.DISPLAY_P3, 'Display P3 (Wide Gamut)'],
                          [ICCProfileId.ADOBE_RGB_1998, 'Adobe RGB (1998 Print)'],
                        ] as const
                      ).map(([prof, label]) => (
                        <button
                          key={prof}
                          type="button"
                          role="menuitem"
                          onClick={() => closeAndRun(() => bridge.setIccProfile(prof))}
                          className={itemClass}
                        >
                          <span>{label}</span>
                          {snapshot.iccProfile === prof && (
                            <Check className="w-3.5 h-3.5 text-emerald-400" />
                          )}
                        </button>
                      ))}

                      <div className={dividerClass} />
                      <div className={sectionHeaderClass}>{t.menus.compositingSection}</div>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() =>
                          closeAndRun(() => bridge.setColorSpace(ColorSpaceMode.LINEAR_LIGHT))
                        }
                        className={itemClass}
                      >
                        <span>{t.topBar.colorSpaceLinear}</span>
                        {snapshot.colorSpace === ColorSpaceMode.LINEAR_LIGHT && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() =>
                          closeAndRun(() => bridge.setColorSpace(ColorSpaceMode.SRGB_ENCODED))
                        }
                        className={itemClass}
                      >
                        <span>{t.topBar.colorSpaceSrgb}</span>
                        {snapshot.colorSpace === ColorSpaceMode.SRGB_ENCODED && (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        )}
                      </button>

                      <div className={dividerClass} />
                      <div className={sectionHeaderClass}>{t.menus.themeSection}</div>
                      {(
                        [
                          ['graphite', t.topBar.themeGraphite],
                          ['obsidian', t.topBar.themeDark],
                          ['daylight', t.topBar.themeLight],
                        ] as const
                      ).map(([tid, label]) => (
                        <button
                          key={tid}
                          type="button"
                          role="menuitem"
                          onClick={() => closeAndRun(() => onChangeTheme(tid))}
                          className={itemClass}
                        >
                          <span>{label}</span>
                          {themeId === tid && <Check className="w-3.5 h-3.5 text-emerald-400" />}
                        </button>
                      ))}

                      <div className={dividerClass} />
                      <div className={sectionHeaderClass}>{t.menus.languageSection}</div>
                      {(
                        [
                          ['pt-BR', 'Português (BR)'],
                          ['en-US', 'English (US)'],
                          ['es-ES', 'Español (ES)'],
                        ] as const
                      ).map(([loc, label]) => (
                        <button
                          key={loc}
                          type="button"
                          role="menuitem"
                          onClick={() => closeAndRun(() => onChangeLocale(loc))}
                          className={itemClass}
                        >
                          <span>{label}</span>
                          {locale === loc && <Check className="w-3.5 h-3.5 text-emerald-400" />}
                        </button>
                      ))}

                      <div className={dividerClass} />
                      <div className={sectionHeaderClass}>CANETA & DINÂMICAS</div>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => closeAndRun(() => onOpenPenCalibration?.())}
                        className={itemClass}
                      >
                        <span>Calibrar Caneta (Sensibilidade)...</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => closeAndRun(() => onOpenCurveLut?.())}
                        className={itemClass}
                      >
                        <span>Perfis & Curvas de Pressão (LUT)...</span>
                      </button>

                      <div className={dividerClass} />
                      <div className={sectionHeaderClass}>{t.menus.devSection}</div>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => closeAndRun(onToggleDevMode)}
                        className={itemClass}
                      >
                        <span>{t.menus.toggleDevInspector}</span>
                        {devModeOpen && <Check className="w-3.5 h-3.5 text-amber-400" />}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => closeAndRun(onToggleTileGridOverlay)}
                        className={itemClass}
                      >
                        <span>{t.menus.toggleTileGridOverlay}</span>
                        {showTileGridOverlay && <Check className="w-3.5 h-3.5 text-emerald-400" />}
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => closeAndRun(onToggleWireframe)}
                        className={itemClass}
                      >
                        <span>{t.menus.toggleWireframeOverlay}</span>
                        {wireframeMode && <Check className="w-3.5 h-3.5 text-amber-400" />}
                      </button>
                    </>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>

      {/* Right: Only Developer Inspector Button (Undo/Redo buttons removed as requested) */}
      <div className="flex items-center gap-1.5 shrink-0">
        <button
          type="button"
          data-testid="topbar-dev-mode-btn"
          onClick={onToggleDevMode}
          aria-pressed={devModeOpen}
          className={`flex items-center gap-1 px-2 py-0.5 text-[11px] font-medium border transition-colors ${
            devModeOpen
              ? 'bg-amber-500 text-slate-950 border-amber-400 font-semibold'
              : `${theme.surfaceSubtle} ${theme.textSecondary} ${theme.borderSolid}`
          }`}
        >
          <Terminal className="w-3 h-3" />
          <span>{devModeOpen ? t.topBar.devModeActive : t.topBar.devMode}</span>
        </button>
      </div>
    </header>
  );
};
