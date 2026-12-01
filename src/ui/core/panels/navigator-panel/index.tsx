/**
 * ARCcC Pillar 2 - UI Core Panel 3 (Top-Right): Navigator Panel
 * Aligned with Lumenia V2 (`ui/plugins/panels/navigator_plugin/panel.py` & `components/navigator_preview.py`):
 * 1. `NavigatorPreview` (`h-[136px]`): Live downsampled artwork + interactive Viewport Frame Rectangle + dotted center crosshair (drag to pan, scroll to zoom)
 * 2. `zoom_box` card: Header (`Zoom` | `100%`) + `[Zoom Out] [Slider] [Zoom In] [Enquadrar Tela]`
 * 3. `angle_box` card: Header (`Ângulo` | `0°`) + `[Espelhar H] [Slider] [Resetar Rotação]`
 */

import React, { useCallback, useEffect, useRef } from 'react';
import { FlipHorizontal, Maximize2, RotateCcw, ZoomIn, ZoomOut } from 'lucide-react';
import {
  StudioBridge,
  StudioStateSnapshot,
  ViewportTransform,
  VIEWPORT_ZOOM_MIN,
  VIEWPORT_ZOOM_MAX,
  clampViewportZoom,
  panViewportToCenterDocumentPoint,
  zoomViewportAtScreenPoint,
} from '../../../infrastructure/bridge-client';
import { FloatingPanelGeometry, FloatingPanelId, StudioThemeTokens } from '../../../utils/theme';
import { TranslationDictionary } from '../../../utils/i18n';
import { FloatingPanelFrame } from '../floating-panel-frame';
import {
  clipPolygonToDocumentBounds,
  mapDocumentPointToNavigatorPreview,
  mapNavigatorPreviewPointToDocument,
} from '../../canvas-viewport/navigator-geometry';
import {
  calculateNavigatorThumbnailLayout,
  createNavigatorThumbnailPixels,
} from '../../canvas-viewport/navigator-thumbnail';

export interface NavigatorViewportSize {
  readonly width: number;
  readonly height: number;
}

interface NavigatorPanelProps {
  snapshot: StudioStateSnapshot;
  bridge: StudioBridge;
  viewport: ViewportTransform;
  onChangeViewport: (next: Partial<ViewportTransform>) => void;
  onFitViewport: () => void;
  viewportSize: NavigatorViewportSize;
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
  onFitViewport,
  viewportSize,
  geometry,
  theme,
  t,
  wireframeMode,
  onMovePanel,
}) => {
  const miniCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const viewportOverlayRef = useRef<HTMLCanvasElement | null>(null);
  const draggingPreviewRef = useRef<boolean>(false);

  // Document pixels are regenerated only when the native bridge reports damage.
  // This avoids resampling the thumbnail for camera-only and metadata updates.
  const drawDocumentThumbnail = useCallback(() => {
    const canvas = miniCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const currentSnapshot = bridge.getSnapshot();
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    if (!currentSnapshot.hasOpenDocument) return;

    const sourceW = Math.max(1, currentSnapshot.canvasWidth);
    const sourceH = Math.max(1, currentSnapshot.canvasHeight);
    const layout = calculateNavigatorThumbnailLayout(
      sourceW,
      sourceH,
      canvas.width,
      canvas.height,
      8,
    );
    const thumbnailPixels = createNavigatorThumbnailPixels(
      bridge.getCompositedPixels(),
      sourceW,
      sourceH,
      layout,
    );
    const imageData = ctx.createImageData(layout.width, layout.height);
    imageData.data.set(thumbnailPixels);
    ctx.putImageData(imageData, layout.x, layout.y);
  }, [bridge]);

  useEffect(() => {
    drawDocumentThumbnail();

    // Coalesce multiple accepted native damage notifications into one thumbnail
    // update per browser frame, matching the canvas viewport's RAF scheduling.
    let rafId: number | null = null;
    const scheduleThumbnailUpdate = () => {
      if (rafId !== null) return;
      rafId = window.requestAnimationFrame(() => {
        rafId = null;
        drawDocumentThumbnail();
      });
    };
    const unsubscribe = bridge.subscribeDamage(scheduleThumbnailUpdate);

    return () => {
      unsubscribe();
      if (rafId !== null) window.cancelAnimationFrame(rafId);
    };
  }, [bridge, drawDocumentThumbnail]);

  // Camera overlays are a separate layer: moving/zooming the viewport never
  // touches the downsampled document thumbnail.
  const drawViewportOverlay = useCallback(() => {
    const canvas = viewportOverlayRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const previewW = canvas.width;
    const previewH = canvas.height;
    ctx.clearRect(0, 0, previewW, previewH);
    if (!snapshot.hasOpenDocument) return;

    const sourceW = Math.max(1, snapshot.canvasWidth);
    const sourceH = Math.max(1, snapshot.canvasHeight);
    const previewRect = calculateNavigatorThumbnailLayout(
      sourceW,
      sourceH,
      previewW,
      previewH,
      8,
    );
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.55)';
    ctx.lineWidth = 1;
    ctx.strokeRect(
      previewRect.x - 0.5,
      previewRect.y - 0.5,
      previewRect.width + 1,
      previewRect.height + 1,
    );

    if (viewportSize.width <= 0 || viewportSize.height <= 0) return;

    const center = {
      x: viewportSize.width * 0.5,
      y: viewportSize.height * 0.5,
    };
    const screenCorners = [
      { x: 0, y: 0 },
      { x: viewportSize.width, y: 0 },
      { x: viewportSize.width, y: viewportSize.height },
      { x: 0, y: viewportSize.height },
    ];
    const documentCorners = screenCorners.map((point) =>
      bridge.screenToDocumentPoint(
        point.x,
        point.y,
        center.x,
        center.y,
        viewport,
      ),
    );
    const visiblePolygon = clipPolygonToDocumentBounds(
      documentCorners,
      sourceW,
      sourceH,
    );

    if (visiblePolygon.length >= 3) {
      const previewPolygon = visiblePolygon.map((point) =>
        mapDocumentPointToNavigatorPreview(point, sourceW, sourceH, previewRect),
      );
      ctx.save();
      ctx.beginPath();
      ctx.moveTo(previewPolygon[0].x, previewPolygon[0].y);
      for (let i = 1; i < previewPolygon.length; i++) {
        ctx.lineTo(previewPolygon[i].x, previewPolygon[i].y);
      }
      ctx.closePath();
      ctx.fillStyle = 'rgba(59, 130, 246, 0.07)';
      ctx.fill();
      ctx.strokeStyle = '#60A5FA';
      ctx.lineWidth = 1.5;
      ctx.setLineDash([]);
      ctx.stroke();
      ctx.restore();
    }

    // The crosshair marks the document point at the center of the canvas view.
    const centerDocumentPoint = bridge.screenToDocumentPoint(
      center.x,
      center.y,
      center.x,
      center.y,
      viewport,
    );
    if (
      centerDocumentPoint.x >= 0 && centerDocumentPoint.x <= sourceW &&
      centerDocumentPoint.y >= 0 && centerDocumentPoint.y <= sourceH
    ) {
      const crosshair = mapDocumentPointToNavigatorPreview(
        centerDocumentPoint,
        sourceW,
        sourceH,
        previewRect,
      );
      ctx.save();
      ctx.strokeStyle = '#93C5FD';
      ctx.lineWidth = 1;
      ctx.setLineDash([2, 2]);
      ctx.beginPath();
      ctx.moveTo(crosshair.x - 5, crosshair.y);
      ctx.lineTo(crosshair.x + 5, crosshair.y);
      ctx.moveTo(crosshair.x, crosshair.y - 5);
      ctx.lineTo(crosshair.x, crosshair.y + 5);
      ctx.stroke();
      ctx.restore();
    }
  }, [
    bridge,
    snapshot.hasOpenDocument,
    snapshot.canvasWidth,
    snapshot.canvasHeight,
    viewport,
    viewportSize,
  ]);

  useEffect(() => {
    drawViewportOverlay();
  }, [drawViewportOverlay]);

  const handlePreviewPan = (clientX: number, clientY: number) => {
    const canvas = viewportOverlayRef.current;
    if (
      !canvas ||
      !snapshot.hasOpenDocument ||
      viewportSize.width <= 0 ||
      viewportSize.height <= 0
    ) {
      return;
    }
    const bounds = canvas.getBoundingClientRect();
    if (bounds.width <= 0 || bounds.height <= 0) return;

    const previewPoint = {
      x: ((clientX - bounds.left) / bounds.width) * canvas.width,
      y: ((clientY - bounds.top) / bounds.height) * canvas.height,
    };
    const previewRect = calculateNavigatorThumbnailLayout(
      snapshot.canvasWidth,
      snapshot.canvasHeight,
      canvas.width,
      canvas.height,
      8,
    );
    const documentPoint = mapNavigatorPreviewPointToDocument(
      previewPoint,
      snapshot.canvasWidth,
      snapshot.canvasHeight,
      previewRect,
    );
    const center = {
      x: viewportSize.width * 0.5,
      y: viewportSize.height * 0.5,
    };
    const nextPan = panViewportToCenterDocumentPoint(
      documentPoint,
      snapshot.canvasWidth,
      snapshot.canvasHeight,
      center,
      viewport,
    );
    onChangeViewport(nextPan);
  };

  const updateZoom = (requestedZoom: number) => {
    if (
      !snapshot.hasOpenDocument ||
      viewportSize.width <= 0 ||
      viewportSize.height <= 0
    ) {
      return;
    }
    const center = {
      x: viewportSize.width * 0.5,
      y: viewportSize.height * 0.5,
    };
    const nextViewport = zoomViewportAtScreenPoint(
      center,
      snapshot.canvasWidth,
      snapshot.canvasHeight,
      center,
      viewport,
      requestedZoom,
    );
    onChangeViewport({
      zoom: nextViewport.zoom,
      panX: nextViewport.panX,
      panY: nextViewport.panY,
    });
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
          aria-hidden="true"
          className="absolute left-1/2 top-1/2 h-full w-auto max-w-full -translate-x-1/2 -translate-y-1/2 pointer-events-none"
        />
        <canvas
          ref={viewportOverlayRef}
          width={236}
          height={132}
          data-testid="navigator-preview-canvas"
          aria-label={`Pré-visualização navegável de ${snapshot.documentName}`}
          title="Arraste para mover · roda para zoom · duplo clique para enquadrar"
          onPointerDown={(e) => {
            if (!snapshot.hasOpenDocument) return;
            e.currentTarget.setPointerCapture(e.pointerId);
            draggingPreviewRef.current = true;
            handlePreviewPan(e.clientX, e.clientY);
          }}
          onPointerMove={(e) => {
            if (draggingPreviewRef.current && (e.buttons & 1) === 1) {
              handlePreviewPan(e.clientX, e.clientY);
            }
          }}
          onPointerUp={(e) => {
            draggingPreviewRef.current = false;
            if (e.currentTarget.hasPointerCapture(e.pointerId)) {
              e.currentTarget.releasePointerCapture(e.pointerId);
            }
          }}
          onPointerCancel={() => {
            draggingPreviewRef.current = false;
          }}
          onLostPointerCapture={() => {
            draggingPreviewRef.current = false;
          }}
          onWheel={(e) => {
            e.preventDefault();
            if (!snapshot.hasOpenDocument) return;
            const delta = e.deltaY < 0 ? 0.1 : -0.1;
            updateZoom(clampViewportZoom(Number((viewport.zoom + delta).toFixed(2))));
          }}
          onDoubleClick={() => {
            if (snapshot.hasOpenDocument) onFitViewport();
          }}
          className="absolute left-1/2 top-1/2 h-full w-auto max-w-full -translate-x-1/2 -translate-y-1/2 block cursor-grab active:cursor-grabbing touch-none"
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
            disabled={!snapshot.hasOpenDocument}
            onClick={() =>
              updateZoom(clampViewportZoom(Number((viewport.zoom - 0.15).toFixed(2))))
            }
            className={`w-[22px] h-[22px] shrink-0 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.panelBg} ${theme.textSecondary} hover:${theme.textPrimary}`}
          >
            <ZoomOut className="w-3 h-3" />
          </button>
          <input
            type="range"
            aria-label={t.panels.zoom}
            disabled={!snapshot.hasOpenDocument}
            min={Math.round(VIEWPORT_ZOOM_MIN * 100)}
            max={Math.round(VIEWPORT_ZOOM_MAX * 100)}
            step={1}
            value={zoomPercent}
            onChange={(e) => updateZoom(Number(e.target.value) / 100)}
            className="flex-1 h-1.5 accent-blue-500 cursor-pointer"
          />
          <button
            type="button"
            title="Zoom In"
            aria-label="Zoom In"
            disabled={!snapshot.hasOpenDocument}
            onClick={() =>
              updateZoom(clampViewportZoom(Number((viewport.zoom + 0.15).toFixed(2))))
            }
            className={`w-[22px] h-[22px] shrink-0 rounded-[4px] flex items-center justify-center border ${theme.borderSolid} ${theme.panelBg} ${theme.textSecondary} hover:${theme.textPrimary}`}
          >
            <ZoomIn className="w-3 h-3" />
          </button>
          <button
            type="button"
            title={t.panels.fitView}
            aria-label={t.panels.fitView}
            disabled={!snapshot.hasOpenDocument}
            onClick={onFitViewport}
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
            aria-pressed={viewport.flipX}
            disabled={!snapshot.hasOpenDocument}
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
            disabled={!snapshot.hasOpenDocument}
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
            disabled={!snapshot.hasOpenDocument}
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
