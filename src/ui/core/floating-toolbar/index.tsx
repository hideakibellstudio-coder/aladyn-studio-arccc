/**
 * ARCcC Pillar 2 - UI Core: Floating Canvas Viewport Toolbar (Lumenia V2)
 * Ported from `ui/plugins/system/workspace_core/workspace/floating_toolbar.py`:
 * - Sleek floating capsule widget positioned over the canvas viewport
 * - Dynamic positioning respecting the open/pinned sidebars and drawers
 * - Quick access to:
 *   - Tools: Pincel (B), Borracha (E), Preenchimento (G), Conta-Gotas (I), Seleção (M), Mão/Pan (H)
 *   - Actions: Desfazer (Ctrl+Z), Refazer (Ctrl+Y), Espelhar Horizontal (Flip H), Enquadrar Vista (Fit), Simetria
 *   - Draggable grip handle with auto-centering
 */

import React, { useRef, useState } from 'react';
import {
  ArrowLeftRight,
  Brush,
  Compass,
  Eraser,
  GripHorizontal,
  Hand,
  Maximize2,
  PaintBucket,
  Pipette,
  Redo2,
  SquareDashedMousePointer,
  Undo2,
} from 'lucide-react';
import {
  ActiveToolId,
  EngineBridgeClient,
  StudioStateSnapshot,
  ViewportTransform,
} from '../../infrastructure/bridge-client';
import { TranslationDictionary } from '../../utils/i18n';
import { StudioThemeTokens } from '../../utils/theme';

interface CanvasFloatingToolbarProps {
  readonly snapshot: StudioStateSnapshot;
  readonly bridge: EngineBridgeClient;
  readonly viewport: ViewportTransform;
  readonly leftOffset: number;
  readonly rightOffset: number;
  readonly theme: StudioThemeTokens;
  readonly t: TranslationDictionary;
  readonly onResetViewport: () => void;
  readonly onToggleFlipHorizontal: () => void;
}

export const CanvasFloatingToolbar: React.FC<CanvasFloatingToolbarProps> = ({
  snapshot,
  bridge,
  leftOffset,
  rightOffset,
  theme,
  t,
  onResetViewport,
  onToggleFlipHorizontal,
}) => {
  const { activeTool, canUndo, canRedo } = snapshot;
  const [customOffset, setCustomOffset] = useState<{ x: number; y: number } | null>(null);
  const dragStartRef = useRef<{ startX: number; startY: number; initX: number; initY: number } | null>(null);

  const tools: { id: ActiveToolId; label: string; icon: React.ReactNode }[] = [
    { id: 'brush', label: t.panels.toolBrush, icon: <Brush className="w-3.5 h-3.5" /> },
    { id: 'eraser', label: t.panels.toolEraser, icon: <Eraser className="w-3.5 h-3.5" /> },
    { id: 'fill', label: t.panels.toolFill, icon: <PaintBucket className="w-3.5 h-3.5" /> },
    { id: 'eyedropper', label: t.panels.toolEyedropper, icon: <Pipette className="w-3.5 h-3.5" /> },
    { id: 'selection', label: t.panels.toolSelection, icon: <SquareDashedMousePointer className="w-3.5 h-3.5" /> },
    { id: 'pan', label: t.panels.toolPan, icon: <Hand className="w-3.5 h-3.5" /> },
  ];

  // Default placement: Centered in available unobstructed viewport space, anchored 14px above bottom status bar
  const defaultLeft = leftOffset + Math.max(10, (window.innerWidth - leftOffset - rightOffset) / 2);
  const defaultBottom = 42; // Above status bar (28px + 14px gap)

  const currentX = customOffset ? customOffset.x : defaultLeft;
  const currentY = customOffset ? customOffset.y : defaultBottom;

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    dragStartRef.current = {
      startX: e.clientX,
      startY: e.clientY,
      initX: currentX,
      initY: currentY,
    };
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragStartRef.current || e.buttons !== 1) return;
    const dx = e.clientX - dragStartRef.current.startX;
    const dy = dragStartRef.current.startY - e.clientY; // Inverted for bottom anchor
    setCustomOffset({
      x: Math.max(leftOffset + 80, Math.min(window.innerWidth - rightOffset - 80, dragStartRef.current.initX + dx)),
      y: Math.max(34, Math.min(window.innerHeight - 80, dragStartRef.current.initY + dy)),
    });
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    dragStartRef.current = null;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };

  return (
    <div
      data-testid="canvas-floating-toolbar"
      style={{
        position: 'fixed',
        left: Math.round(currentX),
        bottom: Math.round(currentY),
        transform: 'translateX(-50%)',
      }}
      className="z-20 pointer-events-auto select-none"
    >
      <div
        className={`h-[42px] px-2 rounded-[21px] ${theme.panelBg} border ${theme.borderSolid} shadow-2xl flex items-center gap-1.5`}
      >
        {/* Drag Grip Handle */}
        <div
          data-testid="floating-toolbar-grip"
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={handlePointerUp}
          title="Arraste para mover a barra flutuante"
          className="cursor-move p-1 text-zinc-500 hover:text-zinc-300 transition-colors flex items-center justify-center shrink-0"
        >
          <GripHorizontal className="w-3.5 h-3.5" />
        </div>

        {/* Quick Tools Strip */}
        <div className="flex items-center gap-1">
          {tools.map((tool) => {
            const isActive = activeTool === tool.id;
            return (
              <button
                key={tool.id}
                type="button"
                data-testid={`floating-tool-${tool.id}`}
                title={tool.label}
                aria-label={tool.label}
                onClick={() => bridge.setTool(tool.id)}
                className={`w-[30px] h-[30px] rounded-full flex items-center justify-center transition-colors ${
                  isActive
                    ? 'bg-amber-500 text-zinc-950 font-bold shadow-md'
                    : `${theme.textSecondary} hover:${theme.surfaceSubtle} hover:${theme.textPrimary}`
                }`}
              >
                {tool.icon}
              </button>
            );
          })}
        </div>

        {/* Separator */}
        <div className={`w-[1px] h-5 ${theme.surfaceSubtle} border-l ${theme.borderSolid} mx-0.5`} />

        {/* Quick Actions Strip */}
        <div className="flex items-center gap-1">
          {/* Undo */}
          <button
            type="button"
            data-testid="floating-action-undo"
            disabled={!canUndo}
            onClick={() => bridge.undo()}
            title={`${t.menus.undo} (Ctrl+Z)`}
            aria-label={t.menus.undo}
            className={`w-[28px] h-[28px] rounded-full flex items-center justify-center transition-colors disabled:opacity-30 ${theme.textSecondary} hover:${theme.surfaceSubtle} hover:${theme.textPrimary}`}
          >
            <Undo2 className="w-3.5 h-3.5" />
          </button>

          {/* Redo */}
          <button
            type="button"
            data-testid="floating-action-redo"
            disabled={!canRedo}
            onClick={() => bridge.redo()}
            title={`${t.menus.redo} (Ctrl+Y)`}
            aria-label={t.menus.redo}
            className={`w-[28px] h-[28px] rounded-full flex items-center justify-center transition-colors disabled:opacity-30 ${theme.textSecondary} hover:${theme.surfaceSubtle} hover:${theme.textPrimary}`}
          >
            <Redo2 className="w-3.5 h-3.5" />
          </button>

          {/* Flip Horizontal */}
          <button
            type="button"
            data-testid="floating-action-fliph"
            onClick={onToggleFlipHorizontal}
            title={t.menus.flipViewHorizontal}
            aria-label={t.menus.flipViewHorizontal}
            className={`w-[28px] h-[28px] rounded-full flex items-center justify-center transition-colors ${theme.textSecondary} hover:${theme.surfaceSubtle} hover:${theme.textPrimary}`}
          >
            <ArrowLeftRight className="w-3.5 h-3.5" />
          </button>

          {/* Fit / Reset View (100%) */}
          <button
            type="button"
            data-testid="floating-action-reset-view"
            onClick={onResetViewport}
            title={t.menus.resetView100}
            aria-label={t.menus.resetView100}
            className={`w-[28px] h-[28px] rounded-full flex items-center justify-center transition-colors ${theme.textSecondary} hover:${theme.surfaceSubtle} hover:${theme.textPrimary}`}
          >
            <Maximize2 className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    </div>
  );
};
