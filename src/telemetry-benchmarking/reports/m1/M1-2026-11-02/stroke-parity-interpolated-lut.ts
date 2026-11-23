import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as wasmModule from '../../../../engine-wasm/aladyn_engine.js';
import { EngineBridgeClient } from '../../../../bridge/core/bindings/index.ts';
import { BezierLutCurve } from '../../../../engine/core/math/index.ts';

type Scenario = 'single-dab' | 'single-dab-low-pressure' | 'single-dab-fixed-size-no-taper' | 'single-dab-fixed-size-taper' | 'straight-stroke' | 'spiral-120';
const SCENARIOS: readonly Scenario[] = ['single-dab', 'single-dab-low-pressure', 'single-dab-fixed-size-no-taper', 'single-dab-fixed-size-taper', 'straight-stroke', 'spiral-120'];
type Runtime = 'typescript' | 'wasm';

type ScenarioResult = {
  scenario: Scenario;
  runtime: Runtime;
  totalDabs: number;
  totalStrokes: number;
  lastStrokeMs: number;
  lastCompositingMs: number;
  layerSha256: string;
  layerBytes: number;
  file: string;
};

const here = dirname(fileURLToPath(import.meta.url));
const wasmPath = join(here, '../../../../engine-wasm/aladyn_engine_bg.wasm');

function runScenario(bridge: EngineBridgeClient, scenario: Scenario): void {
  bridge.resetNewDocument(512, 512, false);
  bridge.selectPreset('g-pen-ink');
  bridge.setColorRgba({ r: 217, g: 83, b: 79, a: 255 });

  if (scenario.startsWith('single-dab')) {
    const fixedSize = scenario.startsWith('single-dab-fixed-size');
    const noTaper = scenario === 'single-dab-low-pressure' || scenario === 'single-dab-fixed-size-no-taper';
    if (fixedSize) bridge.updateActivePreset({ pressureSize: false });
    const sample = { x: 256, y: 256, pressure: noTaper ? 0.01 : 0.72, tiltX: 0, tiltY: 0, timestampMs: 0 };
    bridge.pointerDown(sample);
    bridge.pointerUp();
    return;
  }

  if (scenario === 'straight-stroke') {
    bridge.pointerDown({ x: 48, y: 256, pressure: 0.72, tiltX: 0, tiltY: 0, timestampMs: 0 });
    for (let i = 1; i < 32; i++) {
      bridge.pointerMove({
        x: 48 + i * 12,
        y: 256,
        pressure: 0.72,
        tiltX: 0,
        tiltY: 0,
        timestampMs: i * 8,
      });
    }
    bridge.pointerUp();
    return;
  }

  const samplesCount = 120;
  for (let i = 0; i < samplesCount; i++) {
    const t = i / (samplesCount - 1);
    const angle = t * Math.PI * 4;
    const radius = 20 + t * 140;
    const sample = {
      x: 256 + Math.cos(angle) * radius,
      y: 256 + Math.sin(angle) * radius,
      pressure: 0.35 + 0.6 * Math.sin(t * Math.PI),
      tiltX: 0,
      tiltY: 0,
      timestampMs: i * 8,
    };
    if (i === 0) bridge.pointerDown(sample);
    else bridge.pointerMove(sample);
  }
  bridge.pointerUp();
}

function captureRuntime(runtime: Runtime): ScenarioResult[] {
  const results: ScenarioResult[] = [];
  for (const scenario of SCENARIOS) {
    const bridge = new EngineBridgeClient(512, 512, false, true);
    if ((runtime === 'wasm') !== bridge.isWasmAccelerated) {
      throw new Error(`Expected ${runtime} runtime; accelerated=${bridge.isWasmAccelerated}`);
    }

    const before = bridge.getSnapshot().telemetry;
    runScenario(bridge, scenario);
    const after = bridge.getSnapshot().telemetry;
    const layer = bridge.renderExportBuffer({ includePaper: false, onlyActiveLayer: true, scale: 1 });
    const bytes = Uint8Array.from(layer.buffer);
    const file = `${scenario}-${runtime}-interpolated-lut-active-layer.rgba`;
    writeFileSync(join(here, file), bytes);

    results.push({
      scenario,
      runtime,
      totalDabs: after.totalDabs - before.totalDabs,
      totalStrokes: after.totalStrokes - before.totalStrokes,
      lastStrokeMs: after.lastStrokeMs,
      lastCompositingMs: after.lastCompositingMs,
      layerSha256: createHash('sha256').update(bytes).digest('hex'),
      layerBytes: bytes.byteLength,
      file,
    });
  }
  return results;
}

const originalSample = BezierLutCurve.prototype.sample;
BezierLutCurve.prototype.sample = function(inputVal: number): number {
  if (!this.enabled) return Math.max(0, Math.min(1, inputVal));
  const clamped = Math.max(0, Math.min(1, inputVal));
  const position = clamped * (BezierLutCurve.LUT_SIZE - 1);
  const lower = Math.floor(position);
  const upper = Math.min(BezierLutCurve.LUT_SIZE - 1, lower + 1);
  const fraction = position - lower;
  const lut = this.lut;
  return lut[lower] + (lut[upper] - lut[lower]) * fraction;
};

const typescriptBridge = new EngineBridgeClient(512, 512, false, true);
if (typescriptBridge.isWasmAccelerated) {
  throw new Error('Expected TypeScript fallback before initializing the WASM module.');
}
const typescriptResults = captureRuntimeBeforeInit('typescript');
const wasmBytes = readFileSync(wasmPath);
wasmModule.initSync({ module: wasmBytes });
const wasmResults = captureRuntime('wasm');

function captureRuntimeBeforeInit(_runtime: Runtime): ScenarioResult[] {
  const results: ScenarioResult[] = [];
  for (const scenario of SCENARIOS) {
    const bridge = new EngineBridgeClient(512, 512, false, true);
    if (bridge.isWasmAccelerated) throw new Error('TypeScript runtime unexpectedly selected WASM.');
    const before = bridge.getSnapshot().telemetry;
    runScenario(bridge, scenario);
    const after = bridge.getSnapshot().telemetry;
    const layer = bridge.renderExportBuffer({ includePaper: false, onlyActiveLayer: true, scale: 1 });
    const bytes = Uint8Array.from(layer.buffer);
    const file = `${scenario}-typescript-interpolated-lut-active-layer.rgba`;
    writeFileSync(join(here, file), bytes);
    results.push({
      scenario,
      runtime: 'typescript',
      totalDabs: after.totalDabs - before.totalDabs,
      totalStrokes: after.totalStrokes - before.totalStrokes,
      lastStrokeMs: after.lastStrokeMs,
      lastCompositingMs: after.lastCompositingMs,
      layerSha256: createHash('sha256').update(bytes).digest('hex'),
      layerBytes: bytes.byteLength,
      file,
    });
  }
  return results;
}

const result = {
  schema: 'aladyn-m1-stroke-parity-scenarios/1.0',
  capturedUtc: new Date().toISOString(),
  canvas: { width: 512, height: 512, activeLayerOnly: true, includePaper: false },
  scenarios: [...typescriptResults, ...wasmResults],
  notes: [
    'The TypeScript captures are completed before initSync so they necessarily use the fallback.',
    'The WASM captures are completed after initSync and assert isWasmAccelerated=true.',
    'Dab and stroke deltas are per-scenario relative to a pre-stroke telemetry snapshot.',
    'Layer-only exports isolate the paint layer from the opaque paper compositor.',
  ],
};
writeFileSync(join(here, 'stroke-parity-interpolated-lut.json'), JSON.stringify(result, null, 2) + '\n');
process.stdout.write(JSON.stringify({ ...result, originalSampleRetainedForReference: typeof originalSample === 'function' }, null, 2) + '\n');
