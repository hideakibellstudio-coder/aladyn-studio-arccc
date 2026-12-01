/**
 * Canvas Floating Toolbar
 *
 * Compact, context-aware command surface for the native painting workspace.
 * Painting/document mutations are sent through StudioBridge; viewport camera
 * operations remain presentation state owned by the UI.
 */
import React, { useEffect, useId, useRef, useState } from 'react';
import {
  ArrowLeftRight,
  Brush,
  ChevronDown,
  Crosshair,
  Eraser,
  GripHorizontal,
  Hand,
  Maximize2,
  PaintBucket,
  Pipette,
  Redo2,
  RotateCcw,
  RotateCw,
  SlidersHorizontal,
  SquareDashedMousePointer,
  Undo2,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';
import {
  ActiveToolId,
  StudioBridge,
  StudioStateSnapshot,
  SymmetryMode,
  ViewportTransform,
} from '../../infrastructure/bridge-client';
import { TranslationDictionary } from '../../utils/i18n';
import { StudioThemeTokens } from '../../utils/theme';
import { normalizeViewportRotation } from '../canvas-viewport/viewport-gesture';
import { CompactSlider } from '../panels/compact-slider';
import { calculateFloatingToolbarLayout } from './toolbar-layout';

interface CanvasFloatingToolbarProps {
  readonly snapshot: StudioStateSnapshot;
  readonly bridge: StudioBridge;
  readonly viewport: ViewportTransform;
  readonly leftOffset: number;
  readonly rightOffset: number;
  readonly theme: StudioThemeTokens;
  readonly t: TranslationDictionary;
  readonly onChangeViewport: (patch: Partial<ViewportTransform>) => void;
  readonly onZoomViewport: (factor: number) => void;
  readonly fillTolerance: number;
  readonly onChangeFillTolerance: (value: number) => void;
  readonly onFitViewport: () => void;
  readonly onResetViewport: () => void;
  readonly onToggleFlipHorizontal: () => void;
}

type ToolbarTool = {
  readonly id: ActiveToolId;
  readonly label: string;
  readonly shortcut: string;
  readonly icon: React.ReactNode;
};

const SYMMETRY_MODES: readonly {
  readonly mode: SymmetryMode;
  readonly key: 'symNone' | 'symVertical' | 'symHorizontal' | 'symQuad' | 'symRadial';
  readonly shortLabel: string;
}[] = [
  { mode: SymmetryMode.NONE, key: 'symNone', shortLabel: 'Off' },
  { mode: SymmetryMode.VERTICAL, key: 'symVertical', shortLabel: 'V' },
  { mode: SymmetryMode.HORIZONTAL, key: 'symHorizontal', shortLabel: 'H' },
  { mode: SymmetryMode.QUAD, key: 'symQuad', shortLabel: '4×' },
  { mode: SymmetryMode.RADIAL_6, key: 'symRadial', shortLabel: '6×' },
];

function colorToCss(color: StudioStateSnapshot['activeColor']): string {
  const alpha = Math.max(0, Math.min(255, color.a)) / 255;
  return 'rgba(' + color.r + ', ' + color.g + ', ' + color.b + ', ' + alpha + ')';
}

export const CanvasFloatingToolbar: React.FC<CanvasFloatingToolbarProps> = ({
  snapshot,
  bridge,
  viewport,
  leftOffset,
  rightOffset,
  theme,
  t,
  onChangeViewport,
  onZoomViewport,
  fillTolerance,
  onChangeFillTolerance,
  onFitViewport,
  onResetViewport,
  onToggleFlipHorizontal,
}) => {
  const { activeTool, canUndo, canRedo } = snapshot;
  const rootRef = useRef<HTMLDivElement | null>(null);
  const toolbarSurfaceRef = useRef<HTMLDivElement | null>(null);
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const [selectionExpandAmount, setSelectionExpandAmount] = useState(8);
  const [actionFailed, setActionFailed] = useState(false);
  const [actionErrorDetail, setActionErrorDetail] = useState<string | null>(null);
  const [layoutRevision, setLayoutRevision] = useState(0);
  const [customOffset, setCustomOffset] = useState<{ x: number; y: number } | null>(null);
  const dragStartRef = useRef<{
    pointerId: number;
    startX: number;
    startY: number;
    initX: number;
    initY: number;
  } | null>(null);
  const advancedPanelId = useId();

  const tools: ToolbarTool[] = [
    { id: 'brush', label: t.panels.toolBrush, shortcut: 'B', icon: <Brush className="h-4 w-4" /> },
    { id: 'eraser', label: t.panels.toolEraser, shortcut: 'E', icon: <Eraser className="h-4 w-4" /> },
    { id: 'fill', label: t.panels.toolFill, shortcut: 'G', icon: <PaintBucket className="h-4 w-4" /> },
    { id: 'eyedropper', label: t.panels.toolEyedropper, shortcut: 'I', icon: <Pipette className="h-4 w-4" /> },
    { id: 'selection', label: t.panels.toolSelection, shortcut: 'M', icon: <SquareDashedMousePointer className="h-4 w-4" /> },
    { id: 'pan', label: t.panels.toolPan, shortcut: 'H', icon: <Hand className="h-4 w-4" /> },
    { id: 'rotate', label: t.panels.toolRotate, shortcut: 'R', icon: <RotateCw className="h-4 w-4" /> },
  ];

  // Position both surfaces inside the true usable area, not merely inside
  // the desktop window. Dock drawers can consume a large part of the canvas.
  const defaultLeft = (leftOffset + window.innerWidth - rightOffset) * 0.5;
  const defaultBottom = 42;
  const measuredSurface = toolbarSurfaceRef.current?.getBoundingClientRect();
  const layout = calculateFloatingToolbarLayout({
    viewportWidth: window.innerWidth,
    viewportHeight: window.innerHeight,
    leftInset: leftOffset,
    rightInset: rightOffset,
    toolbarWidth: measuredSurface?.width || Math.min(520, window.innerWidth),
    toolbarHeight: measuredSurface?.height || 44,
    requestedCenterX: customOffset?.x ?? defaultLeft,
    requestedBottom: customOffset?.y ?? defaultBottom,
  });
  const currentX = layout.centerX;
  const currentY = layout.bottom;
  const hasSelection = snapshot.selectionRect !== null;
  const activeSymmetry = SYMMETRY_MODES.find((item) => item.mode === snapshot.symmetryMode);
  const hoverSurface = theme.isDark ? 'hover:bg-white/10' : 'hover:bg-black/5';
  const dividerColor = theme.isDark ? 'bg-white/10' : 'bg-black/10';
  const focusRing = 'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-amber-400';
  const iconButtonBase = 'inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full transition-colors disabled:cursor-not-allowed disabled:opacity-30 ' +
    theme.textSecondary + ' ' + hoverSurface + ' ' + focusRing;
  const compactButtonBase = 'inline-flex min-h-8 items-center justify-center gap-1.5 rounded-md border px-2.5 py-1.5 text-[11px] transition-colors disabled:cursor-not-allowed disabled:opacity-35 ' +
    theme.borderSolid + ' ' + theme.textSecondary + ' ' + hoverSurface + ' ' + focusRing;
  const panelSectionClass = 'min-w-0 rounded-lg border p-3 ' + theme.borderSolid;
  const sectionHeadingClass = 'mb-2 flex items-center justify-between text-[10px] font-semibold uppercase tracking-[0.12em] ' + theme.textMuted;

  const runBridgeAction = (label: string, action: () => void | Promise<void>) => {
    setActionFailed(false);
    setActionErrorDetail(null);
    const reportFailure = (error: unknown) => {
      console.error('[CanvasFloatingToolbar] ' + label + ' failed:', error);
      setActionErrorDetail(error instanceof Error ? error.message : String(error));
      setActionFailed(true);
    };
    try {
      void Promise.resolve(action()).catch(reportFailure);
    } catch (error) {
      reportFailure(error);
    }
  };

  const applyZoom = (factor: number) => {
    onZoomViewport(factor);
  };

  const rotateView = (delta: number) => {
    onChangeViewport({ rotationDeg: normalizeViewportRotation(viewport.rotationDeg + delta) });
  };

  const handleGripPointerDown = (event: React.PointerEvent<HTMLDivElement>) => {
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    dragStartRef.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      initX: currentX,
      initY: currentY,
    };
  };

  const handleGripPointerMove = (event: React.PointerEvent<HTMLDivElement>) => {
    const drag = dragStartRef.current;
    if (!drag || drag.pointerId !== event.pointerId || (event.buttons !== 1 && event.pointerType !== 'touch')) {
      return;
    }
    const dx = event.clientX - drag.startX;
    const dy = drag.startY - event.clientY;
    const surface = toolbarSurfaceRef.current?.getBoundingClientRect();
    const next = calculateFloatingToolbarLayout({
      viewportWidth: window.innerWidth,
      viewportHeight: window.innerHeight,
      leftInset: leftOffset,
      rightInset: rightOffset,
      toolbarWidth: surface?.width || 520,
      toolbarHeight: surface?.height || 44,
      requestedCenterX: drag.initX + dx,
      requestedBottom: drag.initY + dy,
    });
    setCustomOffset({ x: next.centerX, y: next.bottom });
  };

  const releaseGrip = (event: React.PointerEvent<HTMLDivElement>) => {
    if (dragStartRef.current?.pointerId === event.pointerId) {
      dragStartRef.current = null;
    }
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };

  useEffect(() => {
    if (!advancedOpen) return;
    const closeOnOutsidePointer = (event: PointerEvent) => {
      if (rootRef.current && !rootRef.current.contains(event.target as Node)) {
        setAdvancedOpen(false);
      }
    };
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setAdvancedOpen(false);
    };
    window.addEventListener('pointerdown', closeOnOutsidePointer);
    window.addEventListener('keydown', closeOnEscape);
    return () => {
      window.removeEventListener('pointerdown', closeOnOutsidePointer);
      window.removeEventListener('keydown', closeOnEscape);
    };
  }, [advancedOpen]);

  useEffect(() => {
    const syncLayout = () => {
      const surface = toolbarSurfaceRef.current?.getBoundingClientRect();
      setCustomOffset((previous) => {
        if (!previous) return previous;
        const next = calculateFloatingToolbarLayout({
          viewportWidth: window.innerWidth,
          viewportHeight: window.innerHeight,
          leftInset: leftOffset,
          rightInset: rightOffset,
          toolbarWidth: surface?.width || 520,
          toolbarHeight: surface?.height || 44,
          requestedCenterX: previous.x,
          requestedBottom: previous.y,
        });
        return { x: next.centerX, y: next.bottom };
      });
      setLayoutRevision((revision) => revision + 1);
    };
    const surface = toolbarSurfaceRef.current;
    const observer = surface ? new ResizeObserver(syncLayout) : null;
    if (surface && observer) observer.observe(surface);
    window.addEventListener('resize', syncLayout);
    return () => {
      observer?.disconnect();
      window.removeEventListener('resize', syncLayout);
    };
  }, [leftOffset, rightOffset]);

  return (
    <div
      ref={rootRef}
      data-testid="canvas-floating-toolbar"
      data-layout-revision={layoutRevision}
      role="toolbar"
      aria-orientation="horizontal"
      aria-label={t.panels.toolsLabel}
      className="pointer-events-auto fixed z-30 select-none"
      style={{
        left: Math.round(currentX),
        bottom: Math.round(currentY),
        transform: 'translateX(-50%)',
      }}
    >
      {advancedOpen && (
        <div
          id={advancedPanelId}
          data-testid="floating-toolbar-advanced-panel"
          className={'absolute z-40 -translate-x-1/2 rounded-xl border p-3 shadow-2xl ' +
            theme.panelBg + ' ' + theme.borderSolid}
          style={{
            left: `calc(50% + ${layout.panelOffsetX}px)`,
            width: `${layout.panelWidth}px`,
            maxHeight: `${layout.panelMaxHeight}px`,
            overflowY: 'auto',
            ...(layout.opensAbove
              ? { bottom: 'calc(100% + 10px)' }
              : { top: 'calc(100% + 10px)' }),
          }}
        >
          <div
            role="region"
            aria-label={t.panels.toolbarControls}
            className={'grid gap-3 ' + (layout.advancedColumns === 2 ? 'grid-cols-2' : 'grid-cols-1')}
          >
            <section className={panelSectionClass}>
              <div className={sectionHeadingClass}>
                <span>{t.menus.symmetry}</span>
                <span className="font-mono normal-case tracking-normal">
                  {activeSymmetry ? t.topBar[activeSymmetry.key] : t.topBar.symNone}
                </span>
              </div>
              <div className="grid grid-cols-5 gap-1">
                {SYMMETRY_MODES.map((item) => {
                  const selected = snapshot.symmetryMode === item.mode;
                  return (
                    <button
                      key={item.mode}
                      type="button"
                      data-testid={'floating-symmetry-' + item.shortLabel.toLowerCase()}
                      aria-pressed={selected}
                      title={t.topBar[item.key]}
                      onClick={() => runBridgeAction('set symmetry', () => bridge.setSymmetryMode(item.mode))}
                      className={'flex min-w-0 flex-col items-center gap-1 rounded-md border px-1 py-2 text-[10px] transition-colors ' +
                        (selected
                          ? theme.accentBg + ' border-transparent text-white'
                          : theme.borderSolid + ' ' + theme.textSecondary + ' ' + hoverSurface)}
                    >
                      <Crosshair className="h-4 w-4" />
                      <span className="truncate">{item.shortLabel}</span>
                    </button>
                  );
                })}
              </div>
            </section>

            <section className={panelSectionClass}>
              <div className={sectionHeadingClass}>
                <span>{t.menus.selection}</span>
                <span className="font-mono normal-case tracking-normal">
                  {hasSelection ? t.statusBar.selectionActive : t.statusBar.noSelection}
                </span>
              </div>
              <div className="mb-2 space-y-1">
                <div className={`text-[10px] ${theme.textMuted}`}>
                  {t.panels.selectionExpandAmount}
                </div>
                <CompactSlider
                  prefix="Δ"
                  value={selectionExpandAmount}
                  min={1}
                  max={64}
                  step={1}
                  displayValue={selectionExpandAmount + ' px'}
                  ariaLabel={t.panels.selectionExpandAmount}
                  testId="floating-selection-offset"
                  theme={theme}
                  onChange={setSelectionExpandAmount}
                />
              </div>
              <div className="flex flex-wrap gap-1.5">
                <button
                  type="button"
                  data-testid="floating-selection-all"
                  disabled={!snapshot.hasOpenDocument}
                  onClick={() => runBridgeAction('select all', () => bridge.selectAll())}
                  className={compactButtonBase}
                >
                  {t.menus.selectAll}
                </button>
                <button
                  type="button"
                  data-testid="floating-selection-invert"
                  disabled={!hasSelection}
                  onClick={() => runBridgeAction('invert selection', () => bridge.invertSelection())}
                  className={compactButtonBase}
                >
                  {t.menus.invertSelection}
                </button>
                <button
                  type="button"
                  data-testid="floating-selection-expand"
                  disabled={!hasSelection}
                  onClick={() => runBridgeAction('expand selection', () => bridge.expandSelection(selectionExpandAmount))}
                  aria-label={t.panels.selectionExpand + ' ' + selectionExpandAmount + ' px'}
                  className={compactButtonBase}
                >
                  {t.panels.selectionExpand} +{selectionExpandAmount} px
                </button>
                <button
                  type="button"
                  data-testid="floating-selection-contract"
                  disabled={!hasSelection}
                  onClick={() => runBridgeAction('contract selection', () => bridge.expandSelection(-selectionExpandAmount))}
                  aria-label={t.panels.selectionContract + ' ' + selectionExpandAmount + ' px'}
                  className={compactButtonBase}
                >
                  {t.panels.selectionContract} −{selectionExpandAmount} px
                </button>
                <button
                  type="button"
                  data-testid="floating-selection-clear"
                  disabled={!hasSelection}
                  onClick={() => runBridgeAction('clear selection', () => bridge.setSelectionRect(null))}
                  className={compactButtonBase}
                >
                  <XIcon />
                  {t.menus.deselect}
                </button>
              </div>
              {snapshot.selectionRect && (
                <p className={'mt-2 text-[10px] ' + theme.textMuted}>
                  {Math.round(snapshot.selectionRect.width)} × {Math.round(snapshot.selectionRect.height)} px
                  {snapshot.selectionInverted ? ' · ' + t.menus.invertSelection : ''}
                </p>
              )}
            </section>

            {activeTool === 'fill' && (
              <section className={panelSectionClass + ' sm:col-span-2'}>
                <div className={sectionHeadingClass}>
                  <span>{t.panels.fillTolerance}</span>
                  <span className="font-mono normal-case tracking-normal tabular-nums">
                    {fillTolerance}/255
                  </span>
                </div>
                <CompactSlider
                  prefix="Tol."
                  value={fillTolerance}
                  min={0}
                  max={255}
                  step={1}
                  displayValue={fillTolerance + '/255'}
                  ariaLabel={t.panels.fillTolerance}
                  testId="floating-fill-tolerance"
                  theme={theme}
                  onChange={onChangeFillTolerance}
                />
                <p className={'mt-2 text-[10px] ' + theme.textMuted}>
                  {t.panels.fillToleranceHint}
                </p>
              </section>
            )}

            <section className={panelSectionClass + ' sm:col-span-2'}>
              <div className={sectionHeadingClass}>
                <span>{t.panels.navigatorTitle}</span>
                <span className="font-mono normal-case tracking-normal tabular-nums">
                  {Math.round(viewport.zoom * 100)}% · {Math.round(viewport.rotationDeg)}°
                  {viewport.flipX ? ' · Flip X' : ''}
                </span>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                <button
                  type="button"
                  data-testid="floating-zoom-out"
                  aria-label={t.panels.zoom + ' -'}
                  title={t.panels.zoom + ' -'}
                  onClick={() => applyZoom(1 / 1.2)}
                  className={iconButtonBase}
                >
                  <ZoomOut className="h-4 w-4" />
                </button>
                <button
                  type="button"
                  data-testid="floating-zoom-in"
                  aria-label={t.panels.zoom + ' +'}
                  title={t.panels.zoom + ' +'}
                  onClick={() => applyZoom(1.2)}
                  className={iconButtonBase}
                >
                  <ZoomIn className="h-4 w-4" />
                </button>
                <span className={'min-w-[52px] text-center text-xs font-mono tabular-nums ' + theme.textPrimary}>
                  {Math.round(viewport.zoom * 100)}%
                </span>
                <span className={'mx-1 h-5 w-px ' + dividerColor} />
                <button
                  type="button"
                  data-testid="floating-rotate-left"
                  title={t.menus.rotateViewLeft15}
                  aria-label={t.menus.rotateViewLeft15}
                  onClick={() => rotateView(-15)}
                  className={iconButtonBase}
                >
                  <RotateCcw className="h-4 w-4" />
                </button>
                <button
                  type="button"
                  data-testid="floating-rotate-right"
                  title={t.menus.rotateViewRight15}
                  aria-label={t.menus.rotateViewRight15}
                  onClick={() => rotateView(15)}
                  className={iconButtonBase}
                >
                  <RotateCw className="h-4 w-4" />
                </button>
                <button
                  type="button"
                  data-testid="floating-flip-view"
                  aria-pressed={viewport.flipX}
                  title={t.menus.flipViewHorizontal}
                  aria-label={t.menus.flipViewHorizontal}
                  onClick={onToggleFlipHorizontal}
                  className={iconButtonBase + (viewport.flipX ? ' ' + theme.accentText : '')}
                >
                  <ArrowLeftRight className="h-4 w-4" />
                </button>
                <span className="flex-1" />
                <button
                  type="button"
                  data-testid="floating-reset-view"
                  onClick={onResetViewport}
                  className={compactButtonBase}
                >
                  {t.panels.resetView}
                </button>
                <button
                  type="button"
                  data-testid="floating-fit-view"
                  onClick={onFitViewport}
                  className={compactButtonBase}
                >
                  <Maximize2 className="h-3.5 w-3.5" />
                  {t.panels.fitView}
                </button>
              </div>
            </section>
          </div>
        </div>
      )}

      <div
        ref={toolbarSurfaceRef}
        data-testid="floating-toolbar-surface"
        className={'flex h-11 items-center gap-1.5 overflow-x-auto rounded-full border px-2 shadow-2xl backdrop-blur-xl ' +
          theme.panelBg + ' ' + theme.borderSolid}
        style={{ maxWidth: `${layout.toolbarMaxWidth}px` }}
      >
        <div
          data-testid="floating-toolbar-grip"
          onPointerDown={handleGripPointerDown}
          onPointerMove={handleGripPointerMove}
          onPointerUp={releaseGrip}
          onPointerCancel={releaseGrip}
          onLostPointerCapture={releaseGrip}
          onDoubleClick={() => setCustomOffset(null)}
          onKeyDown={(event) => {
            const step = event.shiftKey ? 32 : 8;
            const movement: Record<string, { x: number; y: number }> = {
              ArrowLeft: { x: -step, y: 0 },
              ArrowRight: { x: step, y: 0 },
              ArrowUp: { x: 0, y: step },
              ArrowDown: { x: 0, y: -step },
            };
            if (event.key === 'Home') {
              event.preventDefault();
              setCustomOffset(null);
              return;
            }
            const delta = movement[event.key];
            if (!delta) return;
            event.preventDefault();
            const surface = toolbarSurfaceRef.current?.getBoundingClientRect();
            const next = calculateFloatingToolbarLayout({
              viewportWidth: window.innerWidth,
              viewportHeight: window.innerHeight,
              leftInset: leftOffset,
              rightInset: rightOffset,
              toolbarWidth: surface?.width || 520,
              toolbarHeight: surface?.height || 44,
              requestedCenterX: currentX + delta.x,
              requestedBottom: currentY + delta.y,
            });
            setCustomOffset({ x: next.centerX, y: next.bottom });
          }}
          role="group"
          tabIndex={0}
          aria-keyshortcuts="ArrowLeft ArrowRight ArrowUp ArrowDown Home"
          title={t.panels.toolbarMoveHelp + ' · ' + t.panels.toolbarCenter}
          aria-label={t.panels.toolbarMove}
          className={'flex h-7 w-6 shrink-0 touch-none cursor-move items-center justify-center rounded-md ' +
            theme.textMuted + ' ' + hoverSurface}
        >
          <GripHorizontal className="h-4 w-4" />
        </div>

        <div className="flex shrink-0 items-center gap-0.5" aria-label={t.panels.toolsLabel}>
          {tools.map((tool) => {
            const isActive = activeTool === tool.id;
            return (
              <button
                key={tool.id}
                type="button"
                data-testid={'floating-tool-' + tool.id}
                title={tool.label + ' · ' + tool.shortcut}
                aria-label={tool.label}
                aria-pressed={isActive}
                onClick={() => runBridgeAction('select tool ' + tool.id, () => bridge.setTool(tool.id))}
                className={'relative flex h-8 w-8 shrink-0 items-center justify-center rounded-full transition-colors ' +
                  focusRing + ' ' +
                  (isActive
                    ? theme.accentBg + ' text-white shadow-md'
                    : theme.textSecondary + ' ' + hoverSurface)}
              >
                {tool.icon}
                <span className="pointer-events-none absolute bottom-0 right-0.5 text-[8px] font-mono opacity-70">
                  {tool.shortcut}
                </span>
              </button>
            );
          })}
        </div>

        <div className={'mx-0.5 h-5 w-px shrink-0 ' + dividerColor} />

        <div className="flex shrink-0 items-center gap-0.5">
          <button
            type="button"
            data-testid="floating-action-undo"
            disabled={!canUndo}
            onClick={() => runBridgeAction('undo', () => bridge.undo())}
            title={t.menus.undo + ' (Ctrl+Z)'}
            aria-label={t.menus.undo}
            className={iconButtonBase}
          >
            <Undo2 className="h-4 w-4" />
          </button>
          <button
            type="button"
            data-testid="floating-action-redo"
            disabled={!canRedo}
            onClick={() => runBridgeAction('redo', () => bridge.redo())}
            title={t.menus.redo + ' (Ctrl+Y)'}
            aria-label={t.menus.redo}
            className={iconButtonBase}
          >
            <Redo2 className="h-4 w-4" />
          </button>
        </div>

        <div className={'mx-0.5 h-5 w-px shrink-0 ' + dividerColor} />

        <button
          type="button"
          data-testid="floating-action-swap-colors"
          onClick={() => runBridgeAction('swap colors', () => bridge.swapPrimarySecondaryColors())}
          title={t.panels.swapColors}
          aria-label={t.panels.swapColors}
          className={'relative flex h-8 w-9 shrink-0 items-center justify-center rounded-full ' +
            theme.textSecondary + ' ' + hoverSurface + ' ' + focusRing}
        >
          <span
            className="absolute left-1.5 top-1.5 h-3.5 w-3.5 rounded-sm border border-black/40 shadow-sm"
            style={{ backgroundColor: colorToCss(snapshot.activeColor) }}
          />
          <span
            className="absolute bottom-1.5 right-1.5 h-3.5 w-3.5 rounded-sm border border-black/40 shadow-sm"
            style={{ backgroundColor: colorToCss(snapshot.secondaryColor) }}
          />
        </button>

        <button
          type="button"
          data-testid="floating-action-symmetry"
          aria-expanded={advancedOpen}
          aria-controls={advancedPanelId}
          aria-pressed={snapshot.symmetryMode !== SymmetryMode.NONE}
          onClick={() => setAdvancedOpen((open) => !open)}
          title={t.menus.symmetry + ': ' + (activeSymmetry ? t.topBar[activeSymmetry.key] : t.topBar.symNone)}
          aria-label={t.menus.symmetry}
          className={'flex h-8 w-8 shrink-0 items-center justify-center rounded-full transition-colors ' +
            focusRing + ' ' +
            (snapshot.symmetryMode !== SymmetryMode.NONE
              ? theme.accentBg + ' text-white'
              : theme.textSecondary + ' ' + hoverSurface)}
        >
          <Crosshair className="h-4 w-4" />
        </button>

        <button
          type="button"
          data-testid="floating-toolbar-more"
          aria-expanded={advancedOpen}
          aria-controls={advancedPanelId}
          onClick={() => setAdvancedOpen((open) => !open)}
          title={advancedOpen ? t.panels.toolbarCollapse : t.panels.toolbarControls}
          aria-label={t.panels.toolbarControls}
          className={'flex h-8 w-8 shrink-0 items-center justify-center rounded-full transition-colors ' +
            focusRing + ' ' +
            (advancedOpen
              ? theme.accentBg + ' text-white'
              : theme.textSecondary + ' ' + hoverSurface)}
        >
          <SlidersHorizontal className="h-4 w-4" />
          <ChevronDown className={'ml-[-5px] mt-[-15px] h-2.5 w-2.5 transition-transform ' +
            (advancedOpen ? 'rotate-180' : '')}
          />
        </button>
      </div>

      {actionFailed && (
        <div
          role="alert"
          aria-live="assertive"
          data-testid="floating-toolbar-action-error"
          title={actionErrorDetail ?? undefined}
          className={'absolute z-50 flex items-center gap-2 rounded-lg border px-3 py-2 text-[11px] shadow-xl ' +
            theme.panelBg + ' ' + theme.borderSolid + ' ' + theme.textPrimary}
          style={{
            left: `calc(50% + ${layout.panelOffsetX}px)`,
            maxWidth: 'min(360px, calc(100vw - 24px))',
            ...(layout.opensAbove
              ? { top: 'calc(100% + 8px)' }
              : { bottom: 'calc(100% + 8px)' }),
          }}
        >
          <span className="min-w-0 flex-1">{t.panels.toolbarActionFailed}</span>
          <button
            type="button"
            aria-label={t.panels.toolbarDismissError}
            onClick={() => setActionFailed(false)}
            className={'flex h-6 w-6 shrink-0 items-center justify-center rounded ' + hoverSurface + ' ' + focusRing}
          >
            <XIcon />
          </button>
        </div>
      )}
    </div>
  );
};

const XIcon: React.FC = () => (
  <span aria-hidden="true" className="inline-flex h-3.5 w-3.5 items-center justify-center text-xs leading-none">
    ×
  </span>
);
