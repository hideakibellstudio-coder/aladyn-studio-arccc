/**
 * ARCcC Pillar 2 - UI Core: Advanced Brush Studio Dialog (Lumenia V2)
 * Aligned with Lumenia V2 (`WorkspaceContainer._open_brush_studio` & `FloatingPanelWindow`):
 * - Positioned and sized dynamically relative to the central canvas viewport between the left and right docks
 * - Respects strict 20px margin from active sidebars / drawers and top / bottom bars
 * - Features:
 *   1. Dialog header with icon, title, and close button
 *   2. Top live interactive StrokePreview canvas
 *   3. Left category navigation: 'Traço & Espaçamento', 'Dinâmica & Pressão', 'Mistura Úmida (Óleo)', 'Textura de Papel'
 *   4. Right parameters editor powered by high-precision `CompactSlider` controls
 *   5. Action footer with 'Restaurar Padrões' and 'Fechar'
 */

import React, { useEffect, useRef, useState } from 'react';
import {
  Brush,
  Check,
  Droplets,
  Layers,
  RotateCcw,
  Settings2,
  Sliders,
  Sparkles,
  Waves,
  X,
} from 'lucide-react';
import {
  BrushPreset,
  EngineBridgeClient,
  StudioStateSnapshot,
} from '../../infrastructure/bridge-client';
import { TranslationDictionary } from '../../utils/i18n';
import { StudioThemeTokens } from '../../utils/theme';
import { CompactSlider } from '../panels/compact-slider';

interface BrushStudioDialogProps {
  readonly isOpen: boolean;
  readonly snapshot: StudioStateSnapshot;
  readonly bridge: EngineBridgeClient;
  readonly leftOffset: number;
  readonly rightOffset: number;
  readonly theme: StudioThemeTokens;
  readonly t: TranslationDictionary;
  readonly onClose: () => void;
}

type StudioCategoryTab = 'stroke' | 'dynamics' | 'wet_mix' | 'texture';

export const BrushStudioDialog: React.FC<BrushStudioDialogProps> = ({
  isOpen,
  snapshot,
  bridge,
  leftOffset,
  rightOffset,
  theme,
  t,
  onClose,
}) => {
  const [activeTab, setActiveTab] = useState<StudioCategoryTab>('stroke');
  const previewCanvasRef = useRef<HTMLCanvasElement | null>(null);

  const { activePreset, textures, activeColor, activeTool } = snapshot;

  // Render live interactive preview of the active brush preset
  useEffect(() => {
    if (!isOpen) return;
    const canvas = previewCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;

    // Checkerboard pattern
    ctx.fillStyle = '#FFFFFF';
    ctx.fillRect(0, 0, w, h);
    ctx.fillStyle = '#E5E7EB';
    const sq = 8;
    for (let y = 0; y < h; y += sq) {
      for (let x = 0; x < w; x += sq) {
        if ((Math.floor(x / sq) + Math.floor(y / sq)) % 2 === 1) {
          ctx.fillRect(x, y, sq, sq);
        }
      }
    }

    // Sinusoidal stroke with live dynamics
    const margin = 16;
    const amp = h * 0.5 - margin;
    const usableW = Math.max(1, w - margin * 2);
    const previewSize = Math.min(38, Math.max(3, activePreset.sizePx * 0.6));
    const stepPx = Math.max(1.2, previewSize * Math.max(0.04, activePreset.spacingRatio));

    const rCol = activeTool === 'eraser' ? 255 : activeColor.r;
    const gCol = activeTool === 'eraser' ? 255 : activeColor.g;
    const bCol = activeTool === 'eraser' ? 255 : activeColor.b;

    for (let xPos = margin; xPos <= w - margin; xPos += stepPx) {
      const tNorm = (xPos - margin) / usableW;
      const yPos = h * 0.5 + Math.sin(tNorm * Math.PI * 2) * amp * 0.7;
      const pressureSim = activePreset.pressureSize
        ? 0.2 + 0.8 * Math.sin(tNorm * Math.PI)
        : 0.85;
      const radius = Math.max(0.8, (previewSize * pressureSim) * 0.5);
      const alphaBase =
        activePreset.opacity *
        activePreset.flow *
        (activePreset.pressureOpacity ? 0.3 + 0.7 * Math.sin(tNorm * Math.PI) : 1.0);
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
  }, [isOpen, activePreset, activeColor, activeTool]);

  if (!isOpen) return null;

  // Viewport and drawer distance rules:
  // Fills internal viewport without touching top/bottom borders and with a small gap from drawer
  const topBarHeight = 36;
  const statusBarHeight = 28;
  const gap = 12; // Pequeno espaço entre a gaveta, as bordas do viewport e o diálogo

  const leftPos = leftOffset + gap;
  const topPos = topBarHeight + gap;
  // Compact, comfortable dialog width opening flush against the drawer without stretching across viewport
  const maxAvailableW = window.innerWidth - leftOffset - rightOffset - gap * 2;
  const dialogWidth = Math.min(520, Math.max(380, maxAvailableW));
  const dialogHeight = Math.max(320, window.innerHeight - topBarHeight - statusBarHeight - gap * 2);

  const categoryTabs: { id: StudioCategoryTab; label: string; icon: React.ReactNode }[] = [
    { id: 'stroke', label: 'Traço & Forma', icon: <Brush className="w-3.5 h-3.5" /> },
    { id: 'dynamics', label: 'Dinâmica & Pressão', icon: <Waves className="w-3.5 h-3.5" /> },
    { id: 'wet_mix', label: 'Mistura Úmida (Óleo)', icon: <Droplets className="w-3.5 h-3.5" /> },
    { id: 'texture', label: 'Textura de Papel', icon: <Layers className="w-3.5 h-3.5" /> },
  ];

  const handleResetPresetDefaults = () => {
    bridge.updateActivePreset({
      sizePx: 32,
      opacity: 1.0,
      flow: 1.0,
      hardness: 0.85,
      spacingRatio: 0.08,
      stabilizer: 0.35,
      pressureSize: true,
      pressureOpacity: true,
      wetMix: 0.0,
      textureId: 'none',
      textureStrength: 0.0,
    });
  };

  return (
    <div
      data-testid="brush-studio-dialog-backdrop"
      className="fixed inset-0 z-[160] pointer-events-auto"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        data-testid="brush-studio-dialog"
        style={{
          position: 'fixed',
          left: Math.round(leftPos),
          top: Math.round(topPos),
          width: Math.round(dialogWidth),
          height: Math.round(dialogHeight),
        }}
        className={`rounded-[10px] ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} shadow-2xl flex flex-col select-none overflow-hidden`}
      >
        {/* 1. Dialog Title Bar */}
        <div
          className={`h-[38px] px-3.5 flex items-center justify-between border-b ${theme.borderSolid} ${theme.panelHeaderBg} shrink-0`}
        >
          <div className="flex items-center gap-2">
            <Settings2 className="w-4 h-4 text-amber-400" />
            <h2 className="text-xs font-bold uppercase tracking-wider">
              Estúdio de Pincel &middot; {activePreset.defaultName}
            </h2>
          </div>
          <button
            type="button"
            data-testid="brush-studio-close-btn"
            onClick={onClose}
            aria-label="Fechar Estúdio de Pincel"
            className={`w-[26px] h-[26px] rounded-[6px] flex items-center justify-center ${theme.textSecondary} hover:bg-rose-500 hover:text-white transition-colors`}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>

        {/* 2. Top Interactive Live StrokePreview (54px tall) */}
        <div
          className={`px-3 py-2 border-b ${theme.borderSolid} ${theme.surfaceSubtle} shrink-0 flex items-center gap-3`}
        >
          <div className="w-[140px] shrink-0">
            <div className="text-[10px] font-bold text-amber-400 truncate">
              {activePreset.defaultName}
            </div>
            <div className={`text-[9px] font-mono ${theme.textMuted}`}>
              {activePreset.sizePx}px &middot; {Math.round(activePreset.opacity * 100)}% opac
            </div>
          </div>
          <div className={`flex-1 h-[44px] rounded-[6px] border ${theme.borderSolid} overflow-hidden`}>
            <canvas
              ref={previewCanvasRef}
              width={480}
              height={44}
              data-testid="brush-studio-preview-canvas"
              className="w-full h-full block"
            />
          </div>
        </div>

        {/* 3. 2-Column Body: Category Navigation on Left | Parameters Editor on Right */}
        <div className="flex-1 min-h-0 flex items-stretch">
          {/* Category Tabs (170px wide) */}
          <div
            className={`w-[170px] shrink-0 p-2 border-r ${theme.borderSolid} ${theme.panelHeaderBg} flex flex-col gap-1`}
          >
            {categoryTabs.map((tab) => {
              const isSelected = activeTab === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  data-testid={`brush-studio-tab-${tab.id}`}
                  onClick={() => setActiveTab(tab.id)}
                  className={`w-full px-2.5 py-2 rounded-[6px] text-left text-xs flex items-center gap-2 border transition-colors ${
                    isSelected
                      ? `${theme.accentBg} text-white border-transparent font-bold shadow-sm`
                      : `${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary} hover:${theme.textPrimary}`
                  }`}
                >
                  {tab.icon}
                  <span className="truncate">{tab.label}</span>
                </button>
              );
            })}

            <div className="mt-auto pt-2 border-t border-zinc-800/80">
              <button
                type="button"
                onClick={handleResetPresetDefaults}
                className={`w-full px-2 py-1.5 rounded-[4px] text-[10px] flex items-center justify-center gap-1.5 border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary}`}
              >
                <RotateCcw className="w-3 h-3" />
                <span>Restaurar Padrões</span>
              </button>
            </div>
          </div>

          {/* Right Parameters Editor */}
          <div className="flex-1 p-3.5 overflow-y-auto space-y-3">
            {activeTab === 'stroke' && (
              <div className="space-y-2.5">
                <div className={`text-[10px] font-bold uppercase tracking-wider text-amber-400 mb-1`}>
                  Geometria & Espaçamento do Traço
                </div>

                <CompactSlider
                  prefix="Tamanho:"
                  value={activePreset.sizePx}
                  min={1}
                  max={250}
                  unit="px"
                  ariaLabel="Tamanho do Pincel"
                  theme={theme}
                  onChange={(sizePx) => bridge.updateActivePreset({ sizePx })}
                />

                <CompactSlider
                  prefix="Opacidade:"
                  value={Math.round(activePreset.opacity * 100)}
                  min={1}
                  max={100}
                  unit="%"
                  ariaLabel="Opacidade"
                  theme={theme}
                  onChange={(pct) => bridge.updateActivePreset({ opacity: pct / 100 })}
                />

                <CompactSlider
                  prefix="Fluxo:"
                  value={Math.round(activePreset.flow * 100)}
                  min={1}
                  max={100}
                  unit="%"
                  ariaLabel="Fluxo de Tinta"
                  theme={theme}
                  onChange={(pct) => bridge.updateActivePreset({ flow: pct / 100 })}
                />

                <CompactSlider
                  prefix="Dureza:"
                  value={Math.round(activePreset.hardness * 100)}
                  min={0}
                  max={100}
                  unit="%"
                  ariaLabel="Dureza da Borda"
                  theme={theme}
                  onChange={(pct) => bridge.updateActivePreset({ hardness: pct / 100 })}
                />

                <CompactSlider
                  prefix="Espaçamento:"
                  value={Math.round(activePreset.spacingRatio * 100)}
                  min={4}
                  max={60}
                  unit="%"
                  ariaLabel="Espaçamento dos Dabs"
                  theme={theme}
                  onChange={(pct) => bridge.updateActivePreset({ spacingRatio: pct / 100 })}
                />
              </div>
            )}

            {activeTab === 'dynamics' && (
              <div className="space-y-2.5">
                <div className={`text-[10px] font-bold uppercase tracking-wider text-amber-400 mb-1`}>
                  Modulação por Pressão & Estabilização
                </div>

                <CompactSlider
                  prefix="Estabilizador:"
                  value={Math.round(activePreset.stabilizer * 100)}
                  min={0}
                  max={95}
                  unit="%"
                  ariaLabel="Estabilizador de Traço"
                  theme={theme}
                  onChange={(pct) => bridge.updateActivePreset({ stabilizer: pct / 100 })}
                />

                <div className="pt-1.5 space-y-2">
                  <label className="text-[11px] font-bold block text-zinc-300">
                    Controles de Dinâmica de Pressão
                  </label>

                  <div className="grid grid-cols-2 gap-2">
                    <button
                      type="button"
                      onClick={() =>
                        bridge.updateActivePreset({ pressureSize: !activePreset.pressureSize })
                      }
                      className={`p-2 rounded-[6px] border text-left text-xs flex items-center justify-between ${
                        activePreset.pressureSize
                          ? `${theme.accentBg} text-white border-transparent font-bold`
                          : `${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary}`
                      }`}
                    >
                      <span>Tamanho por Pressão</span>
                      <Check className={`w-3.5 h-3.5 ${activePreset.pressureSize ? 'opacity-100' : 'opacity-0'}`} />
                    </button>

                    <button
                      type="button"
                      onClick={() =>
                        bridge.updateActivePreset({ pressureOpacity: !activePreset.pressureOpacity })
                      }
                      className={`p-2 rounded-[6px] border text-left text-xs flex items-center justify-between ${
                        activePreset.pressureOpacity
                          ? `${theme.accentBg} text-white border-transparent font-bold`
                          : `${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary}`
                      }`}
                    >
                      <span>Opacidade por Pressão</span>
                      <Check className={`w-3.5 h-3.5 ${activePreset.pressureOpacity ? 'opacity-100' : 'opacity-0'}`} />
                    </button>
                  </div>
                </div>
              </div>
            )}

            {activeTab === 'wet_mix' && (
              <div className="space-y-2.5">
                <div className={`text-[10px] font-bold uppercase tracking-wider text-amber-400 mb-1`}>
                  Simulação de Mistura Úmida & Óleo Impasto
                </div>

                <CompactSlider
                  prefix="Mistura Úmida:"
                  value={Math.round(activePreset.wetMix * 100)}
                  min={0}
                  max={100}
                  unit="%"
                  ariaLabel="Taxa de Mistura Úmida"
                  theme={theme}
                  onChange={(pct) => bridge.updateActivePreset({ wetMix: pct / 100 })}
                />

                <p className={`text-[11px] leading-relaxed ${theme.textMuted} p-2.5 rounded-[6px] ${theme.surfaceSubtle} border ${theme.borderSolid}`}>
                  A mistura úmida captura proporcionalmente os pigmentos existentes sob o traçado no canvas e mescla suavemente com a cor ativa, emulando óleo sobre tela em camadas combinadas.
                </p>
              </div>
            )}

            {activeTab === 'texture' && (
              <div className="space-y-2.5">
                <div className={`text-[10px] font-bold uppercase tracking-wider text-amber-400 mb-1`}>
                  Motor de Textura e Grão de Papel
                </div>

                <div className="space-y-1">
                  <label className={`block text-[10px] font-bold ${theme.textSecondary}`}>
                    Textura da Superfície
                  </label>
                  <select
                    value={activePreset.textureId}
                    onChange={(e) =>
                      bridge.updateActivePreset({
                        textureId: e.target.value,
                        textureStrength:
                          e.target.value === 'none'
                            ? 0
                            : Math.max(0.4, activePreset.textureStrength),
                      })
                    }
                    className={`w-full h-8 px-2 text-xs rounded-[4px] ${theme.surfaceSubtle} ${theme.textPrimary} border ${theme.borderSolid}`}
                  >
                    {textures.map((tex) => (
                      <option key={tex.id} value={tex.id}>
                        {tex.name}
                      </option>
                    ))}
                  </select>
                </div>

                {activePreset.textureId !== 'none' && (
                  <CompactSlider
                    prefix="Intensidade do Grão:"
                    value={Math.round(activePreset.textureStrength * 100)}
                    min={0}
                    max={100}
                    unit="%"
                    ariaLabel="Intensidade do Grão"
                    theme={theme}
                    onChange={(pct) =>
                      bridge.updateActivePreset({ textureStrength: pct / 100 })
                    }
                  />
                )}
              </div>
            )}
          </div>
        </div>

        {/* 4. Action Footer */}
        <div
          className={`h-[42px] px-4 flex items-center justify-end gap-2.5 border-t ${theme.borderSolid} ${theme.panelHeaderBg} shrink-0`}
        >
          <button
            type="button"
            onClick={onClose}
            className="h-[28px] px-4 rounded-[6px] bg-amber-500 text-zinc-950 font-bold text-xs hover:bg-amber-400 transition-colors"
          >
            Concluir
          </button>
        </div>
      </div>
    </div>
  );
};
