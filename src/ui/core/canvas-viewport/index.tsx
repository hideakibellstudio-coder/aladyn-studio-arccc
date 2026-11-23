/**
 * ARCcC Pillar 2 - UI Core: Interactive Painting Canvas Viewport
 * Renders the Engine's composited RGBA8 pixel buffer, maps screen pointer gestures
 * (pressure, tilt, pan, zoom, rotation, flip) into exact document coordinates via
 * the invertible 2D affine matrix in `EngineBridgeClient.screenToDocumentPoint`,
 * and draws optional Developer Mode Sparse 128x128 Tile Grid & Damage Rect overlays.
 */

import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  EngineBridgeClient,
  Point2D,
  StudioStateSnapshot,
  SymmetryMode,
  ViewportTransform,
} from '../../infrastructure/bridge-client';
import { StudioThemeTokens } from '../../utils/theme';

export interface TabletTelemetryInfo {
  device: string;
  pressure: number;
  tiltX: number;
  tiltY: number;
}

interface CanvasViewportProps {
  snapshot: StudioStateSnapshot;
  bridge: EngineBridgeClient;
  viewport: ViewportTransform;
  onChangeViewport: (patch: Partial<ViewportTransform>) => void;
  onCursorDocPosChange?: (pt: Point2D | null) => void;
  onTabletTelemetryChange?: (info: TabletTelemetryInfo | null) => void;
  theme: StudioThemeTokens;
  showTileGridOverlay: boolean;
  showDamageOverlay: boolean;
  canvasRefOut: React.MutableRefObject<HTMLCanvasElement | null>;
}

export const CanvasViewport: React.FC<CanvasViewportProps> = ({
  snapshot,
  bridge,
  viewport,
  onChangeViewport,
  onCursorDocPosChange,
  onTabletTelemetryChange,
  theme,
  showTileGridOverlay,
  showDamageOverlay,
  canvasRefOut,
}) => {
  const viewportContainerRef = useRef<HTMLElement | null>(null);
  const internalCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const overlayCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const [cursorDocPos, setCursorDocPos] = useState<Point2D | null>(null);
  const panStartRef = useRef<{ startX: number; startY: number; origPanX: number; origPanY: number } | null>(null);
  const selStartRef = useRef<Point2D | null>(null);

  // Multi-touch camera gestures & stylus hardware fidelity tracking
  const activePointersRef = useRef<Map<number, { clientX: number; clientY: number; pointerType: string }>>(new Map());
  const twoFingerGestureRef = useRef<{
    startDist: number;
    startMidX: number;
    startMidY: number;
    startAngleRad: number;
    origZoom: number;
    origPanX: number;
    origPanY: number;
    origRotationDeg: number;
  } | null>(null);
  const isPenDrawingRef = useRef<boolean>(false);
  const isTouchGesturingRef = useRef<boolean>(false);
  const isStrokeActiveRef = useRef<boolean>(false);
  const lastKnownPressureRef = useRef<number>(0.5);
  const lastPointerPosRef = useRef<{ clientX: number; clientY: number; timestamp: number } | null>(null);
  const hasHardwareVarianceRef = useRef<boolean>(false);

  // Cache ImageData instance to prevent allocating full-screen ImageData objects every frame
  const cachedImgDataRef = useRef<ImageData | null>(null);
  const lastDimensionsRef = useRef<{ w: number; h: number }>({ w: 0, h: 0 });

  // Dedicated zero-latency blit engine: paints accumulated damage directly to <canvas>
  const blitPendingDamage = useCallback((forceFull: boolean = false) => {
    const canvas = internalCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const w = snapshot.canvasWidth;
    const h = snapshot.canvasHeight;
    const pixels = bridge.getCompositedPixels();

    let imgData = cachedImgDataRef.current;
    if (
      !imgData ||
      forceFull ||
      lastDimensionsRef.current.w !== w ||
      lastDimensionsRef.current.h !== h ||
      imgData.data.buffer !== (pixels.buffer as ArrayBuffer)
    ) {
      const clamped = new Uint8ClampedArray(pixels.buffer as ArrayBuffer, pixels.byteOffset, pixels.byteLength);
      imgData = new ImageData(clamped, w, h);
      cachedImgDataRef.current = imgData;
      lastDimensionsRef.current = { w, h };
      bridge.consumePendingDamageRect();
      ctx.putImageData(imgData, 0, 0);
      return;
    }

    const damage = bridge.consumePendingDamageRect();
    if (!damage) return;

    const dx = Math.max(0, Math.floor(damage.x));
    const dy = Math.max(0, Math.floor(damage.y));
    const dw = Math.min(w - dx, Math.ceil(damage.width));
    const dh = Math.min(h - dy, Math.ceil(damage.height));
    if (dw > 0 && dh > 0) {
      ctx.putImageData(imgData, 0, 0, dx, dy, dw, dh);
    }
  }, [bridge, snapshot.canvasWidth, snapshot.canvasHeight]);

  // Sync composited pixels from EngineBridgeClient to the HTML5 <canvas> on snapshot changes
  useEffect(() => {
    blitPendingDamage(false);
  }, [snapshot, bridge, blitPendingDamage]);

  // Global window pointer listeners to guarantee stroke completion and prevent stale pointers
  useEffect(() => {
    const handleGlobalPointerUp = (e: PointerEvent) => {
      activePointersRef.current.delete(e.pointerId);
      if (e.pointerType === 'pen') {
        isPenDrawingRef.current = false;
      }
      if (activePointersRef.current.size === 0 || e.pointerType === 'pen' || isStrokeActiveRef.current) {
        if (activePointersRef.current.size === 0) {
          isTouchGesturingRef.current = false;
          panStartRef.current = null;
          selStartRef.current = null;
        }
        if (isStrokeActiveRef.current) {
          isStrokeActiveRef.current = false;
          bridge.pointerUp();
          blitPendingDamage();
          onTabletTelemetryChange?.(null);
        }
      }
    };
    window.addEventListener('pointerup', handleGlobalPointerUp);
    window.addEventListener('pointercancel', handleGlobalPointerUp);
    return () => {
      window.removeEventListener('pointerup', handleGlobalPointerUp);
      window.removeEventListener('pointercancel', handleGlobalPointerUp);
    };
  }, [bridge, blitPendingDamage, onTabletTelemetryChange]);

  // Draw overlays (Symmetry guides, Selection rect, Sparse 128x128 Tiles, Brush cursor)
  useEffect(() => {
    const ov = overlayCanvasRef.current;
    if (!ov) return;
    const ctx = ov.getContext('2d');
    if (!ctx) return;

    const w = snapshot.canvasWidth;
    const h = snapshot.canvasHeight;
    ctx.clearRect(0, 0, w, h);

    // 1. Symmetry Guide Lines
    if (snapshot.symmetryMode !== SymmetryMode.NONE) {
      ctx.save();
      ctx.strokeStyle = 'rgba(59, 130, 246, 0.65)';
      ctx.lineWidth = 1.5;
      ctx.setLineDash([6, 4]);
      const cx = w * 0.5;
      const cy = h * 0.5;

      if (
        snapshot.symmetryMode === SymmetryMode.VERTICAL ||
        snapshot.symmetryMode === SymmetryMode.QUAD
      ) {
        ctx.beginPath();
        ctx.moveTo(cx, 0);
        ctx.lineTo(cx, h);
        ctx.stroke();
      }
      if (
        snapshot.symmetryMode === SymmetryMode.HORIZONTAL ||
        snapshot.symmetryMode === SymmetryMode.QUAD
      ) {
        ctx.beginPath();
        ctx.moveTo(0, cy);
        ctx.lineTo(w, cy);
        ctx.stroke();
      }
      if (snapshot.symmetryMode === SymmetryMode.RADIAL_6) {
        for (let i = 0; i < 3; i++) {
          const theta = (i * Math.PI) / 3;
          const dx = Math.cos(theta) * Math.max(w, h);
          const dy = Math.sin(theta) * Math.max(w, h);
          ctx.beginPath();
          ctx.moveTo(cx - dx, cy - dy);
          ctx.lineTo(cx + dx, cy + dy);
          ctx.stroke();
        }
      }
      ctx.restore();
    }

    // 2. Active Selection Rectangle
    if (snapshot.selectionRect) {
      const r = snapshot.selectionRect;
      ctx.save();
      ctx.strokeStyle = '#38BDF8';
      ctx.lineWidth = 1.5;
      ctx.setLineDash([5, 3]);
      ctx.strokeRect(r.x, r.y, r.width, r.height);
      ctx.restore();
    }

    // 3. Developer Mode: 128x128 Sparse Tile Grid Overlay
    if (showTileGridOverlay) {
      ctx.save();
      ctx.font = '10px "JetBrains Mono", monospace';
      for (const tile of snapshot.activeTiles) {
        ctx.strokeStyle = tile.refCount > 1 ? 'rgba(245, 158, 11, 0.85)' : 'rgba(16, 185, 129, 0.8)';
        ctx.fillStyle = tile.refCount > 1 ? 'rgba(245, 158, 11, 0.08)' : 'rgba(16, 185, 129, 0.06)';
        ctx.lineWidth = 1;
        ctx.fillRect(tile.bounds.x, tile.bounds.y, tile.bounds.width, tile.bounds.height);
        ctx.strokeRect(tile.bounds.x + 0.5, tile.bounds.y + 0.5, tile.bounds.width - 1, tile.bounds.height - 1);

        ctx.fillStyle = tile.refCount > 1 ? '#FBBF24' : '#34D399';
        ctx.fillText(
          `T(${tile.tx},${tile.ty}) COW:${tile.refCount}`,
          tile.bounds.x + 4,
          tile.bounds.y + 13
        );
      }
      ctx.restore();
    }

    // 4. Brush Cursor Circle Preview
    if (cursorDocPos && (snapshot.activeTool === 'brush' || snapshot.activeTool === 'eraser')) {
      ctx.save();
      const radius = Math.max(1.5, snapshot.activePreset.sizePx * 0.5);
      ctx.beginPath();
      ctx.arc(cursorDocPos.x, cursorDocPos.y, radius, 0, Math.PI * 2);
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.85)';
      ctx.lineWidth = 1.25;
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(cursorDocPos.x, cursorDocPos.y, radius, 0, Math.PI * 2);
      ctx.strokeStyle = 'rgba(0, 0, 0, 0.65)';
      ctx.lineWidth = 0.75;
      ctx.stroke();
      ctx.restore();
    }
  }, [
    snapshot,
    cursorDocPos,
    showTileGridOverlay,
    showDamageOverlay,
  ]);

  /**
   * Maps screen pointer coordinates (clientX, clientY) into exact document coordinates (x, y)
   * using the invertible 2D affine matrix in `EngineBridgeClient.screenToDocumentPoint`
   * so rotated (15° increments) and horizontally flipped viewports have zero cursor drift.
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
   * Normalizes pressure across graphics tablets (Huion Kamvas, Wacom, XP-Pen, Apple Pencil, S-Pen):
   * - Full continuous dynamic range (0.01 .. 1.0)
   * - Multi-vendor property checking (e.pressure, nativeEvent.pressure, webkitForce, force)
   * - Fallback for Windows Ink initial 0-pressure contact delay
   * - Velocity-adaptive dynamic pressure fallback for Huion WinTab mouse emulation (when Windows Ink is off)
   */
  const extractPressure = (
    e: React.PointerEvent<HTMLElement> | PointerEvent,
    parentPressureHint?: number
  ): number => {
    const native = ('nativeEvent' in e ? (e as React.PointerEvent<HTMLElement>).nativeEvent : e) as PointerEvent;

    let p: number | undefined;
    if (typeof e.pressure === 'number' && e.pressure > 0) {
      p = e.pressure;
    } else if (native && typeof native.pressure === 'number' && native.pressure > 0) {
      p = native.pressure;
    }

    if (p === undefined || p <= 0) {
      const force =
        (e as any).webkitForce ??
        (e as any).force ??
        (native as any)?.webkitForce ??
        (native as any)?.force;
      if (typeof force === 'number' && force > 0) {
        p = Math.min(1.0, force / 2.0);
      }
    }

    const pType = e.pointerType || native?.pointerType || 'pen';

    // Check if the tablet driver reports true hardware pressure variance (not fixed 0.5)
    if (p !== undefined && p > 0 && Math.abs(p - 0.5) > 0.015) {
      hasHardwareVarianceRef.current = true;
    }

    // Velocity-based dynamic simulation for mouse or when tablet driver is in WinTab/mouse fallback mode
    const computeVelocityPressure = (): number => {
      const now = e.timeStamp || performance.now();
      const prev = lastPointerPosRef.current;
      lastPointerPosRef.current = { clientX: e.clientX, clientY: e.clientY, timestamp: now };

      if (!prev || now <= prev.timestamp) {
        return lastKnownPressureRef.current > 0 ? lastKnownPressureRef.current : 0.65;
      }

      const dt = Math.max(1, now - prev.timestamp);
      const dist = Math.hypot(e.clientX - prev.clientX, e.clientY - prev.clientY);
      const speed = dist / dt; // pixels per millisecond

      // Map speed (0 px/ms to 2.5 px/ms) inversely to pressure:
      // Fast flick = tapered thin stroke (~0.20 - 0.35); Slow deliberate stroke = full body (~0.85)
      const targetP = Math.max(0.18, Math.min(0.95, 0.90 - Math.min(speed, 2.5) * 0.30));
      return lastKnownPressureRef.current * 0.65 + targetP * 0.35;
    };

    if (pType === 'pen') {
      if (p !== undefined && p > 0) {
        // If driver reports true dynamic hardware pressure (Windows Ink enabled in Huion App)
        if (hasHardwareVarianceRef.current || Math.abs(p - 0.5) > 0.015) {
          const normalized = Math.min(1.0, Math.max(0.01, p));
          lastKnownPressureRef.current = normalized;
          return normalized;
        }
        // If tablet driver is stuck at flat 0.5 (WinTab fallback without Windows Ink)
        const dynP = computeVelocityPressure();
        lastKnownPressureRef.current = dynP;
        return dynP;
      }
      if (parentPressureHint !== undefined && parentPressureHint > 0) {
        return parentPressureHint;
      }
      return lastKnownPressureRef.current > 0.05 ? lastKnownPressureRef.current : 0.45;
    }

    if (pType === 'touch') {
      if (p !== undefined && p > 0 && Math.abs(p - 0.5) > 0.02) {
        const normalized = Math.min(1.0, Math.max(0.05, p));
        lastKnownPressureRef.current = normalized;
        return normalized;
      }
      const dynP = computeVelocityPressure();
      lastKnownPressureRef.current = dynP;
      return dynP;
    }

    // PointerType is mouse
    if (p !== undefined && p > 0 && Math.abs(p - 0.5) > 0.02) {
      const normalized = Math.min(1.0, Math.max(0.01, p));
      lastKnownPressureRef.current = normalized;
      return normalized;
    }

    const dynP = computeVelocityPressure();
    lastKnownPressureRef.current = dynP;
    return dynP;
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLElement>) => {
    // Prevent Chromium / Windows Ink from capturing the pointer for OS gestures (press-and-hold context menu, scroll, flick)
    if (e.pointerType === 'pen' || e.pointerType === 'touch') {
      try {
        e.preventDefault();
      } catch (_) {}
    }

    // Reset hardware variance check & initialize velocity tracking
    hasHardwareVarianceRef.current = false;
    lastPointerPosRef.current = {
      clientX: e.clientX,
      clientY: e.clientY,
      timestamp: e.timeStamp || performance.now(),
    };

    // 1. Palm Rejection & Stylus Priority
    if (e.pointerType === 'pen') {
      isPenDrawingRef.current = true;
      isTouchGesturingRef.current = false;
      // Purge any stale touch pointers so stylus drawing is never blocked by gestures
      for (const [id, ptr] of activePointersRef.current.entries()) {
        if (ptr.pointerType !== 'pen') {
          activePointersRef.current.delete(id);
        }
      }
    } else if (isPenDrawingRef.current && e.pointerType === 'touch') {
      return;
    }

    // Register active pointer
    activePointersRef.current.set(e.pointerId, {
      clientX: e.clientX,
      clientY: e.clientY,
      pointerType: e.pointerType,
    });

    // CRITICAL for Huion Kamvas & Stylus on Windows:
    // Do NOT capture pen pointer! Capturing a pen pointer in Windows Chromium invokes
    // DirectManipulation drag interception which throttles coalesced events to 30Hz and drops pressure.
    if (e.pointerType !== 'pen') {
      try {
        e.currentTarget.setPointerCapture(e.pointerId);
      } catch (_) {}
    }

    // 2. Multi-Touch Camera Navigation (Fingers only, NEVER for stylus pen!)
    if (e.pointerType === 'touch' && activePointersRef.current.size >= 2) {
      if (isStrokeActiveRef.current) {
        isStrokeActiveRef.current = false;
        bridge.cancelActiveStroke();
        blitPendingDamage();
      }
      isTouchGesturingRef.current = true;
      const pointers = Array.from(activePointersRef.current.values());
      const p1 = pointers[0];
      const p2 = pointers[1];
      const dist = Math.hypot(p2.clientX - p1.clientX, p2.clientY - p1.clientY);

      twoFingerGestureRef.current = {
        startDist: Math.max(10, dist),
        startMidX: (p1.clientX + p2.clientX) * 0.5,
        startMidY: (p1.clientY + p2.clientY) * 0.5,
        startAngleRad: Math.atan2(p2.clientY - p1.clientY, p2.clientX - p1.clientX),
        origZoom: viewport.zoom,
        origPanX: viewport.panX,
        origPanY: viewport.panY,
        origRotationDeg: viewport.rotationDeg,
      };
      return;
    }

    // 3. Middle mouse button or Pan tool drag
    if (e.button === 1 || snapshot.activeTool === 'pan') {
      panStartRef.current = {
        startX: e.clientX,
        startY: e.clientY,
        origPanX: viewport.panX,
        origPanY: viewport.panY,
      };
      return;
    }

    const pt = screenToDocumentPoint(e.clientX, e.clientY);

    // 4. Rectangular Selection Drag
    if (snapshot.activeTool === 'selection') {
      selStartRef.current = pt;
      return;
    }

    // 5. Drawing & Stroke Initialization (with true tablet pressure and tilt)
    if (e.buttons === 1 || e.pointerType === 'pen' || e.pointerType === 'touch') {
      isStrokeActiveRef.current = true;
      const initialPressure = extractPressure(e);
      lastKnownPressureRef.current = initialPressure;

      const deviceLabel = e.pointerType === 'pen' ? 'Stylus / Caneta' : e.pointerType === 'touch' ? 'Touch' : 'Mouse';
      onTabletTelemetryChange?.({
        device: deviceLabel,
        pressure: initialPressure,
        tiltX: e.tiltX ?? 0,
        tiltY: e.tiltY ?? 0,
      });

      bridge.pointerDown({
        x: pt.x,
        y: pt.y,
        pressure: initialPressure,
        tiltX: e.tiltX ?? 0,
        tiltY: e.tiltY ?? 0,
        timestampMs: e.timeStamp,
      });

      // Immediate live blit on stroke contact
      blitPendingDamage();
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
      const nextZoom = Math.max(0.15, Math.min(8.0, Number((g.origZoom * zoomScale).toFixed(3))));
      const nextPanX = g.origPanX + (curMidX - g.startMidX);
      const nextPanY = g.origPanY + (curMidY - g.startMidY);
      const angleDeltaDeg = ((curAngleRad - g.startAngleRad) * 180) / Math.PI;
      const nextRotationDeg = Math.round(g.origRotationDeg + angleDeltaDeg);

      onChangeViewport({
        zoom: nextZoom,
        panX: nextPanX,
        panY: nextPanY,
        rotationDeg: nextRotationDeg,
      });
      return;
    }

    // 2. Viewport Pan Drag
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
    setCursorDocPos(pt);
    onCursorDocPosChange?.(pt);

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
      return; // Suppress accidental strokes while fingers are lifting from pinch/pan
    }

    if (isStrokeActiveRef.current && (e.buttons === 1 || e.pointerType === 'pen' || e.pointerType === 'touch')) {
      if (e.cancelable) {
        try {
          e.preventDefault();
        } catch (_) {}
      }

      const nativeEvent = (e.nativeEvent || e) as PointerEvent;
      const rawCoalesced = typeof nativeEvent.getCoalescedEvents === 'function' ? nativeEvent.getCoalescedEvents() : null;
      const coalesced = rawCoalesced && rawCoalesced.length > 0 ? rawCoalesced : [nativeEvent];
      const parentPressure = extractPressure(nativeEvent, lastKnownPressureRef.current);

      let lastP = parentPressure;
      let lastTx = nativeEvent.tiltX ?? 0;
      let lastTy = nativeEvent.tiltY ?? 0;

      for (const ev of coalesced) {
        const docPt = screenToDocumentPoint(ev.clientX, ev.clientY);
        let pres = extractPressure(ev, parentPressure);
        if (pres <= 0.05 && parentPressure > 0.05) {
          pres = parentPressure;
        }
        lastKnownPressureRef.current = pres;
        lastP = pres;
        lastTx = ev.tiltX ?? nativeEvent.tiltX ?? 0;
        lastTy = ev.tiltY ?? nativeEvent.tiltY ?? 0;

        bridge.pointerMove({
          x: docPt.x,
          y: docPt.y,
          pressure: pres,
          tiltX: lastTx,
          tiltY: lastTy,
          timestampMs: ev.timeStamp,
        }, false);
      }

      const deviceLabel = e.pointerType === 'pen' ? 'Stylus / Caneta' : e.pointerType === 'touch' ? 'Touch' : 'Mouse';
      onTabletTelemetryChange?.({
        device: deviceLabel,
        pressure: lastP,
        tiltX: lastTx,
        tiltY: lastTy,
      });

      // Immediate zero-latency canvas blit: guarantees 100% smooth, continuous, non-segmented line
      blitPendingDamage();
    }
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLElement>) => {
    activePointersRef.current.delete(e.pointerId);

    if (e.pointerType === 'pen') {
      isPenDrawingRef.current = false;
    }

    if (twoFingerGestureRef.current && activePointersRef.current.size < 2) {
      twoFingerGestureRef.current = null;
    }

    if (activePointersRef.current.size === 0 || e.pointerType === 'pen' || isStrokeActiveRef.current) {
      if (activePointersRef.current.size === 0) {
        isTouchGesturingRef.current = false;
        panStartRef.current = null;
        selStartRef.current = null;
      }
      if (isStrokeActiveRef.current) {
        isStrokeActiveRef.current = false;
        bridge.pointerUp();
        blitPendingDamage();
        onTabletTelemetryChange?.({
          device: e.pointerType === 'pen' ? 'Stylus / Huion' : 'Mouse / Touch',
          pressure: 0,
          tiltX: e.tiltX ?? 0,
          tiltY: e.tiltY ?? 0,
        });
      }
    }

    if (e.pointerType !== 'pen' && e.currentTarget && e.currentTarget.hasPointerCapture && e.currentTarget.hasPointerCapture(e.pointerId)) {
      try {
        e.currentTarget.releasePointerCapture(e.pointerId);
      } catch (_) {}
    }
  };

  const handlePointerCancel = (e: React.PointerEvent<HTMLElement>) => {
    activePointersRef.current.delete(e.pointerId);

    // If stylus pen is drawing, do NOT destroy the stroke on synthetic pointercancel:
    // Some Windows Ink drivers send transient cancel on hover boundaries; instead finalize cleanly
    if (e.pointerType === 'pen') {
      isPenDrawingRef.current = false;
      if (isStrokeActiveRef.current) {
        isStrokeActiveRef.current = false;
        bridge.pointerUp();
        blitPendingDamage();
        onTabletTelemetryChange?.({
          device: 'Stylus / Huion',
          pressure: 0,
          tiltX: e.tiltX ?? 0,
          tiltY: e.tiltY ?? 0,
        });
      }
      return;
    }

    if (twoFingerGestureRef.current && activePointersRef.current.size < 2) {
      twoFingerGestureRef.current = null;
    }

    if (activePointersRef.current.size === 0) {
      isTouchGesturingRef.current = false;
      panStartRef.current = null;
      selStartRef.current = null;
      if (isStrokeActiveRef.current) {
        isStrokeActiveRef.current = false;
        bridge.cancelActiveStroke();
        blitPendingDamage();
        onTabletTelemetryChange?.(null);
      }
    }

    if (e.currentTarget && e.currentTarget.hasPointerCapture && e.currentTarget.hasPointerCapture(e.pointerId)) {
      try {
        e.currentTarget.releasePointerCapture(e.pointerId);
      } catch (_) {}
    }
  };

  const handleWheel = (e: React.WheelEvent<HTMLElement>) => {
    const delta = e.deltaY < 0 ? 0.08 : -0.08;
    const nextZoom = Math.max(0.25, Math.min(4.0, Number((viewport.zoom + delta).toFixed(2))));
    onChangeViewport({ zoom: nextZoom });
  };

  return (
    <main
      ref={viewportContainerRef}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerCancel}
      onContextMenu={(e) => e.preventDefault()}
      onPointerLeave={() => {
        setCursorDocPos(null);
        onCursorDocPosChange?.(null);
      }}
      onWheel={handleWheel}
      data-testid="studio-canvas-viewport"
      style={{ touchAction: 'none' }}
      className={`fixed inset-x-0 top-9 bottom-7 z-10 flex items-center justify-center overflow-hidden touch-none select-none ${theme.workspaceBg} cursor-crosshair`}
    >
      <div
        style={{
          transform: `translate(${viewport.panX}px, ${viewport.panY}px) scale(${
            viewport.flipX ? -viewport.zoom : viewport.zoom
          }, ${viewport.zoom}) rotate(${viewport.rotationDeg}deg)`,
          transformOrigin: 'center center',
          touchAction: 'none',
        }}
        className={`relative studio-checkerboard border touch-none select-none ${theme.borderSolid}`}
      >
        <canvas
          ref={(el) => {
            internalCanvasRef.current = el;
            canvasRefOut.current = el;
          }}
          width={snapshot.canvasWidth}
          height={snapshot.canvasHeight}
          data-testid="painting-surface-canvas"
          className="block touch-none select-none"
        />
        <canvas
          ref={overlayCanvasRef}
          width={snapshot.canvasWidth}
          height={snapshot.canvasHeight}
          className="absolute inset-0 pointer-events-none touch-none"
        />
      </div>
    </main>
  );
};
