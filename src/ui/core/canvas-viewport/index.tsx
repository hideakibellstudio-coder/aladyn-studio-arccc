/**
 * ARCcC Pillar 2 - UI Core: Interactive Painting Canvas Viewport
 * Implements ROTA 1: High-Performance Screen-Resolution WebGL 2 Viewport (Figma/Photopea Standard).
 * - Fixed screen-resolution canvas (never creates 4000x4000 DOM surfaces, saving 192 MB VRAM).
 * - Real-time GPU 2D affine vertex/fragment shader camera (pan, zoom, rotation, flipX at 144 FPS).
 * - Zero-copy surgical GPU texture streaming via `gl.texSubImage2D` with row stride offsets.
 * - Screen-sized overlay canvas for dual-tone circular cursor, symmetry guides & selection marquee.
 * - Maps pointer gestures into exact document coordinates via `StudioBridge.screenToDocumentPoint`.
 */

import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  StudioBridge,
  Point2D,
  StudioStateSnapshot,
  SymmetryMode,
  ViewportTransform,
  clampViewportZoom,
  panViewportToPlaceDocumentPointAtScreenPoint,
  zoomViewportAtScreenPoint,
} from '../../infrastructure/bridge-client';
import { StudioThemeTokens } from '../../utils/theme';
import { WebGLViewportRenderer } from './webgl-viewport-renderer';
import {
  getCoalescedDocumentPointerBatch,
  getCoalescedDocumentPointerSamples,
  normalizePointerPressure,
} from './pointer-input';
import type { PenInputSampleBatch } from './pen-input-diagnostics';
import type { StrokeReplayCommandInput } from './stroke-replay-capture';
import {
  calculateViewportRotationFromDrag,
  calculateViewportRotationFromHorizontalDrag,
} from './viewport-gesture';

interface CanvasViewportProps {
  snapshot: StudioStateSnapshot;
  bridge: StudioBridge;
  viewport: ViewportTransform;
  fillTolerance: number;
  onChangeViewport: (patch: Partial<ViewportTransform>) => void;
  onCursorDocPosChange?: (pt: Point2D | null) => void;
  onPenInputBatch?: (batch: PenInputSampleBatch) => void;
  onStrokeReplayCommand?: (command: StrokeReplayCommandInput) => void;
  strokeReplayPreparationActive?: boolean;
  strokeReplayCaptureActive?: boolean;
  onStrokeActiveChange?: (active: boolean) => void;
  onViewportSizeChange?: (size: { width: number; height: number }) => void;
  workspaceInsets: { left: number; right: number };
  theme: StudioThemeTokens;
  showTileGridOverlay: boolean;
  showDamageOverlay: boolean;
  canvasRefOut: React.MutableRefObject<HTMLCanvasElement | null>;
}

export const CanvasViewportComponent: React.FC<CanvasViewportProps> = ({
  snapshot,
  bridge,
  viewport,
  fillTolerance,
  onChangeViewport,
  onCursorDocPosChange,
  onPenInputBatch,
  onStrokeReplayCommand,
  strokeReplayPreparationActive = false,
  strokeReplayCaptureActive = false,
  onStrokeActiveChange,
  onViewportSizeChange,
  workspaceInsets,
  theme,
  showTileGridOverlay,
  showDamageOverlay,
  canvasRefOut,
}) => {
  const viewportContainerRef = useRef<HTMLElement | null>(null);
  const webglCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const overlayCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const webglRendererRef = useRef<WebGLViewportRenderer | null>(null);

  // Pure decoupled cursor position reference - eliminates 100% of React re-render thrashing during strokes
  const cursorDocPosRef = useRef<Point2D | null>(null);
  const hoverCoordRafIdRef = useRef<number | null>(null);
  const lastPointerMoveTimeRef = useRef<number>(0);

  const panStartRef = useRef<{ startX: number; startY: number; origPanX: number; origPanY: number } | null>(null);
  const rotateStartRef = useRef<{
    centerX: number;
    centerY: number;
    startX: number;
    startAngleRad: number;
    initialRotationDeg: number;
    mode: 'angular' | 'horizontal';
  } | null>(null);
  const spacePanActiveRef = useRef(false);
  const [isPanning, setIsPanning] = useState(false);
  const selStartRef = useRef<Point2D | null>(null);

  // Multi-touch camera gestures & stylus hardware fidelity tracking
  const activePointersRef = useRef<Map<number, { clientX: number; clientY: number; pointerType: string }>>(new Map());
  const twoFingerGestureRef = useRef<{
    startDist: number;
    startAngleRad: number;
    origZoom: number;
    origRotationDeg: number;
    origFlipX: boolean;
    anchorDocumentPoint: Point2D;
  } | null>(null);
  const isPenDrawingRef = useRef<boolean>(false);
  const isTouchGesturingRef = useRef<boolean>(false);
  const isStrokeActiveRef = useRef<boolean>(false);
  const activeStrokePointerIdRef = useRef<number | null>(null);
  const completedStrokePointerIdRef = useRef<number | null>(null);

  const lastDimensionsRef = useRef<{ w: number; h: number }>({ w: 0, h: 0 });
  const viewportSizeRef = useRef<{ width: number; height: number; dpr: number }>({
    width: 800,
    height: 600,
    dpr: 1,
  });

  // Space temporarily activates hand-pan without changing the selected tool.
  useEffect(() => {
    const isInteractiveTarget = (target: EventTarget | null): boolean => {
      if (!(target instanceof HTMLElement)) return false;
      const control = target.closest(
        'input, textarea, select, button, [role="button"], [role="group"], [contenteditable="true"]',
      );
      if (!control) return false;
      if (control.matches('input, textarea, select, [contenteditable="true"]')) {
        return true;
      }
      // A mouse-focused toolbar button should not block Space+drag; a
      // keyboard-focused control must retain its native Space activation.
      return control.matches(':focus-visible');
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.code !== 'Space' || isInteractiveTarget(event.target)) return;
      event.preventDefault();
      spacePanActiveRef.current = true;
    };
    const handleKeyUp = (event: KeyboardEvent) => {
      if (event.code === 'Space') spacePanActiveRef.current = false;
    };
    const clearTemporaryPan = () => {
      spacePanActiveRef.current = false;
      if (panStartRef.current) {
        panStartRef.current = null;
        setIsPanning(false);
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    window.addEventListener('keyup', handleKeyUp);
    window.addEventListener('blur', clearTemporaryPan);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('keyup', handleKeyUp);
      window.removeEventListener('blur', clearTemporaryPan);
      clearTemporaryPan();
    };
  }, []);

  // 1. Initialize WebGL 2 Renderer on mount
  useEffect(() => {
    const canvas = webglCanvasRef.current;
    if (!canvas) return;

    const renderer = new WebGLViewportRenderer(canvas);
    webglRendererRef.current = renderer;

    return () => {
      renderer.destroy();
      webglRendererRef.current = null;
    };
  }, []);

  // 2. High-Performance Screen Resize Observer
  useEffect(() => {
    const container = viewportContainerRef.current;
    if (!container) return;

    const updateSize = () => {
      const rect = container.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      const physW = Math.max(1, Math.round(rect.width * dpr));
      const physH = Math.max(1, Math.round(rect.height * dpr));

      viewportSizeRef.current = {
        width: rect.width,
        height: rect.height,
        dpr,
      };
      onViewportSizeChange?.({ width: rect.width, height: rect.height });

      if (webglCanvasRef.current) {
        if (webglCanvasRef.current.width !== physW || webglCanvasRef.current.height !== physH) {
          webglCanvasRef.current.width = physW;
          webglCanvasRef.current.height = physH;
          webglRendererRef.current?.resize(physW, physH);
        }
      }

      if (overlayCanvasRef.current) {
        if (overlayCanvasRef.current.width !== physW || overlayCanvasRef.current.height !== physH) {
          overlayCanvasRef.current.width = physW;
          overlayCanvasRef.current.height = physH;
        }
      }

      renderCanvasPixels(true);
    };

    const ro = new ResizeObserver(updateSize);
    ro.observe(container);
    updateSize();

    return () => ro.disconnect();
  }, [onViewportSizeChange]);

  // 3. Render Canvas Pixels via WebGL 2 (Zero-Copy Surgical Sub-Image Streaming)
  const renderCanvasPixels = useCallback((forceFullRedraw: boolean = false) => {
    const renderer = webglRendererRef.current;
    if (!renderer || !renderer.isSupported()) return;

    const w = snapshot.canvasWidth;
    const h = snapshot.canvasHeight;
    const pixels = bridge.getCompositedPixels();
    const dpr = viewportSizeRef.current.dpr;
    const vpW = viewportSizeRef.current.width;
    const vpH = viewportSizeRef.current.height;

    const centerScreenX = (vpW * 0.5) * dpr;
    const centerScreenY = (vpH * 0.5) * dpr;

    if (
      forceFullRedraw ||
      lastDimensionsRef.current.w !== w ||
      lastDimensionsRef.current.h !== h
    ) {
      renderer.uploadFullDocument(w, h, pixels);
      bridge.consumePendingDamageRect();
      lastDimensionsRef.current = { w, h };
    } else {
      const dirty = bridge.consumePendingDamageRect();
      if (dirty) {
        renderer.uploadDirtyRegion(dirty, w, h, pixels);
      }
    }

    renderer.render({
      viewport,
      viewportCenter: { x: centerScreenX, y: centerScreenY },
      canvasWidth: w,
      canvasHeight: h,
      hasOpenDocument: snapshot.hasOpenDocument,
      showTileGrid: showTileGridOverlay,
      themeWorkspaceBg: theme.workspaceHex,
      dpr,
    });
  }, [
    snapshot.canvasWidth,
    snapshot.canvasHeight,
    snapshot.hasOpenDocument,
    bridge,
    viewport,
    showTileGridOverlay,
    theme.workspaceHex,
  ]);

  const renderCanvasPixelsRef = useRef<(forceFull?: boolean) => void>(() => {});
  renderCanvasPixelsRef.current = renderCanvasPixels;

  // Sync on React snapshot state changes or camera viewport changes
  useEffect(() => {
    renderCanvasPixels();
  }, [
    renderCanvasPixels,
    snapshot.layers,
    snapshot.paperVisible,
    snapshot.paperColor,
    snapshot.paperTextureId,
    snapshot.paperTextureStrength,
    snapshot.telemetry?.canvasPixelHash,
  ]);

  // High-frequency RAF-throttled sub-rectangle blit during active stroke, completely decoupled from React
  // Depends exclusively on bridge (singleton) - NEVER cancels pending frames due to React parent re-renders!
  useEffect(() => {
    let rafId: number | null = null;
    const scheduleRender = () => {
      if (rafId === null) {
        rafId = requestAnimationFrame(() => {
          rafId = null;
          renderCanvasPixelsRef.current();
        });
      }
    };
    const unsubscribe = bridge.subscribeDamage(scheduleRender);
    return () => {
      unsubscribe();
      if (rafId !== null) {
        cancelAnimationFrame(rafId);
      }
    };
  }, [bridge]);

  /**
   * Maps screen pointer coordinates (clientX, clientY) into exact document coordinates (x, y)
   * using the invertible 2D affine matrix in `StudioBridge.screenToDocumentPoint`
   */
  const screenToDocumentPoint = (clientX: number, clientY: number): Point2D => {
    const container = viewportContainerRef.current;
    if (!container) return { x: 0, y: 0 };
    const rect = container.getBoundingClientRect();
    const centerX = rect.left + rect.width * 0.5;
    const centerY = rect.top + rect.height * 0.5;
    return bridge.screenToDocumentPoint(clientX, clientY, centerX, centerY, viewport);
  };

  /**
   * Maps document coordinates (docX, docY) into screen container pixel coordinates (x, y)
   */
  const documentToScreenContainerPoint = (docX: number, docY: number): Point2D => {
    const vpW = viewportSizeRef.current.width;
    const vpH = viewportSizeRef.current.height;
    const centerX = vpW * 0.5;
    const centerY = vpH * 0.5;
    return bridge.documentToScreenPoint(docX, docY, centerX, centerY, viewport);
  };

  /**
   * High-Performance Screen-Sized Overlay Canvas:
   * Renders Symmetry guides, Selection marquee, and the classic Dual-Tone Brush Ring Cursor.
   * Runs directly in physical screen space without touching the document textures.
   */
  const drawOverlays = useCallback(() => {
    const canvas = overlayCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = viewportSizeRef.current.dpr;
    const physW = canvas.width;
    const physH = canvas.height;

    ctx.clearRect(0, 0, physW, physH);
    ctx.save();
    ctx.scale(dpr, dpr);

    const docW = snapshot.canvasWidth;
    const docH = snapshot.canvasHeight;

    // 1. Symmetry Guide Lines
    if (snapshot.hasOpenDocument && snapshot.symmetryMode !== SymmetryMode.NONE) {
      ctx.save();
      ctx.strokeStyle = 'rgba(59, 130, 246, 0.70)';
      ctx.lineWidth = 1.25;
      ctx.setLineDash([6, 4]);

      const cx = docW * 0.5;
      const cy = docH * 0.5;

      if (
        snapshot.symmetryMode === SymmetryMode.VERTICAL ||
        snapshot.symmetryMode === SymmetryMode.QUAD
      ) {
        const p1 = documentToScreenContainerPoint(cx, 0);
        const p2 = documentToScreenContainerPoint(cx, docH);
        ctx.beginPath();
        ctx.moveTo(p1.x, p1.y);
        ctx.lineTo(p2.x, p2.y);
        ctx.stroke();
      }
      if (
        snapshot.symmetryMode === SymmetryMode.HORIZONTAL ||
        snapshot.symmetryMode === SymmetryMode.QUAD
      ) {
        const p1 = documentToScreenContainerPoint(0, cy);
        const p2 = documentToScreenContainerPoint(docW, cy);
        ctx.beginPath();
        ctx.moveTo(p1.x, p1.y);
        ctx.lineTo(p2.x, p2.y);
        ctx.stroke();
      }
      if (snapshot.symmetryMode === SymmetryMode.RADIAL_6) {
        const maxDim = Math.max(docW, docH);
        for (let i = 0; i < 3; i++) {
          const theta = (i * Math.PI) / 3;
          const dx = Math.cos(theta) * maxDim;
          const dy = Math.sin(theta) * maxDim;
          const p1 = documentToScreenContainerPoint(cx - dx, cy - dy);
          const p2 = documentToScreenContainerPoint(cx + dx, cy + dy);
          ctx.beginPath();
          ctx.moveTo(p1.x, p1.y);
          ctx.lineTo(p2.x, p2.y);
          ctx.stroke();
        }
      }
      ctx.restore();
    }

    // 2. Active Selection Marquee
    if (snapshot.hasOpenDocument && snapshot.selectionRect) {
      const r = snapshot.selectionRect;
      const p0 = documentToScreenContainerPoint(r.x, r.y);
      const p1 = documentToScreenContainerPoint(r.x + r.width, r.y);
      const p2 = documentToScreenContainerPoint(r.x + r.width, r.y + r.height);
      const p3 = documentToScreenContainerPoint(r.x, r.y + r.height);

      ctx.save();
      ctx.strokeStyle = '#38BDF8';
      ctx.lineWidth = 1.5;
      ctx.setLineDash([5, 3]);
      ctx.beginPath();
      ctx.moveTo(p0.x, p0.y);
      ctx.lineTo(p1.x, p1.y);
      ctx.lineTo(p2.x, p2.y);
      ctx.lineTo(p3.x, p3.y);
      ctx.closePath();
      ctx.stroke();
      ctx.restore();
    }

    // 3. Classic Dual-Tone Circular Brush Cursor (Paint Tool SAI / Clip Studio Paint Standard)
    const curPos = cursorDocPosRef.current;
    if (
      snapshot.hasOpenDocument &&
      curPos &&
      (snapshot.activeTool === 'brush' || snapshot.activeTool === 'eraser')
    ) {
      const activeTipPos = isStrokeActiveRef.current ? bridge.getActiveStrokeTipPos() : null;
      const displayPos = activeTipPos ?? curPos;
      const screenPt = documentToScreenContainerPoint(displayPos.x, displayPos.y);
      const screenRadius = Math.max(1.5, (snapshot.activePreset.sizePx * 0.5) * viewport.zoom);

      ctx.save();
      // Outer bright ring
      ctx.beginPath();
      ctx.arc(screenPt.x, screenPt.y, screenRadius, 0, Math.PI * 2);
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.90)';
      ctx.lineWidth = 1.25;
      ctx.stroke();

      // Inner contrast ring
      ctx.beginPath();
      ctx.arc(screenPt.x, screenPt.y, screenRadius, 0, Math.PI * 2);
      ctx.strokeStyle = 'rgba(0, 0, 0, 0.70)';
      ctx.lineWidth = 0.75;
      ctx.stroke();
      ctx.restore();
    }

    ctx.restore();
  }, [
    snapshot.hasOpenDocument,
    snapshot.canvasWidth,
    snapshot.canvasHeight,
    snapshot.symmetryMode,
    snapshot.selectionRect,
    snapshot.activeTool,
    snapshot.activePreset.sizePx,
    viewport,
    bridge,
  ]);

  const drawOverlaysRef = useRef<() => void>(() => {});
  drawOverlaysRef.current = drawOverlays;

  useEffect(() => {
    drawOverlays();
  }, [drawOverlays]);

  // Continuous catchup RAF loop during active stroke (solves the event-driven freeze bug when pen pauses)
  // Stable loop dependent only on bridge & activeTool - NEVER unmounts during mouse movements!
  useEffect(() => {
    let animId: number;
    let catchupPending = false;
    let disposed = false;

    const tickCatchup = () => {
      if (!catchupPending &&
        isStrokeActiveRef.current &&
        (snapshot.activeTool === 'brush' || snapshot.activeTool === 'eraser')) {
        const now = performance.now();
        if (now - lastPointerMoveTimeRef.current >= 20) {
          catchupPending = true;
          const catchup = bridge.tickStrokeCatchup(now);
          onStrokeReplayCommand?.({
            kind: 'tick_stroke_catchup',
            currentTimeMs: now,
          });
          void Promise.resolve(catchup)
            .then((advanced) => {
              if (!disposed && (advanced || bridge.getActiveStrokeTipPos())) {
                drawOverlaysRef.current();
              }
            })
            .catch((error: unknown) => {
              if (!disposed) {
                console.error('[CanvasViewport] Native stroke catch-up failed:', error);
              }
            })
            .finally(() => {
              catchupPending = false;
            });
        }
      }
      animId = requestAnimationFrame(tickCatchup);
    };

    animId = requestAnimationFrame(tickCatchup);
    return () => {
      disposed = true;
      cancelAnimationFrame(animId);
    };
  }, [bridge, snapshot.activeTool, onStrokeReplayCommand]);

  const handlePointerDown = (e: React.PointerEvent<HTMLElement>) => {
    completedStrokePointerIdRef.current = null;
    if (strokeReplayPreparationActive) {
      e.preventDefault();
      return;
    }
    e.currentTarget.focus({ preventScroll: true });

    // 1. Palm Rejection: When a stylus pen is active, discard simultaneous touch events
    if (e.pointerType === 'pen') {
      isPenDrawingRef.current = true;
    } else if (isPenDrawingRef.current && e.pointerType === 'touch') {
      return;
    }

    // Clicking the canvas releases focus from the floating toolbar so Space can
    // become the temporary pan modifier instead of activating the last button.
    const focusedElement = document.activeElement;
    if (focusedElement instanceof HTMLElement &&
      focusedElement.closest('[data-testid="canvas-floating-toolbar"]')) {
      focusedElement.blur();
    }

    // Register active pointer
    activePointersRef.current.set(e.pointerId, {
      clientX: e.clientX,
      clientY: e.clientY,
      pointerType: e.pointerType,
    });

    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch (_) {}

    // 2. Multi-Touch Camera Navigation (2+ fingers pinch-zoom, pan, rotate)
    if (activePointersRef.current.size >= 2) {
      if (isStrokeActiveRef.current) {
        isStrokeActiveRef.current = false;
        const strokePointerId = activeStrokePointerIdRef.current ?? e.pointerId;
        bridge.cancelActiveStroke();
        onStrokeReplayCommand?.({
          kind: 'pointer_cancel',
          strokePointerId,
          triggerPointerId: e.pointerId,
          reason: 'multi_touch_preemption',
          rawEvent: e.nativeEvent,
          eventKind: 'pointerdown',
        });
        activeStrokePointerIdRef.current = null;
        completedStrokePointerIdRef.current = strokePointerId;
        onStrokeActiveChange?.(false);
      }
      isTouchGesturingRef.current = true;
      panStartRef.current = null;
      rotateStartRef.current = null;
      const pointers = Array.from(activePointersRef.current.values());
      const p1 = pointers[0];
      const p2 = pointers[1];
      const dist = Math.hypot(p2.clientX - p1.clientX, p2.clientY - p1.clientY);
      const midX = (p1.clientX + p2.clientX) * 0.5;
      const midY = (p1.clientY + p2.clientY) * 0.5;
      const angleRad = Math.atan2(p2.clientY - p1.clientY, p2.clientX - p1.clientX);

      const anchorDocumentPoint = screenToDocumentPoint(midX, midY);
      twoFingerGestureRef.current = {
        startDist: dist,
        startAngleRad: angleRad,
        origZoom: viewport.zoom,
        origRotationDeg: viewport.rotationDeg,
        origFlipX: viewport.flipX,
        anchorDocumentPoint,
      };
      return;
    }

    // 3. Explicit Hand tool and temporary Space pan.
    if (e.button === 0 && (snapshot.activeTool === 'pan' || spacePanActiveRef.current)) {
      panStartRef.current = {
        startX: e.clientX,
        startY: e.clientY,
        origPanX: viewport.panX,
        origPanY: viewport.panY,
      };
      setIsPanning(true);
      return;
    }

    // 4. Rotate tool: drag around the viewport center to rotate the camera.
    if (e.button === 0 && snapshot.activeTool === 'rotate') {
      const container = viewportContainerRef.current;
      if (!container) return;
      const rect = container.getBoundingClientRect();
      const centerX = rect.left + rect.width * 0.5;
      const centerY = rect.top + rect.height * 0.5;
      const startDistance = Math.hypot(e.clientX - centerX, e.clientY - centerY);
      rotateStartRef.current = {
        centerX,
        centerY,
        startX: e.clientX,
        startAngleRad: Math.atan2(e.clientY - centerY, e.clientX - centerX),
        initialRotationDeg: viewport.rotationDeg,
        mode: startDistance < 48 ? 'horizontal' : 'angular',
      };
      return;
    }

    // 5. Middle Mouse Button or Alt+Drag remains an alternate pan gesture.
    if (e.button === 1 || e.buttons === 4 || e.altKey) {
      panStartRef.current = {
        startX: e.clientX,
        startY: e.clientY,
        origPanX: viewport.panX,
        origPanY: viewport.panY,
      };
      setIsPanning(true);
      return;
    }

    const pt = screenToDocumentPoint(e.clientX, e.clientY);

    // 5. Eyedropper Tool
    if (snapshot.activeTool === 'eyedropper') {
      bridge.sampleColorAt(pt.x, pt.y);
      return;
    }

    // 5. Fill Tool
    if (snapshot.activeTool === 'fill') {
      bridge.floodFill(Math.floor(pt.x), Math.floor(pt.y), fillTolerance);
      return;
    }

    // 6. Selection Tool Drag
    if (snapshot.activeTool === 'selection') {
      selStartRef.current = pt;
      bridge.setSelectionRect({
        x: Math.round(pt.x),
        y: Math.round(pt.y),
        width: 1,
        height: 1,
      });
      return;
    }

    // 7. Brush / Eraser Painting Stroke
    if (snapshot.activeTool === 'brush' || snapshot.activeTool === 'eraser') {
      if (e.pointerType === 'pen' && e.buttons === 32) {
        // Tablet Pen Barrel Button 2 acts as instant EyeDropper
        bridge.sampleColorAt(pt.x, pt.y);
        return;
      }

      const pointerSample = {
        x: pt.x,
        y: pt.y,
        pressure: normalizePointerPressure(e.pointerType, e.pressure),
        tiltX: Number.isFinite(e.tiltX) ? e.tiltX : 0,
        tiltY: Number.isFinite(e.tiltY) ? e.tiltY : 0,
        timestampMs: e.timeStamp,
      };

      isStrokeActiveRef.current = true;
      activeStrokePointerIdRef.current = e.pointerId;
      onStrokeActiveChange?.(true);

      // Record the beginning before the bridge emits its synchronous
      // delivery-submission telemetry for this first native request.
      if (e.pointerType === 'pen') {
        onStrokeReplayCommand?.({
          kind: 'pointer_down',
          pointerId: e.pointerId,
          rawEvent: e.nativeEvent,
          sample: pointerSample,
        });
      }
      bridge.pointerDown(pointerSample);

      // Existing v2 diagnostics remain independent from the replay archive.
      if (e.pointerType === 'pen') {
        onPenInputBatch?.({
          pointerType: e.pointerType,
          pointerId: e.pointerId,
          phase: 'down',
          samples: [pointerSample],
          coalescedSamples: 0,
        });
      }
    }
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLElement>) => {
    // Palm Rejection
    if (isPenDrawingRef.current && e.pointerType === 'touch') {
      return;
    }

    if (activePointersRef.current.has(e.pointerId)) {
      activePointersRef.current.set(e.pointerId, {
        clientX: e.clientX,
        clientY: e.clientY,
        pointerType: e.pointerType,
      });
    }

    // 1. Multi-Touch Camera Gestures (Pinch to Zoom, Two-Finger Pan, Two-Finger Free Rotation)
    if (twoFingerGestureRef.current && activePointersRef.current.size >= 2) {
      const pointers = Array.from(activePointersRef.current.values());
      const p1 = pointers[0];
      const p2 = pointers[1];
      const g = twoFingerGestureRef.current;

      const curDist = Math.hypot(p2.clientX - p1.clientX, p2.clientY - p1.clientY);
      const curMidX = (p1.clientX + p2.clientX) * 0.5;
      const curMidY = (p1.clientY + p2.clientY) * 0.5;
      const curAngleRad = Math.atan2(p2.clientY - p1.clientY, p2.clientX - p1.clientX);

      const zoomScale = g.startDist > 0 ? curDist / g.startDist : 1.0;
      const nextZoom = clampViewportZoom(Number((g.origZoom * zoomScale).toFixed(3)));
      const angleDeltaDeg = ((curAngleRad - g.startAngleRad) * 180) / Math.PI;
      const nextRotationDeg = ((Math.round(g.origRotationDeg + angleDeltaDeg) + 540) % 360) - 180;
      const container = viewportContainerRef.current;
      if (!container) return;
      const rect = container.getBoundingClientRect();
      const center = {
        x: rect.left + rect.width * 0.5,
        y: rect.top + rect.height * 0.5,
      };
      // Keep the document point under the initial pinch midpoint beneath the
      // moving midpoint. This combines pinch zoom, two-finger pan and rotation
      // without introducing camera drift over repeated gesture frames.
      const nextPan = panViewportToPlaceDocumentPointAtScreenPoint(
        g.anchorDocumentPoint,
        { x: curMidX, y: curMidY },
        snapshot.canvasWidth,
        snapshot.canvasHeight,
        center,
        {
          zoom: nextZoom,
          panX: 0,
          panY: 0,
          rotationDeg: nextRotationDeg,
          flipX: g.origFlipX,
        },
      );
      const nextPanX = nextPan.panX;
      const nextPanY = nextPan.panY;

      onChangeViewport({
        zoom: nextZoom,
        panX: nextPanX,
        panY: nextPanY,
        rotationDeg: nextRotationDeg,
      });
      return;
    }

    // 2. Dedicated Rotate tool drag (shortest angular path around viewport center).
    if (rotateStartRef.current) {
      const gesture = rotateStartRef.current;
      const currentAngleRad = Math.atan2(
        e.clientY - gesture.centerY,
        e.clientX - gesture.centerX,
      );
      onChangeViewport({
        rotationDeg: gesture.mode === 'horizontal'
          ? calculateViewportRotationFromHorizontalDrag(
              gesture.startX,
              e.clientX,
              gesture.initialRotationDeg,
            )
          : calculateViewportRotationFromDrag(
              gesture.startAngleRad,
              currentAngleRad,
              gesture.initialRotationDeg,
            ),
      });
      return;
    }

    // 3. Viewport Pan Drag
    if (panStartRef.current) {
      const dx = e.clientX - panStartRef.current.startX;
      const dy = e.clientY - panStartRef.current.startY;
      onChangeViewport({
        panX: panStartRef.current.origPanX + dx,
        panY: panStartRef.current.origPanY + dy,
      });
      return;
    }

    const pt = screenToDocumentPoint(e.clientX, e.clientY);
    cursorDocPosRef.current = pt;
    lastPointerMoveTimeRef.current = performance.now();

    // Throttle hover coordinates to requestAnimationFrame and NEVER during an active stroke
    if (!isStrokeActiveRef.current) {
      if (hoverCoordRafIdRef.current === null) {
        hoverCoordRafIdRef.current = requestAnimationFrame(() => {
          hoverCoordRafIdRef.current = null;
          onCursorDocPosChange?.(cursorDocPosRef.current);
        });
      }
    }

    // 3. Selection Drag
    if (selStartRef.current && (e.buttons === 1 || e.pointerType === 'pen' || e.pointerType === 'touch')) {
      const x = Math.min(selStartRef.current.x, pt.x);
      const y = Math.min(selStartRef.current.y, pt.y);
      const width = Math.abs(pt.x - selStartRef.current.x);
      const height = Math.abs(pt.y - selStartRef.current.y);
      bridge.setSelectionRect({
        x: Math.round(x),
        y: Math.round(y),
        width: Math.round(width),
        height: Math.round(height),
      });
      return;
    }

    // 4. Painting Stroke (with high-frequency Coalesced Events for 200Hz+ tablet fidelity)
    if (isTouchGesturingRef.current) {
      return;
    }

    if (isStrokeActiveRef.current) {
      const hasPrimaryContact =
        (e.buttons & 1) !== 0 ||
        (e.pointerType === 'pen' && (e.pressure > 0.01 || e.buttons !== 0));
      if (!hasPrimaryContact && e.pointerType !== 'touch') {
        isStrokeActiveRef.current = false;
        const strokePointerId = activeStrokePointerIdRef.current ?? e.pointerId;
        bridge.pointerUp();
        onStrokeReplayCommand?.({
          kind: 'pointer_up',
          strokePointerId,
          triggerPointerId: e.pointerId,
          reason: 'implicit_contact_release',
          rawEvent: e.nativeEvent,
          eventKind: 'pointermove',
        });
        activeStrokePointerIdRef.current = null;
        completedStrokePointerIdRef.current = strokePointerId;
        onStrokeActiveChange?.(false);
        return;
      }

      const nativeEvent = e.nativeEvent as PointerEvent;
      const replayBatch = strokeReplayCaptureActive &&
        onStrokeReplayCommand &&
        e.pointerType === 'pen'
        ? getCoalescedDocumentPointerBatch(nativeEvent, screenToDocumentPoint)
        : null;
      const samples = replayBatch?.samples ?? getCoalescedDocumentPointerSamples(
        nativeEvent,
        screenToDocumentPoint,
      );
      for (let i = 0; i < samples.length; i++) {
        // Keep every coalesced input sample. Only the final sample in this
        // pointer event triggers recomposition; the viewport uploads damage on RAF.
        bridge.pointerMove(samples[i], i < samples.length - 1);
      }

      // Replay and diagnostic bookkeeping happen after the exact batch is submitted.
      if (replayBatch && e.pointerType === 'pen') {
        onStrokeReplayCommand?.({
          kind: 'pointer_move_batch',
          pointerId: e.pointerId,
          rawEvents: replayBatch.events,
          eventSources: replayBatch.eventSources,
          eventSampleIndices: replayBatch.eventSampleIndices,
          samples,
        });
      }
      if (e.pointerType === 'pen') {
        onPenInputBatch?.({
          pointerType: e.pointerType,
          pointerId: e.pointerId,
          phase: 'move',
          samples,
          coalescedSamples: Math.max(0, samples.length - 1),
        });
      }
      drawOverlays();
    } else {
      drawOverlays();
    }
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLElement>) => {
    activePointersRef.current.delete(e.pointerId);

    if (e.pointerType === 'pen') {
      isPenDrawingRef.current = false;
    }

    if (twoFingerGestureRef.current && activePointersRef.current.size < 2) {
      twoFingerGestureRef.current = null;
      isTouchGesturingRef.current = false;
    }

    panStartRef.current = null;
    rotateStartRef.current = null;
    setIsPanning(false);

    if (selStartRef.current) {
      selStartRef.current = null;
    }

    if (isStrokeActiveRef.current) {
      isStrokeActiveRef.current = false;
      const strokePointerId = activeStrokePointerIdRef.current ?? e.pointerId;
      bridge.pointerUp();
      onStrokeReplayCommand?.({
        kind: 'pointer_up',
        strokePointerId,
        triggerPointerId: e.pointerId,
        reason: 'pointerup',
        rawEvent: e.nativeEvent,
        eventKind: 'pointerup',
      });
      activeStrokePointerIdRef.current = null;
      completedStrokePointerIdRef.current = strokePointerId;
      onStrokeActiveChange?.(false);
      onCursorDocPosChange?.(cursorDocPosRef.current);
      drawOverlays();
    } else if (
      completedStrokePointerIdRef.current !== null &&
      completedStrokePointerIdRef.current === e.pointerId &&
      e.pointerType === 'pen'
    ) {
      onStrokeReplayCommand?.({
        kind: 'pointer_event_observed',
        pointerId: e.pointerId,
        rawEvent: e.nativeEvent,
        eventKind: 'pointerup',
      });
    }
  };

  const handlePointerCancel = (e: React.PointerEvent<HTMLElement>) => {
    activePointersRef.current.delete(e.pointerId);
    if (e.pointerType === 'pen') {
      isPenDrawingRef.current = false;
    }
    twoFingerGestureRef.current = null;
    isTouchGesturingRef.current = false;
    panStartRef.current = null;
    rotateStartRef.current = null;
    setIsPanning(false);
    selStartRef.current = null;

    if (isStrokeActiveRef.current) {
      isStrokeActiveRef.current = false;
      const strokePointerId = activeStrokePointerIdRef.current ?? e.pointerId;
      bridge.cancelActiveStroke();
      const eventKind = e.type === 'lostpointercapture'
        ? 'lostpointercapture'
        : 'pointercancel';
      onStrokeReplayCommand?.({
        kind: 'pointer_cancel',
        strokePointerId,
        triggerPointerId: e.pointerId,
        reason: eventKind,
        rawEvent: e.nativeEvent,
        eventKind,
      });
      activeStrokePointerIdRef.current = null;
      completedStrokePointerIdRef.current = strokePointerId;
      onStrokeActiveChange?.(false);
      drawOverlays();
    } else if (
      completedStrokePointerIdRef.current !== null &&
      completedStrokePointerIdRef.current === e.pointerId
    ) {
      const eventKind = e.type === 'lostpointercapture'
        ? 'lostpointercapture'
        : 'pointercancel';
      onStrokeReplayCommand?.({
        kind: 'pointer_event_observed',
        pointerId: e.pointerId,
        rawEvent: e.nativeEvent,
        eventKind,
      });
    }
  };

  const handleWheel = (e: React.WheelEvent<HTMLElement>) => {
    const container = viewportContainerRef.current;
    if (!container) return;
    e.preventDefault();

    const rect = container.getBoundingClientRect();
    const anchor = {
      x: e.clientX - rect.left,
      y: e.clientY - rect.top,
    };
    const center = {
      x: rect.width * 0.5,
      y: rect.height * 0.5,
    };
    const delta = e.deltaY < 0 ? 0.08 : -0.08;
    const nextZoom = clampViewportZoom(Number((viewport.zoom + delta).toFixed(2)));
    const nextViewport = zoomViewportAtScreenPoint(
      anchor,
      snapshot.canvasWidth,
      snapshot.canvasHeight,
      center,
      viewport,
      nextZoom,
    );

    onChangeViewport({
      zoom: nextViewport.zoom,
      panX: nextViewport.panX,
      panY: nextViewport.panY,
    });
  };

  return (
    <main
      ref={viewportContainerRef}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerCancel}
      onLostPointerCapture={handlePointerCancel}
      onPointerLeave={() => {
        cursorDocPosRef.current = null;
        drawOverlays();
        onCursorDocPosChange?.(null);
      }}
      onWheel={handleWheel}
      data-testid="studio-canvas-viewport"
      tabIndex={0}
      aria-label="Canvas viewport. Press Space and drag to pan."
      style={{
        touchAction: 'none',
        left: workspaceInsets.left,
        right: workspaceInsets.right,
      }}
      className={`fixed inset-x-0 top-9 bottom-7 z-10 overflow-hidden touch-none select-none ${theme.workspaceBg} ${isPanning ? 'cursor-grabbing' : snapshot.activeTool === 'pan' ? 'cursor-grab' : snapshot.activeTool === 'rotate' ? 'cursor-alias' : 'cursor-crosshair'}`}
    >
      {/* 1. Ultra-High Performance WebGL 2 Screen-Resolution Viewport Canvas */}
      <canvas
        ref={(el) => {
          webglCanvasRef.current = el;
          canvasRefOut.current = el;
        }}
        data-testid="painting-surface-canvas"
        className="absolute inset-0 w-full h-full block touch-none select-none"
      />

      {/* 2. High-Performance Screen-Sized Vector Overlay (Symmetry, Selection & Brush Ring Cursor) */}
      <canvas
        ref={overlayCanvasRef}
        className="absolute inset-0 w-full h-full pointer-events-none touch-none select-none"
      />
    </main>
  );
};

export const CanvasViewport = React.memo(CanvasViewportComponent);
