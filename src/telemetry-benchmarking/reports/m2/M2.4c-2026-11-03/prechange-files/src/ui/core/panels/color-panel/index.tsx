/**
 * ARCcC Pillar 2 - UI Core Panel 1 (Top-Left): Studio Color Wheel Panel
 * Aligned with Lumenia V2 (`ui/core/widgets/color_picker/color_wheel.py` & `color_swatch_widgets.py`):
 * 1. Top Hex Header: Centered #RRGGBB input + Copy Hex button + ICC Gamut indicator
 * 2. WheelArea: Outer Hue Ring + inscribed Saturation/Value square with dual-ring markers
 * 3. Bottom Split Section: 5x2 Quick Swatches Grid (Left) | 1px Vertical Divider | OverlappingColorSwitcher + Swap Button (Right)
 * 4. Expandable RGB & HSV CompactSliders with square [-] / [+] step buttons
 */

import React, { useEffect, useRef, useState } from 'react';
import { ArrowLeftRight, AlertTriangle, Check, CheckCircle2, ChevronDown, ChevronRight, Copy } from 'lucide-react';
import {
  ColorEngine,
  EngineBridgeClient,
  StudioStateSnapshot,
} from '../../../infrastructure/bridge-client';
import { FloatingPanelGeometry, FloatingPanelId, StudioThemeTokens } from '../../../utils/theme';
import { TranslationDictionary } from '../../../utils/i18n';
import { FloatingPanelFrame } from '../floating-panel-frame';
import { CompactSlider } from '../compact-slider';

const STUDIO_SWATCHES = [
  '#3B82F6', '#EF4444', '#10B981', '#F59E0B', '#8B5CF6',
  '#FFFFFF', '#9CA3AF', '#4B5563', '#1F2937', '#000000',
];

const WHEEL_SIZE = 152;
const OUTER_RADIUS = 72;
const INNER_RADIUS = 54;
const INSCRIBED_HALF = 36;

interface ColorPanelProps {
  snapshot: StudioStateSnapshot;
  bridge: EngineBridgeClient;
  geometry: FloatingPanelGeometry;
  theme: StudioThemeTokens;
  t: TranslationDictionary;
  wireframeMode: boolean;
  onMovePanel: (id: FloatingPanelId, x: number, y: number) => void;
  onToggleAdvanced: (id: FloatingPanelId) => void;
}

export const ColorPanel: React.FC<ColorPanelProps> = ({
  snapshot,
  bridge,
  geometry,
  theme,
  t,
  wireframeMode,
  onMovePanel,
  onToggleAdvanced,
}) => {
  const wheelCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const dragModeRef = useRef<'ring' | 'sv' | null>(null);

  const { activeColor, secondaryColor, activeHsv, gamutWarning } = snapshot;
  const activeHex = ColorEngine.rgbaToHex(activeColor);
  const secondaryHex = ColorEngine.rgbaToHex(secondaryColor);

  const [hexDraft, setHexDraft] = useState<string>(activeHex);
  const [copiedHex, setCopiedHex] = useState<boolean>(false);
  const [rgbExpanded, setRgbExpanded] = useState<boolean>(false);
  const [hsvExpanded, setHsvExpanded] = useState<boolean>(false);

  useEffect(() => {
    setHexDraft(activeHex);
  }, [activeHex]);

  // Render the outer Hue Ring + inscribed Saturation-Value square + dual-ring markers
  useEffect(() => {
    const canvas = wheelCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const cx = WHEEL_SIZE * 0.5;
    const cy = WHEEL_SIZE * 0.5;
    const imgData = ctx.createImageData(WHEEL_SIZE, WHEEL_SIZE);
    const data = imgData.data;

    const sqX0 = cx - INSCRIBED_HALF;
    const sqY0 = cy - INSCRIBED_HALF;
    const sqSize = INSCRIBED_HALF * 2;

    for (let y = 0; y < WHEEL_SIZE; y++) {
      const dy = y - cy;
      for (let x = 0; x < WHEEL_SIZE; x++) {
        const dx = x - cx;
        const dist = Math.hypot(dx, dy);
        const off = (y * WHEEL_SIZE + x) * 4;

        // 1. Outer Hue Ring (INNER_RADIUS <= dist <= OUTER_RADIUS)
        if (dist >= INNER_RADIUS - 0.5 && dist <= OUTER_RADIUS + 0.5) {
          let angleDeg = (Math.atan2(dy, dx) * 180) / Math.PI;
          if (angleDeg < 0) angleDeg += 360;
          const rgb = ColorEngine.hsvToRgb({ h: Math.round(angleDeg) % 360, s: 100, v: 100 });
          let alpha = 255;
          if (dist < INNER_RADIUS + 0.5) {
            alpha = Math.round(Math.max(0, Math.min(1, dist - (INNER_RADIUS - 0.5))) * 255);
          } else if (dist > OUTER_RADIUS - 0.5) {
            alpha = Math.round(Math.max(0, Math.min(1, OUTER_RADIUS + 0.5 - dist)) * 255);
          }
          data[off] = rgb.r;
          data[off + 1] = rgb.g;
          data[off + 2] = rgb.b;
          data[off + 3] = alpha;
        } else if (
          x >= sqX0 &&
          x <= sqX0 + sqSize &&
          y >= sqY0 &&
          y <= sqY0 + sqSize
        ) {
          // 2. Inscribed SV Square for the current Hue
          const s = Math.max(0, Math.min(100, ((x - sqX0) / sqSize) * 100));
          const v = Math.max(0, Math.min(100, (1 - (y - sqY0) / sqSize) * 100));
          const rgb = ColorEngine.hsvToRgb({ h: activeHsv.h, s, v });
          data[off] = rgb.r;
          data[off + 1] = rgb.g;
          data[off + 2] = rgb.b;
          data[off + 3] = 255;
        }
      }
    }

    ctx.putImageData(imgData, 0, 0);

    // Subtle border around inscribed SV square
    ctx.strokeStyle = 'rgba(0, 0, 0, 0.5)';
    ctx.lineWidth = 1;
    ctx.strokeRect(sqX0 - 0.5, sqY0 - 0.5, sqSize + 1, sqSize + 1);

    // Hue Ring marker
    const hueRad = (activeHsv.h * Math.PI) / 180;
    const midRadius = (OUTER_RADIUS + INNER_RADIUS) * 0.5;
    const hx = cx + Math.cos(hueRad) * midRadius;
    const hy = cy + Math.sin(hueRad) * midRadius;

    ctx.beginPath();
    ctx.arc(hx, hy, 5.5, 0, Math.PI * 2);
    ctx.fillStyle = '#FFFFFF';
    ctx.fill();
    ctx.strokeStyle = '#000000';
    ctx.lineWidth = 2;
    ctx.stroke();

    // SV Square dual-ring marker
    const svX = sqX0 + (activeHsv.s / 100) * sqSize;
    const svY = sqY0 + (1 - activeHsv.v / 100) * sqSize;

    ctx.beginPath();
    ctx.arc(svX, svY, 6, 0, Math.PI * 2);
    ctx.strokeStyle = '#000000';
    ctx.lineWidth = 2;
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(svX, svY, 4, 0, Math.PI * 2);
    ctx.strokeStyle = '#FFFFFF';
    ctx.lineWidth = 2;
    ctx.stroke();
  }, [activeHsv.h, activeHsv.s, activeHsv.v]);

  const handleWheelPointer = (clientX: number, clientY: number, isInitialDown: boolean) => {
    const canvas = wheelCanvasRef.current;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const lx = ((clientX - rect.left) / rect.width) * WHEEL_SIZE;
    const ly = ((clientY - rect.top) / rect.height) * WHEEL_SIZE;
    const cx = WHEEL_SIZE * 0.5;
    const cy = WHEEL_SIZE * 0.5;
    const dx = lx - cx;
    const dy = ly - cy;
    const dist = Math.hypot(dx, dy);

    const sqX0 = cx - INSCRIBED_HALF;
    const sqY0 = cy - INSCRIBED_HALF;
    const sqSize = INSCRIBED_HALF * 2;

    if (isInitialDown) {
      // First priority: check if pointer clicked inside or right on the border of the inscribed SV square
      const insideSquare =
        lx >= sqX0 - 2 &&
        lx <= sqX0 + sqSize + 2 &&
        ly >= sqY0 - 2 &&
        ly <= sqY0 + sqSize + 2;

      if (insideSquare) {
        dragModeRef.current = 'sv';
      } else if (dist >= INNER_RADIUS && dist <= OUTER_RADIUS + 6) {
        dragModeRef.current = 'ring';
      } else if (dist < INNER_RADIUS) {
        dragModeRef.current = 'sv';
      } else {
        dragModeRef.current = 'ring';
      }
    }

    if (dragModeRef.current === 'ring') {
      let angleDeg = (Math.atan2(dy, dx) * 180) / Math.PI;
      if (angleDeg < 0) angleDeg += 360;
      bridge.setColorHsv({
        h: Math.round(angleDeg) % 360,
        s: activeHsv.s,
        v: activeHsv.v,
      });
    } else if (dragModeRef.current === 'sv') {
      const s = Math.max(0, Math.min(100, Math.round(((lx - sqX0) / sqSize) * 100)));
      const v = Math.max(0, Math.min(100, Math.round((1 - (ly - sqY0) / sqSize) * 100)));
      bridge.setColorHsv({
        h: activeHsv.h,
        s,
        v,
      });
    }
  };

  const commitHexDraft = (raw: string) => {
    const normalized = raw.trim().startsWith('#') ? raw.trim() : `#${raw.trim()}`;
    if (/^#[0-9A-Fa-f]{6}$/.test(normalized)) {
      bridge.setColorRgba(ColorEngine.hexToRgba(normalized.toUpperCase(), activeColor.a));
    } else {
      setHexDraft(activeHex);
    }
  };

  const handleCopyHex = () => {
    navigator.clipboard?.writeText(activeHex).catch(() => {});
    setCopiedHex(true);
    setTimeout(() => setCopiedHex(false), 1200);
  };

  return (
    <FloatingPanelFrame
      geometry={geometry}
      theme={theme}
      title={t.panels.colorTitle}
      wireframeMode={wireframeMode}
      onMovePanel={onMovePanel}
      onToggleAdvanced={onToggleAdvanced}
    >
      {/* 1. COLOR WHEEL AREA (Hue Ring + Inscribed SV Square at Top) */}
      <div className="flex flex-col items-center justify-center py-0.5">
        <canvas
          ref={wheelCanvasRef}
          width={WHEEL_SIZE}
          height={WHEEL_SIZE}
          data-testid="studio-color-wheel-canvas"
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            handleWheelPointer(e.clientX, e.clientY, true);
          }}
          onPointerMove={(e) => {
            if (e.buttons === 1 && dragModeRef.current) {
              handleWheelPointer(e.clientX, e.clientY, false);
            }
          }}
          onPointerUp={(e) => {
            dragModeRef.current = null;
            if (e.currentTarget.hasPointerCapture(e.pointerId)) {
              e.currentTarget.releasePointerCapture(e.pointerId);
            }
          }}
          style={{ touchAction: 'none' }}
          className="cursor-crosshair block touch-none"
        />
      </div>

      {/* 2. BOTTOM SPLIT SECTION (5x2 Swatches Grid | VLine | OverlappingColorSwitcher with Rounded Corners) */}
      <div className="flex items-center gap-2.5 pt-0.5">
        {/* Left: 5x2 Swatches Grid (label removed as requested) */}
        <div className="flex-1 min-w-0">
          <div className={`p-1.5 rounded-[6px] border ${theme.borderSolid} grid grid-cols-5 gap-1.5 justify-items-center`}>
            {STUDIO_SWATCHES.map((hex) => (
              <button
                key={hex}
                type="button"
                aria-label={`Swatch ${hex}`}
                onClick={() => bridge.setColorRgba(ColorEngine.hexToRgba(hex, 255))}
                style={{ backgroundColor: hex }}
                className={`w-[18px] h-[18px] rounded-[5px] border transition-transform hover:scale-105 ${
                  activeHex === hex ? 'border-white ring-1 ring-amber-400' : theme.borderSolid
                }`}
              />
            ))}
          </div>
        </div>

        {/* Vertical Separator Line */}
        <div className={`w-[1px] h-14 ${theme.surfaceSubtle} border-l ${theme.borderSolid} shrink-0`} />

        {/* Right: OverlappingColorSwitcher with Rounded Corners */}
        <div className="relative w-[64px] h-[64px] shrink-0 select-none">
          {/* Swap Colors Button at Top-Right */}
          <button
            type="button"
            onClick={() => bridge.swapPrimarySecondaryColors()}
            title={t.panels.swapColors}
            aria-label={t.panels.swapColors}
            className={`absolute top-0 right-0 z-20 w-[18px] h-[18px] flex items-center justify-center rounded-[4px] border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary}`}
          >
            <ArrowLeftRight className="w-2.5 h-2.5" />
          </button>

          {/* Secondary Color Swatch (34x34 with rounded corners) */}
          <button
            type="button"
            onClick={() => bridge.swapPrimarySecondaryColors()}
            title={`${t.panels.secondaryColor} (${secondaryHex}) · Clique para alternar`}
            aria-label={t.panels.secondaryColor}
            style={{ backgroundColor: secondaryHex }}
            className="absolute bottom-1 right-1 z-0 w-[34px] h-[34px] rounded-[6px] border border-black/60 shadow-sm cursor-pointer overflow-hidden"
          >
            <span className="block w-full h-full rounded-[5px] border border-white/30 pointer-events-none" />
          </button>

          {/* Primary Color Swatch (34x34 with rounded corners) */}
          <div
            title={`${t.panels.primaryColor} (${activeHex})`}
            style={{ backgroundColor: activeHex }}
            className="absolute top-2.5 left-1 z-10 w-[34px] h-[34px] rounded-[6px] border border-black/60 shadow-md overflow-hidden"
          >
            <span className="block w-full h-full rounded-[5px] border border-white/40 pointer-events-none" />
          </div>
        </div>
      </div>

      {/* 3. HEX WIDGET (Positioned right before the collapsible RGB & HSV sections) */}
      <div className="flex items-center justify-center gap-1.5 py-1">
        <input
          type="text"
          aria-label="Hex Color"
          value={hexDraft}
          maxLength={7}
          onChange={(e) => {
            const val = e.target.value;
            setHexDraft(val);
            const normalized = val.trim().startsWith('#') ? val.trim() : `#${val.trim()}`;
            if (/^#[0-9A-Fa-f]{6}$/.test(normalized)) {
              bridge.setColorRgba(ColorEngine.hexToRgba(normalized.toUpperCase(), activeColor.a));
            }
          }}
          onBlur={() => commitHexDraft(hexDraft)}
          onKeyDown={(e) => {
            if (e.key === 'Enter') {
              commitHexDraft(hexDraft);
            }
          }}
          className={`w-24 h-[22px] px-2 text-[11px] font-mono rounded-[4px] ${theme.surfaceSubtle} ${theme.textPrimary} border ${theme.borderSolid} text-center focus:outline-none focus:border-amber-400`}
        />
        <button
          type="button"
          onClick={handleCopyHex}
          title="Copiar Hex"
          aria-label="Copiar Hex"
          className={`w-[22px] h-[22px] flex items-center justify-center rounded-[4px] border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary} transition-colors`}
        >
          {copiedHex ? (
            <Check className="w-3 h-3 text-emerald-400" />
          ) : (
            <Copy className="w-3 h-3" />
          )}
        </button>
        <span
          title={gamutWarning ? t.panels.gamutWarning : t.panels.gamutSafe}
          className="ml-0.5 flex items-center"
        >
          {gamutWarning ? (
            <AlertTriangle className="w-3.5 h-3.5 text-amber-500" />
          ) : (
            <CheckCircle2 className="w-3.5 h-3.5 text-emerald-500" />
          )}
        </span>
      </div>

      {/* 4. COLLAPSIBLE SECTIONS: RGB & HSV with Channel-Colored Sliders */}
      <div className={`pt-1 border-t ${theme.borderSolid} space-y-1`}>
        {/* Collapsible RGB Section */}
        <div className="rounded-[4px] border border-zinc-800/80 overflow-hidden">
          <button
            type="button"
            onClick={() => setRgbExpanded((v) => !v)}
            className={`w-full h-6 px-2 flex items-center justify-between text-[10px] font-bold uppercase tracking-wider ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary} transition-colors`}
          >
            <div className="flex items-center gap-1.5">
              {rgbExpanded ? <ChevronDown className="w-3 h-3" /> : <ChevronRight className="w-3 h-3" />}
              <span>RGB</span>
            </div>
            <span className="font-mono text-[9px] opacity-75 lowercase tracking-normal">
              {activeColor.r}, {activeColor.g}, {activeColor.b}
            </span>
          </button>

          {rgbExpanded && (
            <div className="p-1.5 space-y-1.5 bg-black/15">
              <CompactSlider
                prefix="R:"
                value={activeColor.r}
                min={0}
                max={255}
                ariaLabel="Canal Vermelho (R)"
                theme={theme}
                fillColor="#EF4444"
                trackGradient={`linear-gradient(to right, rgb(0, ${activeColor.g}, ${activeColor.b}), rgb(255, ${activeColor.g}, ${activeColor.b}))`}
                onChange={(r) => bridge.setColorRgba({ ...activeColor, r })}
              />
              <CompactSlider
                prefix="G:"
                value={activeColor.g}
                min={0}
                max={255}
                ariaLabel="Canal Verde (G)"
                theme={theme}
                fillColor="#10B981"
                trackGradient={`linear-gradient(to right, rgb(${activeColor.r}, 0, ${activeColor.b}), rgb(${activeColor.r}, 255, ${activeColor.b}))`}
                onChange={(g) => bridge.setColorRgba({ ...activeColor, g })}
              />
              <CompactSlider
                prefix="B:"
                value={activeColor.b}
                min={0}
                max={255}
                ariaLabel="Canal Azul (B)"
                theme={theme}
                fillColor="#3B82F6"
                trackGradient={`linear-gradient(to right, rgb(${activeColor.r}, ${activeColor.g}, 0), rgb(${activeColor.r}, ${activeColor.g}, 255))`}
                onChange={(b) => bridge.setColorRgba({ ...activeColor, b })}
              />
            </div>
          )}
        </div>

        {/* Collapsible HSV Section */}
        <div className="rounded-[4px] border border-zinc-800/80 overflow-hidden">
          <button
            type="button"
            onClick={() => setHsvExpanded((v) => !v)}
            className={`w-full h-6 px-2 flex items-center justify-between text-[10px] font-bold uppercase tracking-wider ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary} transition-colors`}
          >
            <div className="flex items-center gap-1.5">
              {hsvExpanded ? <ChevronDown className="w-3 h-3" /> : <ChevronRight className="w-3 h-3" />}
              <span>HSV</span>
            </div>
            <span className="font-mono text-[9px] opacity-75 tracking-normal">
              {activeHsv.h}°, {activeHsv.s}%, {activeHsv.v}%
            </span>
          </button>

          {hsvExpanded && (
            <div className="p-1.5 space-y-1.5 bg-black/15">
              <CompactSlider
                prefix="H:"
                value={activeHsv.h}
                min={0}
                max={359}
                unit="°"
                ariaLabel="Matiz (Hue)"
                theme={theme}
                trackGradient="linear-gradient(to right, #ff0000 0%, #ffff00 17%, #00ff00 33%, #00ffff 50%, #0000ff 67%, #ff00ff 83%, #ff0000 100%)"
                onChange={(h) => bridge.setColorHsv({ ...activeHsv, h })}
              />
              <CompactSlider
                prefix="S:"
                value={activeHsv.s}
                min={0}
                max={100}
                unit="%"
                ariaLabel="Saturação (Saturation)"
                theme={theme}
                fillColor="#A855F7"
                trackGradient={`linear-gradient(to right, hsl(${activeHsv.h}, 0%, ${Math.max(20, activeHsv.v * 0.5)}%), hsl(${activeHsv.h}, 100%, ${Math.max(20, activeHsv.v * 0.5)}%))`}
                onChange={(s) => bridge.setColorHsv({ ...activeHsv, s })}
              />
              <CompactSlider
                prefix="V:"
                value={activeHsv.v}
                min={0}
                max={100}
                unit="%"
                ariaLabel="Brilho/Valor (Value)"
                theme={theme}
                fillColor="#F59E0B"
                trackGradient={`linear-gradient(to right, #000000, hsl(${activeHsv.h}, ${activeHsv.s}%, 50%))`}
                onChange={(v) => bridge.setColorHsv({ ...activeHsv, v })}
              />
            </div>
          )}
        </div>
      </div>
    </FloatingPanelFrame>
  );
};
