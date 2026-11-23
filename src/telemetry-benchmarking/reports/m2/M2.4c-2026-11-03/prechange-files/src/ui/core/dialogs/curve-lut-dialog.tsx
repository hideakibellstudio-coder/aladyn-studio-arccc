/**
 * ARCcC Pillar 2 - UI Core: Brush Dynamics & LUT Curves Dialog (Lumenia V2)
 * Interactive graphical 2D Cubic Bezier curve editor with real-time 256-entry LUT generation
 * for Pressure-to-Size, Pressure-to-Flow, and Velocity-to-Size brush dynamics.
 */

import React, { useEffect, useRef, useState } from 'react';
import { Activity, Sliders, Sparkles, X, Check } from 'lucide-react';
import {
  BEZIER_CURVE_PRESETS,
  BezierLutCurve,
  CurvePresetId,
  EngineBridgeClient,
  Point2D,
  StudioStateSnapshot,
} from '../../infrastructure/bridge-client';
import { TranslationDictionary } from '../../utils/i18n';
import { StudioThemeTokens } from '../../utils/theme';

export type CurveTargetType = 'pressure_size' | 'pressure_flow' | 'velocity_size';

export interface CurveLutDialogProps {
  readonly isOpen: boolean;
  readonly snapshot: StudioStateSnapshot;
  readonly theme: StudioThemeTokens;
  readonly t: TranslationDictionary;
  readonly bridge: EngineBridgeClient;
  readonly onClose: () => void;
}

const PAD = 24;
const CANVAS_W = 340;
const CANVAS_H = 220;

export const CurveLutDialog: React.FC<CurveLutDialogProps> = ({
  isOpen,
  snapshot,
  theme,
  t,
  bridge,
  onClose,
}) => {
  const [activeCurveType, setActiveCurveType] = useState<CurveTargetType>('pressure_size');

  // Curve instances held per type
  const [sizeCurve, setSizeCurve] = useState<BezierLutCurve>(() => {
    return snapshot.activePreset.pressureSizeCurve ?? new BezierLutCurve({ x: 0.33, y: 0.33 }, { x: 0.66, y: 0.66 }, true);
  });
  const [flowCurve, setFlowCurve] = useState<BezierLutCurve>(() => {
    return snapshot.activePreset.pressureFlowCurve ?? new BezierLutCurve({ x: 0.33, y: 0.33 }, { x: 0.66, y: 0.66 }, true);
  });
  const [velocityCurve, setVelocityCurve] = useState<BezierLutCurve>(() => {
    return snapshot.activePreset.velocitySizeCurve ?? new BezierLutCurve({ x: 0.33, y: 0.33 }, { x: 0.66, y: 0.66 }, false);
  });

  const [draggingHandle, setDraggingHandle] = useState<1 | 2 | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);

  // Synchronize when dialog opens or active preset changes
  useEffect(() => {
    if (isOpen) {
      if (snapshot.activePreset.pressureSizeCurve) {
        setSizeCurve(snapshot.activePreset.pressureSizeCurve);
      }
      if (snapshot.activePreset.pressureFlowCurve) {
        setFlowCurve(snapshot.activePreset.pressureFlowCurve);
      }
      if (snapshot.activePreset.velocitySizeCurve) {
        setVelocityCurve(snapshot.activePreset.velocitySizeCurve);
      }
    }
  }, [isOpen, snapshot.activePresetId]);

  const currentCurve =
    activeCurveType === 'pressure_size'
      ? sizeCurve
      : activeCurveType === 'pressure_flow'
      ? flowCurve
      : velocityCurve;

  const setCurrentCurve = (updated: BezierLutCurve) => {
    if (activeCurveType === 'pressure_size') {
      setSizeCurve(updated);
      bridge.updateActivePresetCurves({ pressureSizeCurve: updated });
    } else if (activeCurveType === 'pressure_flow') {
      setFlowCurve(updated);
      bridge.updateActivePresetCurves({ pressureFlowCurve: updated });
    } else {
      setVelocityCurve(updated);
      bridge.updateActivePresetCurves({ velocitySizeCurve: updated });
    }
  };

  // Screen to normalized (0..1) coordinates inside graph
  const screenToNorm = (screenX: number, screenY: number): Point2D => {
    const innerW = CANVAS_W - 2 * PAD;
    const innerH = CANVAS_H - 2 * PAD;
    const nx = Math.max(0.0, Math.min(1.0, (screenX - PAD) / innerW));
    const ny = Math.max(0.0, Math.min(1.0, 1.0 - (screenY - PAD) / innerH));
    return { x: nx, y: ny };
  };

  // Normalized to SVG screen coordinates
  const normToScreen = (norm: Point2D): Point2D => {
    const innerW = CANVAS_W - 2 * PAD;
    const innerH = CANVAS_H - 2 * PAD;
    return {
      x: PAD + norm.x * innerW,
      y: PAD + (1.0 - norm.y) * innerH,
    };
  };

  const handlePointerDownHandle = (handleIndex: 1 | 2, e: React.PointerEvent) => {
    e.stopPropagation();
    (e.target as Element).setPointerCapture?.(e.pointerId);
    setDraggingHandle(handleIndex);
  };

  const handleSvgPointerMove = (e: React.PointerEvent<SVGSVGElement>) => {
    if (!draggingHandle || !svgRef.current) return;
    const rect = svgRef.current.getBoundingClientRect();
    const screenX = e.clientX - rect.left;
    const screenY = e.clientY - rect.top;
    const norm = screenToNorm(screenX, screenY);

    const next = new BezierLutCurve(
      draggingHandle === 1 ? norm : currentCurve.p1,
      draggingHandle === 2 ? norm : currentCurve.p2,
      currentCurve.enabled
    );
    setCurrentCurve(next);
  };

  const handleSvgPointerUp = (e: React.PointerEvent) => {
    if (draggingHandle) {
      setDraggingHandle(null);
    }
  };

  const handlePreset = (presetId: CurvePresetId) => {
    const config = BEZIER_CURVE_PRESETS[presetId];
    if (config) {
      const next = new BezierLutCurve(config.p1, config.p2, currentCurve.enabled);
      setCurrentCurve(next);
    }
  };

  const handleInvert = () => {
    const next = new BezierLutCurve(
      { x: currentCurve.p1.x, y: 1.0 - currentCurve.p1.y },
      { x: currentCurve.p2.x, y: 1.0 - currentCurve.p2.y },
      currentCurve.enabled
    );
    setCurrentCurve(next);
  };

  const handleToggleEnabled = (enabled: boolean) => {
    const next = new BezierLutCurve(currentCurve.p1, currentCurve.p2, enabled);
    setCurrentCurve(next);
  };

  if (!isOpen) return null;

  const p0Screen = normToScreen(currentCurve.p0);
  const p1Screen = normToScreen(currentCurve.p1);
  const p2Screen = normToScreen(currentCurve.p2);
  const p3Screen = normToScreen(currentCurve.p3);

  // Path data for Cubic Bezier
  const bezierPathD = `M ${p0Screen.x} ${p0Screen.y} C ${p1Screen.x} ${p1Screen.y}, ${p2Screen.x} ${p2Screen.y}, ${p3Screen.x} ${p3Screen.y}`;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm p-4">
      <div
        className={`relative w-full max-w-md rounded-xl shadow-2xl border ${theme.panelBg} ${theme.borderSolid} ${theme.textPrimary} flex flex-col overflow-hidden`}
      >
        {/* Header */}
        <div
          className={`flex items-center justify-between px-5 py-3.5 border-b ${theme.borderSolid} ${theme.panelHeaderBg}`}
        >
          <div className="flex items-center gap-2.5">
            <Activity className="w-5 h-5 text-indigo-400" />
            <div>
              <span className="font-semibold text-sm tracking-wide">
                Perfis & Curvas de Pressão (LUT)
              </span>
              <div className="text-[11px] text-slate-400">
                Pincel Ativo: <strong className="text-slate-200">{snapshot.activePreset.defaultName}</strong>
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-white/10 transition-colors text-slate-400 hover:text-white"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Curve Type Tabs */}
        <div
          className={`grid grid-cols-3 p-1.5 gap-1 border-b text-xs text-center font-medium ${theme.borderSolid} ${theme.panelHeaderBg}`}
        >
          <button
            type="button"
            onClick={() => setActiveCurveType('pressure_size')}
            className={`py-1.5 px-2 rounded transition-colors ${
              activeCurveType === 'pressure_size'
                ? 'bg-indigo-600 text-white shadow-sm'
                : 'text-slate-400 hover:text-white hover:bg-white/5'
            }`}
          >
            Tamanho (Ponta)
          </button>
          <button
            type="button"
            onClick={() => setActiveCurveType('pressure_flow')}
            className={`py-1.5 px-2 rounded transition-colors ${
              activeCurveType === 'pressure_flow'
                ? 'bg-indigo-600 text-white shadow-sm'
                : 'text-slate-400 hover:text-white hover:bg-white/5'
            }`}
          >
            Fluxo (Opacidade)
          </button>
          <button
            type="button"
            onClick={() => setActiveCurveType('velocity_size')}
            className={`py-1.5 px-2 rounded transition-colors ${
              activeCurveType === 'velocity_size'
                ? 'bg-indigo-600 text-white shadow-sm'
                : 'text-slate-400 hover:text-white hover:bg-white/5'
            }`}
          >
            Velocidade
          </button>
        </div>

        {/* Content Body */}
        <div className="p-5 space-y-4">
          {/* Controls Bar: Toggle & Presets */}
          <div className="flex items-center justify-between gap-2">
            <label className="flex items-center gap-2 cursor-pointer text-xs select-none">
              <input
                type="checkbox"
                checked={currentCurve.enabled}
                onChange={(e) => handleToggleEnabled(e.target.checked)}
                className="w-4 h-4 rounded text-indigo-600 focus:ring-indigo-500 accent-indigo-600"
              />
              <span className={currentCurve.enabled ? 'text-slate-200 font-medium' : 'text-slate-500'}>
                Ativar nesta dinâmica
              </span>
            </label>

            <div className="flex items-center gap-1">
              {(
                [
                  ['linear', 'Lin'],
                  ['soft', 'Suave'],
                  ['hard', 'Duro'],
                  ['s', 'S'],
                ] as const
              ).map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => handlePreset(id)}
                  className="px-2 py-0.5 text-[11px] font-medium rounded border border-slate-700 bg-slate-800/80 hover:bg-slate-700 text-slate-300 transition-colors"
                >
                  {label}
                </button>
              ))}
              <button
                type="button"
                onClick={handleInvert}
                className="px-2 py-0.5 text-[11px] font-medium rounded border border-slate-700 bg-slate-800/80 hover:bg-slate-700 text-slate-300 transition-colors"
                title="Inverter Curva"
              >
                Inverter
              </button>
            </div>
          </div>

          {/* Interactive SVG Curve Editor */}
          <div className="relative rounded-lg overflow-hidden border border-slate-700/80 shadow-inner flex justify-center bg-slate-950">
            <svg
              ref={svgRef}
              width={CANVAS_W}
              height={CANVAS_H}
              className={`select-none touch-none ${
                currentCurve.enabled ? 'cursor-crosshair' : 'opacity-40 pointer-events-none'
              }`}
              onPointerMove={handleSvgPointerMove}
              onPointerUp={handleSvgPointerUp}
              onPointerCancel={handleSvgPointerUp}
            >
              {/* Background Graph Grid */}
              <rect
                x={PAD}
                y={PAD}
                width={CANVAS_W - 2 * PAD}
                height={CANVAS_H - 2 * PAD}
                fill="#0b0f19"
                stroke="#1e293b"
                strokeWidth="1"
              />
              {[0.25, 0.5, 0.75].map((ratio) => {
                const gx = PAD + ratio * (CANVAS_W - 2 * PAD);
                const gy = PAD + ratio * (CANVAS_H - 2 * PAD);
                return (
                  <g key={ratio}>
                    <line x1={gx} y1={PAD} x2={gx} y2={CANVAS_H - PAD} stroke="rgba(255,255,255,0.06)" strokeWidth="1" strokeDasharray="3 3" />
                    <line x1={PAD} y1={gy} x2={CANVAS_W - PAD} y2={gy} stroke="rgba(255,255,255,0.06)" strokeWidth="1" strokeDasharray="3 3" />
                  </g>
                );
              })}

              {/* Tangent Guide Lines */}
              <line
                x1={p0Screen.x}
                y1={p0Screen.y}
                x2={p1Screen.x}
                y2={p1Screen.y}
                stroke="#6366f1"
                strokeWidth="1.2"
                strokeDasharray="4 3"
                opacity="0.6"
              />
              <line
                x1={p3Screen.x}
                y1={p3Screen.y}
                x2={p2Screen.x}
                y2={p2Screen.y}
                stroke="#6366f1"
                strokeWidth="1.2"
                strokeDasharray="4 3"
                opacity="0.6"
              />

              {/* Main Bezier Curve */}
              <path
                d={bezierPathD}
                fill="none"
                stroke="#6366f1"
                strokeWidth="2.5"
                strokeLinecap="round"
              />

              {/* Fixed End Points (P0 and P3) */}
              <circle cx={p0Screen.x} cy={p0Screen.y} r="3.5" fill="#94a3b8" />
              <circle cx={p3Screen.x} cy={p3Screen.y} r="3.5" fill="#94a3b8" />

              {/* Interactive Draggable Handle P1 */}
              <circle
                cx={p1Screen.x}
                cy={p1Screen.y}
                r={draggingHandle === 1 ? 8 : 6}
                fill="#818cf8"
                stroke="#ffffff"
                strokeWidth="2"
                className="cursor-pointer hover:r-7 transition-all"
                onPointerDown={(e) => handlePointerDownHandle(1, e)}
              />

              {/* Interactive Draggable Handle P2 */}
              <circle
                cx={p2Screen.x}
                cy={p2Screen.y}
                r={draggingHandle === 2 ? 8 : 6}
                fill="#818cf8"
                stroke="#ffffff"
                strokeWidth="2"
                className="cursor-pointer hover:r-7 transition-all"
                onPointerDown={(e) => handlePointerDownHandle(2, e)}
              />

              {/* Axis Labels */}
              <text
                x={CANVAS_W / 2}
                y={CANVAS_H - 6}
                textAnchor="middle"
                fontSize="9"
                fill="#64748b"
                className="select-none font-mono tracking-tight"
              >
                Entrada ({activeCurveType === 'velocity_size' ? 'Velocidade' : 'Pressão'}) →
              </text>
              <text
                x={8}
                y={CANVAS_H / 2}
                textAnchor="middle"
                fontSize="9"
                fill="#64748b"
                transform={`rotate(-90 8 ${CANVAS_H / 2})`}
                className="select-none font-mono tracking-tight"
              >
                ← Saída
              </text>
            </svg>
          </div>

          {/* Numerical Coordinate Readout */}
          <div className="flex items-center justify-between text-[11px] text-slate-400 font-mono px-1">
            <span>P1: ({currentCurve.p1.x.toFixed(2)}, {currentCurve.p1.y.toFixed(2)})</span>
            <span>LUT: 256 Bins O(1)</span>
            <span>P2: ({currentCurve.p2.x.toFixed(2)}, {currentCurve.p2.y.toFixed(2)})</span>
          </div>
        </div>

        {/* Footer */}
        <div
          className={`flex items-center justify-between px-5 py-3 border-t ${theme.borderSolid} ${theme.panelHeaderBg}`}
        >
          <div className="text-xs text-emerald-400 flex items-center gap-1.5">
            <Check className="w-3.5 h-3.5" />
            Sincronizado ao motor nativo
          </div>
          <button
            type="button"
            onClick={onClose}
            className="px-4 py-1.5 text-xs font-medium rounded bg-indigo-600 hover:bg-indigo-500 text-white transition-colors"
          >
            Concluir
          </button>
        </div>
      </div>
    </div>
  );
};
