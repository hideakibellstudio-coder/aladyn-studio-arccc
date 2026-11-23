/**
 * ARCcC Pillar 2 - UI Core: Artist Status Bar
 * Bottom desktop status bar displaying strictly artist-pertinent studio context:
 * - Cursor document coordinates (X, Y px)
 * - Document name, Canvas resolution (W × H px), and DPI
 * - Viewport Zoom %, Rotation °, and Mirror state
 * - Active Tool, Brush Preset name, Size (px), and Opacity (%)
 * - Active Layer name, Blend Mode, Opacity (%), and Lock/AlphaLock indicators
 * - Active Symmetry axis and Selection bounds (when active)
 * - Active ICC Color Profile & Compositing Math Space
 */

import React from 'react';
import {
  ColorEngine,
  ColorSpaceMode,
  ICCProfileId,
  Point2D,
  StudioStateSnapshot,
  SymmetryMode,
  ViewportTransform,
} from '../../infrastructure/bridge-client';
import { TranslationDictionary } from '../../utils/i18n';
import { StudioThemeTokens } from '../../utils/theme';

export interface TabletStatusInfo {
  device: string;
  pressure: number;
  tiltX: number;
  tiltY: number;
}

interface StatusBarProps {
  snapshot: StudioStateSnapshot;
  viewport: ViewportTransform;
  cursorDocPos: Point2D | null;
  tabletInfo?: TabletStatusInfo | null;
  theme: StudioThemeTokens;
  t: TranslationDictionary;
  wireframeMode: boolean;
}

export const StatusBar: React.FC<StatusBarProps> = ({
  snapshot,
  viewport,
  cursorDocPos,
  tabletInfo,
  theme,
  t,
  wireframeMode,
}) => {
  const hasDoc = snapshot.hasOpenDocument;
  const activeLayer =
    snapshot.layers.find((l) => l.uid === snapshot.activeLayerUid) ?? snapshot.layers[0];
  const activeHex = ColorEngine.rgbaToHex(snapshot.activeColor);

  const toolLabelMap: Record<StudioStateSnapshot['activeTool'], string> = {
    brush: t.panels.toolBrush,
    eraser: t.panels.toolEraser,
    fill: t.panels.toolFill,
    eyedropper: t.panels.toolEyedropper,
    selection: t.panels.toolSelection,
    pan: t.panels.toolPan,
    rotate: t.panels.rotation,
  };

  const iccShortMap: Record<ICCProfileId, string> = {
    [ICCProfileId.SRGB_IEC61966]: 'sRGB',
    [ICCProfileId.DISPLAY_P3]: 'Display P3',
    [ICCProfileId.ADOBE_RGB_1998]: 'Adobe RGB',
  };

  return (
    <footer
      data-testid="artist-status-bar"
      className={`fixed bottom-0 left-0 right-0 h-7 z-30 flex items-center justify-between gap-3 px-3 border-t ${
        wireframeMode ? 'border-amber-400' : theme.borderSolid
      } ${theme.topBarBg} text-[11px] select-none overflow-x-auto`}
    >
      {/* Left: Cursor Coordinates, Document Name, Canvas Dimensions & Viewport State */}
      <div className="flex items-center gap-3 shrink-0 font-mono">
        {!hasDoc ? (
          <span className="text-amber-400 font-semibold" data-testid="status-no-document">
            {t.statusBar.noDocument}
          </span>
        ) : (
          <>
            <span className={theme.textSecondary} data-testid="status-cursor-coords">
              {t.statusBar.cursor}:{' '}
              <strong className={theme.textPrimary}>
                {cursorDocPos
                  ? `X: ${Math.round(cursorDocPos.x)}, Y: ${Math.round(cursorDocPos.y)} px`
                  : '—'}
              </strong>
              <span
                data-testid="status-tablet-indicator"
                title="Dica Huion Kamvas: No app 'Huion Tablet', marque 'Habilitar Windows Ink' na aba Caneta para sensibilidade máxima de 8192 níveis. No WinTab mouse, a dinâmica por velocidade é aplicada automaticamente."
                className="ml-2 px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 text-[10px] font-mono tracking-tight select-none inline-flex items-center gap-1"
              >
                <span className="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse" />
                {tabletInfo
                  ? `${tabletInfo.device}: ${tabletInfo.pressure > 0 ? `${Math.round(tabletInfo.pressure * 100)}%` : 'Pronta'}${
                      (Math.abs(tabletInfo.tiltX) > 0 || Math.abs(tabletInfo.tiltY) > 0)
                        ? ` · ${Math.round(Math.hypot(tabletInfo.tiltX, tabletInfo.tiltY))}°`
                        : ''
                    }`
                  : 'Mesa / Stylus: Pronta (8192 Níveis)'}
              </span>
            </span>

            <span className={theme.textMuted}>|</span>

            <span className={theme.textSecondary} data-testid="status-canvas-size">
              <strong className="text-amber-400">{snapshot.documentName}</strong> ·{' '}
              <strong className={theme.textPrimary}>
                {snapshot.canvasWidth} × {snapshot.canvasHeight} px
              </strong>{' '}
              <span className={theme.textMuted}>({snapshot.dpi} DPI)</span>
            </span>

            <span className={theme.textMuted}>|</span>

            <span className={theme.textSecondary} data-testid="status-viewport-info">
              {t.statusBar.zoom}:{' '}
              <strong className={theme.textPrimary}>{Math.round(viewport.zoom * 100)}%</strong>
              {' · '}
              {t.statusBar.rotation}:{' '}
              <strong className={theme.textPrimary}>{viewport.rotationDeg}°</strong>
              {viewport.flipX && (
                <span className="ml-1.5 px-1 py-0.2 bg-sky-500/20 text-sky-400 border border-sky-500/40">
                  {t.statusBar.mirrored}
                </span>
              )}
            </span>
          </>
        )}
      </div>

      {/* Center: Active Tool, Brush Preset & Active Layer */}
      <div className="flex items-center gap-3 shrink-0">
        <div className="flex items-center gap-1.5">
          <span
            style={{ backgroundColor: activeHex }}
            className={`inline-block w-2.5 h-2.5 border ${theme.borderSolid}`}
          />
          <span className={theme.textSecondary}>
            <strong className={theme.textPrimary}>{toolLabelMap[snapshot.activeTool]}</strong>
            {(snapshot.activeTool === 'brush' || snapshot.activeTool === 'eraser') && (
              <span className="font-mono ml-1">
                · {snapshot.activePreset.defaultName} ({snapshot.activePreset.sizePx} px ·{' '}
                {Math.round(snapshot.activePreset.opacity * 100)}%)
              </span>
            )}
          </span>
        </div>

        {hasDoc && activeLayer && (
          <>
            <span className={theme.textMuted}>|</span>
            <span className={theme.textSecondary} data-testid="status-active-layer">
              {t.statusBar.activeLayer}:{' '}
              <strong className={theme.textPrimary}>{activeLayer.name}</strong>{' '}
              <span className="font-mono">
                ({activeLayer.blendMode} · {Math.round(activeLayer.opacity * 100)}%)
              </span>
            </span>
          </>
        )}
      </div>

      {/* Right: Symmetry, Selection & Color Profile Info */}
      <div className="flex items-center gap-3 shrink-0 font-mono">
        {snapshot.symmetryMode !== SymmetryMode.NONE && (
          <>
            <span className="text-sky-400">
              {t.topBar.symmetry}: {snapshot.symmetryMode}
            </span>
            <span className={theme.textMuted}>|</span>
          </>
        )}

        <span className={theme.textSecondary}>
          {hasDoc && snapshot.selectionRect
            ? `${t.statusBar.selectionActive}: ${snapshot.selectionRect.width}×${snapshot.selectionRect.height} px`
            : t.statusBar.noSelection}
        </span>

        <span className={theme.textMuted}>|</span>

        <span className={theme.textSecondary} data-testid="status-color-profile">
          {iccShortMap[snapshot.iccProfile]} ·{' '}
          {snapshot.colorSpace === ColorSpaceMode.LINEAR_LIGHT
            ? t.topBar.colorSpaceLinear
            : t.topBar.colorSpaceSrgb}
        </span>
      </div>
    </footer>
  );
};
