import React, { createContext, useContext, useRef } from 'react';
import { SlidersHorizontal, Move } from 'lucide-react';
import { FloatingPanelGeometry, FloatingPanelId, StudioThemeTokens } from '../../../utils/theme';

export const DockEmbeddedContext = createContext<boolean>(false);

interface FloatingPanelFrameProps {
  geometry: FloatingPanelGeometry;
  theme: StudioThemeTokens;
  title: string;
  advancedLabel?: string;
  wireframeMode: boolean;
  onMovePanel: (id: FloatingPanelId, x: number, y: number) => void;
  onToggleAdvanced?: (id: FloatingPanelId) => void;
  children: React.ReactNode;
}

export const FloatingPanelFrame: React.FC<FloatingPanelFrameProps> = ({
  geometry,
  theme,
  title,
  advancedLabel,
  wireframeMode,
  onMovePanel,
  onToggleAdvanced,
  children,
}) => {
  const isEmbeddedInDock = useContext(DockEmbeddedContext);
  const dragOffset = useRef<{ dx: number; dy: number } | null>(null);

  if (isEmbeddedInDock) {
    return <div className="space-y-2.5">{children}</div>;
  }

  if (!geometry.visible) {
    return null;
  }

  const handleHeaderPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest('button')) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    dragOffset.current = {
      dx: e.clientX - geometry.x,
      dy: e.clientY - geometry.y,
    };
  };

  const handleHeaderPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragOffset.current) return;
    const nextX = Math.max(4, Math.min(window.innerWidth - geometry.width - 4, e.clientX - dragOffset.current.dx));
    const nextY = Math.max(44, Math.min(window.innerHeight - 60, e.clientY - dragOffset.current.dy));
    onMovePanel(geometry.id, Math.round(nextX), Math.round(nextY));
  };

  const handleHeaderPointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragOffset.current) return;
    dragOffset.current = null;
    e.currentTarget.releasePointerCapture(e.pointerId);
  };

  return (
    <section
      aria-label={title}
      data-testid={`floating-panel-${geometry.id}`}
      style={{
        left: `${geometry.x}px`,
        top: `${geometry.y}px`,
        width: `${geometry.width}px`,
        maxHeight: `${geometry.advancedOpen ? Math.min(540, geometry.height + 160) : geometry.height}px`,
      }}
      className={`fixed ${geometry.advancedOpen ? 'z-30' : 'z-20'} flex flex-col ${theme.panelBg} border ${
        wireframeMode ? 'border-amber-400 ring-1 ring-amber-400/50' : theme.borderSolid
      } shadow-none select-none overflow-hidden`}
    >
      {/* Wireframe Jurisdiction Overlay when Dev Mode Wireframe is enabled */}
      {wireframeMode && (
        <div className="bg-amber-400/15 border-b border-amber-400/40 px-2 py-0.5 text-[10px] font-mono text-amber-300 flex items-center justify-between">
          <span>{geometry.arcccJurisdiction}</span>
          <span>
            {geometry.x},{geometry.y} · {geometry.width}×{geometry.height}
          </span>
        </div>
      )}

      {/* Flat Industrial Panel Header (No border gradients) */}
      <div
        onPointerDown={handleHeaderPointerDown}
        onPointerMove={handleHeaderPointerMove}
        onPointerUp={handleHeaderPointerUp}
        className={`flex items-center justify-between px-2.5 py-1.5 border-b ${theme.borderSolid} ${theme.panelHeaderBg} cursor-move shrink-0`}
      >
        <div className="flex items-center gap-1.5 min-w-0">
          <Move className={`w-3 h-3 ${theme.textMuted} shrink-0`} />
          <h2 className={`text-xs font-semibold tracking-tight ${theme.textPrimary} truncate`}>
            {title}
          </h2>
        </div>

        {advancedLabel && onToggleAdvanced && (
          <button
            type="button"
            onClick={() => onToggleAdvanced(geometry.id)}
            aria-expanded={geometry.advancedOpen}
            className={`flex items-center gap-1 px-2 py-0.5 text-[11px] font-medium border transition-colors whitespace-nowrap shrink-0 ${
              geometry.advancedOpen
                ? `${theme.accentBg} text-white border-transparent`
                : `${theme.surfaceSubtle} ${theme.textSecondary} ${theme.borderSolid} hover:${theme.textPrimary}`
            }`}
          >
            <SlidersHorizontal className="w-3 h-3" />
            <span>{advancedLabel}</span>
          </button>
        )}
      </div>

      {/* Scrollable Panel Body */}
      <div className="flex-1 overflow-y-auto p-2.5 space-y-2.5">{children}</div>
    </section>
  );
};
