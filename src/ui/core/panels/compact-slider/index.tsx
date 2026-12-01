/**
 * ARCcC Pillar 2 - UI Core Widget: CompactSlider & LayersOpacitySlider
 * Ported from Lumenia V2 (`ui/core/widgets/compact_slider.py` & `ui/plugins/panels/layers_plugin/header.py`):
 * - Proportional accent-filled bar with centered bold `Prefix ValueUnit` text
 * - Horizontal pointer drag to scrub value smoothly
 * - Square `[-]` and `[+]` step buttons (`20×20px`) on left and right for 1-step precision
 */

import React, { useRef } from 'react';
import { Minus, Plus } from 'lucide-react';
import { StudioThemeTokens } from '../../../utils/theme';

interface CompactSliderProps {
  readonly prefix: string;
  readonly value: number;
  readonly min: number;
  readonly max: number;
  readonly step?: number;
  readonly unit?: string;
  readonly displayValue?: string;
  readonly ariaLabel: string;
  readonly testId?: string;
  readonly showStepButtons?: boolean;
  readonly heightClass?: string;
  readonly trackGradient?: string;
  readonly fillColor?: string;
  readonly theme: StudioThemeTokens;
  readonly onChange: (nextValue: number) => void;
  readonly onChangeComplete?: (nextValue: number) => void;
}

export const CompactSlider: React.FC<CompactSliderProps> = ({
  prefix,
  value,
  min,
  max,
  step = 1,
  unit = '',
  displayValue,
  ariaLabel,
  testId,
  showStepButtons = true,
  heightClass = 'h-[22px]',
  trackGradient,
  fillColor,
  theme,
  onChange,
  onChangeComplete,
}) => {
  const trackRef = useRef<HTMLDivElement | null>(null);
  const dragStartRef = useRef<{ startX: number; startVal: number } | null>(null);
  const lastValueRef = useRef(value);
  const hasKeyboardChangeRef = useRef(false);

  const clamp = (val: number) => {
    const clamped = Math.max(min, Math.min(max, val));
    if (step >= 1) return Math.round(clamped);
    const inv = Math.round(1 / step);
    return Math.round(clamped * inv) / inv;
  };

  const fraction = Math.max(0, Math.min(1, (value - min) / Math.max(1e-6, max - min)));
  const formattedText =
    displayValue !== undefined
      ? `${prefix} ${displayValue}`.trim()
      : `${prefix} ${value}${unit}`.trim();

  const handleTrackPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    dragStartRef.current = {
      startX: e.clientX,
      startVal: value,
    };
    const rect = e.currentTarget.getBoundingClientRect();
    if (rect.width > 0) {
      const rel = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
      const nextValue = clamp(min + rel * (max - min));
      lastValueRef.current = nextValue;
      onChange(nextValue);
    }
  };

  const handleTrackPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragStartRef.current || e.buttons !== 1) return;
    const rect = e.currentTarget.getBoundingClientRect();
    if (rect.width <= 0) return;
    const rel = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    const nextValue = clamp(min + rel * (max - min));
    lastValueRef.current = nextValue;
    onChange(nextValue);
  };

  const finishPointerGesture = () => {
    if (!dragStartRef.current) return;
    dragStartRef.current = null;
    onChangeComplete?.(lastValueRef.current);
  };

  const handleTrackPointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    finishPointerGesture();
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };

  const commitKeyboardChange = () => {
    if (!hasKeyboardChangeRef.current) return;
    hasKeyboardChangeRef.current = false;
    onChangeComplete?.(lastValueRef.current);
  };

  const applyStep = (nextValue: number) => {
    const normalized = clamp(nextValue);
    lastValueRef.current = normalized;
    onChange(normalized);
    onChangeComplete?.(normalized);
  };

  return (
    <div
      data-testid={testId}
      className={`flex items-center gap-[3px] w-full ${heightClass} select-none`}
    >
      {showStepButtons && (
        <button
          type="button"
          aria-label={`Diminuir ${ariaLabel}`}
          onClick={() => applyStep(value - step)}
          className={`w-5 h-full shrink-0 flex items-center justify-center rounded-[3px] border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textPrimary} hover:border-amber-400 active:bg-amber-500/30 transition-colors`}
        >
          <Minus className="w-2.5 h-2.5" />
        </button>
      )}

      {/* Proportional Fill Core Track + Accessible Range Input for Keyboard/Screen Readers */}
      <div
        ref={trackRef}
        onPointerDown={handleTrackPointerDown}
        onPointerMove={handleTrackPointerMove}
        onPointerUp={handleTrackPointerUp}
        onPointerCancel={handleTrackPointerUp}
        onLostPointerCapture={finishPointerGesture}
        style={{
          ...(trackGradient ? { background: trackGradient } : {}),
          touchAction: 'none',
        }}
        className={`relative flex-1 h-full rounded-[3px] border ${theme.borderSolid} ${
          trackGradient ? '' : theme.surfaceSubtle
        } overflow-hidden cursor-ew-resize flex items-center justify-center touch-none`}
      >
        <div
          style={{
            width: `${Math.round(fraction * 100)}%`,
            backgroundColor: fillColor ?? undefined,
          }}
          className={`absolute inset-y-0 left-0 ${
            fillColor || trackGradient ? '' : theme.accentBg
          } opacity-50 pointer-events-none transition-[width] duration-75`}
        />
        {/* Subtle scrubber tick indicator line at fraction position */}
        <div
          style={{ left: `${Math.round(fraction * 100)}%` }}
          className="absolute inset-y-0 w-[2px] bg-white/80 pointer-events-none -ml-[1px] shadow-sm"
        />
        <span
          className={`relative z-10 text-[11px] font-bold font-mono tabular-nums tracking-tight text-white drop-shadow-[0_1px_2px_rgba(0,0,0,0.85)] pointer-events-none truncate px-1.5`}
        >
          {formattedText}
        </span>
        <input
          type="range"
          aria-label={ariaLabel}
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={(e) => {
            const nextValue = clamp(Number(e.target.value));
            lastValueRef.current = nextValue;
            hasKeyboardChangeRef.current = true;
            onChange(nextValue);
          }}
          onKeyUp={commitKeyboardChange}
          onBlur={commitKeyboardChange}
          className="sr-only"
        />
      </div>

      {showStepButtons && (
        <button
          type="button"
          aria-label={`Aumentar ${ariaLabel}`}
          onClick={() => applyStep(value + step)}
          className={`w-5 h-full shrink-0 flex items-center justify-center rounded-[3px] border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textPrimary} hover:border-amber-400 active:bg-amber-500/30 transition-colors`}
        >
          <Plus className="w-2.5 h-2.5" />
        </button>
      )}
    </div>
  );
};
