/**
 * ARCcC Pillar 2 - UI Core Panel 2 (Bottom-Left): Brush & Tools Panel
 * Aligned with Lumenia V2 (`ui/plugins/panels/brush_plugin/panel.py`):
 * - Left Column (`ToolSelectionColumn`, 34px): Vertical strip of 28x28px tool icon buttons
 * - Vertical 1px Divider
 * - Right Column:
 *   1. Row 1: `BrushDropdown` (Preset Selector) + `btn_adv` (26x26px Gear button for Advanced Brush Studio)
 *   2. Row 2: Live `StrokePreview` canvas (48px tall sinusoidal S-curve preview over checkerboard)
 *   3. Row 3: `QuickSlidersSection` (`PARÂMETROS RÁPIDOS`) using `CompactSlider` (`[-] [Tam: 24px] [+]`)
 *   4. Curated Brush Presets Grid & Expandable Advanced Brush Studio (`CompactSlider` dynamics)
 */

import React, { useEffect, useRef, useState } from 'react';
import {
  Brush,
  ChevronDown,
  Eraser,
  Hand,
  PaintBucket,
  Pipette,
  Settings,
  SquareDashedMousePointer,
} from 'lucide-react';
import {
  ActiveToolId,
  EngineBridgeClient,
  StudioStateSnapshot,
} from '../../../infrastructure/bridge-client';
import { FloatingPanelGeometry, FloatingPanelId, StudioThemeTokens } from '../../../utils/theme';
import { TranslationDictionary } from '../../../utils/i18n';
import { FloatingPanelFrame } from '../floating-panel-frame';
import { CompactSlider } from '../compact-slider';

interface BrushPanelProps {
  snapshot: StudioStateSnapshot;
  bridge: EngineBridgeClient;
  geometry: FloatingPanelGeometry;
  theme: StudioThemeTokens;
  t: TranslationDictionary;
  wireframeMode: boolean;
  onMovePanel: (id: FloatingPanelId, x: number, y: number) => void;
  onToggleAdvanced: (id: FloatingPanelId) => void;
  onOpenBrushStudio?: () => void;
}

export const BrushPanel: React.FC<BrushPanelProps> = ({
  snapshot,
  bridge,
  geometry,
  theme,
  t,
  wireframeMode,
  onMovePanel,
  onToggleAdvanced,
  onOpenBrushStudio,
}) => {
  const { activeTool, activePreset, presets, textures, activeColor } = snapshot;
  const [presetPopupOpen, setPresetPopupOpen] = useState<boolean>(false);
  const strokePreviewCanvasRef = useRef<HTMLCanvasElement | null>(null);

  const tools: { id: ActiveToolId; label: string; icon: React.ReactNode }[] = [
    { id: 'brush', label: t.panels.toolBrush, icon: <Brush className="w-3.5 h-3.5" /> },
    { id: 'eraser', label: t.panels.toolEraser, icon: <Eraser className="w-3.5 h-3.5" /> },
    { id: 'fill', label: t.panels.toolFill, icon: <PaintBucket className="w-3.5 h-3.5" /> },
    { id: 'eyedropper', label: t.panels.toolEyedropper, icon: <Pipette className="w-3.5 h-3.5" /> },
    { id: 'selection', label: t.panels.toolSelection, icon: <SquareDashedMousePointer className="w-3.5 h-3.5" /> },
    { id: 'pan', label: t.panels.toolPan, icon: <Hand className="w-3.5 h-3.5" /> },
  ];

  // Render live sinusoidal S-curve StrokePreview (ported from Lumenia V2 `stroke_preview.py`)
  useEffect(() => {
    const canvas = strokePreviewCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;

    // 1. Checkerboard background
    ctx.fillStyle = '#FFFFFF';
    ctx.fillRect(0, 0, w, h);
    ctx.fillStyle = '#E1E1E1';
    const sq = 8;
    for (let y = 0; y < h; y += sq) {
      for (let x = 0; x < w; x += sq) {
        if ((Math.floor(x / sq) + Math.floor(y / sq)) % 2 === 1) {
          ctx.fillRect(x, y, sq, sq);
        }
      }
    }

    // 2. Sinusoidal S-curve dab stamping
    const margin = 12;
    const amp = h * 0.5 - margin;
    const usableW = Math.max(1, w - margin * 2);
    const previewSize = Math.min(34, Math.max(3, activePreset.sizePx * 0.55));
    const stepPx = Math.max(1.2, previewSize * Math.max(0.05, activePreset.spacingRatio));
    const rCol = activeTool === 'eraser' ? 255 : activeColor.r;
    const gCol = activeTool === 'eraser' ? 255 : activeColor.g;
    const bCol = activeTool === 'eraser' ? 255 : activeColor.b;

    for (let xPos = margin; xPos <= w - margin; xPos += stepPx) {
      const tNorm = (xPos - margin) / usableW;
      const yPos = h * 0.5 + Math.sin(tNorm * Math.PI * 2) * amp * 0.65;
      const pressureSim = activePreset.pressureSize
        ? 0.25 + 0.75 * Math.sin(tNorm * Math.PI)
        : 0.85;
      const radius = Math.max(0.8, (previewSize * pressureSim) * 0.5);
      const alphaBase =
        activePreset.opacity *
        activePreset.flow *
        (activePreset.pressureOpacity ? 0.35 + 0.65 * Math.sin(tNorm * Math.PI) : 1.0);
      const stop = Math.max(0.05, Math.min(0.98, activePreset.hardness));

      const grad = ctx.createRadialGradient(xPos, yPos, 0, xPos, yPos, radius);
      grad.addColorStop(0, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase})`);
      grad.addColorStop(stop, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase * 0.85})`);
      grad.addColorStop(1, `rgba(${rCol}, ${gCol}, ${bCol}, 0)`);

      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.arc(xPos, yPos, radius, 0, Math.PI * 2);
      ctx.fill();
    }
  }, [
    activePreset.sizePx,
    activePreset.opacity,
    activePreset.flow,
    activePreset.hardness,
    activePreset.spacingRatio,
    activePreset.pressureSize,
    activePreset.pressureOpacity,
    activeColor.r,
    activeColor.g,
    activeColor.b,
    activeTool,
  ]);

  return (
    <FloatingPanelFrame
      geometry={geometry}
      theme={theme}
      title={t.panels.brushTitle}
      wireframeMode={wireframeMode}
      onMovePanel={onMovePanel}
      onToggleAdvanced={onToggleAdvanced}
    >
      {/* 2-Column Split Layout: ToolSelectionColumn (42px) | 1px VLine | Brush Properties Column */}
      <div className="flex items-stretch gap-2.5">
        {/* Left: ToolSelectionColumn (42px wide vertical strip with comfortable breathing room) */}
        <div
          data-testid="tool-selection-column"
          className={`w-[42px] shrink-0 py-2 px-1.5 rounded-[8px] bg-black/25 border ${theme.borderSolid} flex flex-col items-center gap-1.5`}
        >
          {tools.map((tool) => {
            const isActive = activeTool === tool.id;
            return (
              <button
                key={tool.id}
                type="button"
                title={tool.label}
                aria-label={tool.label}
                onClick={() => bridge.setTool(tool.id)}
                className={`w-[28px] h-[28px] rounded-[6px] flex items-center justify-center border transition-colors ${
                  isActive
                    ? `${theme.accentBg} text-white border-transparent shadow-sm`
                    : `border-transparent ${theme.textSecondary} hover:${theme.surfaceSubtle} hover:${theme.textPrimary}`
                }`}
              >
                {tool.icon}
              </button>
            );
          })}
        </div>

        {/* Vertical Divider */}
        <div className={`w-[1px] ${theme.surfaceSubtle} border-l ${theme.borderSolid} shrink-0`} />

        {/* Right: BrushDropdown + Gear Button + StrokePreview + QuickSlidersSection */}
        <div className="flex-1 min-w-0 flex flex-col gap-2">
          {/* Row 1: BrushDropdown + Advanced Gear Button (26x26px) */}
          <div className="relative flex items-center gap-1">
            <button
              type="button"
              data-testid="brush-preset-dropdown-btn"
              onClick={() => setPresetPopupOpen((v) => !v)}
              title={`${t.panels.presetsLabel}: ${activePreset.defaultName}`}
              className={`flex-1 h-[26px] px-2 rounded-[4px] border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textPrimary} hover:border-amber-400 text-[11px] font-bold flex items-center justify-between min-w-0 transition-colors`}
            >
              <span className="truncate">{activePreset.defaultName}</span>
              <ChevronDown className="w-3 h-3 opacity-80 shrink-0 ml-1" />
            </button>

            <button
              type="button"
              data-testid="brush-advanced-gear-btn"
              onClick={() => (onOpenBrushStudio ? onOpenBrushStudio() : onToggleAdvanced('brush'))}
              title="Estúdio de Pincel (Opções Avançadas)"
              aria-label="Estúdio de Pincel"
              className={`w-[26px] h-[26px] shrink-0 rounded-[4px] flex items-center justify-center border transition-colors ${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary} hover:border-amber-400 hover:${theme.textPrimary}`}
            >
              <Settings className="w-3.5 h-3.5" />
            </button>

            {/* Popover 3-Column Grid of Brush Presets when Dropdown is clicked */}
            {presetPopupOpen && (
              <div
                data-testid="brush-preset-popup"
                className={`absolute left-0 right-0 top-full mt-1 p-2 rounded-[8px] border ${theme.borderSolid} ${theme.panelBg} shadow-2xl z-40 space-y-1.5`}
              >
                <div className={`text-[9px] font-bold uppercase tracking-wider ${theme.textMuted}`}>
                  {t.panels.presetsLabel}
                </div>
                <div className="grid grid-cols-3 gap-1">
                  {presets.map((preset) => {
                    const isSelected = preset.id === activePreset.id;
                    return (
                      <button
                        key={preset.id}
                        type="button"
                        onClick={() => {
                          bridge.selectPreset(preset.id);
                          setPresetPopupOpen(false);
                        }}
                        className={`p-1.5 rounded-[5px] border text-center flex flex-col items-center justify-center gap-0.5 transition-colors ${
                          isSelected
                            ? `${theme.accentBg} text-white border-transparent font-bold`
                            : `${theme.surfaceSubtle} ${theme.textSecondary} ${theme.borderSolid} hover:${theme.textPrimary}`
                        }`}
                      >
                        <Brush className="w-3.5 h-3.5" />
                        <span className="text-[9px] leading-tight truncate w-full">
                          {preset.defaultName}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}
          </div>

          {/* Row 2: Live StrokePreview Canvas (48px tall) */}
          <div
            className={`w-full h-[48px] rounded-[6px] border ${theme.borderSolid} overflow-hidden shrink-0`}
          >
            <canvas
              ref={strokePreviewCanvasRef}
              width={210}
              height={48}
              data-testid="brush-stroke-preview-canvas"
              className="w-full h-full block"
            />
          </div>

          {/* Row 3: QuickSlidersSection (`PARÂMETROS RÁPIDOS`) with CompactSlider */}
          <div className="space-y-1.5">
            <div className={`text-[9px] font-bold uppercase tracking-wider ${theme.textMuted}`}>
              PARÂMETROS RÁPIDOS
            </div>

            <CompactSlider
              prefix="Tam:"
              value={activePreset.sizePx}
              min={1}
              max={200}
              unit="px"
              ariaLabel={t.panels.size}
              testId="quick-slider-size"
              theme={theme}
              onChange={(sizePx) => bridge.updateActivePreset({ sizePx })}
            />

            <CompactSlider
              prefix="Opac:"
              value={Math.round(activePreset.opacity * 100)}
              min={1}
              max={100}
              unit="%"
              ariaLabel={t.panels.opacity}
              testId="quick-slider-opacity"
              theme={theme}
              onChange={(pct) => bridge.updateActivePreset({ opacity: pct / 100 })}
            />

            <CompactSlider
              prefix="Estabilizador:"
              value={Math.round((activePreset.stabilizer ?? 0.20) * 100)}
              min={0}
              max={95}
              unit="%"
              ariaLabel={t.panels.stabilizer}
              testId="quick-slider-stabilizer"
              theme={theme}
              onChange={(pct) =>
                bridge.updateActivePreset({
                  stabilizer: pct / 100,
                  stabilizerEnabled: true,
                })
              }
            />

            <div className="flex items-center justify-between text-[10px] pt-0.5">
              <span className={`text-[9px] font-medium ${theme.textMuted}`}>Arremate:</span>
              <div className="flex gap-1">
                {(['none', 'natural', 'curved'] as const).map((m) => {
                  const isCur = (activePreset.endTaperMode ?? 'none') === m;
                  const label = m === 'none' ? 'Off' : m === 'natural' ? 'SAI' : 'Curvo';
                  return (
                    <button
                      key={m}
                      type="button"
                      onClick={() => bridge.updateActivePreset({ endTaperMode: m })}
                      className={`px-1.5 py-0.5 rounded text-[9px] font-semibold border transition-colors ${
                        isCur
                          ? 'bg-amber-500/20 text-amber-300 border-amber-500/50'
                          : `${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary} hover:text-white`
                      }`}
                      title={
                        m === 'none'
                          ? 'Corte Seco (Sem arremate adicional / Padrão OFF)'
                          : m === 'natural'
                          ? 'Arremate Natural (Estilo PaintTool SAI, sem chicotes retos)'
                          : 'Arremate Curvo Suave (Estilo Clip Studio Paint)'
                      }
                    >
                      {label}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>

          {/* Direct Curated Preset Chips */}
          <div>
            <div className={`text-[9px] font-bold uppercase tracking-wider ${theme.textMuted} mb-1`}>
              {t.panels.presetsLabel}
            </div>
            <div className="grid grid-cols-2 gap-1">
              {presets.map((preset) => {
                const isSelected = preset.id === activePreset.id;
                return (
                  <button
                    key={preset.id}
                    type="button"
                    onClick={() => bridge.selectPreset(preset.id)}
                    className={`flex items-center justify-between px-2 py-1 rounded-[4px] text-left border transition-colors ${
                      isSelected
                        ? `${theme.accentBorder} ${theme.surfaceSubtle} ${theme.textPrimary} ring-1 ring-blue-500/40 font-semibold`
                        : `${theme.surfaceSubtle} ${theme.textSecondary} ${theme.borderSolid} hover:${theme.textPrimary}`
                    }`}
                  >
                    <span className="text-[10px] truncate">{preset.defaultName}</span>
                    <span className={`text-[9px] font-mono ${theme.textMuted} ml-1 shrink-0`}>
                      {preset.sizePx}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </div>
    </FloatingPanelFrame>
  );
};
