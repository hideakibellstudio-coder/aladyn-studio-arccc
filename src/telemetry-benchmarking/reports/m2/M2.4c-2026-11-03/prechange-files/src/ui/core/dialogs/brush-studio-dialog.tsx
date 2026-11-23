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
  Compass,
  Droplets,
  Layers,
  Navigation,
  Palette,
  RotateCcw,
  Settings2,
  Sliders,
  Sparkles,
  Waves,
  X,
} from 'lucide-react';
import {
  BUILTIN_TIP_SHAPES,
  BrushPreset,
  EngineBridgeClient,
  EngineType,
  StudioStateSnapshot,
  TextureDescriptor,
  TextureEngine,
  TipShapeDescriptor,
  TipShapeEngine,
  TipShapeId,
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

type StudioCategoryTab = 'stroke' | 'dynamics' | 'material_physics' | 'wet_mix' | 'texture';

const TexturePreviewCard: React.FC<{
  readonly descriptor: TextureDescriptor;
  readonly isSelected: boolean;
  readonly theme: StudioThemeTokens;
  readonly onSelect: () => void;
}> = ({ descriptor, isSelected, theme, onSelect }) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const size = 56;
    const imgData = ctx.createImageData(size, size);
    const data = imgData.data;

    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const idx = (y * size + x) * 4;
        if (descriptor.id === 'none') {
          // Smooth off-white paper
          data[idx] = 236;
          data[idx + 1] = 238;
          data[idx + 2] = 242;
          data[idx + 3] = 255;
        } else {
          // Sample true procedural paper grain with 85% contrast for crisp visual swatch
          const grain = TextureEngine.samplePaperGrain(x * 1.25, y * 1.25, descriptor.id, 0.85);
          const v = Math.round(grain * 255);
          data[idx] = v;
          data[idx + 1] = v;
          data[idx + 2] = v;
          data[idx + 3] = 255;
        }
      }
    }
    ctx.putImageData(imgData, 0, 0);
  }, [descriptor.id]);

  const descriptions: Record<string, string> = {
    none: 'Superfície perfeitamente lisa sem relevo ou granulação',
    'cold-press': 'Papel de aquarela prensado a frio com granulação mineral orgânica',
    'canvas-weave': 'Trama de linho cruzada para pintura a óleo e acrílico',
    'charcoal-tooth': 'Dente micro-áspero e poroso para reter grafite e carvão',
    'halftone-grid': 'Matriz geométrica de pontos para retícula e hachura mangá',
  };

  return (
    <div
      role="button"
      tabIndex={0}
      onClick={onSelect}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') onSelect();
      }}
      className={`p-2.5 rounded-[6px] border cursor-pointer transition-all flex items-center gap-3 ${
        isSelected
          ? `${theme.accentBg}/15 border-amber-500/70 shadow-sm text-white`
          : `${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary} hover:border-zinc-700 hover:${theme.textPrimary}`
      }`}
    >
      <canvas
        ref={canvasRef}
        width={56}
        height={56}
        className={`w-11 h-11 rounded-[4px] border shrink-0 block ${
          isSelected ? 'border-amber-400' : 'border-zinc-800'
        }`}
      />

      <div className="flex-1 min-w-0 text-left">
        <div className="flex items-center justify-between">
          <div className={`text-xs font-semibold ${isSelected ? 'text-amber-300 font-bold' : ''} truncate`}>
            {descriptor.name}
          </div>
          {isSelected && (
            <div className="w-4 h-4 rounded-full bg-amber-500 flex items-center justify-center shrink-0 ml-1.5">
              <Check className="w-2.5 h-2.5 text-black stroke-[3]" />
            </div>
          )}
        </div>
        <div className={`text-[10px] ${theme.textMuted} line-clamp-2 mt-0.5 leading-snug`}>
          {descriptions[descriptor.id] ?? 'Textura procedural de papel'}
        </div>
      </div>
    </div>
  );
};

const TipShapeCard: React.FC<{
  readonly descriptor: TipShapeDescriptor;
  readonly isSelected: boolean;
  readonly theme: StudioThemeTokens;
  readonly onSelect: () => void;
}> = ({ descriptor, isSelected, theme, onSelect }) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const size = 40;
    ctx.clearRect(0, 0, size, size);

    // Deep dark background
    ctx.fillStyle = '#18181B';
    ctx.fillRect(0, 0, size, size);

    const mask = TipShapeEngine.getMaskBuffer(descriptor.id);
    if (mask) {
      const imgData = ctx.createImageData(size, size);
      const data = imgData.data;
      const maskDim = 128;
      for (let y = 0; y < size; y++) {
        const my = Math.floor((y / size) * maskDim);
        for (let x = 0; x < size; x++) {
          const mx = Math.floor((x / size) * maskDim);
          const alpha = mask[my * maskDim + mx];
          const idx = (y * size + x) * 4;
          if (isSelected) {
            data[idx] = 245;     // Amber-500
            data[idx + 1] = 158;
            data[idx + 2] = 11;
          } else {
            data[idx] = 228;     // Crisp Light Zinc
            data[idx + 1] = 228;
            data[idx + 2] = 231;
          }
          data[idx + 3] = alpha;
        }
      }
      ctx.putImageData(imgData, 0, 0);
    } else {
      ctx.save();
      ctx.translate(size / 2, size / 2);
      ctx.fillStyle = isSelected ? '#F59E0B' : '#E4E4E7';

      if (descriptor.id === 'chisel') {
        const s = 13;
        ctx.beginPath();
        ctx.roundRect(-s, -s * 0.6, s * 2, s * 1.2, 4);
        ctx.fill();
      } else if (descriptor.id === 'flat') {
        const s = 13;
        ctx.beginPath();
        ctx.roundRect(-s, -s * 0.35, s * 2, s * 0.7, 1);
        ctx.fill();
      } else {
        ctx.beginPath();
        ctx.arc(0, 0, 13, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.restore();
    }
  }, [descriptor.id, isSelected]);

  return (
    <div
      role="button"
      tabIndex={0}
      data-testid={`tip-shape-card-${descriptor.id}`}
      onClick={onSelect}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') onSelect();
      }}
      className={`p-2 rounded-[6px] border cursor-pointer transition-all flex items-center gap-2.5 ${
        isSelected
          ? `${theme.accentBg}/15 border-amber-500/70 shadow-sm text-white`
          : `${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary} hover:border-zinc-700 hover:${theme.textPrimary}`
      }`}
    >
      <canvas
        ref={canvasRef}
        width={40}
        height={40}
        className={`w-9 h-9 rounded-[4px] border shrink-0 block ${
          isSelected ? 'border-amber-400' : 'border-zinc-800'
        }`}
      />

      <div className="flex-1 min-w-0 text-left">
        <div className="flex items-center justify-between">
          <div className={`text-[11px] font-semibold ${isSelected ? 'text-amber-300 font-bold' : ''} truncate`}>
            {descriptor.name}
          </div>
          {isSelected && (
            <div className="w-3.5 h-3.5 rounded-full bg-amber-500 flex items-center justify-center shrink-0 ml-1">
              <Check className="w-2.5 h-2.5 text-black stroke-[3]" />
            </div>
          )}
        </div>
        <div className={`text-[9px] ${theme.textMuted} truncate mt-0.5 leading-snug`}>
          {descriptor.description}
        </div>
      </div>
    </div>
  );
};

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

    // Sinusoidal stroke with live dynamics and physical material characteristics
    const margin = 16;
    const amp = h * 0.5 - margin;
    const usableW = Math.max(1, w - margin * 2);
    const previewSize = Math.min(38, Math.max(3, activePreset.sizePx * 0.6));
    const stepPx = Math.max(1.2, previewSize * Math.max(0.04, activePreset.spacingRatio));

    const isEraser = activeTool === 'eraser' || activePreset.engineType === 'eraser';
    const rCol = isEraser ? 255 : activeColor.r;
    const gCol = isEraser ? 255 : activeColor.g;
    const bCol = isEraser ? 255 : activeColor.b;

    const minSize = typeof activePreset.minSizeRatio === 'number' ? activePreset.minSizeRatio : 0.0;
    const minOpac = typeof activePreset.minOpacityRatio === 'number' ? activePreset.minOpacityRatio : 0.0;
    const scatterN =
      activePreset.scatterCount && activePreset.scatterCount > 1
        ? Math.min(16, Math.round(activePreset.scatterCount))
        : 1;
    const scatterR = typeof activePreset.scatterRadius === 'number' ? activePreset.scatterRadius : 1.0;
    const engineType = activePreset.engineType ?? 'standard';
    const roundness = typeof activePreset.roundness === 'number' ? Math.max(0.1, Math.min(1.0, activePreset.roundness)) : 1.0;
    const baseAngleRad = ((activePreset.angleDeg ?? 0) * Math.PI) / 180;
    const followTrajectory = !!activePreset.followTrajectory;
    const tipShapeId: TipShapeId = (activePreset.tipShapeId as TipShapeId) ?? 'round';

    let tipStampCanvas: HTMLCanvasElement | null = null;
    if (tipShapeId !== 'round') {
      const stampDim = 64;
      tipStampCanvas = document.createElement('canvas');
      tipStampCanvas.width = stampDim;
      tipStampCanvas.height = stampDim;
      const sCtx = tipStampCanvas.getContext('2d');
      if (sCtx) {
        const mask = TipShapeEngine.getMaskBuffer(tipShapeId);
        if (mask) {
          const img = sCtx.createImageData(stampDim, stampDim);
          const data = img.data;
          const maskDim = 128;
          for (let y = 0; y < stampDim; y++) {
            const my = Math.floor((y / stampDim) * maskDim);
            for (let x = 0; x < stampDim; x++) {
              const mx = Math.floor((x / stampDim) * maskDim);
              const a = mask[my * maskDim + mx];
              const idx = (y * stampDim + x) * 4;
              data[idx] = rCol;
              data[idx + 1] = gCol;
              data[idx + 2] = bCol;
              data[idx + 3] = a;
            }
          }
          sCtx.putImageData(img, 0, 0);
        } else if (tipShapeId === 'chisel') {
          sCtx.fillStyle = `rgb(${rCol}, ${gCol}, ${bCol})`;
          sCtx.beginPath();
          sCtx.roundRect(8, 16, 48, 32, 6);
          sCtx.fill();
        } else if (tipShapeId === 'flat') {
          sCtx.fillStyle = `rgb(${rCol}, ${gCol}, ${bCol})`;
          sCtx.beginPath();
          sCtx.roundRect(6, 20, 52, 24, 2);
          sCtx.fill();
        }
      }
    }

    for (let xPos = margin; xPos <= w - margin; xPos += stepPx) {
      const tNorm = (xPos - margin) / usableW;
      const yPos = h * 0.5 + Math.sin(tNorm * Math.PI * 2) * amp * 0.7;

      // Tangent angle of the sine curve for directional brush tips
      const slope = Math.cos(tNorm * Math.PI * 2) * (2 * Math.PI / usableW) * amp * 0.7;
      const trajectoryAngle = Math.atan2(slope, 1.0);
      const dabAngle = followTrajectory ? trajectoryAngle + baseAngleRad : baseAngleRad;

      // Simulated pressure bell curve: 0.0 at stroke tips, 1.0 in center
      const rawSimPressure = Math.sin(tNorm * Math.PI);
      const sizeRatio = activePreset.pressureSize
        ? minSize + (1.0 - minSize) * rawSimPressure
        : 1.0;
      const radius = Math.max(0.6, previewSize * sizeRatio * 0.5);

      const opacRatio = activePreset.pressureOpacity
        ? minOpac + (1.0 - minOpac) * rawSimPressure
        : 1.0;
      const alphaBase = activePreset.opacity * activePreset.flow * opacRatio;
      const stop = Math.max(0.05, Math.min(0.98, activePreset.hardness));

      if (scatterN > 1) {
        for (let k = 0; k < scatterN; k++) {
          const seed = Math.sin(xPos * 12.9898 + yPos * 78.233 + k * 37.719) * 43758.5453;
          const r1 = (seed - Math.floor(seed)) * 2.0 - 1.0;
          const seed2 = Math.sin(xPos * 39.346 + yPos * 11.135 + k * 83.153) * 23421.631;
          const r2 = (seed2 - Math.floor(seed2)) * 2.0 - 1.0;

          const px = xPos + r1 * radius * scatterR;
          const py = yPos + r2 * radius * scatterR;
          const pr = Math.max(0.6, radius * 0.4);

          ctx.save();
          ctx.translate(px, py);
          ctx.rotate(dabAngle);
          ctx.scale(1.0, roundness);
          if (tipStampCanvas) {
            ctx.globalAlpha = Math.max(0.01, Math.min(1.0, alphaBase * 0.7));
            ctx.drawImage(tipStampCanvas, -pr, -pr, pr * 2, pr * 2);
          } else {
            ctx.fillStyle = `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase * 0.7})`;
            ctx.beginPath();
            ctx.arc(0, 0, pr, 0, Math.PI * 2);
            ctx.fill();
          }
          ctx.restore();
        }
      } else {
        ctx.save();
        ctx.translate(xPos, yPos);
        ctx.rotate(dabAngle);
        ctx.scale(1.0, roundness);

        if (tipStampCanvas) {
          ctx.globalAlpha = Math.max(0.01, Math.min(1.0, alphaBase));
          ctx.drawImage(tipStampCanvas, -radius, -radius, radius * 2, radius * 2);
        } else {
          const grad = ctx.createRadialGradient(0, 0, 0, 0, 0, radius);

          if (engineType === 'watercolor') {
            // Translucent wash with darker coffee-ring drying edge
            grad.addColorStop(0, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase * 0.4})`);
            grad.addColorStop(0.75, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase * 0.45})`);
            grad.addColorStop(0.95, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase * 0.85})`);
            grad.addColorStop(1, `rgba(${rCol}, ${gCol}, ${bCol}, 0)`);
          } else if (engineType === 'marker') {
            // Sharp marker edge with solvent bleed
            grad.addColorStop(0, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase * 0.65})`);
            grad.addColorStop(stop, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase * 0.7})`);
            grad.addColorStop(0.98, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase * 0.95})`);
            grad.addColorStop(1, `rgba(${rCol}, ${gCol}, ${bCol}, 0)`);
          } else if (engineType === 'oil_impasto') {
            // Rich opaque paste with specular crest
            grad.addColorStop(0, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase})`);
            grad.addColorStop(stop, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase * 0.9})`);
            grad.addColorStop(1, `rgba(${rCol}, ${gCol}, ${bCol}, 0)`);
          } else {
            grad.addColorStop(0, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase})`);
            grad.addColorStop(stop, `rgba(${rCol}, ${gCol}, ${bCol}, ${alphaBase * 0.85})`);
            grad.addColorStop(1, `rgba(${rCol}, ${gCol}, ${bCol}, 0)`);
          }

          ctx.fillStyle = grad;
          ctx.beginPath();
          ctx.arc(0, 0, radius, 0, Math.PI * 2);
          ctx.fill();

          // 3D Impasto specular glint accent on top-left of the stroke
          if (engineType === 'oil_impasto' && radius > 4) {
            ctx.fillStyle = `rgba(255, 255, 255, ${alphaBase * 0.22})`;
            ctx.beginPath();
            ctx.arc(-radius * 0.3, -radius * 0.3, radius * 0.25, 0, Math.PI * 2);
            ctx.fill();
          }
        }

        ctx.restore();
      }
    }
  }, [isOpen, activePreset, activeColor, activeTool]);

  if (!isOpen) return null;

  // Viewport and drawer distance rules:
  const topBarHeight = 36;
  const statusBarHeight = 28;
  const gap = 12;

  const leftPos = leftOffset + gap;
  const topPos = topBarHeight + gap;
  const maxAvailableW = window.innerWidth - leftOffset - rightOffset - gap * 2;
  const dialogWidth = Math.min(540, Math.max(390, maxAvailableW));
  const dialogHeight = Math.max(340, window.innerHeight - topBarHeight - statusBarHeight - gap * 2);

  const categoryTabs: { id: StudioCategoryTab; label: string; icon: React.ReactNode }[] = [
    { id: 'stroke', label: 'Traço & Forma', icon: <Brush className="w-3.5 h-3.5" /> },
    { id: 'dynamics', label: 'Dinâmica & Pressão', icon: <Waves className="w-3.5 h-3.5" /> },
    { id: 'material_physics', label: 'Física do Material', icon: <Palette className="w-3.5 h-3.5" /> },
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
      stabilizer: 0.20,
      stabilizerEnabled: true,
      endTaperMode: 'none',
      pressureSize: true,
      pressureOpacity: true,
      minSizeRatio: 0.0,
      minOpacityRatio: 0.0,
      velocityToFlow: 0.0,
      scatterCount: 1,
      scatterRadius: 1.0,
      engineType: 'standard',
      wetMix: 0.0,
      textureId: 'none',
      textureStrength: 0.0,
    });
  };

  const currentEngine: EngineType = activePreset.engineType ?? 'standard';

  const engineOptions: { id: EngineType; label: string; desc: string }[] = [
    { id: 'standard', label: 'Standard Acrílico', desc: 'Motor clássico de dabs alfa e fluxo' },
    { id: 'inker', label: 'Nanquim / Inker', desc: 'Tinta opaca, afinamento dinâmico sem lag (SAI/CSP)' },
    { id: 'pencil', label: 'Grafite Artístico', desc: 'Traço seco com microtextura e dureza 9B-2H' },
    { id: 'marker', label: 'Copic Marker', desc: 'Solvente álcool com borda capilar e vidrado' },
    { id: 'watercolor', label: 'Aquarela Wash', desc: 'Pigmento aquoso, dispersão úmida e anel de café' },
    { id: 'oil_impasto', label: 'Óleo Impasto 3D', desc: 'Pasta encorpada, ranhuras de cerdas e brilho' },
    { id: 'smudge', label: 'Esfuminho Smudge', desc: 'Mistura e arrasto de pigmentos na tela sem lama' },
    { id: 'blur', label: 'Desfoque Blur', desc: 'Suavização gaussiana rápida de gradientes' },
    { id: 'eraser', label: 'Borracha Física', desc: 'Subtração suave de pigmentos com pressão' },
  ];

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

                {/* Visual Tip Shape Matrix Gallery (Passo 4) */}
                <div className="pt-2.5 mt-2 border-t border-zinc-800/80 space-y-2">
                  <div className={`text-[10px] font-bold uppercase tracking-wider text-amber-400 flex items-center justify-between`}>
                    <div className="flex items-center gap-1.5">
                      <Sparkles className="w-3.5 h-3.5" />
                      <span>Forma da Ponta (Matriz de Silhueta)</span>
                    </div>
                    <span className="text-[9px] font-mono text-zinc-500">
                      {BUILTIN_TIP_SHAPES.length} formas
                    </span>
                  </div>

                  <div className="grid grid-cols-2 gap-2">
                    {BUILTIN_TIP_SHAPES.map((shape) => (
                      <TipShapeCard
                        key={shape.id}
                        descriptor={shape}
                        isSelected={(activePreset.tipShapeId ?? 'round') === shape.id}
                        theme={theme}
                        onSelect={() => bridge.updateActivePreset({ tipShapeId: shape.id })}
                      />
                    ))}
                  </div>
                </div>

                {/* Tip Shape Geometry & Orientation (Passo 1) */}
                <div className="pt-2.5 mt-2 border-t border-zinc-800/80 space-y-2.5">
                  <div className={`text-[10px] font-bold uppercase tracking-wider text-amber-400 flex items-center justify-between`}>
                    <div className="flex items-center gap-1.5">
                      <Compass className="w-3.5 h-3.5" />
                      <span>Geometria da Ponta & Orientação</span>
                    </div>
                    {activePreset.followTrajectory && (
                      <span className="text-[9px] px-1.5 py-0.5 rounded bg-amber-500/20 text-amber-300 font-mono font-medium">
                        Tangente Ativa
                      </span>
                    )}
                  </div>

                  {/* Visual Tip Silhouette & Angle Compass */}
                  <div className={`p-2.5 rounded-[6px] border ${theme.borderSolid} ${theme.surfaceSubtle} flex items-center gap-3`}>
                    <div className="w-12 h-12 rounded-[6px] bg-zinc-950/80 border border-zinc-800 flex items-center justify-center shrink-0">
                      <svg className="w-10 h-10" viewBox="0 0 40 40">
                        {/* Outer circular guide */}
                        <circle
                          cx="20"
                          cy="20"
                          r="17"
                          fill="transparent"
                          stroke="currentColor"
                          strokeDasharray="2 2"
                          className="text-zinc-700"
                        />
                        {/* Dynamic Tip Ellipse */}
                        <g transform={`translate(20, 20) rotate(${activePreset.angleDeg ?? 0})`}>
                          <ellipse
                            cx="0"
                            cy="0"
                            rx="15"
                            ry={Math.max(2, 15 * (activePreset.roundness ?? 1.0))}
                            fill="rgba(245, 158, 11, 0.25)"
                            stroke="#F59E0B"
                            strokeWidth="1.5"
                          />
                          <line x1="0" y1="0" x2="15" y2="0" stroke="#F59E0B" strokeWidth="1.5" />
                          <circle cx="15" cy="0" r="2" fill="#F59E0B" />
                        </g>
                      </svg>
                    </div>

                    <div className="flex-1 min-w-0">
                      <div className="text-xs font-semibold text-zinc-200">
                        {Math.round((activePreset.roundness ?? 1.0) * 100) === 100
                          ? 'Ponta Circular Padrão'
                          : `Ponta Oval / Elíptica (${Math.round((activePreset.roundness ?? 1.0) * 100)}% achatamento)`}
                      </div>
                      <div className={`text-[10px] ${theme.textMuted} truncate`}>
                        {activePreset.followTrajectory
                          ? 'Gira acompanhando a curva do traço'
                          : `Orientação fixa a ${Math.round(activePreset.angleDeg ?? 0)}°`}
                      </div>
                    </div>
                  </div>

                  <CompactSlider
                    prefix="Achatamento:"
                    value={Math.round((activePreset.roundness ?? 1.0) * 100)}
                    min={10}
                    max={100}
                    unit="%"
                    ariaLabel="Achatamento da Ponta"
                    theme={theme}
                    onChange={(pct) => bridge.updateActivePreset({ roundness: pct / 100 })}
                  />

                  <CompactSlider
                    prefix="Ângulo de Rotação:"
                    value={Math.round(activePreset.angleDeg ?? 0)}
                    min={0}
                    max={360}
                    unit="°"
                    ariaLabel="Ângulo de Rotação da Ponta"
                    theme={theme}
                    onChange={(angleDeg) => bridge.updateActivePreset({ angleDeg })}
                  />

                  {/* Follow Trajectory Toggle Switch */}
                  <div
                    role="button"
                    tabIndex={0}
                    onClick={() => bridge.updateActivePreset({ followTrajectory: !activePreset.followTrajectory })}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        bridge.updateActivePreset({ followTrajectory: !activePreset.followTrajectory });
                      }
                    }}
                    className={`w-full p-2.5 rounded-[6px] border cursor-pointer transition-all flex items-center justify-between ${
                      activePreset.followTrajectory
                        ? `${theme.accentBg}/15 border-amber-500/50 text-white`
                        : `${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary} hover:${theme.textPrimary}`
                    }`}
                  >
                    <div className="flex items-center gap-2">
                      <Navigation
                        className={`w-3.5 h-3.5 transition-transform ${
                          activePreset.followTrajectory
                            ? 'text-amber-400 rotate-45'
                            : 'text-zinc-500'
                        }`}
                      />
                      <div className="text-left">
                        <div className="text-xs font-semibold">Seguir Direção do Traço</div>
                        <div className={`text-[9px] ${theme.textMuted}`}>
                          Gira a ponta na tangente da curva (caligrafia, cerdas e fitas)
                        </div>
                      </div>
                    </div>
                    <div
                      className={`w-4 h-4 rounded-[4px] border flex items-center justify-center transition-colors ${
                        activePreset.followTrajectory
                          ? 'bg-amber-500 border-amber-400 text-black'
                          : 'border-zinc-700 bg-zinc-900'
                      }`}
                    >
                      {activePreset.followTrajectory && <Check className="w-3 h-3 stroke-[3]" />}
                    </div>
                  </div>
                </div>
              </div>
            )}

            {activeTab === 'dynamics' && (
              <div className="space-y-2.5">
                <div className={`text-[10px] font-bold uppercase tracking-wider text-amber-400 mb-1`}>
                  Modulação por Pressão & Dinâmica (SAI / CSP)
                </div>

                <div className="p-2 rounded-[6px] bg-zinc-900/60 border border-zinc-800 space-y-0.5">
                  <div className="text-[11px] font-medium text-zinc-200">Estabilizador de Traço</div>
                  <div className="text-[10px] text-zinc-400">
                    Suavização física contínua IIR + Spline C¹ (filtra tremores da mão e arredonda curvas rápidas)
                  </div>
                </div>

                <CompactSlider
                  prefix="Força:"
                  value={Math.round((activePreset.stabilizer ?? 0.20) * 100)}
                  min={0}
                  max={95}
                  unit="%"
                  ariaLabel="Estabilizador de Traço"
                  theme={theme}
                  onChange={(pct) =>
                    bridge.updateActivePreset({
                      stabilizer: pct / 100,
                      stabilizerEnabled: true,
                    })
                  }
                />

                <div className="pt-1 pb-1 space-y-1.5">
                  <div className="flex items-center justify-between text-[11px]">
                    <span className="font-medium text-zinc-300">Arremate Final (Tapering):</span>
                    <span className="text-[10px] text-amber-400 font-bold uppercase">
                      {activePreset.endTaperMode === 'curved'
                        ? 'Curvo Suave (CSP)'
                        : activePreset.endTaperMode === 'natural'
                        ? 'Natural (Estilo SAI)'
                        : 'Desligado (Corte Seco)'}
                    </span>
                  </div>
                  <div className="grid grid-cols-3 gap-1.5">
                    <button
                      type="button"
                      onClick={() => bridge.updateActivePreset({ endTaperMode: 'none' })}
                      className={`py-1.5 px-2 rounded-[5px] border text-center text-[10px] transition-colors ${
                        (activePreset.endTaperMode ?? 'none') === 'none'
                          ? 'bg-amber-500/20 text-amber-300 border-amber-500/50 font-bold'
                          : `${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary} hover:text-white`
                      }`}
                      title="Padrão OFF (Corte Seco): O traço cessa imediatamente sem arremates adicionais"
                    >
                      Desligado (Off)
                    </button>
                    <button
                      type="button"
                      onClick={() => bridge.updateActivePreset({ endTaperMode: 'natural' })}
                      className={`py-1.5 px-2 rounded-[5px] border text-center text-[10px] transition-colors ${
                        activePreset.endTaperMode === 'natural'
                          ? 'bg-amber-500/20 text-amber-300 border-amber-500/50 font-bold'
                          : `${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary} hover:text-white`
                      }`}
                      title="Padrão PaintTool SAI: O traço cessa organicamente onde a ponta estabilizada estava, sem chicotes retos ou artificiais"
                    >
                      Estilo SAI (Natural)
                    </button>
                    <button
                      type="button"
                      onClick={() => bridge.updateActivePreset({ endTaperMode: 'curved' })}
                      className={`py-1.5 px-2 rounded-[5px] border text-center text-[10px] transition-colors ${
                        activePreset.endTaperMode === 'curved'
                          ? 'bg-amber-500/20 text-amber-300 border-amber-500/50 font-bold'
                          : `${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary} hover:text-white`
                      }`}
                      title="Estilo Clip Studio Paint: Afunila a pressão seguindo suavemente a curvatura tangencial C1 da spline"
                    >
                      Curvo Suave (CSP)
                    </button>
                  </div>
                </div>

                {activePreset.endTaperMode === 'curved' && (
                  <CompactSlider
                    prefix="Comprimento Arremate:"
                    value={activePreset.endTaperLength ?? 25}
                    min={5}
                    max={80}
                    unit="px"
                    ariaLabel="Comprimento do Arremate Curvo"
                    theme={theme}
                    onChange={(len) => bridge.updateActivePreset({ endTaperLength: len })}
                  />
                )}

                <CompactSlider
                  prefix="Tamanho Mínimo:"
                  value={Math.round((activePreset.minSizeRatio ?? 0.0) * 100)}
                  min={0}
                  max={100}
                  unit="%"
                  ariaLabel="Tamanho Mínimo da Ponta"
                  theme={theme}
                  onChange={(pct) => bridge.updateActivePreset({ minSizeRatio: pct / 100 })}
                />

                <CompactSlider
                  prefix="Opacidade Mínima:"
                  value={Math.round((activePreset.minOpacityRatio ?? 0.0) * 100)}
                  min={0}
                  max={100}
                  unit="%"
                  ariaLabel="Opacidade Mínima"
                  theme={theme}
                  onChange={(pct) => bridge.updateActivePreset({ minOpacityRatio: pct / 100 })}
                />

                <CompactSlider
                  prefix="Velocidade > Fluxo:"
                  value={Math.round((activePreset.velocityToFlow ?? 0.0) * 100)}
                  min={0}
                  max={100}
                  unit="%"
                  ariaLabel="Atenuação de Fluxo por Velocidade"
                  theme={theme}
                  onChange={(pct) => bridge.updateActivePreset({ velocityToFlow: pct / 100 })}
                />

                <CompactSlider
                  prefix="Partículas Scatter:"
                  value={activePreset.scatterCount ?? 1}
                  min={1}
                  max={16}
                  unit="un"
                  ariaLabel="Partículas de Dispersão Scatter"
                  theme={theme}
                  onChange={(count) => bridge.updateActivePreset({ scatterCount: count })}
                />

                {(activePreset.scatterCount ?? 1) > 1 && (
                  <CompactSlider
                    prefix="Raio Dispersão:"
                    value={Math.round((activePreset.scatterRadius ?? 1.0) * 100)}
                    min={10}
                    max={300}
                    unit="%"
                    ariaLabel="Raio de Dispersão Scatter"
                    theme={theme}
                    onChange={(pct) => bridge.updateActivePreset({ scatterRadius: pct / 100 })}
                  />
                )}

                <div className="pt-1.5 space-y-2">
                  <label className="text-[11px] font-bold block text-zinc-300">
                    Chaves de Sensibilidade de Hardware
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

            {activeTab === 'material_physics' && (
              <div className="space-y-3">
                <div className={`text-[10px] font-bold uppercase tracking-wider text-amber-400 mb-1`}>
                  Motor Físico do Material
                </div>

                <div className="grid grid-cols-3 gap-1.5">
                  {engineOptions.map((opt) => {
                    const isCur = currentEngine === opt.id;
                    return (
                      <button
                        key={opt.id}
                        type="button"
                        onClick={() => bridge.updateActivePreset({ engineType: opt.id })}
                        className={`p-2 rounded-[6px] border text-left flex flex-col justify-between transition-colors ${
                          isCur
                            ? `${theme.accentBg} text-white border-transparent font-bold shadow-sm`
                            : `${theme.surfaceSubtle} ${theme.borderSolid} ${theme.textSecondary} hover:${theme.textPrimary}`
                        }`}
                      >
                        <span className="text-[11px] truncate">{opt.label}</span>
                        <span className={`text-[9px] leading-tight line-clamp-1 mt-0.5 ${isCur ? 'text-zinc-900 font-semibold' : theme.textMuted}`}>
                          {opt.desc}
                        </span>
                      </button>
                    );
                  })}
                </div>

                <div className={`pt-2 border-t ${theme.borderSolid} space-y-2.5`}>
                  <div className="text-[10px] font-bold uppercase tracking-wider text-amber-400">
                    Parâmetros Específicos &middot; {engineOptions.find(o => o.id === currentEngine)?.label}
                  </div>

                  {currentEngine === 'inker' && (
                    <div className={`text-[11px] leading-relaxed ${theme.textMuted} p-2.5 rounded-[6px] ${theme.surfaceSubtle} border ${theme.borderSolid}`}>
                      O Inker utiliza a Lei de Afinamento Paint Tool SAI / Clip Studio Paint: afinamento estritamente controlado pela pressão do stylus e tamanho mínimo da ponta (0% = agulha fina). Sem atraso artificial de rabo ou chicote.
                    </div>
                  )}

                  {currentEngine === 'pencil' && (
                    <div className="space-y-2">
                      <CompactSlider
                        prefix="Dureza Grafite (6B-2H):"
                        value={Math.round((activePreset.pencilParams?.graphiteHardness ?? 0.5) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Dureza do Grafite"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            pencilParams: {
                              graphiteHardness: pct / 100,
                              tiltShadingEnabled: activePreset.pencilParams?.tiltShadingEnabled ?? true,
                            },
                          })
                        }
                      />
                      <p className={`text-[10px] ${theme.textMuted}`}>
                        0% = 6B macio e escuro &middot; 100% = 2H duro e metálico. O grafite deposita pigmento nos picos microscópicos da textura de papel.
                      </p>
                    </div>
                  )}

                  {currentEngine === 'marker' && (
                    <div className="space-y-2">
                      <CompactSlider
                        prefix="Solvente (Álcool):"
                        value={Math.round((activePreset.markerParams?.solventWetness ?? 0.4) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Solvente do Marcador"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            markerParams: {
                              solventWetness: pct / 100,
                              edgeDarkening: activePreset.markerParams?.edgeDarkening ?? 0.5,
                            },
                          })
                        }
                      />
                      <CompactSlider
                        prefix="Borda Escurecida:"
                        value={Math.round((activePreset.markerParams?.edgeDarkening ?? 0.5) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Borda Escurecida do Marcador"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            markerParams: {
                              solventWetness: activePreset.markerParams?.solventWetness ?? 0.4,
                              edgeDarkening: pct / 100,
                            },
                          })
                        }
                      />
                      <p className={`text-[10px] ${theme.textMuted}`}>
                        Simula o vidrado de álcool com StrokeInkLedger: camadas contínuas acumulam transparência sem queimar para lama preta.
                      </p>
                    </div>
                  )}

                  {currentEngine === 'watercolor' && (
                    <div className="space-y-2">
                      <CompactSlider
                        prefix="Nível de Água:"
                        value={Math.round((activePreset.watercolorParams?.waterLevel ?? 0.7) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Nível de Água da Aquarela"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            watercolorParams: {
                              ...(activePreset.watercolorParams ?? {
                                waterLevel: 0.7,
                                pigmentBleed: 0.45,
                                fringeIntensity: 0.65,
                                granulation: 0.55,
                              }),
                              waterLevel: pct / 100,
                            },
                          })
                        }
                      />
                      <CompactSlider
                        prefix="Sangria Capilar:"
                        value={Math.round((activePreset.watercolorParams?.pigmentBleed ?? 0.45) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Sangria Capilar da Aquarela"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            watercolorParams: {
                              ...(activePreset.watercolorParams ?? {
                                waterLevel: 0.7,
                                pigmentBleed: 0.45,
                                fringeIntensity: 0.65,
                                granulation: 0.55,
                              }),
                              pigmentBleed: pct / 100,
                            },
                          })
                        }
                      />
                      <CompactSlider
                        prefix="Anel de Secagem:"
                        value={Math.round((activePreset.watercolorParams?.fringeIntensity ?? 0.65) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Anel de Secagem da Aquarela"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            watercolorParams: {
                              ...(activePreset.watercolorParams ?? {
                                waterLevel: 0.7,
                                pigmentBleed: 0.45,
                                fringeIntensity: 0.65,
                                granulation: 0.55,
                              }),
                              fringeIntensity: pct / 100,
                            },
                          })
                        }
                      />
                      <CompactSlider
                        prefix="Granulação do Papel:"
                        value={Math.round((activePreset.watercolorParams?.granulation ?? 0.55) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Granulação da Aquarela"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            watercolorParams: {
                              ...(activePreset.watercolorParams ?? {
                                waterLevel: 0.7,
                                pigmentBleed: 0.45,
                                fringeIntensity: 0.65,
                                granulation: 0.55,
                              }),
                              granulation: pct / 100,
                            },
                          })
                        }
                      />
                    </div>
                  )}

                  {currentEngine === 'oil_impasto' && (
                    <div className="space-y-2">
                      <CompactSlider
                        prefix="Relevo Impasto 3D:"
                        value={Math.round((activePreset.oilParams?.impastoDepth ?? 0.65) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Relevo Impasto 3D"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            oilParams: {
                              ...(activePreset.oilParams ?? {
                                impastoDepth: 0.65,
                                bristleGrooves: 0.55,
                                specularBrilliance: 0.45,
                                viscosity: 0.7,
                                paintDepletion: 0,
                              }),
                              impastoDepth: pct / 100,
                            },
                          })
                        }
                      />
                      <CompactSlider
                        prefix="Ranhuras de Cerdas:"
                        value={Math.round((activePreset.oilParams?.bristleGrooves ?? 0.55) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Ranhuras de Cerdas"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            oilParams: {
                              ...(activePreset.oilParams ?? {
                                impastoDepth: 0.65,
                                bristleGrooves: 0.55,
                                specularBrilliance: 0.45,
                                viscosity: 0.7,
                                paintDepletion: 0,
                              }),
                              bristleGrooves: pct / 100,
                            },
                          })
                        }
                      />
                      <CompactSlider
                        prefix="Brilho Especular:"
                        value={Math.round((activePreset.oilParams?.specularBrilliance ?? 0.45) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Brilho Especular"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            oilParams: {
                              ...(activePreset.oilParams ?? {
                                impastoDepth: 0.65,
                                bristleGrooves: 0.55,
                                specularBrilliance: 0.45,
                                viscosity: 0.7,
                                paintDepletion: 0,
                              }),
                              specularBrilliance: pct / 100,
                            },
                          })
                        }
                      />
                      <CompactSlider
                        prefix="Viscosidade:"
                        value={Math.round((activePreset.oilParams?.viscosity ?? 0.7) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Viscosidade da Pasta"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            oilParams: {
                              ...(activePreset.oilParams ?? {
                                impastoDepth: 0.65,
                                bristleGrooves: 0.55,
                                specularBrilliance: 0.45,
                                viscosity: 0.7,
                                paintDepletion: 0,
                              }),
                              viscosity: pct / 100,
                            },
                          })
                        }
                      />
                    </div>
                  )}

                  {currentEngine === 'smudge' && (
                    <div className="space-y-2">
                      <CompactSlider
                        prefix="Taxa de Mistura:"
                        value={Math.round((activePreset.smudgeParams?.mixRatio ?? 0.7) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Taxa de Mistura do Esfuminho"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            smudgeParams: {
                              ...(activePreset.smudgeParams ?? {
                                mixRatio: 0.7,
                                colorPickup: 0.75,
                                smudgeStretch: 0.6,
                              }),
                              mixRatio: pct / 100,
                            },
                          })
                        }
                      />
                      <CompactSlider
                        prefix="Captura de Pigmento:"
                        value={Math.round((activePreset.smudgeParams?.colorPickup ?? 0.75) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Captura de Pigmento"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            smudgeParams: {
                              ...(activePreset.smudgeParams ?? {
                                mixRatio: 0.7,
                                colorPickup: 0.75,
                                smudgeStretch: 0.6,
                              }),
                              colorPickup: pct / 100,
                            },
                          })
                        }
                      />
                      <CompactSlider
                        prefix="Arrasto do Traço:"
                        value={Math.round((activePreset.smudgeParams?.smudgeStretch ?? 0.6) * 100)}
                        min={0}
                        max={100}
                        unit="%"
                        ariaLabel="Arrasto do Traço"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            smudgeParams: {
                              ...(activePreset.smudgeParams ?? {
                                mixRatio: 0.7,
                                colorPickup: 0.75,
                                smudgeStretch: 0.6,
                              }),
                              smudgeStretch: pct / 100,
                            },
                          })
                        }
                      />
                    </div>
                  )}

                  {currentEngine === 'blur' && (
                    <div className="space-y-2">
                      <CompactSlider
                        prefix="Raio do Kernel:"
                        value={activePreset.blurParams?.blurRadius ?? 2}
                        min={1}
                        max={5}
                        unit="px"
                        ariaLabel="Raio do Kernel de Desfoque"
                        theme={theme}
                        onChange={(radius) =>
                          bridge.updateActivePreset({
                            blurParams: {
                              blurRadius: radius,
                              blurStrength: activePreset.blurParams?.blurStrength ?? 0.7,
                            },
                          })
                        }
                      />
                      <CompactSlider
                        prefix="Intensidade Desfoque:"
                        value={Math.round((activePreset.blurParams?.blurStrength ?? 0.7) * 100)}
                        min={1}
                        max={100}
                        unit="%"
                        ariaLabel="Intensidade do Desfoque"
                        theme={theme}
                        onChange={(pct) =>
                          bridge.updateActivePreset({
                            blurParams: {
                              blurRadius: activePreset.blurParams?.blurRadius ?? 2,
                              blurStrength: pct / 100,
                            },
                          })
                        }
                      />
                    </div>
                  )}

                  {currentEngine === 'standard' && (
                    <div className={`text-[11px] leading-relaxed ${theme.textMuted} p-2.5 rounded-[6px] ${theme.surfaceSubtle} border ${theme.borderSolid}`}>
                      Motor padrão de pintura acrílica com modulação de dureza de borda, opacidade, fluxo e textura.
                    </div>
                  )}

                  {currentEngine === 'eraser' && (
                    <div className={`text-[11px] leading-relaxed ${theme.textMuted} p-2.5 rounded-[6px] ${theme.surfaceSubtle} border ${theme.borderSolid}`}>
                      Borracha física com atenuação proporcional aos dabs sem alteração do matiz das camadas inferiores.
                    </div>
                  )}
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
              <div className="space-y-3">
                <div className={`text-[10px] font-bold uppercase tracking-wider text-amber-400 mb-1 flex items-center justify-between`}>
                  <div className="flex items-center gap-1.5">
                    <Layers className="w-3.5 h-3.5" />
                    <span>Galeria Visual de Texturas de Papel</span>
                  </div>
                  {activePreset.textureId !== 'none' && (
                    <span className="text-[9px] px-1.5 py-0.5 rounded bg-amber-500/20 text-amber-300 font-mono">
                      {Math.round(activePreset.textureStrength * 100)}% dente
                    </span>
                  )}
                </div>

                <div className="grid grid-cols-1 gap-2">
                  {textures.map((tex) => (
                    <TexturePreviewCard
                      key={tex.id}
                      descriptor={tex}
                      isSelected={activePreset.textureId === tex.id}
                      theme={theme}
                      onSelect={() =>
                        bridge.updateActivePreset({
                          textureId: tex.id,
                          textureStrength:
                            tex.id === 'none'
                              ? 0
                              : Math.max(0.4, activePreset.textureStrength > 0.05 ? activePreset.textureStrength : 0.65),
                        })
                      }
                    />
                  ))}
                </div>

                {activePreset.textureId !== 'none' && (
                  <div className="pt-2.5 mt-1 border-t border-zinc-800/80 space-y-2">
                    <CompactSlider
                      prefix="Intensidade do Grão:"
                      value={Math.round(activePreset.textureStrength * 100)}
                      min={1}
                      max={100}
                      unit="%"
                      ariaLabel="Intensidade do Grão"
                      theme={theme}
                      onChange={(pct) =>
                        bridge.updateActivePreset({ textureStrength: pct / 100 })
                      }
                    />
                  </div>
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
