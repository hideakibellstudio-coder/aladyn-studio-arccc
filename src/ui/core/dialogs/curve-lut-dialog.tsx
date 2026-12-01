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
  StudioBridge,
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
  readonly bridge: StudioBridge;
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
  const makeCurve = (
    curve: BezierLutCurve | undefined,
    enabledFallback: boolean,
  ) => new BezierLutCurve(
    curve?.p1 ?? { x: 0.33, y: 0.33 },
    curve?.p2 ?? { x: 0.66, y: 0.66 },
    curve?.enabled ?? enabledFallback,
    curve?.inverted ?? false,
  );

  const [activeCurveType, setActiveCurveType] = useState<CurveTargetType>('pressure_size');
  const [sizeCurve, setSizeCurve] = useState<BezierLutCurve>(() =>
    makeCurve(snapshot.activePreset.pressureSizeCurve, true));
  const [flowCurve, setFlowCurve] = useState<BezierLutCurve>(() =>
    makeCurve(snapshot.activePreset.pressureFlowCurve, true));
  const [velocityCurve, setVelocityCurve] = useState<BezierLutCurve>(() =>
    makeCurve(snapshot.activePreset.velocitySizeCurve, false));
  const [draggingHandle, setDraggingHandle] = useState<1 | 2 | null>(null);
  const [isSaving, setIsSaving] = useState(false);
  const [isSynced, setIsSynced] = useState(true);
  const [saveError, setSaveError] = useState<string | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const draggingCurveTypeRef = useRef<CurveTargetType | null>(null);
  const curveDraftsRef = useRef({
    pressure_size: sizeCurve,
    pressure_flow: flowCurve,
    velocity_size: velocityCurve,
  });

  // Rehydrate every curve on each preset change. Missing curves get their own
  // documented defaults; never retain the previous preset's handles by accident.
  useEffect(() => {
    if (!isOpen) return;
    const next = {
      pressure_size: makeCurve(snapshot.activePreset.pressureSizeCurve, true),
      pressure_flow: makeCurve(snapshot.activePreset.pressureFlowCurve, true),
      velocity_size: makeCurve(snapshot.activePreset.velocitySizeCurve, false),
    };
    curveDraftsRef.current = next;
    setSizeCurve(next.pressure_size);
    setFlowCurve(next.pressure_flow);
    setVelocityCurve(next.velocity_size);
    setSaveError(null);
    setIsSynced(true);
  }, [isOpen, snapshot.activePresetId]);

  const currentCurve = curveDraftsRef.current[activeCurveType];

  const setCurrentCurve = (
    updated: BezierLutCurve,
    curveType: CurveTargetType = activeCurveType,
  ) => {
    curveDraftsRef.current[curveType] = updated;
    if (curveType === 'pressure_size') setSizeCurve(updated);
    else if (curveType === 'pressure_flow') setFlowCurve(updated);
    else setVelocityCurve(updated);
    setIsSynced(false);
    setSaveError(null);
  };

  const persistCurve = async (
    curveType: CurveTargetType,
    curve: BezierLutCurve,
  ): Promise<boolean> => {
    setIsSaving(true);
    setSaveError(null);
    setIsSynced(false);
    const patch = curveType === 'pressure_size'
      ? { pressureSizeCurve: curve }
      : curveType === 'pressure_flow'
      ? { pressureFlowCurve: curve }
      : { velocitySizeCurve: curve };

    try {
      await bridge.updateActivePresetCurves(patch);
      setIsSynced(true);
      return true;
    } catch (error) {
      setSaveError(
        error instanceof Error && error.message.trim()
          ? error.message
          : 'Não foi possível confirmar esta curva no motor nativo.',
      );
      return false;
    } finally {
      setIsSaving(false);
    }
  };

  const commitCurrentCurve = (curve: BezierLutCurve) => {
    setCurrentCurve(curve);
    void persistCurve(activeCurveType, curve);
  };

  // Screen to normalized (0..1) coordinates inside graph.
  const screenToNorm = (screenX: number, screenY: number): Point2D => {
    const innerW = CANVAS_W - 2 * PAD;
    const innerH = CANVAS_H - 2 * PAD;
    const nx = Math.max(0.0, Math.min(1.0, (screenX - PAD) / innerW));
    const ny = Math.max(0.0, Math.min(1.0, 1.0 - (screenY - PAD) / innerH));
    return { x: nx, y: ny };
  };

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
    draggingCurveTypeRef.current = activeCurveType;
    setDraggingHandle(handleIndex);
    setIsSynced(false);
  };

  const handleSvgPointerMove = (e: React.PointerEvent<SVGSVGElement>) => {
    const curveType = draggingCurveTypeRef.current;
    if (!draggingHandle || !curveType || !svgRef.current) return;
    const rect = svgRef.current.getBoundingClientRect();
    const norm = screenToNorm(e.clientX - rect.left, e.clientY - rect.top);
    const curve = curveDraftsRef.current[curveType];
    const controlPoint = curve.inverted ? { ...norm, y: 1.0 - norm.y } : norm;
    const next = new BezierLutCurve(
      draggingHandle === 1 ? controlPoint : curve.p1,
      draggingHandle === 2 ? controlPoint : curve.p2,
      curve.enabled,
      curve.inverted,
    );
    setCurrentCurve(next, curveType);
  };

  const handleSvgPointerUp = () => {
    const curveType = draggingCurveTypeRef.current;
    if (!curveType || !draggingHandle) return;
    setDraggingHandle(null);
    draggingCurveTypeRef.current = null;
    void persistCurve(curveType, curveDraftsRef.current[curveType]);
  };

  const handlePreset = (presetId: CurvePresetId) => {
    const config = BEZIER_CURVE_PRESETS[presetId];
    if (config) {
      commitCurrentCurve(new BezierLutCurve(
        config.p1,
        config.p2,
        currentCurve.enabled,
        currentCurve.inverted,
      ));
    }
  };

  const handleInvert = () => {
    commitCurrentCurve(new BezierLutCurve(
      currentCurve.p1,
      currentCurve.p2,
      currentCurve.enabled,
      !currentCurve.inverted,
    ));
  };

  const handleToggleEnabled = (enabled: boolean) => {
    commitCurrentCurve(new BezierLutCurve(
      currentCurve.p1,
      currentCurve.p2,
      enabled,
      currentCurve.inverted,
    ));
  };

  if (!isOpen) return null;

  const toVisiblePoint = (point: Point2D): Point2D => ({
    x: point.x,
    y: currentCurve.inverted ? 1.0 - point.y : point.y,
  });
  const p0Screen = normToScreen(toVisiblePoint(currentCurve.p0));
  const p1Screen = normToScreen(toVisiblePoint(currentCurve.p1));
  const p2Screen = normToScreen(toVisiblePoint(currentCurve.p2));
  const p3Screen = normToScreen(toVisiblePoint(currentCurve.p3));

  // Path data for Cubic Bezier
  const bezierPathD = `M ${p0Screen.x} ${p0Screen.y} C ${p1Screen.x} ${p1Screen.y}, ${p2Screen.x} ${p2Screen.y}, ${p3Screen.x} ${p3Screen.y}`;

  return (
    <div className="fixed inset-0 z-[180] flex items-center justify-center bg-black/60 backdrop-blur-sm p-4">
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
                Curvas de Sensibilidade (LUT)
              </span>
              <div className="text-[11px] text-slate-400">
                Pincel Ativo: <strong className="text-slate-200">{snapshot.activePreset.defaultName}</strong>
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            disabled={isSaving || draggingHandle !== null}
            aria-label="Fechar editor de curvas"
            className="p-1.5 rounded-lg hover:bg-white/10 transition-colors text-slate-400 hover:text-white disabled:opacity-40 disabled:cursor-not-allowed"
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
            Velocidade → Tamanho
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
                aria-pressed={currentCurve.inverted}
                className={`px-2 py-0.5 text-[11px] font-medium rounded border transition-colors ${
                  currentCurve.inverted
                    ? 'border-indigo-400/70 bg-indigo-500/20 text-indigo-200'
                    : 'border-slate-700 bg-slate-800/80 hover:bg-slate-700 text-slate-300'
                }`}
                title="Inverter a direção de resposta: entrada baixa passa a gerar saída alta"
              >
                {currentCurve.inverted ? 'Saída invertida' : 'Inverter saída'}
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
          className={`flex items-center justify-between gap-3 px-5 py-3 border-t ${theme.borderSolid} ${theme.panelHeaderBg}`}
        >
          <div className="min-w-0 text-xs flex items-center gap-1.5">
            {saveError ? (
              <span role="alert" aria-live="assertive" className="text-rose-300 truncate">
                Falha ao salvar: {saveError}
              </span>
            ) : isSaving ? (
              <span className="text-amber-300">Salvando no motor nativo…</span>
            ) : isSynced ? (
              <span className="text-emerald-400 flex items-center gap-1.5">
                <Check className="w-3.5 h-3.5" />
                Confirmado pelo motor nativo
              </span>
            ) : (
              <span className="text-amber-300">Arraste e solte para confirmar a curva</span>
            )}
          </div>
          <button
            type="button"
            onClick={onClose}
            disabled={isSaving || draggingHandle !== null}
            className="px-4 py-1.5 text-xs font-medium rounded bg-indigo-600 hover:bg-indigo-500 text-white transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
          >
            Concluir
          </button>
        </div>
      </div>
    </div>
  );
};
