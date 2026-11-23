/**
 * ARCcC Pillar 2 - UI Core: Studio Modal Dialogs (Lumenia V2 Design System)
 * Provides:
 * 1. `NewDocumentDialog` (2-Column Lumenia V2 layout: Left `PresetGallery` with interactive `PresetCard`s
 *    | Vertical Divider | Right properties form with `Dimensões do Canvas` & `Papel de Fundo (Layer 0)`
 *    + Footer with live Megapixel & RAM Estimator)
 * 2. `ExportDocumentDialog` (.lumen & .png with paper visibility, layer scope & scale)
 * 3. `DockLayoutManagerDialog` (Left & Right drawer panel ordering & side movement)
 */

import React, { useState } from 'react';
import {
  ArrowDown,
  ArrowUp,
  Brush,
  Check,
  Compass,
  Download,
  FileImage,
  FileJson,
  FilePlus2,
  FileText,
  Layers,
  LayoutPanelLeft,
  Monitor,
  Palette,
  RefreshCw,
  Sparkles,
  Square,
  X,
} from 'lucide-react';
import {
  ColorRGBA,
  ColorSpaceMode,
  CreateDocumentSpec,
  ExportRenderOptions,
  ICCProfileId,
  TextureDescriptor,
} from '../../infrastructure/bridge-client';
import { TranslationDictionary } from '../../utils/i18n';
import { FloatingPanelId, StudioThemeTokens } from '../../utils/theme';

export interface DockAssignmentState {
  readonly left: readonly FloatingPanelId[];
  readonly right: readonly FloatingPanelId[];
}

export { BrushStudioDialog } from './brush-studio-dialog';
export { PenCalibrationDialog } from './pen-calibration-dialog';
export { CurveLutDialog } from './curve-lut-dialog';

interface NewDocumentDialogProps {
  readonly isOpen: boolean;
  readonly textures: readonly TextureDescriptor[];
  readonly theme: StudioThemeTokens;
  readonly t: TranslationDictionary;
  readonly onClose: () => void;
  readonly onCreateDocument: (spec: CreateDocumentSpec) => void;
}

const PAPER_SWATCHES: readonly { label: string; color: ColorRGBA; hex: string }[] = [
  { label: 'Marfim Quente', color: { r: 250, g: 247, b: 240, a: 255 }, hex: '#FAF7F0' },
  { label: 'Branco Puro', color: { r: 255, g: 255, b: 255, a: 255 }, hex: '#FFFFFF' },
  { label: 'Pergaminho', color: { r: 242, g: 232, b: 213, a: 255 }, hex: '#F2E8D5' },
  { label: 'Cinza Neutro', color: { r: 128, g: 128, b: 128, a: 255 }, hex: '#808080' },
  { label: 'Carvão Escuro', color: { r: 34, g: 37, b: 42, a: 255 }, hex: '#22252A' },
];

const SIZE_PRESETS: readonly {
  id: string;
  label: string;
  desc: string;
  width: number;
  height: number;
  dpi: number;
  icon: 'screen' | 'square' | 'doc';
}[] = [
  {
    id: 'studio_std',
    label: 'Estúdio Padrão (1024 × 768)',
    desc: 'Proporção 4:3 • Ilustração Digital',
    width: 1024,
    height: 768,
    dpi: 300,
    icon: 'screen',
  },
  {
    id: 'hd_wide',
    label: 'HD Widescreen (1280 × 720)',
    desc: 'Proporção 16:9 • Concept & Telas',
    width: 1280,
    height: 720,
    dpi: 300,
    icon: 'screen',
  },
  {
    id: 'square_art',
    label: 'Quadrado Editorial (1024 × 1024)',
    desc: 'Proporção 1:1 • Arte & Redes',
    width: 1024,
    height: 1024,
    dpi: 300,
    icon: 'square',
  },
  {
    id: 'portrait_art',
    label: 'Retrato Ilustração (768 × 1024)',
    desc: 'Proporção 3:4 • Pôster & Mangá',
    width: 768,
    height: 1024,
    dpi: 300,
    icon: 'doc',
  },
  {
    id: 'pro_large',
    label: 'Tela Grande Pro (1600 × 1200)',
    desc: 'Alta Resolução • Pintura Detalhada',
    width: 1600,
    height: 1200,
    dpi: 300,
    icon: 'screen',
  },
];

function estimateRamUsageMb(width: number, height: number, numLayers: number = 3): number {
  const bytesPerPixel = 4;
  const canvasBytes = width * height * bytesPerPixel;
  const totalBytes = canvasBytes * (numLayers + 1.5);
  return totalBytes / (1024 * 1024);
}

export const NewDocumentDialog: React.FC<NewDocumentDialogProps> = ({
  isOpen,
  textures,
  theme,
  t,
  onClose,
  onCreateDocument,
}) => {
  const [name, setName] = useState<string>('Sem Título-1');
  const [width, setWidth] = useState<number>(1024);
  const [height, setHeight] = useState<number>(768);
  const [dpi, setDpi] = useState<number>(300);
  const [paperColor, setPaperColor] = useState<ColorRGBA>({ r: 250, g: 247, b: 240, a: 255 });
  const [paperVisible, setPaperVisible] = useState<boolean>(true);
  const [paperTextureId, setPaperTextureId] = useState<string>('none');
  const [paperTextureStrength, setPaperTextureStrength] = useState<number>(0.35);
  const [colorSpace, setColorSpace] = useState<ColorSpaceMode>(ColorSpaceMode.LINEAR_LIGHT);
  const [iccProfile, setIccProfile] = useState<ICCProfileId>(ICCProfileId.SRGB_IEC61966);
  const [seedStarterArtwork, setSeedStarterArtwork] = useState<boolean>(false);

  if (!isOpen) return null;

  const paperHex = `#${paperColor.r.toString(16).padStart(2, '0')}${paperColor.g
    .toString(16)
    .padStart(2, '0')}${paperColor.b.toString(16).padStart(2, '0')}`;

  const megapixels = ((width * height) / 1_000_000).toFixed(1);
  const estimatedRamMb = estimateRamUsageMb(width, height, 3).toFixed(1);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    onCreateDocument({
      name: name.trim() || 'Sem Título',
      width: Math.max(64, Math.min(4096, width)),
      height: Math.max(64, Math.min(4096, height)),
      dpi,
      paperColor,
      paperVisible,
      paperTextureId,
      paperTextureStrength: paperTextureId === 'none' ? 0 : paperTextureStrength,
      colorSpace,
      iccProfile,
      seedStarterArtwork,
    });
    onClose();
  };

  return (
    <div
      data-testid="new-document-dialog-backdrop"
      className="fixed inset-0 z-[200] flex items-center justify-center bg-black/75 p-4"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        data-testid="new-document-dialog"
        className={`w-full max-w-[760px] rounded-[10px] ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} shadow-2xl select-none overflow-hidden`}
      >
        {/* DialogTitleBar (38px tall) */}
        <div
          className={`h-[38px] flex items-center justify-between px-4 border-b ${theme.borderSolid} ${theme.panelHeaderBg}`}
        >
          <div className="flex items-center gap-2">
            <FilePlus2 className="w-4 h-4 text-amber-400" />
            <h2 className="text-xs font-bold tracking-wider uppercase">{t.dialogs.newDocTitle}</h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className={`w-[26px] h-[26px] rounded-[6px] flex items-center justify-center ${theme.textSecondary} hover:bg-rose-500 hover:text-white transition-colors`}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="p-4 space-y-3.5 text-xs">
          {/* 2-Column Content Split: Left PresetGallery | 1px Divider | Right Details Form */}
          <div className="flex items-stretch gap-3.5">
            {/* LEFT COLUMN: PRESET GALLERY (`PresetGallery` + `PresetCard`s) */}
            <div className="w-[300px] shrink-0 flex flex-col gap-2">
              <div className="flex items-center justify-between">
                <span className={`text-[10px] font-bold uppercase tracking-wider ${theme.textMuted}`}>
                  PRESETS DE PROJETO
                </span>
                <select
                  data-testid="new-doc-preset-select"
                  aria-label={t.dialogs.newDocPreset}
                  value={`${width}x${height}`}
                  onChange={(e) => {
                    const found = SIZE_PRESETS.find(
                      (p) => `${p.width}x${p.height}` === e.target.value
                    );
                    if (found) {
                      setWidth(found.width);
                      setHeight(found.height);
                      setDpi(found.dpi);
                    }
                  }}
                  className={`h-6 px-1.5 text-[10px] rounded-[4px] ${theme.surfaceSubtle} border ${theme.borderSolid} ${theme.textSecondary}`}
                >
                  {SIZE_PRESETS.map((p) => (
                    <option key={p.id} value={`${p.width}x${p.height}`}>
                      {p.label}
                    </option>
                  ))}
                  <option value={`${width}x${height}`}>
                    Personalizado ({width} × {height})
                  </option>
                </select>
              </div>

              <div className="space-y-1.5 max-h-[340px] overflow-y-auto pr-0.5">
                {(() => {
                  const hasExactMatch = SIZE_PRESETS.some(
                    (p) => p.width === width && p.height === height
                  );
                  return SIZE_PRESETS.map((preset) => {
                    const isMatched = hasExactMatch
                      ? width === preset.width && height === preset.height
                      : width === preset.height && height === preset.width;
                    return (
                      <button
                        key={preset.id}
                        type="button"
                        data-testid={`preset-card-${preset.id}`}
                        onClick={() => {
                          setWidth(preset.width);
                          setHeight(preset.height);
                          setDpi(preset.dpi);
                        }}
                      className={`w-full h-[56px] px-2.5 py-1.5 rounded-[6px] text-left flex items-center gap-2.5 border transition-colors ${
                        isMatched
                          ? `${theme.accentBorder} bg-blue-500/10 ring-1 ring-blue-500/40`
                          : `${theme.surfaceSubtle} ${theme.borderSolid} hover:border-amber-400/70`
                      }`}
                    >
                      <div
                        className={`w-[30px] h-[30px] rounded-[6px] shrink-0 flex items-center justify-center ${
                          isMatched ? `${theme.accentBg} text-white` : `${theme.panelBg} ${theme.textSecondary}`
                        }`}
                      >
                        {preset.icon === 'square' ? (
                          <Square className="w-3.5 h-3.5" />
                        ) : preset.icon === 'doc' ? (
                          <FileText className="w-3.5 h-3.5" />
                        ) : (
                          <Monitor className="w-3.5 h-3.5" />
                        )}
                      </div>

                      <div className="min-w-0 flex-1">
                        <div className="flex items-center justify-between gap-1.5">
                          <span className="text-[11px] font-bold truncate">
                            {preset.label.split(' (')[0]}
                          </span>
                          <span className="px-1.5 py-0.2 rounded-[3px] text-[9px] font-semibold bg-blue-500/15 text-blue-400 shrink-0">
                            {preset.dpi} DPI
                          </span>
                        </div>
                        <div className={`text-[10px] ${theme.textMuted} truncate mt-0.5`}>
                          {preset.width} × {preset.height} px • {preset.desc}
                        </div>
                      </div>
                    </button>
                  );
                  });
                })()}
              </div>
            </div>

            {/* Vertical Divider */}
            <div className={`w-[1px] ${theme.surfaceSubtle} border-l ${theme.borderSolid} shrink-0`} />

            {/* RIGHT COLUMN: DOCUMENT PROPERTIES FORM */}
            <div className="flex-1 min-w-0 flex flex-col gap-2.5">
              {/* 1. Nome do Documento */}
              <div className="flex items-center gap-2">
                <label className="text-[11px] font-bold shrink-0">{t.dialogs.newDocName}:</label>
                <input
                  data-testid="new-doc-name-input"
                  type="text"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  className={`flex-1 h-[26px] px-2 rounded-[4px] ${theme.surfaceSubtle} border ${theme.borderSolid} ${theme.textPrimary} text-[11px] focus:outline-none focus:border-amber-500`}
                />
              </div>

              {/* 2. Grupo: Dimensões do Canvas */}
              <div
                className={`p-2.5 rounded-[8px] border ${theme.borderSolid} ${theme.surfaceSubtle} space-y-2`}
              >
                <div className="text-[10px] font-bold uppercase tracking-wider text-amber-400">
                  Dimensões do Canvas
                </div>

                {/* Largura + Botão Swap ⤨ + Altura */}
                <div className="flex items-end gap-2">
                  <div className="flex-1">
                    <label className={`block text-[10px] ${theme.textSecondary} mb-0.5`}>
                      {t.dialogs.newDocWidth}:
                    </label>
                    <input
                      data-testid="new-doc-width-input"
                      type="number"
                      min={64}
                      max={4096}
                      value={width}
                      onChange={(e) => setWidth(Number(e.target.value) || 1024)}
                      className={`w-full h-[26px] px-2 rounded-[4px] font-mono ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} text-[11px]`}
                    />
                  </div>

                  <button
                    type="button"
                    title="Alternar Orientação (Paisagem ⤨ Retrato)"
                    aria-label="Alternar Orientação"
                    onClick={() => {
                      setWidth(height);
                      setHeight(width);
                    }}
                    className={`w-[30px] h-[26px] rounded-[4px] shrink-0 flex items-center justify-center border ${theme.borderSolid} ${theme.panelBg} ${theme.textSecondary} hover:border-amber-400 hover:${theme.textPrimary}`}
                  >
                    <RefreshCw className="w-3.5 h-3.5" />
                  </button>

                  <div className="flex-1">
                    <label className={`block text-[10px] ${theme.textSecondary} mb-0.5`}>
                      {t.dialogs.newDocHeight}:
                    </label>
                    <input
                      data-testid="new-doc-height-input"
                      type="number"
                      min={64}
                      max={4096}
                      value={height}
                      onChange={(e) => setHeight(Number(e.target.value) || 768)}
                      className={`w-full h-[26px] px-2 rounded-[4px] font-mono ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} text-[11px]`}
                    />
                  </div>
                </div>

                {/* Resolução DPI, Espaço de Cor & Perfil ICC */}
                <div className="grid grid-cols-3 gap-2 pt-0.5">
                  <div>
                    <label className={`block text-[10px] ${theme.textSecondary} mb-0.5`}>
                      {t.dialogs.newDocDpi}:
                    </label>
                    <select
                      data-testid="new-doc-dpi-select"
                      value={dpi}
                      onChange={(e) => setDpi(Number(e.target.value))}
                      className={`w-full h-[24px] px-1.5 rounded-[4px] font-mono ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} text-[11px]`}
                    >
                      <option value={72}>72 DPI</option>
                      <option value={150}>150 DPI</option>
                      <option value={300}>300 DPI</option>
                      <option value={600}>600 DPI</option>
                    </select>
                  </div>

                  <div>
                    <label className={`block text-[10px] ${theme.textSecondary} mb-0.5`}>
                      {t.dialogs.newDocColorSpace}:
                    </label>
                    <select
                      value={colorSpace}
                      onChange={(e) => setColorSpace(e.target.value as ColorSpaceMode)}
                      className={`w-full h-[24px] px-1.5 rounded-[4px] ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} text-[11px]`}
                    >
                      <option value={ColorSpaceMode.LINEAR_LIGHT}>{t.topBar.colorSpaceLinear}</option>
                      <option value={ColorSpaceMode.SRGB_ENCODED}>{t.topBar.colorSpaceSrgb}</option>
                    </select>
                  </div>

                  <div>
                    <label className={`block text-[10px] ${theme.textSecondary} mb-0.5`}>
                      {t.dialogs.newDocIccProfile}:
                    </label>
                    <select
                      value={iccProfile}
                      onChange={(e) => setIccProfile(e.target.value as ICCProfileId)}
                      className={`w-full h-[24px] px-1.5 rounded-[4px] ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} text-[11px]`}
                    >
                      <option value={ICCProfileId.SRGB_IEC61966}>sRGB Padrão</option>
                      <option value={ICCProfileId.DISPLAY_P3}>Display P3</option>
                      <option value={ICCProfileId.ADOBE_RGB_1998}>Adobe RGB</option>
                    </select>
                  </div>
                </div>
              </div>

              {/* 3. Grupo: Papel de Fundo (Layer 0) */}
              <div
                className={`p-2.5 rounded-[8px] border ${theme.borderSolid} ${theme.surfaceSubtle} space-y-2`}
              >
                <div className="flex items-center justify-between">
                  <span className="text-[10px] font-bold uppercase tracking-wider text-amber-400">
                    Papel de Fundo (Layer 0)
                  </span>
                  <label className="flex items-center gap-1.5 cursor-pointer text-[10px]">
                    <input
                      type="checkbox"
                      checked={paperVisible}
                      onChange={(e) => setPaperVisible(e.target.checked)}
                      className="accent-amber-500"
                    />
                    <span>Papel Visível</span>
                  </label>
                </div>

                {/* Swatches de Cor do Papel */}
                <div className="flex items-center gap-1.5 flex-wrap">
                  {PAPER_SWATCHES.map((sw) => {
                    const isSelected =
                      paperColor.r === sw.color.r &&
                      paperColor.g === sw.color.g &&
                      paperColor.b === sw.color.b;
                    return (
                      <button
                        key={sw.label}
                        type="button"
                        onClick={() => setPaperColor(sw.color)}
                        className={`h-6 px-2 rounded-[4px] flex items-center gap-1.5 border text-[10px] transition-colors ${
                          isSelected
                            ? 'border-amber-400 bg-amber-500/15 font-semibold'
                            : `${theme.borderSolid} ${theme.panelBg}`
                        }`}
                      >
                        <span
                          className="w-3 h-3 rounded-[2px] border border-black/40 inline-block"
                          style={{ backgroundColor: sw.hex }}
                        />
                        <span>{sw.label}</span>
                      </button>
                    );
                  })}
                  <input
                    data-testid="new-doc-paper-color-input"
                    type="color"
                    value={paperHex}
                    onChange={(e) => {
                      const hex = e.target.value.replace('#', '');
                      if (hex.length === 6) {
                        setPaperColor({
                          r: parseInt(hex.slice(0, 2), 16),
                          g: parseInt(hex.slice(2, 4), 16),
                          b: parseInt(hex.slice(4, 6), 16),
                          a: 255,
                        });
                      }
                    }}
                    className="w-6 h-6 p-0 border border-zinc-600 rounded-[4px] cursor-pointer bg-transparent"
                  />
                </div>

                {/* Textura do Papel & Intensidade */}
                <div className="grid grid-cols-2 gap-2 pt-0.5">
                  <div>
                    <label className={`block text-[10px] ${theme.textSecondary} mb-0.5`}>
                      {t.dialogs.newDocPaperTexture}:
                    </label>
                    <select
                      data-testid="new-doc-paper-texture-select"
                      value={paperTextureId}
                      onChange={(e) => setPaperTextureId(e.target.value)}
                      className={`w-full h-[24px] px-1.5 rounded-[4px] ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} text-[11px]`}
                    >
                      {textures.map((tex) => (
                        <option key={tex.id} value={tex.id}>
                          {tex.name}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div>
                    <div className="flex justify-between mb-0.5">
                      <label className={`text-[10px] ${theme.textSecondary}`}>
                        {t.dialogs.newDocPaperStrength}:
                      </label>
                      <span className="font-mono text-[10px]">
                        {paperTextureId === 'none'
                          ? '0%'
                          : `${Math.round(paperTextureStrength * 100)}%`}
                      </span>
                    </div>
                    <input
                      data-testid="new-doc-paper-strength-slider"
                      type="range"
                      min={0}
                      max={1}
                      step={0.05}
                      disabled={paperTextureId === 'none'}
                      value={paperTextureStrength}
                      onChange={(e) => setPaperTextureStrength(Number(e.target.value))}
                      className="w-full accent-amber-500 disabled:opacity-40"
                    />
                  </div>
                </div>
              </div>

              {/* Starter Artwork Option */}
              <label
                className={`flex items-center gap-2 px-2.5 py-1.5 rounded-[6px] ${theme.surfaceSubtle} border ${theme.borderSolid} cursor-pointer`}
              >
                <input
                  data-testid="new-doc-starter-checkbox"
                  type="checkbox"
                  checked={seedStarterArtwork}
                  onChange={(e) => setSeedStarterArtwork(e.target.checked)}
                  className="accent-amber-500"
                />
                <Sparkles className="w-3.5 h-3.5 text-amber-400 shrink-0" />
                <span className="text-[11px]">{t.dialogs.newDocStarterArtwork}</span>
              </label>
            </div>
          </div>

          {/* Footer: Dynamic Megapixel & RAM Estimator + Action Buttons */}
          <div
            className={`flex items-center justify-between pt-2.5 border-t ${theme.borderSolid}`}
          >
            <span
              data-testid="new-doc-ram-estimate"
              className={`text-[10px] font-mono ${theme.textMuted}`}
            >
              {megapixels} Megapixels (8-bit) • RAM estimada: ~{estimatedRamMb} MB (3 camadas)
            </span>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={onClose}
                className={`h-[30px] px-4 rounded-[6px] border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary} font-semibold`}
              >
                {t.dialogs.newDocCancel}
              </button>
              <button
                data-testid="new-doc-submit-btn"
                type="submit"
                className="h-[30px] px-4 rounded-[6px] bg-amber-500 text-zinc-950 font-bold hover:bg-amber-400 transition-colors flex items-center gap-1.5"
              >
                <Check className="w-3.5 h-3.5" />
                <span>{t.dialogs.newDocCreate}</span>
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
};

interface ExportDocumentDialogProps {
  readonly isOpen: boolean;
  readonly defaultName: string;
  readonly canvasWidth: number;
  readonly canvasHeight: number;
  readonly defaultPaperVisible: boolean;
  readonly theme: StudioThemeTokens;
  readonly t: TranslationDictionary;
  readonly onClose: () => void;
  readonly onConfirmExport: (
    format: 'lumen' | 'png',
    filename: string,
    options: ExportRenderOptions
  ) => void;
}

export const ExportDocumentDialog: React.FC<ExportDocumentDialogProps> = ({
  isOpen,
  defaultName,
  canvasWidth,
  canvasHeight,
  defaultPaperVisible,
  theme,
  t,
  onClose,
  onConfirmExport,
}) => {
  const [filename, setFilename] = useState<string>(defaultName || 'aladyn-studio');
  const [format, setFormat] = useState<'lumen' | 'png'>('png');
  const [includePaper, setIncludePaper] = useState<boolean>(defaultPaperVisible);
  const [onlyActiveLayer, setOnlyActiveLayer] = useState<boolean>(false);
  const [scale, setScale] = useState<number>(1);

  if (!isOpen) return null;

  const outW = Math.max(1, Math.round(canvasWidth * scale));
  const outH = Math.max(1, Math.round(canvasHeight * scale));

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const cleanName = (filename.trim() || 'aladyn-studio').replace(/\.(lumen|png)$/i, '');
    onConfirmExport(format, cleanName, {
      includePaper,
      onlyActiveLayer,
      scale,
    });
    onClose();
  };

  return (
    <div
      data-testid="export-document-dialog-backdrop"
      className="fixed inset-0 z-[200] flex items-center justify-center bg-black/75 p-4"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        data-testid="export-document-dialog"
        className={`w-full max-w-[540px] rounded-[10px] ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} shadow-2xl select-none overflow-hidden`}
      >
        <div
          className={`h-[38px] flex items-center justify-between px-4 border-b ${theme.borderSolid} ${theme.panelHeaderBg}`}
        >
          <div className="flex items-center gap-2">
            <Download className="w-4 h-4 text-amber-400" />
            <h2 className="text-xs font-bold uppercase tracking-wider">{t.dialogs.exportTitle}</h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className={`w-[26px] h-[26px] rounded-[6px] flex items-center justify-center ${theme.textSecondary} hover:bg-rose-500 hover:text-white transition-colors`}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="p-5 space-y-4 text-xs">
          <div>
            <label
              className={`block text-[10px] font-semibold uppercase tracking-wider ${theme.textMuted} mb-1`}
            >
              {t.dialogs.exportFilename}
            </label>
            <div className="flex items-center">
              <input
                data-testid="export-filename-input"
                type="text"
                value={filename}
                onChange={(e) => setFilename(e.target.value)}
                className={`flex-1 h-8 px-2.5 rounded-l-[6px] ${theme.surfaceSubtle} border ${theme.borderSolid} ${theme.textPrimary} text-xs focus:outline-none focus:border-amber-500`}
              />
              <span
                className={`h-8 px-3 rounded-r-[6px] flex items-center font-mono text-xs border border-l-0 ${theme.borderSolid} ${theme.panelHeaderBg} text-amber-400`}
              >
                .{format}
              </span>
            </div>
          </div>

          <div className="space-y-2">
            <label
              className={`block text-[10px] font-semibold uppercase tracking-wider ${theme.textMuted}`}
            >
              {t.dialogs.exportFormat}
            </label>

            <div className="grid grid-cols-2 gap-3">
              <button
                data-testid="export-format-png-btn"
                type="button"
                onClick={() => setFormat('png')}
                className={`p-3 rounded-[8px] text-left border transition-colors ${
                  format === 'png'
                    ? 'border-amber-400 bg-amber-500/10'
                    : `${theme.borderSolid} ${theme.surfaceSubtle}`
                }`}
              >
                <div className="flex items-center gap-2 font-semibold mb-1">
                  <FileImage className="w-4 h-4 text-amber-400" />
                  <span>{t.dialogs.exportFormatPngTitle}</span>
                </div>
                <p className={`text-[11px] leading-relaxed ${theme.textMuted}`}>
                  {t.dialogs.exportFormatPngDesc}
                </p>
              </button>

              <button
                data-testid="export-format-lumen-btn"
                type="button"
                onClick={() => setFormat('lumen')}
                className={`p-3 rounded-[8px] text-left border transition-colors ${
                  format === 'lumen'
                    ? 'border-amber-400 bg-amber-500/10'
                    : `${theme.borderSolid} ${theme.surfaceSubtle}`
                }`}
              >
                <div className="flex items-center gap-2 font-semibold mb-1">
                  <FileJson className="w-4 h-4 text-amber-400" />
                  <span>{t.dialogs.exportFormatLumenTitle}</span>
                </div>
                <p className={`text-[11px] leading-relaxed ${theme.textMuted}`}>
                  {t.dialogs.exportFormatLumenDesc}
                </p>
              </button>
            </div>
          </div>

          {format === 'png' && (
            <div
              className={`p-3.5 rounded-[8px] ${theme.surfaceSubtle} border ${theme.borderSolid} space-y-3`}
            >
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  data-testid="export-include-paper-checkbox"
                  type="checkbox"
                  checked={includePaper}
                  onChange={(e) => setIncludePaper(e.target.checked)}
                  className="accent-amber-500"
                />
                <span>{t.dialogs.exportIncludePaper}</span>
              </label>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label
                    className={`block text-[10px] font-semibold uppercase tracking-wider ${theme.textMuted} mb-1`}
                  >
                    {t.dialogs.exportScopeLabel}
                  </label>
                  <select
                    data-testid="export-scope-select"
                    value={onlyActiveLayer ? 'active' : 'all'}
                    onChange={(e) => setOnlyActiveLayer(e.target.value === 'active')}
                    className={`w-full h-8 px-2 rounded-[4px] ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} text-xs`}
                  >
                    <option value="all">{t.dialogs.exportScopeAllLayers}</option>
                    <option value="active">{t.dialogs.exportScopeActiveLayer}</option>
                  </select>
                </div>

                <div>
                  <label
                    className={`block text-[10px] font-semibold uppercase tracking-wider ${theme.textMuted} mb-1`}
                  >
                    {t.dialogs.exportScaleLabel} ({outW} × {outH} px)
                  </label>
                  <select
                    data-testid="export-scale-select"
                    value={scale}
                    onChange={(e) => setScale(Number(e.target.value))}
                    className={`w-full h-8 px-2 rounded-[4px] font-mono ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} text-xs`}
                  >
                    <option value={0.5}>
                      0.5x ({Math.round(canvasWidth * 0.5)} × {Math.round(canvasHeight * 0.5)})
                    </option>
                    <option value={1}>
                      1.0x ({canvasWidth} × {canvasHeight})
                    </option>
                    <option value={2}>
                      2.0x ({canvasWidth * 2} × {canvasHeight * 2})
                    </option>
                  </select>
                </div>
              </div>
            </div>
          )}

          <div className={`flex items-center justify-end gap-2.5 pt-2 border-t ${theme.borderSolid}`}>
            <button
              type="button"
              onClick={onClose}
              className={`h-8 px-4 rounded-[6px] border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary}`}
            >
              {t.dialogs.exportCancel}
            </button>
            <button
              data-testid="export-confirm-btn"
              type="submit"
              className="h-8 px-5 rounded-[6px] bg-amber-500 text-zinc-950 font-semibold hover:bg-amber-400 transition-colors flex items-center gap-1.5"
            >
              <Download className="w-3.5 h-3.5" />
              <span>{t.dialogs.exportConfirm}</span>
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};

interface DockLayoutManagerDialogProps {
  readonly isOpen: boolean;
  readonly dockAssignment: DockAssignmentState;
  readonly theme: StudioThemeTokens;
  readonly t: TranslationDictionary;
  readonly onClose: () => void;
  readonly onMovePanelSide: (panelId: FloatingPanelId, targetSide: 'left' | 'right') => void;
  readonly onReorderPanelInSide: (panelId: FloatingPanelId, direction: 'up' | 'down') => void;
  readonly onApplyPreset?: (preset: DockAssignmentState) => void;
}

const PANEL_METADATA: Record<
  FloatingPanelId,
  { title: string; desc: string; icon: React.ReactNode }
> = {
  color: {
    title: 'Roda de Cores & Harmonias',
    desc: 'Seletor HSV, anel de matiz, swatches e sliders RGB/HSV',
    icon: <Palette className="w-4 h-4 text-rose-400" />,
  },
  brush: {
    title: 'Pincel & Ferramentas',
    desc: 'Presets de pintura, preview do traço e dinâmica da caneta',
    icon: <Brush className="w-4 h-4 text-amber-400" />,
  },
  navigator: {
    title: 'Navegador & Câmera',
    desc: 'Miniatura da tela, zoom 100%, rotação e enquadramento',
    icon: <Compass className="w-4 h-4 text-sky-400" />,
  },
  layers: {
    title: 'Camadas & Papel',
    desc: 'Árvore hierárquica, modos de mesclagem e textura de papel',
    icon: <Layers className="w-4 h-4 text-emerald-400" />,
  },
};

export const DockLayoutManagerDialog: React.FC<DockLayoutManagerDialogProps> = ({
  isOpen,
  dockAssignment,
  theme,
  t,
  onClose,
  onMovePanelSide,
  onReorderPanelInSide,
}) => {
  if (!isOpen) return null;

  const handleApplyPreset = (layout: DockAssignmentState) => {
    // Transfer panels to match layout
    layout.left.forEach((pid) => onMovePanelSide(pid, 'left'));
    layout.right.forEach((pid) => onMovePanelSide(pid, 'right'));
  };

  return (
    <div
      data-testid="dock-manager-dialog-backdrop"
      className="fixed inset-0 z-[200] flex items-center justify-center bg-black/75 p-4 select-none"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        data-testid="dock-manager-dialog"
        className={`w-full max-w-[720px] rounded-[10px] ${theme.panelBg} border ${theme.borderSolid} ${theme.textPrimary} shadow-2xl flex flex-col overflow-hidden`}
      >
        {/* Title Bar */}
        <div
          className={`h-[38px] flex items-center justify-between px-4 border-b ${theme.borderSolid} ${theme.panelHeaderBg} shrink-0`}
        >
          <div className="flex items-center gap-2">
            <LayoutPanelLeft className="w-4 h-4 text-amber-400" />
            <h2 className="text-xs font-bold uppercase tracking-wider">
              {t.dialogs.dockManagerTitle}
            </h2>
          </div>
          <button
            type="button"
            data-testid="dock-manager-close-top-btn"
            onClick={onClose}
            className={`w-[26px] h-[26px] rounded-[6px] flex items-center justify-center ${theme.textSecondary} hover:bg-rose-500 hover:text-white transition-colors`}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>

        {/* Layout Presets Toolbar */}
        <div
          className={`px-4 py-2 border-b ${theme.borderSolid} ${theme.surfaceSubtle} flex items-center justify-between gap-2 shrink-0`}
        >
          <span className={`text-[10px] font-bold uppercase tracking-wider ${theme.textMuted}`}>
            Disposições Rápidas:
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() =>
                handleApplyPreset({
                  left: ['color', 'brush'],
                  right: ['navigator', 'layers'],
                })
              }
              className={`px-2.5 py-1 rounded-[4px] text-[10px] font-semibold border ${theme.borderSolid} ${theme.panelBg} hover:border-amber-400 text-zinc-200 transition-colors`}
            >
              Padrão Estúdio 2×2
            </button>
            <button
              type="button"
              onClick={() =>
                handleApplyPreset({
                  left: ['color', 'brush', 'layers', 'navigator'],
                  right: [],
                })
              }
              className={`px-2.5 py-1 rounded-[4px] text-[10px] font-semibold border ${theme.borderSolid} ${theme.panelBg} hover:border-amber-400 text-zinc-200 transition-colors`}
            >
              Foco Pintura (Tudo à Esquerda)
            </button>
            <button
              type="button"
              onClick={() =>
                handleApplyPreset({
                  left: [],
                  right: ['navigator', 'layers', 'color', 'brush'],
                })
              }
              className={`px-2.5 py-1 rounded-[4px] text-[10px] font-semibold border ${theme.borderSolid} ${theme.panelBg} hover:border-amber-400 text-zinc-200 transition-colors`}
            >
              Foco Composição (Tudo à Direita)
            </button>
          </div>
        </div>

        {/* 2-Column Body: Left Dock Drawer (Gaveta Esquerda) | Right Dock Drawer (Gaveta Direita) */}
        <div className="p-4 grid grid-cols-2 gap-4 text-xs overflow-y-auto max-h-[460px]">
          {/* Gaveta Esquerda */}
          <div
            className={`p-3.5 rounded-[8px] ${theme.surfaceSubtle} border ${theme.borderSolid} flex flex-col gap-2`}
          >
            <div className="flex items-center justify-between pb-2 border-b border-zinc-800/80">
              <div className="flex items-center gap-2">
                <span className="w-2 h-2 rounded-full bg-amber-400" />
                <span className="text-[11px] font-bold uppercase tracking-wider text-amber-400">
                  {t.dialogs.dockLeftSide}
                </span>
              </div>
              <span className={`text-[10px] font-mono ${theme.textMuted}`}>
                {dockAssignment.left.length} {dockAssignment.left.length === 1 ? 'painel' : 'painéis'}
              </span>
            </div>

            <div className="space-y-2 flex-1">
              {dockAssignment.left.length === 0 ? (
                <div className={`p-6 text-center text-xs ${theme.textMuted} italic`}>
                  Nenhum painel nesta gaveta.
                </div>
              ) : (
                dockAssignment.left.map((pid, idx) => {
                  const meta = PANEL_METADATA[pid];
                  return (
                    <div
                      key={pid}
                      className={`p-2.5 rounded-[6px] ${theme.panelBg} border ${theme.borderSolid} flex items-center justify-between gap-2 shadow-sm`}
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <div className="w-7 h-7 rounded-[5px] bg-black/25 flex items-center justify-center shrink-0">
                          {meta.icon}
                        </div>
                        <div className="min-w-0">
                          <div className="font-bold text-[11px] truncate">{meta.title}</div>
                          <div className={`text-[9px] ${theme.textMuted} truncate mt-0.5`}>
                            {meta.desc}
                          </div>
                        </div>
                      </div>

                      <div className="flex items-center gap-1 shrink-0">
                        <button
                          type="button"
                          disabled={idx === 0}
                          onClick={() => onReorderPanelInSide(pid, 'up')}
                          className={`p-1 rounded-[4px] border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary} disabled:opacity-30 transition-colors`}
                          title="Subir na gaveta"
                        >
                          <ArrowUp className="w-3 h-3" />
                        </button>
                        <button
                          type="button"
                          disabled={idx === dockAssignment.left.length - 1}
                          onClick={() => onReorderPanelInSide(pid, 'down')}
                          className={`p-1 rounded-[4px] border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary} disabled:opacity-30 transition-colors`}
                          title="Descer na gaveta"
                        >
                          <ArrowDown className="w-3 h-3" />
                        </button>
                        <button
                          data-testid={`dock-move-right-${pid}`}
                          type="button"
                          onClick={() => onMovePanelSide(pid, 'right')}
                          className={`px-2 py-1 rounded-[4px] text-[10px] font-semibold border border-amber-400/40 bg-amber-500/10 hover:bg-amber-500/20 text-amber-400 transition-colors`}
                          title="Mover para a gaveta direita"
                        >
                          → Dir
                        </button>
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </div>

          {/* Gaveta Direita */}
          <div
            className={`p-3.5 rounded-[8px] ${theme.surfaceSubtle} border ${theme.borderSolid} flex flex-col gap-2`}
          >
            <div className="flex items-center justify-between pb-2 border-b border-zinc-800/80">
              <div className="flex items-center gap-2">
                <span className="w-2 h-2 rounded-full bg-sky-400" />
                <span className="text-[11px] font-bold uppercase tracking-wider text-sky-400">
                  {t.dialogs.dockRightSide}
                </span>
              </div>
              <span className={`text-[10px] font-mono ${theme.textMuted}`}>
                {dockAssignment.right.length} {dockAssignment.right.length === 1 ? 'painel' : 'painéis'}
              </span>
            </div>

            <div className="space-y-2 flex-1">
              {dockAssignment.right.length === 0 ? (
                <div className={`p-6 text-center text-xs ${theme.textMuted} italic`}>
                  Nenhum painel nesta gaveta.
                </div>
              ) : (
                dockAssignment.right.map((pid, idx) => {
                  const meta = PANEL_METADATA[pid];
                  return (
                    <div
                      key={pid}
                      className={`p-2.5 rounded-[6px] ${theme.panelBg} border ${theme.borderSolid} flex items-center justify-between gap-2 shadow-sm`}
                    >
                      <div className="flex items-center gap-1 shrink-0">
                        <button
                          data-testid={`dock-move-left-${pid}`}
                          type="button"
                          onClick={() => onMovePanelSide(pid, 'left')}
                          className={`px-2 py-1 rounded-[4px] text-[10px] font-semibold border border-sky-400/40 bg-sky-500/10 hover:bg-sky-500/20 text-sky-400 transition-colors`}
                          title="Mover para a gaveta esquerda"
                        >
                          ← Esq
                        </button>
                        <button
                          type="button"
                          disabled={idx === 0}
                          onClick={() => onReorderPanelInSide(pid, 'up')}
                          className={`p-1 rounded-[4px] border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary} disabled:opacity-30 transition-colors`}
                          title="Subir na gaveta"
                        >
                          <ArrowUp className="w-3 h-3" />
                        </button>
                        <button
                          type="button"
                          disabled={idx === dockAssignment.right.length - 1}
                          onClick={() => onReorderPanelInSide(pid, 'down')}
                          className={`p-1 rounded-[4px] border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary} disabled:opacity-30 transition-colors`}
                          title="Descer na gaveta"
                        >
                          <ArrowDown className="w-3 h-3" />
                        </button>
                      </div>

                      <div className="flex items-center gap-2.5 min-w-0 text-right">
                        <div className="min-w-0">
                          <div className="font-bold text-[11px] truncate">{meta.title}</div>
                          <div className={`text-[9px] ${theme.textMuted} truncate mt-0.5`}>
                            {meta.desc}
                          </div>
                        </div>
                        <div className="w-7 h-7 rounded-[5px] bg-black/25 flex items-center justify-center shrink-0">
                          {meta.icon}
                        </div>
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </div>
        </div>

        {/* Footer */}
        <div
          className={`px-4 py-2.5 border-t ${theme.borderSolid} ${theme.panelHeaderBg} flex items-center justify-between shrink-0`}
        >
          <span className={`text-[10px] ${theme.textMuted}`}>
            Arraste botões entre as barras laterais no estúdio ou use os controles acima.
          </span>
          <button
            data-testid="dock-manager-close-btn"
            type="button"
            onClick={onClose}
            className="h-[28px] px-5 rounded-[6px] bg-amber-500 text-zinc-950 font-bold text-xs hover:bg-amber-400 transition-colors"
          >
            {t.dialogs.dockClose}
          </button>
        </div>
      </div>
    </div>
  );
};
