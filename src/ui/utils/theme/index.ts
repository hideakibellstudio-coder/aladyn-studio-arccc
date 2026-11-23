/**
 * ARCcC Pillar 2 - UI Utils: Theme & Floating Panel Layout Contracts
 * Flat, solid studio themes without border gradients, plus real-time mutable
 * geometry for the 4 canonical floating panels (Color, Brush & Tools, Navigator, Layers).
 */

export type StudioThemeId = 'graphite' | 'obsidian' | 'daylight';

export interface StudioThemeTokens {
  readonly id: StudioThemeId;
  readonly isDark: boolean;
  readonly workspaceHex: string;
  readonly workspaceBg: string;
  readonly topBarBg: string;
  readonly panelBg: string;
  readonly panelHeaderBg: string;
  readonly surfaceSubtle: string;
  readonly borderSolid: string;
  readonly textPrimary: string;
  readonly textSecondary: string;
  readonly textMuted: string;
  readonly accentBg: string;
  readonly accentText: string;
  readonly accentBorder: string;
}

export const STUDIO_THEMES: Record<StudioThemeId, StudioThemeTokens> = {
  graphite: {
    id: 'graphite',
    isDark: true,
    workspaceHex: '#181A1F',
    workspaceBg: 'bg-[#181A1F]',
    topBarBg: 'bg-[#21242B]',
    panelBg: 'bg-[#21242B]',
    panelHeaderBg: 'bg-[#282C34]',
    surfaceSubtle: 'bg-[#1B1D23]',
    borderSolid: 'border-[#343944]',
    textPrimary: 'text-[#EAECEF]',
    textSecondary: 'text-[#B4BAC6]',
    textMuted: 'text-[#7D8594]',
    accentBg: 'bg-[#3B82F6]',
    accentText: 'text-[#60A5FA]',
    accentBorder: 'border-[#3B82F6]',
  },
  obsidian: {
    id: 'obsidian',
    isDark: true,
    workspaceHex: '#0D0F12',
    workspaceBg: 'bg-[#0D0F12]',
    topBarBg: 'bg-[#14171C]',
    panelBg: 'bg-[#14171C]',
    panelHeaderBg: 'bg-[#1B1F26]',
    surfaceSubtle: 'bg-[#101216]',
    borderSolid: 'border-[#282E38]',
    textPrimary: 'text-[#F3F4F6]',
    textSecondary: 'text-[#9CA3AF]',
    textMuted: 'text-[#6B7280]',
    accentBg: 'bg-[#0EA5E9]',
    accentText: 'text-[#38BDF8]',
    accentBorder: 'border-[#0EA5E9]',
  },
  daylight: {
    id: 'daylight',
    isDark: false,
    workspaceHex: '#E2E5EC',
    workspaceBg: 'bg-[#E2E5EC]',
    topBarBg: 'bg-[#F5F6F8]',
    panelBg: 'bg-[#F5F6F8]',
    panelHeaderBg: 'bg-[#EAECEF]',
    surfaceSubtle: 'bg-[#FFFFFF]',
    borderSolid: 'border-[#CBD0DC]',
    textPrimary: 'text-[#181B20]',
    textSecondary: 'text-[#475061]',
    textMuted: 'text-[#737D91]',
    accentBg: 'bg-[#2563EB]',
    accentText: 'text-[#2563EB]',
    accentBorder: 'border-[#2563EB]',
  },
};

export type FloatingPanelId = 'color' | 'brush' | 'navigator' | 'layers';

export interface FloatingPanelGeometry {
  readonly id: FloatingPanelId;
  readonly arcccJurisdiction: string;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly visible: boolean;
  readonly advancedOpen: boolean;
}

export function createDefaultPanelLayout(viewportWidth: number = 1440, viewportHeight: number = 900): Record<FloatingPanelId, FloatingPanelGeometry> {
  const rightX = Math.max(1080, viewportWidth - 284);
  const bottomLeftH = Math.max(340, viewportHeight - 404);
  const bottomRightH = Math.max(420, viewportHeight - 332);

  return {
    color: {
      id: 'color',
      arcccJurisdiction: 'ui/core/panels/color-panel',
      x: 12,
      y: 44,
      width: 268,
      height: 316,
      visible: true,
      advancedOpen: false,
    },
    brush: {
      id: 'brush',
      arcccJurisdiction: 'ui/core/panels/brush-panel',
      x: 12,
      y: 368,
      width: 268,
      height: Math.min(492, bottomLeftH),
      visible: true,
      advancedOpen: false,
    },
    navigator: {
      id: 'navigator',
      arcccJurisdiction: 'ui/core/panels/navigator-panel',
      x: rightX,
      y: 44,
      width: 272,
      height: 244,
      visible: true,
      advancedOpen: false,
    },
    layers: {
      id: 'layers',
      arcccJurisdiction: 'ui/core/panels/layers-panel',
      x: rightX,
      y: 296,
      width: 272,
      height: Math.min(564, bottomRightH),
      visible: true,
      advancedOpen: false,
    },
  };
}
