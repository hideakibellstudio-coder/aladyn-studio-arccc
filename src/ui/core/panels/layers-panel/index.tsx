/**
 * ARCcC Pillar 2 - UI Core Panel 4 (Bottom-Right): Layers Panel
 * Aligned with Lumenia V2 (`ui/plugins/panels/layers_plugin/panel.py`, `header.py`, `grid.py`, `delegate.py`, `paper.py`):
 * 1. `LayersHeader`: `LayersBlendCombo` (102px) + `LayersOpacitySliderWidget` (filled proportional bar `Opacidade: 100%`)
 * 2. Bottom 2-Column Split:
 *    - Left Column:
 *      a) `LayersSecondaryBar` (24x24px buttons: Nova Camada, Excluir, Mover Cima, Mover Baixo, Mesclar Abaixo)
 *      b) `LayerTreeView` (`48px` rows with 3px active bar, Eye icon, `↳` Clip indicator, `38x28px` thumbnail,
 *         2-line content: Name on line 1, and 3 clickable status icons on line 2: Clipping Mask, Alpha Lock, Lock)
 *      c) `PaperLayerWidget` (`36px` bar at bottom: Eye toggle + `Papel / Fundo` + `ColorCircleButton` + `TextureCircleButton`)
 *    - 1px Vertical Divider
 *    - Right Column (`LayersPrimaryBox`, 38px vertical strip): Duplicate, Clear Layer | separator | Clipping Mask, Alpha Lock, Lock
 */

import React, { useEffect, useRef } from 'react';
import {
  ArrowDownToLine,
  ChevronDown,
  ChevronRight,
  ChevronUp,
  Copy,
  CornerDownRight,
  Eye,
  EyeOff,
  Folder,
  FolderOpen,
  FolderPlus,
  Grid,
  Lock,
  Paperclip,
  Plus,
  Sparkles,
  Trash2,
} from 'lucide-react';
import {
  BlendMode,
  ColorEngine,
  StudioBridge,
  LayerMetadata,
  StudioStateSnapshot,
} from '../../../infrastructure/bridge-client';
import { FloatingPanelGeometry, FloatingPanelId, StudioThemeTokens } from '../../../utils/theme';
import { TranslationDictionary } from '../../../utils/i18n';
import { FloatingPanelFrame } from '../floating-panel-frame';
import { CompactSlider } from '../compact-slider';
import {
  buildHierarchicalTree,
  canDeleteLayer,
  canMergeLayerDown,
  canMoveLayer,
} from './layer-tree';

const BLEND_MODE_OPTIONS: { value: BlendMode; label: string }[] = [
  { value: BlendMode.NORMAL, label: 'Normal' },
  { value: BlendMode.PASS_THROUGH, label: 'Pass-Through (Repassar)' },
  { value: BlendMode.MULTIPLY, label: 'Multiplicar' },
  { value: BlendMode.SCREEN, label: 'Divisão (Screen)' },
  { value: BlendMode.OVERLAY, label: 'Sobrepor (Overlay)' },
  { value: BlendMode.DARKEN, label: 'Escurecer' },
  { value: BlendMode.LIGHTEN, label: 'Clarear' },
  { value: BlendMode.COLOR_DODGE, label: 'Subexposição' },
  { value: BlendMode.COLOR_BURN, label: 'Superexposição' },
  { value: BlendMode.SOFT_LIGHT, label: 'Luz Suave' },
  { value: BlendMode.HARD_LIGHT, label: 'Luz Direta' },
  { value: BlendMode.DIFFERENCE, label: 'Diferença' },
  { value: BlendMode.EXCLUSION, label: 'Exclusão' },
  { value: BlendMode.LUMINOSITY, label: 'Luminosidade' },
  { value: BlendMode.ERASE, label: 'Borracha (Erase)' },
];

const LayerMiniThumb: React.FC<{
  layer: LayerMetadata;
  bridge: StudioBridge;
  telemetryHash: string;
}> = ({ layer, bridge, telemetryHash }) => {
  const ref = useRef<HTMLCanvasElement | null>(null);
  useEffect(() => {
    let cancelled = false;

    void Promise.resolve(bridge.getLayerThumbnailPixels(layer.uid, 38, 28))
      .then((raw) => {
        if (cancelled) return;
        const canvas = ref.current;
        const context = canvas?.getContext('2d');
        if (!context) return;

        const image = context.createImageData(38, 28);
        image.data.set(raw);
        context.putImageData(image, 0, 0);
      })
      .catch((error: unknown) => {
        if (!cancelled) {
          console.error('[LayersPanel] Native thumbnail read failed:', error);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [layer.uid, layer.activeTileCount, telemetryHash, bridge]);

  return (
    <canvas
      ref={ref}
      width={38}
      height={28}
      className="w-[38px] h-[28px] rounded-[2px] bg-white studio-checkerboard border border-black/40 shrink-0"
    />
  );
};

interface LayersPanelProps {
  snapshot: StudioStateSnapshot;
  bridge: StudioBridge;
  geometry: FloatingPanelGeometry;
  theme: StudioThemeTokens;
  t: TranslationDictionary;
  wireframeMode: boolean;
  onMovePanel: (id: FloatingPanelId, x: number, y: number) => void;
  onToggleAdvanced: (id: FloatingPanelId) => void;
}



export const LayersPanel: React.FC<LayersPanelProps> = ({
  snapshot,
  bridge,
  geometry,
  theme,
  t,
  wireframeMode,
  onMovePanel,
  onToggleAdvanced,
}) => {
  const {
    layers,
    activeLayerUid,
    paperColor,
    paperVisible,
    paperTextureId,
    selectionRect,
    telemetry,
  } = snapshot;
  const activeLayer = layers.find((l) => l.uid === activeLayerUid) ?? layers[layers.length - 1];
  const treeRows = buildHierarchicalTree(layers);
  const canDeleteActiveLayer = activeLayer
    ? canDeleteLayer(layers, activeLayer.uid)
    : false;
  const canMoveActiveLayerUp = activeLayer
    ? canMoveLayer(layers, activeLayer.uid, 'up')
    : false;
  const canMoveActiveLayerDown = activeLayer
    ? canMoveLayer(layers, activeLayer.uid, 'down')
    : false;
  const canMergeActiveLayerDown = activeLayer?.nodeType === 'group'
    ? true
    : activeLayer
      ? canMergeLayerDown(layers, activeLayer.uid)
      : false;

  const handleAddLayer = () => {
    if (activeLayer?.nodeType === 'group') {
      bridge.addLayer(undefined, activeLayer.uid);
    } else if (activeLayer?.parentUid != null) {
      bridge.addLayer(undefined, activeLayer.parentUid);
    } else {
      bridge.addLayer();
    }
  };

  const handleAddGroup = () => {
    if (activeLayer?.nodeType === 'group') {
      bridge.addGroup(undefined, activeLayer.uid);
    } else if (activeLayer?.parentUid != null) {
      bridge.addGroup(undefined, activeLayer.parentUid);
    } else {
      bridge.addGroup();
    }
  };

  return (
    <FloatingPanelFrame
      geometry={geometry}
      theme={theme}
      title={t.panels.layersTitle}
      wireframeMode={wireframeMode}
      onMovePanel={onMovePanel}
      onToggleAdvanced={onToggleAdvanced}
    >
      {/* 1. LAYERS HEADER (`LayersBlendCombo` 102px + `LayersOpacitySliderWidget` filled bar) */}
      {activeLayer && (
        <div className="flex items-center gap-1.5 shrink-0">
          <select
            aria-label={t.panels.blendMode}
            title={t.panels.blendMode}
            value={activeLayer.blendMode}
            onChange={(e) =>
              bridge.updateLayerProperties(activeLayer.uid, {
                blendMode: e.target.value as BlendMode,
              })
            }
            className={`w-[104px] h-[24px] px-1.5 text-[11px] font-medium rounded-[4px] ${theme.surfaceSubtle} ${theme.textPrimary} border ${theme.borderSolid} shrink-0 focus:outline-none focus:border-amber-400`}
          >
            {BLEND_MODE_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>

          <div className="flex-1 min-w-0">
            <CompactSlider
              prefix={`${t.panels.opacity}:`}
              value={Math.round(activeLayer.opacity * 100)}
              min={0}
              max={100}
              unit="%"
              ariaLabel={`Layer ${t.panels.opacity}`}
              showStepButtons={false}
              heightClass="h-[24px]"
              theme={theme}
              onChange={(pct) =>
                bridge.updateLayerProperties(activeLayer.uid, {
                  opacity: pct / 100,
                })
              }
            />
          </div>
        </div>
      )}

      {/* 2. CENTER 2-COLUMN SPLIT (Left Column: SecondaryBar + Layer Tree | VDivider | Right Column: PrimaryBox) */}
      <div className="flex items-stretch gap-1.5 flex-1 min-h-0">
        {/* Left Column */}
        <div className="flex-1 min-w-0 flex flex-col border border-zinc-800/80 rounded-[4px] overflow-hidden">
          {/* LayersSecondaryBar (Horizontal strip of 24x24px action buttons) */}
          <div
            data-testid="layers-secondary-bar"
            className={`flex items-center gap-1.5 px-1.5 py-1 border-b ${theme.borderSolid} shrink-0`}
          >
            <button
              type="button"
              title={activeLayer?.nodeType === 'group' ? 'Nova Camada na Pasta' : t.panels.addLayer}
              aria-label={t.panels.addLayer}
              onClick={handleAddLayer}
              className={`w-6 h-6 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textPrimary} hover:border-amber-400 transition-colors`}
            >
              <Plus className="w-3.5 h-3.5" />
            </button>

            <button
              type="button"
              title={activeLayer?.nodeType === 'group' ? 'Novo Subgrupo na Pasta' : 'Nova Pasta / Grupo'}
              aria-label="Nova Pasta"
              onClick={handleAddGroup}
              className={`w-6 h-6 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.surfaceSubtle} text-amber-400 hover:border-amber-400 transition-colors`}
            >
              <FolderPlus className="w-3.5 h-3.5" />
            </button>

            <button
              type="button"
              title={t.panels.deleteLayer}
              aria-label={t.panels.deleteLayer}
              disabled={!canDeleteActiveLayer}
              onClick={() => bridge.deleteLayer(activeLayerUid)}
              className={`w-6 h-6 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.surfaceSubtle} text-rose-400 disabled:opacity-35 hover:border-rose-400 transition-colors`}
            >
              <Trash2 className="w-3.5 h-3.5" />
            </button>

            <button
              type="button"
              title={t.panels.moveUp}
              aria-label={t.panels.moveUp}
              disabled={!canMoveActiveLayerUp}
              onClick={() => bridge.reorderLayer(activeLayerUid, 'up')}
              className={`w-6 h-6 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} disabled:opacity-35 hover:${theme.textPrimary} transition-colors`}
            >
              <ChevronUp className="w-3.5 h-3.5" />
            </button>

            <button
              type="button"
              title={t.panels.moveDown}
              aria-label={t.panels.moveDown}
              disabled={!canMoveActiveLayerDown}
              onClick={() => bridge.reorderLayer(activeLayerUid, 'down')}
              className={`w-6 h-6 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} disabled:opacity-35 hover:${theme.textPrimary} transition-colors`}
            >
              <ChevronDown className="w-3.5 h-3.5" />
            </button>

            <button
              type="button"
              title={activeLayer?.nodeType === 'group' ? 'Achatar Grupo' : t.panels.mergeDown}
              aria-label={activeLayer?.nodeType === 'group' ? 'Achatar Grupo' : t.panels.mergeDown}
              disabled={!canMergeActiveLayerDown}
              onClick={() => {
                if (activeLayer?.nodeType === 'group') {
                  bridge.flattenGroup(activeLayerUid);
                } else {
                  bridge.mergeLayerDown(activeLayerUid);
                }
              }}
              className={`w-6 h-6 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} disabled:opacity-35 hover:${theme.textPrimary} transition-colors`}
            >
              <ArrowDownToLine className="w-3.5 h-3.5" />
            </button>
          </div>

          {/* LayerTreeView (48px rows with recursive cascaded tree) */}
          <div
            role="tree"
            aria-label={t.panels.layersTitle}
            className="divide-y divide-zinc-800/80 flex-1 min-h-0 max-h-[460px] overflow-y-auto"
          >
            {treeRows.map(({ layer, depth, hasChildren, childCount }) => {
              const isActive = layer.uid === activeLayerUid;
              const isGrp = layer.nodeType === 'group';
              const paddingLeft = 8 + depth * 14;

              return (
                <div
                  key={layer.uid}
                  data-testid={`layer-row-${layer.uid}`}
                  role="treeitem"
                  aria-selected={isActive}
                  aria-level={depth + 1}
                  aria-expanded={isGrp ? !layer.collapsed : undefined}
                  tabIndex={isActive ? 0 : -1}
                  onKeyDown={(event) => {
                    if (event.target !== event.currentTarget) return;
                    if (event.key === 'Enter' || event.key === ' ') {
                      event.preventDefault();
                      bridge.setActiveLayer(layer.uid);
                    }
                  }}
                  onClick={() => bridge.setActiveLayer(layer.uid)}
                  style={{
                    paddingLeft: `${paddingLeft}px`,
                    boxShadow: isActive ? 'inset 3px 0 0 0 #3B82F6' : undefined,
                  }}
                  className={`h-[48px] pr-2 flex items-center gap-1.5 cursor-pointer transition-colors ${
                    isActive
                      ? `bg-blue-500/10 ${theme.textPrimary}`
                      : `${theme.surfaceSubtle} hover:bg-white/5 ${
                          layer.visible ? theme.textPrimary : 'opacity-50'
                        }`
                  }`}
                >
                  {/* Indentation branch indicator for nested layers */}
                  {depth > 0 && (
                    <CornerDownRight className="w-3 h-3 text-zinc-500 shrink-0" />
                  )}

                  {/* [0] If group: Collapse / Expand Chevron */}
                  {isGrp && (
                    <button
                      type="button"
                      aria-label={`Toggle Expand ${layer.name}`}
                      aria-expanded={!layer.collapsed}
                      onClick={(e) => {
                        e.stopPropagation();
                        bridge.setLayerCollapsed(layer.uid, !layer.collapsed);
                      }}
                      className={`w-4 h-4 shrink-0 flex items-center justify-center text-zinc-400 hover:text-white transition-colors`}
                    >
                      {layer.collapsed ? (
                        <ChevronRight className="w-3.5 h-3.5" />
                      ) : (
                        <ChevronDown className="w-3.5 h-3.5" />
                      )}
                    </button>
                  )}

                  {/* [1] Visibility Eye Button (20x20) */}
                  <button
                    type="button"
                    aria-label={`Toggle Visibility ${layer.name}`}
                    aria-pressed={layer.visible}
                    onClick={(e) => {
                      e.stopPropagation();
                      bridge.updateLayerProperties(layer.uid, { visible: !layer.visible });
                    }}
                    className={`w-5 h-5 shrink-0 flex items-center justify-center ${
                      layer.visible ? theme.textPrimary : theme.textMuted
                    }`}
                  >
                    {layer.visible ? (
                      <Eye className="w-3.5 h-3.5" />
                    ) : (
                      <EyeOff className="w-3.5 h-3.5" />
                    )}
                  </button>

                  {/* [2] Clipping Mask Arrow `↳` when clipped */}
                  {!isGrp && layer.clippingMask && (
                    <span className="text-xs font-bold text-emerald-400 shrink-0 leading-none">
                      ↳
                    </span>
                  )}

                  {/* [3] Thumbnail (38x28px) or Folder Icon for Groups */}
                  {isGrp ? (
                    <div className="w-[38px] h-[28px] rounded-[2px] bg-amber-500/10 border border-amber-500/30 flex items-center justify-center shrink-0 text-amber-400">
                      {layer.collapsed ? (
                        <Folder className="w-4 h-4" />
                      ) : (
                        <FolderOpen className="w-4 h-4" />
                      )}
                    </div>
                  ) : (
                    <LayerMiniThumb
                      layer={layer}
                      bridge={bridge}
                      telemetryHash={telemetry.canvasPixelHash}
                    />
                  )}

                  {/* [4] Two-Line Right Content */}
                  <div className="min-w-0 flex-1 flex flex-col justify-center gap-0.5">
                    <div className="flex items-center justify-between gap-1">
                      <div className="flex items-center gap-1 min-w-0">
                        <span
                          className={`text-[11px] truncate ${
                            isActive ? 'font-bold' : 'font-medium'
                          } ${isGrp ? 'text-amber-200' : ''}`}
                        >
                          {layer.name}
                        </span>
                        {isGrp && childCount > 0 && (
                          <span className="text-[9px] text-zinc-400 font-mono shrink-0">
                            ({childCount})
                          </span>
                        )}
                      </div>
                      <span className={`text-[9px] font-mono ${theme.textMuted} shrink-0`}>
                        {Math.round(layer.opacity * 100)}%
                      </span>
                    </div>

                    {/* Line 2: Status Icons */}
                    <div className="flex items-center gap-2">
                      {!isGrp && (
                        <>
                          <button
                            type="button"
                            title={t.panels.clippingMask}
                            aria-label={`Clipping Mask ${layer.name}`}
                            aria-pressed={layer.clippingMask}
                            onClick={(e) => {
                              e.stopPropagation();
                              bridge.updateLayerProperties(layer.uid, {
                                clippingMask: !layer.clippingMask,
                              });
                            }}
                            className={`transition-opacity ${
                              layer.clippingMask
                                ? 'text-emerald-400 opacity-100'
                                : `${theme.textMuted} opacity-35 hover:opacity-80`
                            }`}
                          >
                            <Paperclip className="w-3 h-3" />
                          </button>

                          <button
                            type="button"
                            title={t.panels.alphaLock}
                            aria-label={`Alpha Lock ${layer.name}`}
                            aria-pressed={layer.alphaLock}
                            onClick={(e) => {
                              e.stopPropagation();
                              bridge.updateLayerProperties(layer.uid, {
                                alphaLock: !layer.alphaLock,
                              });
                            }}
                            className={`transition-opacity ${
                              layer.alphaLock
                                ? 'text-amber-400 opacity-100'
                                : `${theme.textMuted} opacity-35 hover:opacity-80`
                            }`}
                          >
                            <Grid className="w-3 h-3" />
                          </button>
                        </>
                      )}

                      {isGrp && (
                        <span
                          title={layer.blendMode === BlendMode.PASS_THROUGH ? 'Pass-Through' : 'Isolado'}
                          className="text-[8px] font-bold tracking-wider text-amber-400/80 uppercase"
                        >
                          {layer.blendMode === BlendMode.PASS_THROUGH ? 'PT' : 'ISO'}
                        </span>
                      )}

                      <button
                        type="button"
                        title={`Bloquear ${layer.name}`}
                        aria-label={`Toggle Lock ${layer.name}`}
                        aria-pressed={layer.locked}
                        onClick={(e) => {
                          e.stopPropagation();
                          bridge.updateLayerProperties(layer.uid, {
                            locked: !layer.locked,
                          });
                        }}
                        className={`transition-opacity ${
                          layer.locked
                            ? 'text-sky-400 opacity-100'
                            : `${theme.textMuted} opacity-35 hover:opacity-80`
                        }`}
                      >
                        <Lock className="w-3 h-3" />
                      </button>

                      {!isGrp && (
                        <span className={`ml-auto text-[9px] font-mono ${theme.textMuted}`}>
                          {layer.activeTileCount}T
                        </span>
                      )}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* 1px Vertical Divider */}
        <div className={`w-[1px] ${theme.surfaceSubtle} border-l ${theme.borderSolid} shrink-0`} />

        {/* Right Column: LayersPrimaryBox (38px vertical strip of 28x28px buttons) */}
        <div
          data-testid="layers-primary-box"
          className={`w-[36px] shrink-0 p-1 rounded-[8px] border ${theme.borderSolid} ${theme.surfaceSubtle} flex flex-col items-center gap-1 self-start`}
        >
          {/* Group 1: Duplicate & Clear Layer */}
          <button
            type="button"
            title={t.panels.duplicateLayer}
            aria-label={t.panels.duplicateLayer}
            onClick={() => bridge.duplicateLayer(activeLayerUid)}
            className={`w-7 h-7 rounded-[4px] flex items-center justify-center border border-transparent hover:${theme.borderSolid} ${theme.textSecondary} hover:${theme.textPrimary} transition-colors`}
          >
            <Copy className="w-3.5 h-3.5" />
          </button>

          <button
            type="button"
            title={t.menus.clearLayer}
            aria-label={t.menus.clearLayer}
            onClick={() => bridge.clearActiveLayer()}
            className={`w-7 h-7 rounded-[4px] flex items-center justify-center border border-transparent hover:${theme.borderSolid} text-rose-400 hover:border-rose-400/50 transition-colors`}
          >
            <Trash2 className="w-3.5 h-3.5" />
          </button>

          <div className={`w-5 border-t ${theme.borderSolid} my-0.5`} />

          {/* Group 2: Clipping Mask, Alpha Lock, Lock Active Layer Shortcuts */}
          {activeLayer && (
            <>
              <button
                type="button"
                title={t.panels.clippingMask}
                aria-label={`Toggle Clipping Mask active layer ${activeLayer.name}`}
                aria-pressed={activeLayer.clippingMask}
                onClick={() =>
                  bridge.updateLayerProperties(activeLayer.uid, {
                    clippingMask: !activeLayer.clippingMask,
                  })
                }
                className={`w-7 h-7 rounded-[4px] flex items-center justify-center border ${
                  activeLayer.clippingMask
                    ? 'border-emerald-500 bg-emerald-500/20 text-emerald-300'
                    : `border-transparent hover:${theme.borderSolid} ${theme.textSecondary}`
                } transition-colors`}
              >
                <Paperclip className="w-3.5 h-3.5" />
              </button>

              <button
                type="button"
                title={t.panels.alphaLock}
                aria-label={`Toggle Alpha Lock active layer ${activeLayer.name}`}
                aria-pressed={activeLayer.alphaLock}
                onClick={() =>
                  bridge.updateLayerProperties(activeLayer.uid, {
                    alphaLock: !activeLayer.alphaLock,
                  })
                }
                className={`w-7 h-7 rounded-[4px] flex items-center justify-center border ${
                  activeLayer.alphaLock
                    ? 'border-amber-500 bg-amber-500/20 text-amber-300'
                    : `border-transparent hover:${theme.borderSolid} ${theme.textSecondary}`
                } transition-colors`}
              >
                <Grid className="w-3.5 h-3.5" />
              </button>

              <button
                type="button"
                title={`Bloquear ${activeLayer.name}`}
                aria-label={`Toggle Lock active layer ${activeLayer.name}`}
                aria-pressed={activeLayer.locked}
                onClick={() =>
                  bridge.updateLayerProperties(activeLayer.uid, {
                    locked: !activeLayer.locked,
                  })
                }
                className={`w-7 h-7 rounded-[4px] flex items-center justify-center border ${
                  activeLayer.locked
                    ? 'border-sky-500 bg-sky-500/20 text-sky-300'
                    : `border-transparent hover:${theme.borderSolid} ${theme.textSecondary}`
                } transition-colors`}
              >
                <Lock className="w-3.5 h-3.5" />
              </button>
            </>
          )}
        </div>
      </div>

      {/* 3. PaperLayerWidget: ANCHORED AS PERMANENT FIXED FOOTER AT BOTTOM OF PANEL */}
      <div
        data-testid="paper-layer-widget"
        className={`h-[36px] px-2 flex items-center justify-between border-t ${theme.borderSolid} ${theme.panelHeaderBg} shrink-0 rounded-b-[4px]`}
      >
        <div className="flex items-center gap-1.5 min-w-0">
          <button
            type="button"
            aria-label="Toggle Paper Visibility"
            onClick={() => bridge.setPaperVisible(!paperVisible)}
            className={paperVisible ? theme.textPrimary : theme.textMuted}
          >
            {paperVisible ? (
              <Eye className="w-3.5 h-3.5" />
            ) : (
              <EyeOff className="w-3.5 h-3.5" />
            )}
          </button>
          <span className={`text-[11px] font-bold ${theme.textSecondary} truncate`}>
            {t.panels.paperLayer}
          </span>
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          {/* ColorCircleButton (24x24 circular paper color picker) */}
          <label
            title="Cor do Papel de Fundo (Layer 0)"
            className="relative w-5 h-5 rounded-full border border-zinc-500 overflow-hidden cursor-pointer studio-checkerboard flex items-center justify-center"
          >
            <span
              style={{ backgroundColor: ColorEngine.rgbaToHex(paperColor) }}
              className="w-full h-full block rounded-full"
            />
            <input
              type="color"
              aria-label="Paper Color"
              value={ColorEngine.rgbaToHex(paperColor)}
              onChange={(e) =>
                bridge.setPaperColor(ColorEngine.hexToRgba(e.target.value, 255))
              }
              className="sr-only"
            />
          </label>

          {/* TextureCircleButton indicator */}
          <span
            title={
              paperTextureId !== 'none'
                ? `Textura do Papel Ativa: ${paperTextureId}`
                : 'Papel Liso (Sem Textura)'
            }
            className={`w-5 h-5 rounded-full border flex items-center justify-center text-[9px] font-mono ${
              paperTextureId !== 'none'
                ? 'border-amber-400 bg-amber-500/20 text-amber-300'
                : `${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textMuted}`
            }`}
          >
            T
          </span>
        </div>
      </div>

      {/* Selection Quick Actions when a Selection is active */}
      {selectionRect && (
        <div className={`grid grid-cols-2 gap-1 pt-1.5 border-t ${theme.borderSolid}`}>
          <button
            type="button"
            onClick={() => bridge.invertSelection()}
            className={`px-2 py-1 rounded-[4px] text-[10px] border ${theme.surfaceSubtle} ${theme.textSecondary} ${theme.borderSolid}`}
          >
            {t.panels.invertSelection}
          </button>
          <button
            type="button"
            onClick={() => bridge.setSelectionRect(null)}
            className={`px-2 py-1 rounded-[4px] text-[10px] border ${theme.surfaceSubtle} text-amber-400 ${theme.borderSolid}`}
          >
            {t.panels.clearSelection}
          </button>
        </div>
      )}
    </FloatingPanelFrame>
  );
};
