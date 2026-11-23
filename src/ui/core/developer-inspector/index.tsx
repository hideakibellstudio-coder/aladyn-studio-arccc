/**
 * ARCcC Pillar 2 - UI Core: Real-Time Developer Mode & ARCcC Inspector
 * Allows analyzing, mutating, and debugging the UI structure (panel coordinates,
 * dimensions, visibility, DOM wireframes), the 128x128 Sparse Tile Engine,
 * the 5-Pillar ARCcC contract tree, and running live MCP Practical Vision simulations
 * (both technical micro-flows and the 3 User Profile journeys) validated by Pillar 5.
 */

import React, { useState } from 'react';
import {
  X,
  LayoutGrid,
  Cpu,
  FolderGit2,
  FlaskConical,
  Play,
  RotateCcw,
  CheckCircle2,
  XCircle,
  UserCheck,
} from 'lucide-react';
import {
  ARCCC_MODULE_CATALOG,
  StudioBridge,
  PracticalFlowExecutionReport,
  PracticalSimulationCommand,
  StudioStateSnapshot,
  TelemetryBenchmarkJudge,
  mcpExecutePracticalFlow,
} from '../../infrastructure/bridge-client';
import {
  FloatingPanelGeometry,
  FloatingPanelId,
  StudioThemeTokens,
} from '../../utils/theme';
import { TranslationDictionary } from '../../utils/i18n';

interface DeveloperInspectorProps {
  open: boolean;
  onClose: () => void;
  snapshot: StudioStateSnapshot;
  bridge: StudioBridge;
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

type InspectorTab = 'layout' | 'tiles' | 'architecture' | 'mcp';

export const DeveloperInspector: React.FC<DeveloperInspectorProps> = ({
  open,
  onClose,
  snapshot,
  bridge,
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
  const [lastMcpReport, setLastMcpReport] = useState<PracticalFlowExecutionReport | null>(null);

  if (!open) return null;

  const liveVerdict = TelemetryBenchmarkJudge.evaluateSnapshot(snapshot.telemetry, 128);
  const integrity = bridge.validateArchitectureIntegrity();

  const runSimulation = async (cmd: PracticalSimulationCommand) => {
    try {
      const report = await mcpExecutePracticalFlow(bridge, 'src/engine', cmd);
      setLastMcpReport(report);
    } catch (error) {
      console.error('[DeveloperInspector] Native practical flow failed:', error);
    }
  };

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
          <div className="space-y-2.5">
            {/* Pillar 4 Technical Micro-Flows & User Profile Journeys */}
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                type="button"
                onClick={() => runSimulation('simulate-120-sample-spiral-stroke')}
                className={`flex items-center gap-1 px-2 py-1 text-[11px] font-medium border ${theme.accentBg} text-white border-transparent`}
              >
                <Play className="w-3 h-3" />
                <span>{t.devInspector.runSpiralFlow}</span>
              </button>

              <button
                type="button"
                onClick={() => runSimulation('simulate-symmetry-mandala')}
                className={`flex items-center gap-1 px-2 py-1 text-[11px] font-medium border ${theme.surfaceSubtle} ${theme.textPrimary} ${theme.borderSolid}`}
              >
                <Play className="w-3 h-3" />
                <span>{t.devInspector.runMandalaFlow}</span>
              </button>

              <button
                type="button"
                onClick={() => runSimulation('simulate-wet-oil-blend')}
                className={`flex items-center gap-1 px-2 py-1 text-[11px] font-medium border ${theme.surfaceSubtle} ${theme.textPrimary} ${theme.borderSolid}`}
              >
                <Play className="w-3 h-3" />
                <span>{t.devInspector.runOilFlow}</span>
              </button>

              <button
                type="button"
                onClick={() => runSimulation('profile-beginner-sketch-and-fill')}
                className={`flex items-center gap-1 px-2 py-1 text-[11px] font-medium border ${theme.surfaceSubtle} ${theme.textPrimary} ${theme.borderSolid}`}
              >
                <UserCheck className="w-3 h-3 text-emerald-400" />
                <span>Perfil 1: Iniciante (Esc & Fill)</span>
              </button>

              <button
                type="button"
                onClick={() => runSimulation('profile-illustrator-layers-clipping-wysiwyg')}
                className={`flex items-center gap-1 px-2 py-1 text-[11px] font-medium border ${theme.surfaceSubtle} ${theme.textPrimary} ${theme.borderSolid}`}
              >
                <UserCheck className="w-3 h-3 text-sky-400" />
                <span>Perfil 2: Ilustrador (WYSIWYG & Merge)</span>
              </button>

              <button
                type="button"
                onClick={() => runSimulation('profile-pro-painter-viewport-icc-io')}
                className={`flex items-center gap-1 px-2 py-1 text-[11px] font-medium border ${theme.surfaceSubtle} ${theme.textPrimary} ${theme.borderSolid}`}
              >
                <UserCheck className="w-3 h-3 text-amber-400" />
                <span>Perfil 3: Pro (Viewport 30° & .lumen)</span>
              </button>

              <button
                type="button"
                onClick={() => runSimulation('profile-developer-backend-contracts-audit')}
                className={`flex items-center gap-1 px-2 py-1 text-[11px] font-semibold border ${theme.accentBg} text-white border-transparent shadow-sm`}
              >
                <UserCheck className="w-3 h-3 text-amber-300" />
                <span>Perfil Dev: Auditoria de Contratos de Backend</span>
              </button>
            </div>

            {/* Pillar 5 Telemetry Judge Verdict Table */}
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
                {(lastMcpReport ? lastMcpReport.judgeVerdict : liveVerdict).gates.map((gate) => (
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
