/**
 * ARCcC Pillar 2 - UI Core Panel 3 (Top-Right): Navigator Panel
 * Aligned with Lumenia V2 (`ui/plugins/panels/navigator_plugin/panel.py` & `components/navigator_preview.py`):
 * 1. `NavigatorPreview` (`h-[136px]`): Live downsampled artwork + interactive Viewport Frame Rectangle + dotted center crosshair (drag to pan, scroll to zoom)
 * 2. `zoom_box` card: Header (`Zoom` | `100%`) + `[Zoom Out] [Slider] [Zoom In] [Enquadrar Tela]`
 * 3. `angle_box` card: Header (`Ângulo` | `0°`) + `[Espelhar H] [Slider] [Resetar Rotação]`
 */

import React, { useEffect, useRef } from 'react';
import { FlipHorizontal, Maximize2, RotateCcw, ZoomIn, ZoomOut } from 'lucide-react';
import {
  EngineBridgeClient,
  StudioStateSnapshot,
  ViewportTransform,
} from '../../../infrastructure/bridge-client';
import { FloatingPanelGeometry, FloatingPanelId, StudioThemeTokens } from '../../../utils/theme';
import { TranslationDictionary } from '../../../utils/i18n';
import { FloatingPanelFrame } from '../floating-panel-frame';

interface NavigatorPanelProps {
  snapshot: StudioStateSnapshot;
  bridge: EngineBridgeClient;
  viewport: ViewportTransform;
  onChangeViewport: (next: Partial<ViewportTransform>) => void;
  onResetViewport: () => void;
  geometry: FloatingPanelGeometry;
  theme: StudioThemeTokens;
  t: TranslationDictionary;
  wireframeMode: boolean;
  onMovePanel: (id: FloatingPanelId, x: number, y: number) => void;
}

export const NavigatorPanel: React.FC<NavigatorPanelProps> = ({
  snapshot,
  bridge,
  viewport,
  onChangeViewport,
  onResetViewport,
  geometry,
  theme,
  t,
  wireframeMode,
  onMovePanel,
}) => {
  const miniCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const draggingPreviewRef = useRef<boolean>(false);

  // Render live downsampled artwork + Viewport Rectangle + Crosshair
  useEffect(() => {
    const canvas = miniCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const previewW = canvas.width;
    const previewH = canvas.height;
    ctx.clearRect(0, 0, previewW, previewH);

    const srcW = Math.max(1, snapshot.canvasWidth);
    const srcH = Math.max(1, snapshot.canvasHeight);
    const aspect = srcW / srcH;

    const margin = 8;
    const availW = previewW - margin * 2;
    const availH = previewH - margin * 2;

    let drawW = availW;
    let drawH = drawW / aspect;
    if (drawH > availH) {
      drawH = availH;
      drawW = drawH * aspect;
    }

    const ox = Math.round(margin + (availW - drawW) * 0.5);
    const oy = Math.round(margin + (availH - drawH) * 0.5);
    const dw = Math.max(1, Math.round(drawW));
    const dh = Math.max(1, Math.round(drawH));

    // Draw paper background + composited pixels inside (ox, oy, dw, dh)
    const pixels = bridge.getCompositedPixels();
    const imgData = ctx.createImageData(dw, dh);
    const out = imgData.data;

    for (let y = 0; y < dh; y++) {
      const sy = Math.min(srcH - 1, Math.floor((y / dh) * srcH));
      for (let x = 0; x < dw; x++) {
        const sx = Math.min(srcW - 1, Math.floor((x / dw) * srcW));
        const sOff = (sy * srcW + sx) * 4;
        const dOff = (y * dw + x) * 4;
        out[dOff] = pixels[sOff];
        out[dOff + 1] = pixels[sOff + 1];
        out[dOff + 2] = pixels[sOff + 2];
        out[dOff + 3] = pixels[sOff + 3];
      }
    }
    ctx.putImageData(imgData, ox, oy);

    // Draw 1px border around paper thumbnail
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.45)';
    ctx.lineWidth = 1;
    ctx.strokeRect(ox - 0.5, oy - 0.5, dw + 1, dh + 1);

    // Draw Viewport Frame Rectangle & Dotted Center Crosshair (Lumenia V2 NavigatorPreview)
    const normX = Math.max(0.05, Math.min(0.95, 0.5 - viewport.panX / (viewport.zoom * srcW)));
    const normY = Math.max(0.05, Math.min(0.95, 0.5 - viewport.panY / (viewport.zoom * srcH)));
    const ratioW = Math.min(1.0, 0.85 / Math.max(0.25, viewport.zoom));
    const ratioH = Math.min(1.0, 0.85 / Math.max(0.25, viewport.zoom));

    const vw = dw * ratioW;
    const vh = dh * ratioH;
    const tx = ox + normX * dw;
    const ty = oy + normY * dh;

    ctx.save();
    ctx.translate(tx, ty);
    ctx.rotate((-viewport.rotationDeg * Math.PI) / 180);
    if (viewport.flipX) {
      ctx.scale(-1, 1);
    }

    ctx.strokeStyle = '#3B82F6';
    ctx.lineWidth = 1.75;
    ctx.strokeRect(-vw * 0.5, -vh * 0.5, vw, vh);

    // Center dotted crosshair
    ctx.beginPath();
    ctx.setLineDash([2, 2]);
    ctx.lineWidth = 1;
    ctx.moveTo(-8, 0);
    ctx.lineTo(8, 0);
    ctx.moveTo(0, -8);
    ctx.lineTo(0, 8);
    ctx.stroke();
    ctx.restore();
  }, [snapshot, bridge, viewport]);

  const handlePreviewPan = (clientX: number, clientY: number) => {
    const canvas = miniCanvasRef.current;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;

    const normX = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    const normY = Math.max(0, Math.min(1, (clientY - rect.top) / rect.height));

    const nextPanX = Math.round((0.5 - normX) * viewport.zoom * snapshot.canvasWidth);
    const nextPanY = Math.round((0.5 - normY) * viewport.zoom * snapshot.canvasHeight);
    onChangeViewport({ panX: nextPanX, panY: nextPanY });
  };

  const zoomPercent = Math.round(viewport.zoom * 100);

  return (
    <FloatingPanelFrame
      geometry={geometry}
      theme={theme}
      title={t.panels.navigatorTitle}
      wireframeMode={wireframeMode}
      onMovePanel={onMovePanel}
    >
      {/* 1. NavigatorPreview (Interactive Minimap with Viewport Rectangle & Crosshair) */}
      <div
        className={`relative w-full h-[132px] rounded-[6px] flex items-center justify-center ${theme.surfaceSubtle} border ${theme.borderSolid} overflow-hidden`}
      >
        <canvas
          ref={miniCanvasRef}
          width={236}
          height={132}
          data-testid="navigator-preview-canvas"
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            draggingPreviewRef.current = true;
            handlePreviewPan(e.clientX, e.clientY);
          }}
          onPointerMove={(e) => {
            if (draggingPreviewRef.current && e.buttons === 1) {
              handlePreviewPan(e.clientX, e.clientY);
            }
          }}
          onPointerUp={(e) => {
            draggingPreviewRef.current = false;
            if (e.currentTarget.hasPointerCapture(e.pointerId)) {
              e.currentTarget.releasePointerCapture(e.pointerId);
            }
          }}
          onWheel={(e) => {
            e.preventDefault();
            const delta = e.deltaY < 0 ? 0.1 : -0.1;
            onChangeViewport({
              zoom: Math.max(0.25, Math.min(4.0, Number((viewport.zoom + delta).toFixed(2)))),
            });
          }}
          className="w-full h-full block cursor-pointer"
        />
        <span
          className={`absolute bottom-1 right-1.5 px-1.5 py-0.2 text-[9px] font-mono rounded-[3px] ${theme.panelBg} ${theme.textMuted} border ${theme.borderSolid} pointer-events-none`}
        >
          {snapshot.canvasWidth}×{snapshot.canvasHeight}
        </span>
      </div>

      {/* 2. Row 1: ZOOM Box (`zoom_box` from Lumenia V2) */}
      <div className={`p-2 rounded-[8px] border ${theme.borderSolid} ${theme.surfaceSubtle} space-y-1`}>
        <div className="flex items-center justify-between text-[11px]">
          <span className={`font-bold ${theme.textPrimary}`}>{t.panels.zoom}</span>
          <span className={`font-mono tabular-nums ${theme.textSecondary}`}>{zoomPercent}%</span>
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            title="Zoom Out"
            aria-label="Zoom Out"
            onClick={() =>
              onChangeViewport({ zoom: Math.max(0.25, Number((viewport.zoom - 0.15).toFixed(2))) })
            }
            className={`w-[22px] h-[22px] shrink-0 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.panelBg} ${theme.textSecondary} hover:${theme.textPrimary}`}
          >
            <ZoomOut className="w-3 h-3" />
          </button>
          <input
            type="range"
            aria-label={t.panels.zoom}
            min={25}
            max={400}
            value={zoomPercent}
            onChange={(e) => onChangeViewport({ zoom: Number(e.target.value) / 100 })}
            className="flex-1 h-1.5 accent-blue-500 cursor-pointer"
          />
          <button
            type="button"
            title="Zoom In"
            aria-label="Zoom In"
            onClick={() =>
              onChangeViewport({ zoom: Math.min(4.0, Number((viewport.zoom + 0.15).toFixed(2))) })
            }
            className={`w-[22px] h-[22px] shrink-0 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.panelBg} ${theme.textSecondary} hover:${theme.textPrimary}`}
          >
            <ZoomIn className="w-3 h-3" />
          </button>
          <button
            type="button"
            title={t.panels.resetView}
            aria-label={t.panels.resetView}
            onClick={onResetViewport}
            className={`w-[22px] h-[22px] shrink-0 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.panelBg} ${theme.textSecondary} hover:${theme.textPrimary}`}
          >
            <Maximize2 className="w-3 h-3" />
          </button>
        </div>
      </div>

      {/* 3. Row 2: ANGLE Box (`angle_box` from Lumenia V2) */}
      <div className={`p-2 rounded-[8px] border ${theme.borderSolid} ${theme.surfaceSubtle} space-y-1`}>
        <div className="flex items-center justify-between text-[11px]">
          <span className={`font-bold ${theme.textPrimary}`}>{t.panels.rotation}</span>
          <span className={`font-mono tabular-nums ${theme.textSecondary}`}>
            {viewport.rotationDeg}°
          </span>
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            title={t.panels.flipHorizontal}
            aria-label={t.panels.flipHorizontal}
            onClick={() => onChangeViewport({ flipX: !viewport.flipX })}
            className={`w-[22px] h-[22px] shrink-0 rounded-[4px] flex items-center justify-center border transition-colors ${
              viewport.flipX
                ? `${theme.accentBg} text-white border-transparent`
                : `${theme.panelBg} ${theme.textSecondary} ${theme.borderSolid} hover:${theme.textPrimary}`
            }`}
          >
            <FlipHorizontal className="w-3 h-3" />
          </button>
          <input
            type="range"
            aria-label={t.panels.rotation}
            min={-180}
            max={180}
            value={viewport.rotationDeg}
            onChange={(e) => onChangeViewport({ rotationDeg: Number(e.target.value) })}
            className="flex-1 h-1.5 accent-blue-500 cursor-pointer"
          />
          <button
            type="button"
            title="Resetar Rotação (0°)"
            aria-label="Resetar Rotação (0°)"
            onClick={() => onChangeViewport({ rotationDeg: 0 })}
            className={`w-[22px] h-[22px] shrink-0 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.panelBg} ${theme.textSecondary} hover:${theme.textPrimary}`}
          >
            <RotateCcw className="w-3 h-3" />
          </button>
        </div>
      </div>
    </FloatingPanelFrame>
  );
};
