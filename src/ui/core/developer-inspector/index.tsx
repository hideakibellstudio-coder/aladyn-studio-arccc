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
import type { PointerInputTelemetry } from '../canvas-viewport/pointer-input';

interface DeveloperInspectorProps {
  open: boolean;
  onClose: () => void;
  snapshot: StudioStateSnapshot;
  bridge: StudioBridge;
  penTelemetry: PointerInputTelemetry | null;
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
  penTelemetry,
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
  const [nativePens, setNativePens] = useState<NativeTabletDevice[] | null>(null);
  const [nativePenError, setNativePenError] = useState<string | null>(null);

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

            <section className={`border ${theme.borderSolid} ${theme.surfaceSubtle} p-3 space-y-2`}>
              <div className={`text-xs font-semibold ${theme.textPrimary}`}>
                Última amostra recebida pelo canvas (WebView2)
              </div>
              {penTelemetry ? (
                <div className={`grid grid-cols-2 gap-x-4 gap-y-1 text-[11px] font-mono ${theme.textSecondary}`}>
                  <div>Tipo: {penTelemetry.pointerType}</div>
                  <div>Fase: {penTelemetry.phase}</div>
                  <div>Pointer ID: {penTelemetry.pointerId}</div>
                  <div>Pressão normalizada: {penTelemetry.pressure.toFixed(3)}</div>
                  <div>Tilt X: {penTelemetry.tiltX.toFixed(1)}°</div>
                  <div>Tilt Y: {penTelemetry.tiltY.toFixed(1)}°</div>
                  <div>Timestamp: {penTelemetry.timestampMs.toFixed(2)} ms</div>
                  <div>Amostras coalescidas no evento: {penTelemetry.coalescedSamples}</div>
                </div>
              ) : (
                <div className={`text-xs ${theme.textMuted}`}>
                  Nenhuma amostra de desenho foi observada nesta sessão. Faça um traço no canvas
                  enquanto este painel estiver aberto.
                </div>
              )}
            </section>

            <p className={`text-[10px] leading-relaxed ${theme.textMuted}`}>
              A faixa lógica HID não é uma contagem de níveis de pressão. O valor de pressão exibido
              acima é a amostra normalizada reportada pelo PointerEvent; a confirmação de resposta
              física, curva e continuidade ainda exige teste com a mesa real.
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
