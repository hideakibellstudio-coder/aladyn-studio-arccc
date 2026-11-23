/**
 * ARCcC Pillar 2 - UI Core: Pen Pressure Calibration Dialog (Lumenia V2)
 * Calibrates hardware tablet stylus pressure, normalizing Windows Ink / Wacom
 * physical signal into a full 0.0 .. 1.0 range with interactive PressurePad and p95 habitual suggestion.
 */

import React, { useEffect, useRef, useState } from 'react';
import { Gauge, RotateCcw, Sparkles, Trash2, X } from 'lucide-react';
import {
  EngineBridgeClient,
  PressureCalibration,
  suggestCalibrationFromSamples,
  summarizePressures,
} from '../../infrastructure/bridge-client';
import { TranslationDictionary } from '../../utils/i18n';
import { StudioThemeTokens } from '../../utils/theme';

export interface PenCalibrationDialogProps {
  readonly isOpen: boolean;
  readonly theme: StudioThemeTokens;
  readonly t: TranslationDictionary;
  readonly bridge: EngineBridgeClient;
  readonly onClose: () => void;
}

export const PenCalibrationDialog: React.FC<PenCalibrationDialogProps> = ({
  isOpen,
  theme,
  t,
  bridge,
  onClose,
}) => {
  const [floor, setFloor] = useState<number>(0);
  const [ceiling, setCeiling] = useState<number>(100);
  const [gamma, setGamma] = useState<number>(1.0);
  const [samples, setSamples] = useState<number[]>([]);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const isDrawingRef = useRef<boolean>(false);
  const lastPtRef = useRef<{ x: number; y: number } | null>(null);

  // Initialize from current bridge calibration
  useEffect(() => {
    if (isOpen) {
      const cal = bridge.getPressureCalibration();
      setFloor(Math.round(cal.floor * 100));
      setCeiling(Math.round(cal.ceiling * 100));
      setGamma(Math.round(cal.gamma * 100) / 100);
      setSamples([]);
      clearCanvas();
    }
  }, [isOpen, bridge]);

  const clearCanvas = () => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.fillStyle = '#0f172a';
    ctx.fillRect(0, 0, canvas.width, canvas.height);

    // Subtle grid lines
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.06)';
    ctx.lineWidth = 1;
    for (let x = 40; x < canvas.width; x += 40) {
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, canvas.height);
      ctx.stroke();
    }
    for (let y = 30; y < canvas.height; y += 30) {
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(canvas.width, y);
      ctx.stroke();
    }
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    isDrawingRef.current = true;
    const rect = e.currentTarget.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    lastPtRef.current = { x, y };

    const rawPressure = typeof e.pressure === 'number' && e.pressure > 0 ? e.pressure : 0.5;
    setSamples((prev) => [...prev, rawPressure]);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (!isDrawingRef.current || !lastPtRef.current) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;

    const rawPressure = typeof e.pressure === 'number' && e.pressure > 0 ? e.pressure : 0.5;
    setSamples((prev) => [...prev, rawPressure]);

    const canvas = canvasRef.current;
    if (canvas) {
      const ctx = canvas.getContext('2d');
      if (ctx) {
        // Draw smoothed segment with line thickness proportional to calibrated pressure
        const cal = new PressureCalibration(floor / 100, ceiling / 100, gamma);
        const calibrated = cal.apply(rawPressure);
        const width = Math.max(1.5, calibrated * 14);

        ctx.strokeStyle = '#6366f1';
        ctx.fillStyle = '#6366f1';
        ctx.lineCap = 'round';
        ctx.lineJoin = 'round';
        ctx.lineWidth = width;

        ctx.beginPath();
        ctx.moveTo(lastPtRef.current.x, lastPtRef.current.y);
        ctx.lineTo(x, y);
        ctx.stroke();
      }
    }
    lastPtRef.current = { x, y };
  };

  const handlePointerUp = () => {
    isDrawingRef.current = false;
    lastPtRef.current = null;
  };

  const summary = summarizePressures(samples);
  const suggestion = suggestCalibrationFromSamples(samples);

  const handleUseSuggestion = () => {
    if (suggestion) {
      setFloor(Math.round(suggestion.floor * 100));
      setCeiling(Math.round(suggestion.ceiling * 100));
      setGamma(Math.round(suggestion.gamma * 100) / 100);
    }
  };

  const handleResetDefaults = () => {
    setFloor(0);
    setCeiling(100);
    setGamma(1.0);
  };

  const handleApply = () => {
    bridge.setPressureCalibration(floor / 100, ceiling / 100, gamma);
    onClose();
  };

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm p-4">
      <div
        className={`relative w-full max-w-lg rounded-xl shadow-2xl border ${theme.panelBg} ${theme.borderSolid} ${theme.textPrimary} flex flex-col overflow-hidden`}
      >
        {/* Header */}
        <div
          className={`flex items-center justify-between px-5 py-3.5 border-b ${theme.borderSolid} ${theme.panelHeaderBg}`}
        >
          <div className="flex items-center gap-2.5">
            <Gauge className="w-5 h-5 text-indigo-400" />
            <span className="font-semibold text-sm tracking-wide">
              Calibrar Caneta (Sensibilidade de Pressão)
            </span>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-white/10 transition-colors text-slate-400 hover:text-white"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="p-5 space-y-4 max-h-[80vh] overflow-y-auto">
          <p className="text-xs text-slate-300 leading-relaxed">
            Desenhe no quadro como você desenha no dia a dia. O assistente calcula o aperto habitual
            (percentil 95) da sua mesa digitalizadora para que seus pincéis alcancem 100% de cobertura
            sem exigir força excessiva na mão.
          </p>

          {/* Interactive PressurePad Canvas */}
          <div className="space-y-2">
            <div className="relative rounded-lg overflow-hidden border border-slate-700/80 shadow-inner">
              <canvas
                ref={canvasRef}
                width={460}
                height={160}
                className="w-full h-40 cursor-crosshair touch-none block"
                onPointerDown={handlePointerDown}
                onPointerMove={handlePointerMove}
                onPointerUp={handlePointerUp}
                onPointerCancel={handlePointerUp}
              />
              <span className="absolute bottom-2 right-2 text-[10px] text-slate-500 pointer-events-none select-none">
                Quadro de Medição Ativo
              </span>
            </div>

            {/* Live Statistics / Suggestion Bar */}
            <div
              className={`flex items-center justify-between px-3 py-2 rounded-lg text-xs border ${theme.surfaceSubtle} ${theme.borderSolid}`}
            >
              <div className="text-slate-300">
                {!summary && <span>Nenhuma pressão medida ainda. Dê alguns rabiscos acima.</span>}
                {summary && summary.count < 30 && (
                  <span>
                    Continue desenhando: <strong className="text-amber-400">{summary.count}</strong> de 30 amostras.
                  </span>
                )}
                {summary && summary.count >= 30 && (
                  <span>
                    Pico: <strong className="text-indigo-400">{Math.round(summary.peak * 100)}%</strong> ·
                    Aperto habitual (p95): <strong className="text-emerald-400">{Math.round(summary.habitual * 100)}%</strong> ({summary.count} amostras)
                  </span>
                )}
              </div>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={handleUseSuggestion}
                  disabled={!suggestion || suggestion.isIdentity()}
                  className="px-2.5 py-1 text-xs font-medium rounded bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 disabled:hover:bg-indigo-600 text-white flex items-center gap-1 transition-colors"
                >
                  <Sparkles className="w-3 h-3" />
                  Usar Sugestão
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setSamples([]);
                    clearCanvas();
                  }}
                  className="p-1 rounded hover:bg-white/10 text-slate-400 hover:text-white transition-colors"
                  title="Limpar medição"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          </div>

          {/* Manual Sliders */}
          <div
            className={`p-4 rounded-lg border space-y-3.5 ${theme.surfaceSubtle} ${theme.borderSolid}`}
          >
            <div className="font-medium text-xs text-slate-200">Ajuste Manual da Resposta</div>

            {/* Floor */}
            <div className="space-y-1">
              <div className="flex justify-between text-xs text-slate-300">
                <span>Zona Morta (pressão ignorada de pouso):</span>
                <span className="font-mono text-indigo-400">{floor}%</span>
              </div>
              <input
                type="range"
                min="0"
                max="50"
                value={floor}
                onChange={(e) => setFloor(Number(e.target.value))}
                className="w-full accent-indigo-500 h-1.5 bg-slate-700 rounded-lg cursor-pointer"
              />
            </div>

            {/* Ceiling */}
            <div className="space-y-1">
              <div className="flex justify-between text-xs text-slate-300">
                <span>Pressão Total (a que conta como 100%):</span>
                <span className="font-mono text-indigo-400">{ceiling}%</span>
              </div>
              <input
                type="range"
                min="10"
                max="100"
                value={ceiling}
                onChange={(e) => setCeiling(Number(e.target.value))}
                className="w-full accent-indigo-500 h-1.5 bg-slate-700 rounded-lg cursor-pointer"
              />
            </div>

            {/* Gamma */}
            <div className="space-y-1">
              <div className="flex justify-between text-xs text-slate-300">
                <span>Curva Gama (menor que 1 ergue toque leve):</span>
                <span className="font-mono text-indigo-400">{gamma.toFixed(2)}</span>
              </div>
              <input
                type="range"
                min="0.3"
                max="3.0"
                step="0.05"
                value={gamma}
                onChange={(e) => setGamma(Number(e.target.value))}
                className="w-full accent-indigo-500 h-1.5 bg-slate-700 rounded-lg cursor-pointer"
              />
            </div>
          </div>
        </div>

        {/* Footer */}
        <div
          className={`flex items-center justify-between px-5 py-3 border-t ${theme.borderSolid} ${theme.panelHeaderBg}`}
        >
          <button
            type="button"
            onClick={handleResetDefaults}
            className="flex items-center gap-1.5 text-xs text-slate-400 hover:text-white px-2.5 py-1.5 rounded hover:bg-white/5 transition-colors"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            Restaurar Padrão
          </button>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className="px-3.5 py-1.5 text-xs rounded border border-slate-700 hover:bg-white/5 text-slate-300 transition-colors"
            >
              Cancelar
            </button>
            <button
              type="button"
              onClick={handleApply}
              className="px-4 py-1.5 text-xs font-medium rounded bg-emerald-600 hover:bg-emerald-500 text-white shadow-lg shadow-emerald-900/30 transition-colors"
            >
              Aplicar Calibração
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
