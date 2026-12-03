/**
 * ARCcC Pillar 2 - UI Core: Real-Time Developer Mode & ARCcC Inspector
 * Allows analyzing, mutating, and debugging the UI structure (panel coordinates,
 * dimensions, visibility, DOM wireframes), native session telemetry, the
 * 5-Pillar ARCcC contract tree, and the readiness of the Rust/Tauri MCP harness.
 */

import React, { useEffect, useState } from 'react';
import {
  X,
  LayoutGrid,
  Cpu,
  FolderGit2,
  FlaskConical,
  RotateCcw,
  CheckCircle2,
  XCircle,
  PenLine,
} from 'lucide-react';
import {
  ARCCC_MODULE_CATALOG,
  StudioBridge,
  StudioStateSnapshot,
  TelemetryBenchmarkJudge,
} from '../../infrastructure/bridge-client';
import {
  FloatingPanelGeometry,
  FloatingPanelId,
  StudioThemeTokens,
} from '../../utils/theme';
import { TranslationDictionary } from '../../utils/i18n';
import { TauriDesktopBridge, type NativeTabletDevice } from '../../../bridge/tauri';
import {
  PenInputDiagnosticsController,
  type PenInputDiagnosticsSnapshot,
} from '../canvas-viewport/pen-input-diagnostics';
import {
  StrokeReplayCaptureController,
  type StrokeReplayCaptureSnapshot,
} from '../canvas-viewport/stroke-replay-capture';

interface DeveloperInspectorProps {
  open: boolean;
  onClose: () => void;
  snapshot: StudioStateSnapshot;
  bridge: StudioBridge;
  penDiagnosticsController: PenInputDiagnosticsController;
  penDiagnosticsActive: boolean;
  onStartPenDiagnostics: () => void;
  onStopPenDiagnostics: () => void;
  onClearPenDiagnostics: () => void;
  onExportPenDiagnostics: (
    nativeInventory: NativeTabletDevice[] | null,
    inventoryQueryError: string | null,
  ) => void;
  strokeReplayCaptureController: StrokeReplayCaptureController;
  strokeReplaySetupError: string | null;
  strokeReplayPreparing: boolean;
  onStartStrokeReplay: (
    nativeInventory: NativeTabletDevice[] | null,
    inventoryQueryError: string | null,
  ) => Promise<void>;
  onAbortStrokeReplay: () => void;
  onClearStrokeReplay: () => void;
  onExportStrokeReplay: () => void;
  panels: Record<FloatingPanelId, FloatingPanelGeometry>;
  onUpdatePanelGeometry: (id: FloatingPanelId, patch: Partial<FloatingPanelGeometry>) => void;
  onResetPanels: () => void;
  wireframeMode: boolean;
  onToggleWireframe: () => void;
  showTileGridOverlay: boolean;
  onToggleTileGridOverlay: () => void;
  theme: StudioThemeTokens;
  t: TranslationDictionary;
}

type InspectorTab = 'layout' | 'tiles' | 'pen' | 'architecture' | 'mcp';

export const DeveloperInspector: React.FC<DeveloperInspectorProps> = ({
  open,
  onClose,
  snapshot,
  bridge,
  penDiagnosticsController,
  penDiagnosticsActive,
  onStartPenDiagnostics,
  onStopPenDiagnostics,
  onClearPenDiagnostics,
  onExportPenDiagnostics,
  strokeReplayCaptureController,
  strokeReplaySetupError,
  strokeReplayPreparing,
  onStartStrokeReplay,
  onAbortStrokeReplay,
  onClearStrokeReplay,
  onExportStrokeReplay,
  panels,
  onUpdatePanelGeometry,
  onResetPanels,
  wireframeMode,
  onToggleWireframe,
  showTileGridOverlay,
  onToggleTileGridOverlay,
  theme,
  t,
}) => {
  const [activeTab, setActiveTab] = useState<InspectorTab>('layout');
  const [penDiagnostics, setPenDiagnostics] =
    useState<PenInputDiagnosticsSnapshot>(() => penDiagnosticsController.snapshot());
  const [strokeReplayCapture, setStrokeReplayCapture] =
    useState<StrokeReplayCaptureSnapshot>(() => strokeReplayCaptureController.snapshot());
  const [nativePens, setNativePens] = useState<NativeTabletDevice[] | null>(null);
  const [nativePenError, setNativePenError] = useState<string | null>(null);

  useEffect(() => {
    if (!open || activeTab !== 'pen') return;

    setPenDiagnostics(penDiagnosticsController.snapshot());
    return penDiagnosticsController.subscribe(setPenDiagnostics);
  }, [open, activeTab, penDiagnosticsController]);

  useEffect(() => {
    if (!open || activeTab !== 'pen') return;

    setStrokeReplayCapture(strokeReplayCaptureController.snapshot());
    return strokeReplayCaptureController.subscribe(setStrokeReplayCapture);
  }, [open, activeTab, strokeReplayCaptureController]);

  useEffect(() => {
    if (!open || activeTab !== 'pen') return;

    let active = true;
    setNativePens(null);
    setNativePenError(null);

    TauriDesktopBridge.getNativeTablets()
      .then((devices) => {
        if (active) setNativePens(devices);
      })
      .catch((error: unknown) => {
        if (active) {
          setNativePenError(error instanceof Error ? error.message : String(error));
        }
      });

    return () => {
      active = false;
    };
  }, [open, activeTab]);

  if (!open) return null;

  const liveVerdict = TelemetryBenchmarkJudge.evaluateSnapshot(snapshot.telemetry, 128);
  const integrity = bridge.validateArchitectureIntegrity();

  return (
    <aside
      aria-label={t.devInspector.title}
      data-testid="developer-inspector-drawer"
      className={`fixed bottom-9 left-1/2 -translate-x-1/2 w-[820px] max-w-[96vw] z-40 border ${theme.borderSolid} ${theme.panelBg} select-none`}
    >
      {/* Header */}
      <div
        className={`flex items-center justify-between px-3 py-2 border-b ${theme.borderSolid} ${theme.panelHeaderBg}`}
      >
        <div>
          <h2 className={`text-xs font-semibold ${theme.textPrimary}`}>
            {t.devInspector.title}
          </h2>
          <p className={`text-[11px] ${theme.textMuted}`}>{t.devInspector.subtitle}</p>
        </div>
        <button
          type="button"
          aria-label="Close Developer Inspector"
          onClick={onClose}
          className={`p-1 border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} hover:${theme.textPrimary}`}
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Navigation Tabs */}
      <div className={`flex items-center gap-1 px-3 py-1.5 border-b ${theme.borderSolid} ${theme.surfaceSubtle}`}>
        <button
          type="button"
          onClick={() => setActiveTab('layout')}
          className={`flex items-center gap-1.5 px-2.5 py-1 text-xs font-medium border ${
            activeTab === 'layout'
              ? `${theme.accentBg} text-white border-transparent`
              : `${theme.panelBg} ${theme.textSecondary} ${theme.borderSolid}`
          }`}
        >
          <LayoutGrid className="w-3.5 h-3.5" />
          <span>{t.devInspector.tabLayout}</span>
        </button>

        <button
          type="button"
          onClick={() => setActiveTab('tiles')}
          className={`flex items-center gap-1.5 px-2.5 py-1 text-xs font-medium border ${
            activeTab === 'tiles'
              ? `${theme.accentBg} text-white border-transparent`
              : `${theme.panelBg} ${theme.textSecondary} ${theme.borderSolid}`
          }`}
        >
          <Cpu className="w-3.5 h-3.5" />
          <span>{t.devInspector.tabTiles}</span>
        </button>

        <button
          type="button"
          onClick={() => setActiveTab('pen')}
          className={`flex items-center gap-1.5 px-2.5 py-1 text-xs font-medium border ${
            activeTab === 'pen'
              ? `${theme.accentBg} text-white border-transparent`
              : `${theme.panelBg} ${theme.textSecondary} ${theme.borderSolid}`
          }`}
        >
          <PenLine className="w-3.5 h-3.5" />
          <span>Caneta</span>
        </button>

        <button
          type="button"
          onClick={() => setActiveTab('architecture')}
          className={`flex items-center gap-1.5 px-2.5 py-1 text-xs font-medium border ${
            activeTab === 'architecture'
              ? `${theme.accentBg} text-white border-transparent`
              : `${theme.panelBg} ${theme.textSecondary} ${theme.borderSolid}`
          }`}
        >
          <FolderGit2 className="w-3.5 h-3.5" />
          <span>{t.devInspector.tabArchitecture}</span>
        </button>

        <button
          type="button"
          onClick={() => setActiveTab('mcp')}
          className={`flex items-center gap-1.5 px-2.5 py-1 text-xs font-medium border ${
            activeTab === 'mcp'
              ? `${theme.accentBg} text-white border-transparent`
              : `${theme.panelBg} ${theme.textSecondary} ${theme.borderSolid}`
          }`}
        >
          <FlaskConical className="w-3.5 h-3.5" />
          <span>{t.devInspector.tabMcpJudge}</span>
        </button>
      </div>

      {/* Tab Body */}
      <div className="p-3 max-h-64 overflow-y-auto space-y-3">
        {activeTab === 'layout' && (
          <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={onToggleWireframe}
                  className={`px-2.5 py-1 text-xs border ${
                    wireframeMode
                      ? 'bg-amber-500 text-slate-950 border-amber-400 font-semibold'
                      : `${theme.surfaceSubtle} ${theme.textPrimary} ${theme.borderSolid}`
                  }`}
                >
                  {t.devInspector.wireframeOverlay}
                </button>
                <button
                  type="button"
                  onClick={onToggleTileGridOverlay}
                  className={`px-2.5 py-1 text-xs border ${
                    showTileGridOverlay
                      ? 'bg-emerald-500 text-slate-950 border-emerald-400 font-semibold'
                      : `${theme.surfaceSubtle} ${theme.textPrimary} ${theme.borderSolid}`
                  }`}
                >
                  {t.devInspector.tileGridOverlay}
                </button>
              </div>

              <button
                type="button"
                onClick={onResetPanels}
                className={`flex items-center gap-1 px-2.5 py-1 text-xs border ${theme.surfaceSubtle} ${theme.textSecondary} ${theme.borderSolid} hover:${theme.textPrimary}`}
              >
                <RotateCcw className="w-3 h-3" />
                <span>{t.devInspector.resetPanels}</span>
              </button>
            </div>

            {/* Real-Time Mutable Table of the 4 Floating Panels */}
            <table className={`w-full text-xs border-collapse border ${theme.borderSolid}`}>
              <thead>
                <tr className={`${theme.panelHeaderBg} ${theme.textSecondary} text-left`}>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>Panel ID & Jurisdiction</th>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>{t.devInspector.panelX}</th>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>{t.devInspector.panelY}</th>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>{t.devInspector.panelW}</th>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>{t.devInspector.panelH}</th>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>{t.devInspector.panelVisible}</th>
                </tr>
              </thead>
              <tbody className="font-mono">
                {(Object.keys(panels) as FloatingPanelId[]).map((pid) => {
                  const p = panels[pid];
                  return (
                    <tr key={pid} className={`${theme.surfaceSubtle} ${theme.textPrimary}`}>
                      <td className={`p-1.5 border ${theme.borderSolid}`}>
                        <span className="font-semibold">{p.id}</span>
                        <span className={`block text-[10px] ${theme.textMuted}`}>
                          {p.arcccJurisdiction}
                        </span>
                      </td>
                      <td className={`p-1.5 border ${theme.borderSolid}`}>
                        <input
                          type="number"
                          aria-label={`${p.id} X`}
                          value={p.x}
                          onChange={(e) =>
                            onUpdatePanelGeometry(pid, { x: Number(e.target.value) })
                          }
                          className={`w-16 px-1 py-0.5 ${theme.panelBg} border ${theme.borderSolid}`}
                        />
                      </td>
                      <td className={`p-1.5 border ${theme.borderSolid}`}>
                        <input
                          type="number"
                          aria-label={`${p.id} Y`}
                          value={p.y}
                          onChange={(e) =>
                            onUpdatePanelGeometry(pid, { y: Number(e.target.value) })
                          }
                          className={`w-16 px-1 py-0.5 ${theme.panelBg} border ${theme.borderSolid}`}
                        />
                      </td>
                      <td className={`p-1.5 border ${theme.borderSolid}`}>
                        <input
                          type="number"
                          aria-label={`${p.id} Width`}
                          value={p.width}
                          onChange={(e) =>
                            onUpdatePanelGeometry(pid, {
                              width: Math.max(200, Number(e.target.value)),
                            })
                          }
                          className={`w-16 px-1 py-0.5 ${theme.panelBg} border ${theme.borderSolid}`}
                        />
                      </td>
                      <td className={`p-1.5 border ${theme.borderSolid}`}>
                        <input
                          type="number"
                          aria-label={`${p.id} Height`}
                          value={p.height}
                          onChange={(e) =>
                            onUpdatePanelGeometry(pid, {
                              height: Math.max(160, Number(e.target.value)),
                            })
                          }
                          className={`w-16 px-1 py-0.5 ${theme.panelBg} border ${theme.borderSolid}`}
                        />
                      </td>
                      <td className={`p-1.5 border ${theme.borderSolid} text-center`}>
                        <input
                          type="checkbox"
                          aria-label={`${p.id} Visible`}
                          checked={p.visible}
                          onChange={(e) =>
                            onUpdatePanelGeometry(pid, { visible: e.target.checked })
                          }
                        />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}

        {activeTab === 'tiles' && (
          <div className="space-y-2.5">
            <div className="grid grid-cols-4 gap-2 font-mono text-xs">
              <div className={`p-2 border ${theme.borderSolid} ${theme.surfaceSubtle}`}>
                <div className={`text-[10px] ${theme.textMuted}`}>Allocated 128×128 Tiles</div>
                <div className={`text-sm font-semibold ${theme.textPrimary}`}>
                  {snapshot.telemetry.activeTilesCount} tiles
                </div>
              </div>
              <div className={`p-2 border ${theme.borderSolid} ${theme.surfaceSubtle}`}>
                <div className={`text-[10px] ${theme.textMuted}`}>Sparse Memory (Law 12)</div>
                <div className={`text-sm font-semibold ${theme.textPrimary}`}>
                  {snapshot.telemetry.allocatedMemoryKiB} KiB
                </div>
              </div>
              <div className={`p-2 border ${theme.borderSolid} ${theme.surfaceSubtle}`}>
                <div className={`text-[10px] ${theme.textMuted}`}>COW Detachments</div>
                <div className={`text-sm font-semibold ${theme.textPrimary}`}>
                  {snapshot.telemetry.cowDetachments}
                </div>
              </div>
              <div className={`p-2 border ${theme.borderSolid} ${theme.surfaceSubtle}`}>
                <div className={`text-[10px] ${theme.textMuted}`}>FNV-1a Pixel Hash</div>
                <div className={`text-sm font-semibold text-emerald-400`}>
                  0x{snapshot.telemetry.canvasPixelHash}
                </div>
              </div>
            </div>

            <div className={`p-2 border ${theme.borderSolid} ${theme.surfaceSubtle} text-xs font-mono`}>
              <div className={`${theme.textSecondary} mb-1`}>
                Active 128×128 Sparse Tile Coordinates (tx, ty) & Copy-on-Write RefCounts:
              </div>
              <div className="flex flex-wrap gap-1.5 max-h-24 overflow-y-auto">
                {snapshot.activeTiles.map((tile, idx) => (
                  <span
                    key={`${tile.key}-${idx}`}
                    className={`px-1.5 py-0.5 text-[10px] border ${theme.borderSolid} ${theme.panelBg} ${theme.textPrimary}`}
                  >
                    ({tile.tx},{tile.ty}) · ref:{tile.refCount}
                  </span>
                ))}
              </div>
            </div>
          </div>
        )}

        {activeTab === 'pen' && (
          <div className="space-y-3" data-testid="pen-input-diagnostics">
            <section className={`border ${theme.borderSolid} ${theme.surfaceSubtle} p-3 space-y-2`}>
              <div className={`text-xs font-semibold ${theme.textPrimary}`}>
                Inventário de canetas anexadas ao Windows
              </div>
              <p className={`text-[11px] ${theme.textMuted}`}>
                Consulta nativa via GetPointerDevices e GetPointerDeviceProperties. O inventário
                informa dispositivos presentes e propriedades HID anunciadas; não indica contato ativo.
              </p>

              {nativePenError && (
                <div className="text-xs text-red-400" role="alert">
                  Falha ao consultar inventário nativo: {nativePenError}
                </div>
              )}

              {nativePens === null && !nativePenError && (
                <div className={`text-xs ${theme.textSecondary}`}>Consultando dispositivos...</div>
              )}

              {nativePens !== null && nativePens.length === 0 && !nativePenError && (
                <div className={`text-xs ${theme.textSecondary}`}>
                  O Windows não enumerou nenhuma caneta integrada ou externa neste momento.
                </div>
              )}

              {nativePens?.map((device, index) => (
                <div
                  key={`${device.device_type}:${device.device_name}:${index}`}
                  className={`border ${theme.borderSolid} ${theme.panelBg} p-2 space-y-1`}
                >
                  <div className={`text-xs font-semibold ${theme.textPrimary}`}>
                    {device.device_name}
                  </div>
                  <div className={`text-[10px] font-mono ${theme.textMuted}`}>
                    {device.device_type === 'integrated_pen' ? 'Caneta integrada' : 'Caneta externa'}
                    {' · '}
                    {device.max_active_contacts} contato(s) máximo(s)
                    {' · '}
                    Anexada
                  </div>
                  <div className={`grid grid-cols-2 gap-x-3 gap-y-1 text-[11px] ${theme.textSecondary}`}>
                    <div>
                      Faixa lógica de pressão:{' '}
                      {device.pressure_range
                        ? `${device.pressure_range.min}–${device.pressure_range.max}`
                        : device.capabilities_available ? 'Não anunciada' : 'Não consultável'}
                    </div>
                    <div>
                      Tilt X / Y:{' '}
                      {device.capabilities_available
                        ? `${device.has_tilt_x ? 'sim' : 'não'} / ${device.has_tilt_y ? 'sim' : 'não'}`
                        : 'não consultável'}
                    </div>
                    <div>
                      Twist:{' '}
                      {device.capabilities_available
                        ? device.has_twist ? 'sim' : 'não'
                        : 'não consultável'}
                    </div>
                    <div>
                      Propriedades HID:{' '}
                      {device.capabilities_available ? 'consultadas' : 'indisponíveis'}
                    </div>
                  </div>
                </div>
              ))}
            </section>

            <section className={`border ${theme.borderSolid} ${theme.surfaceSubtle} p-3 space-y-3`}>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <div className={`text-xs font-semibold ${theme.textPrimary}`}>
                    Medição do fluxo de caneta (Canvas → StudioBridge)
                  </div>
                  <div className={`text-[10px] ${theme.textMuted}`}>
                    Registra as mesmas amostras normalizadas encaminhadas pelo canvas, sem alterar o envio ao motor
                  </div>
                </div>
                <span className={`text-[10px] font-semibold ${penDiagnosticsActive ? 'text-emerald-400' : theme.textMuted}`}>
                  {penDiagnosticsActive ? 'CAPTURANDO' : 'PARADA'}
                </span>
              </div>

              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={onStartPenDiagnostics}
                  disabled={penDiagnosticsActive || !snapshot.hasOpenDocument}
                  className={`px-2.5 py-1 text-xs border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textPrimary} disabled:opacity-40`}
                >
                  Iniciar captura
                </button>
                <button
                  type="button"
                  onClick={onStopPenDiagnostics}
                  disabled={!penDiagnosticsActive}
                  className={`px-2.5 py-1 text-xs border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textPrimary} disabled:opacity-40`}
                >
                  Finalizar
                </button>
                <button
                  type="button"
                  onClick={onClearPenDiagnostics}
                  disabled={!penDiagnostics || penDiagnostics.sampleCount === 0}
                  className={`px-2.5 py-1 text-xs border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textSecondary} disabled:opacity-40`}
                >
                  Limpar medição
                </button>
                <button
                  type="button"
                  onClick={() => onExportPenDiagnostics(nativePens, nativePenError)}
                  disabled={
                    penDiagnosticsActive ||
                    !penDiagnostics ||
                    penDiagnostics.sampleCount === 0
                  }
                  className={`px-2.5 py-1 text-xs border ${theme.borderSolid} ${theme.surfaceSubtle} ${theme.textPrimary} disabled:opacity-40`}
                >
                  Exportar relatório JSON
                </button>
              </div>

              {!penDiagnostics || penDiagnostics.sampleCount === 0 ? (
                <div className={`text-xs ${theme.textMuted}`}>
                  {!snapshot.hasOpenDocument
                    ? 'Crie ou abra um documento antes de iniciar a captura de traços.'
                    : penDiagnosticsActive
                      ? 'Captura pronta. Faça traços com a caneta no documento para coletar as amostras.'
                      : 'Inicie uma captura e faça traços com a caneta no documento. O mouse e o toque não entram nesta medição.'}
                </div>
              ) : (
                <>
                  <div className="grid grid-cols-2 md:grid-cols-4 gap-2">
                    <div className={`p-2 border ${theme.borderSolid} ${theme.panelBg}`}>
                      <div className={`text-[10px] ${theme.textMuted}`}>Amostras totais</div>
                      <div className={`text-sm font-semibold font-mono ${theme.textPrimary}`}>
                        {penDiagnostics.sampleCount.toLocaleString()}
                      </div>
                    </div>
                    <div className={`p-2 border ${theme.borderSolid} ${theme.panelBg}`}>
                      <div className={`text-[10px] ${theme.textMuted}`}>Eventos de ponte</div>
                      <div className={`text-sm font-semibold font-mono ${theme.textPrimary}`}>
                        {penDiagnostics.eventCount.toLocaleString()}
                      </div>
                    </div>
                    <div className={`p-2 border ${theme.borderSolid} ${theme.panelBg}`}>
                      <div className={`text-[10px] ${theme.textMuted}`}>Coalescidas adicionais</div>
                      <div className={`text-sm font-semibold font-mono ${theme.textPrimary}`}>
                        {penDiagnostics.coalescedSamples.toLocaleString()}
                      </div>
                    </div>
                    <div className={`p-2 border ${theme.borderSolid} ${theme.panelBg}`}>
                      <div className={`text-[10px] ${theme.textMuted}`}>Duração observada</div>
                      <div className={`text-sm font-semibold font-mono ${theme.textPrimary}`}>
                        {(penDiagnostics.captureDurationMs / 1000).toFixed(2)} s
                      </div>
                    </div>
                  </div>

                  <div className={`border ${theme.borderSolid} ${theme.panelBg} p-2 space-y-1`}>
                    <div className={`text-[11px] font-semibold ${theme.textPrimary}`}>Pressão normalizada (0–1)</div>
                    <div className={`grid grid-cols-2 md:grid-cols-4 gap-2 text-[11px] font-mono ${theme.textSecondary}`}>
                      <div>Mín / média / máx: {penDiagnostics.pressureMin?.toFixed(3)} / {penDiagnostics.pressureMean?.toFixed(3)} / {penDiagnostics.pressureMax?.toFixed(3)}</div>
                      <div>Desvio padrão: {penDiagnostics.pressureStdDev?.toFixed(4) ?? '—'}</div>
                      <div>P05–P95 (janela retida): {penDiagnostics.pressureP05Retained?.toFixed(3) ?? '—'} – {penDiagnostics.pressureP95Retained?.toFixed(3) ?? '—'}</div>
                      <div>Faixas distintas (0,001): {penDiagnostics.distinctPressureBucketsRetained}</div>
                    </div>
                  </div>

                  <div className={`border ${theme.borderSolid} ${theme.panelBg} p-2 space-y-1`}>
                    <div className={`text-[11px] font-semibold ${theme.textPrimary}`}>Inclinação reportada</div>
                    <div className={`grid grid-cols-2 md:grid-cols-4 gap-2 text-[11px] font-mono ${theme.textSecondary}`}>
                      <div>Tilt X: {penDiagnostics.tiltXMin?.toFixed(1)}° a {penDiagnostics.tiltXMax?.toFixed(1)}°</div>
                      <div>Tilt Y: {penDiagnostics.tiltYMin?.toFixed(1)}° a {penDiagnostics.tiltYMax?.toFixed(1)}°</div>
                      <div>Última pressão: {penDiagnostics.lastSample?.pressure.toFixed(3)}</div>
                      <div>Último timestamp: {penDiagnostics.lastSample?.timestampMs.toFixed(2)} ms</div>
                    </div>
                  </div>

                  <div className={`border ${theme.borderSolid} ${theme.panelBg} p-2 space-y-1`}>
                    <div className={`text-[11px] font-semibold ${theme.textPrimary}`}>Intervalos entre amostras (timestamps WebView)</div>
                    <div className={`grid grid-cols-2 md:grid-cols-4 gap-2 text-[11px] font-mono ${theme.textSecondary}`}>
                      <div>Mediana (retida): {penDiagnostics.medianSampleIntervalMs?.toFixed(2) ?? '—'} ms</div>
                      <div>P95 (retida): {penDiagnostics.p95SampleIntervalMs?.toFixed(2) ?? '—'} ms</div>
                      <div>Maior intervalo (sessão): {penDiagnostics.maxSampleIntervalMs?.toFixed(2) ?? '—'} ms</div>
                      <div>Ordem temporal regressiva: {penDiagnostics.nonMonotonicTimestamps}</div>
                    </div>
                  </div>

                  <div className={`border ${theme.borderSolid} ${theme.panelBg} p-2 space-y-2`}>
                    <div className={`text-[11px] font-semibold ${theme.textPrimary}`}>
                      Entrega dos lotes ao host nativo (ACK do Rust)
                    </div>
                    <div className={`grid grid-cols-2 md:grid-cols-4 gap-2 text-[11px] font-mono ${theme.textSecondary}`}>
                      <div>Amostras submetidas: {penDiagnostics.delivery.pointerSamplesSubmitted.toLocaleString()}</div>
                      <div>Amostras confirmadas: {penDiagnostics.delivery.pointerSamplesAcknowledged.toLocaleString()}</div>
                      <div>Amostras em voo: {penDiagnostics.delivery.pointerSamplesInFlight.toLocaleString()}</div>
                      <div>Amostras sem confirmação: {penDiagnostics.delivery.pointerSamplesUnconfirmed.toLocaleString()}</div>
                      <div>Requisições enviadas: {penDiagnostics.delivery.pointerRequestsSubmitted.toLocaleString()}</div>
                      <div>Requisições confirmadas: {penDiagnostics.delivery.pointerRequestsAcknowledged.toLocaleString()}</div>
                      <div>Requisições em voo: {penDiagnostics.delivery.pointerRequestsInFlight.toLocaleString()}</div>
                      <div>Última sequência ACK: {penDiagnostics.delivery.lastAcknowledgedSequence ?? '—'}</div>
                    </div>
                    <div className={`grid grid-cols-2 md:grid-cols-4 gap-2 text-[11px] font-mono ${theme.textSecondary}`}>
                      <div>RTT mediana (janela): {penDiagnostics.delivery.medianAckRoundTripMs?.toFixed(2) ?? '—'} ms</div>
                      <div>RTT P95 (janela): {penDiagnostics.delivery.p95AckRoundTripMs?.toFixed(2) ?? '—'} ms</div>
                      <div>RTT máximo (captura): {penDiagnostics.delivery.maxAckRoundTripMs?.toFixed(2) ?? '—'} ms</div>
                      <div>ACKs na janela: {penDiagnostics.delivery.retainedAckRequestCount.toLocaleString()}</div>
                    </div>
                    <p className={`text-[10px] leading-relaxed ${theme.textMuted}`}>
                      O tempo mede envio da requisição até validação e adoção da resposta no WebView; inclui IPC, processamento do host e decodificação do quadro. Não é RTT puro de IPC nem latência física da tela.
                    </p>
                    {penDiagnostics.delivery.pointerSamplesUnconfirmed > 0 && (
                      <p className="text-[10px] leading-relaxed text-amber-400">
                        Há lotes sem confirmação: a resposta pode ter sido perdida depois do processamento. Não conte esses lotes como perda comprovada nem como confirmados.
                      </p>
                    )}
                  </div>

                  <div className={`text-[10px] font-mono ${theme.textMuted}`}>
                    Buffer: {penDiagnostics.retainedSampleCount.toLocaleString()} / 4.096 amostras ·
                    descartadas da janela: {penDiagnostics.droppedSamples.toLocaleString()} ·
                    amostras inválidas: {penDiagnostics.invalidSamples}
                  </div>
                </>
              )}
            </section>

            <section
              className="border border-slate-700 bg-slate-900/40 p-3 space-y-2"
              data-testid="stroke-replay-capture"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <div className="text-xs font-semibold text-slate-100">
                    Stroke Replay Capture v1 (pesquisa)
                  </div>
                  <p className="text-[10px] text-slate-400">
                    Captura lossless de um proximo stroke de caneta: eventos originais, amostras enviadas,
                    ticks de catch-up, encerramento e documento-base.
                  </p>
                </div>
                <span className="text-[10px] font-mono text-slate-300">
                  {strokeReplayCapture.state.toUpperCase()}
                </span>
              </div>

              {strokeReplayPreparing && (
                <div className="text-xs text-slate-300" role="status">
                  Exportando o documento-base; entrada do canvas temporariamente bloqueada.
                </div>
              )}
              {strokeReplaySetupError && (
                <div className="text-xs text-red-400" role="alert">
                  {strokeReplaySetupError}
                </div>
              )}
              {strokeReplayCapture.invalidReason && (
                <div className="text-xs text-red-400" role="alert">
                  Captura invalida: {strokeReplayCapture.invalidReason}
                </div>
              )}

              <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 text-[10px] font-mono text-slate-300">
                <div>Comandos: {strokeReplayCapture.commandCount.toLocaleString()}</div>
                <div>Eventos brutos: {strokeReplayCapture.rawPointerEventCount.toLocaleString()}</div>
                <div>Amostras: {strokeReplayCapture.mappedPointerSampleCount.toLocaleString()}</div>
                <div>Catch-up: {strokeReplayCapture.catchupTickCount.toLocaleString()}</div>
                <div>Entregas/ACKs: {strokeReplayCapture.deliveryEventCount.toLocaleString()}</div>
                <div>ACKs pendentes: {strokeReplayCapture.pendingDeliveryCount.toLocaleString()}</div>
                <div>Pointer ID: {strokeReplayCapture.pointerId ?? '?'}</div>
                <div className="col-span-2 break-all">
                  ID: {strokeReplayCapture.captureId ?? 'nenhuma captura'}
                </div>
              </div>

              <div className="flex flex-wrap gap-2">
                {(strokeReplayCapture.state === 'idle' ||
                  strokeReplayCapture.state === 'invalid' ||
                  strokeReplayCapture.state === 'aborted') && (
                  <button
                    type="button"
                    disabled={strokeReplayPreparing || !snapshot.hasOpenDocument}
                    onClick={() => { void onStartStrokeReplay(nativePens, nativePenError); }}
                    className="px-2.5 py-1.5 text-[11px] border border-slate-600 bg-slate-800 text-slate-100 disabled:opacity-40"
                  >
                    {strokeReplayPreparing ? 'Preparando...' : 'Armar proximo stroke'}
                  </button>
                )}
                {(strokeReplayCapture.state === 'armed' ||
                  strokeReplayCapture.state === 'recording') && (
                  <button
                    type="button"
                    onClick={onAbortStrokeReplay}
                    className="px-2.5 py-1.5 text-[11px] border border-slate-600 bg-slate-800 text-amber-300"
                  >
                    Abortar captura
                  </button>
                )}
                {strokeReplayCapture.state === 'complete' && (
                  <button
                    type="button"
                    onClick={onExportStrokeReplay}
                    disabled={strokeReplayCapture.pendingDeliveryCount > 0}
                    className="px-2.5 py-1.5 text-[11px] border border-slate-600 bg-slate-700 text-white disabled:opacity-40"
                  >
                    Exportar Stroke Replay JSON
                  </button>
                )}
                {(strokeReplayCapture.state === 'armed' ||
                  strokeReplayCapture.state === 'complete' ||
                  strokeReplayCapture.state === 'invalid' ||
                  strokeReplayCapture.state === 'aborted') && (
                  <button
                    type="button"
                    onClick={onClearStrokeReplay}
                    className="px-2.5 py-1.5 text-[11px] border border-slate-600 bg-slate-800 text-slate-300"
                  >
                    Limpar
                  </button>
                )}
              </div>
              {strokeReplayCapture.state === 'complete' && strokeReplayCapture.pendingDeliveryCount > 0 && (
                <p className="text-[10px] text-amber-300" role="status">
                  Stroke finalizado; aguardando {strokeReplayCapture.pendingDeliveryCount} confirmacao(oes)
                  nativa(s) antes de liberar a exportacao.
                </p>
              )}

              <p className="text-[10px] leading-relaxed text-slate-400">
                O registro so comeca no pointer-down de uma caneta. O inventario Windows e contexto
                ambiental, nao prova qual dispositivo gerou o pointerId. Qualquer overflow ou interrupcao
                antes de up/cancel invalida a captura; nenhum sample e descartado em ring buffer.
                O JSON inclui o documento-base para permitir replay em um estado inicial reproduzivel.
              </p>
            </section>

            <p className={`text-[10px] leading-relaxed ${theme.textMuted}`}>
              Min/máx/média cobrem toda a captura. P05/P95 e intervalos entre amostras usam somente a janela recente retida (até 4.096 amostras). A seção de ACK correlaciona cada requisição de ponteiro pela sessão e sequência nativa. ACK confirma que o host respondeu àquele quadro após executar a operação; não prova linearidade física, pressão máxima do hardware nem latência ponta a ponta de apresentação.
            </p>
            <p className={`text-[10px] leading-relaxed ${theme.textMuted}`}>
              A faixa lógica HID não é uma contagem de níveis de pressão. A validação da curva, dos extremos físicos, da estabilidade, do tilt e da continuidade exige traços reais e comparação com os dados capturados.
            </p>
          </div>
        )}

        {activeTab === 'architecture' && (
          <div className="space-y-2">
            <div className="flex items-center justify-between text-xs font-mono">
              <span className={theme.textSecondary}>
                Bridge Contract v{integrity.contractVersion} · {integrity.modulesCount} Sovereign Jurisdictions
              </span>
              <span className="text-emerald-400">
                validateIntegrity(): {integrity.valid ? 'VALID (ACYCLIC)' : 'INVALID'}
              </span>
            </div>

            <table className={`w-full text-xs border-collapse border ${theme.borderSolid}`}>
              <thead>
                <tr className={`${theme.panelHeaderBg} ${theme.textSecondary} text-left`}>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>Pillar</th>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>Lvl</th>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>Jurisdiction Path</th>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>Single Responsibility & Contracts</th>
                </tr>
              </thead>
              <tbody>
                {ARCCC_MODULE_CATALOG.map((mod) => (
                  <tr key={mod.id} className={`${theme.surfaceSubtle} ${theme.textPrimary}`}>
                    <td className={`p-1.5 border ${theme.borderSolid} font-mono text-[11px]`}>
                      {mod.pillar}
                    </td>
                    <td className={`p-1.5 border ${theme.borderSolid} font-mono text-center`}>
                      {mod.level}
                    </td>
                    <td className={`p-1.5 border ${theme.borderSolid} font-mono text-[11px]`}>
                      {mod.path}
                    </td>
                    <td className={`p-1.5 border ${theme.borderSolid} text-[11px]`}>
                      <div>{mod.responsibility}</div>
                      <div className={`font-mono text-[10px] ${theme.textMuted}`}>
                        Exports: {mod.contractExports.join(', ')}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {activeTab === 'mcp' && (
          <div className={`space-y-3`}>
            <div className={`border ${theme.borderSolid} ${theme.surfaceSubtle} p-3 space-y-2`}>
              <div className={`text-xs font-semibold ${theme.textPrimary}`}>
                MCP nativo aguardando harness Rust/Tauri
              </div>
              <p className={`text-xs leading-relaxed ${theme.textSecondary}`}>
                As simulações TypeScript foram retiradas do runtime da UI para manter o motor de desenho com um único owner Rust.
                As jornadas práticas voltarão quando forem executadas pelo host nativo via protocolo da sessão, com os mesmos ACKs,
                revisões e evidências de pixels do aplicativo.
              </p>
              <p className={`text-[11px] ${theme.textMuted}`}>
                Nenhuma simulação alternativa será iniciada neste WebView. Os gates abaixo mostram apenas a telemetria observada
                da sessão nativa atual; não representam uma auditoria MCP de jornada completa.
              </p>
            </div>

            <table className={`w-full text-xs font-mono border-collapse border ${theme.borderSolid}`}>
              <thead>
                <tr className={`${theme.panelHeaderBg} ${theme.textSecondary} text-left`}>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>Pillar 5 Baseline / Behavioral Gate</th>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>Measured Runtime</th>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>Baseline Budget</th>
                  <th className={`p-1.5 border ${theme.borderSolid}`}>Verdict</th>
                </tr>
              </thead>
              <tbody>
                {liveVerdict.gates.map((gate) => (
                  <tr key={gate.gateName} className={`${theme.surfaceSubtle} ${theme.textPrimary}`}>
                    <td className={`p-1.5 border ${theme.borderSolid}`}>{gate.gateName}</td>
                    <td className={`p-1.5 border ${theme.borderSolid}`}>{gate.measured}</td>
                    <td className={`p-1.5 border ${theme.borderSolid} ${theme.textMuted}`}>
                      {gate.budget}
                    </td>
                    <td className={`p-1.5 border ${theme.borderSolid}`}>
                      {gate.passed ? (
                        <span className="inline-flex items-center gap-1 text-emerald-400">
                          <CheckCircle2 className="w-3.5 h-3.5" />
                          <span>{t.devInspector.gatePassed}</span>
                        </span>
                      ) : (
                        <span className="inline-flex items-center gap-1 text-red-400">
                          <XCircle className="w-3.5 h-3.5" />
                          <span>{t.devInspector.gateFailed}</span>
                        </span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </aside>
  );
};
