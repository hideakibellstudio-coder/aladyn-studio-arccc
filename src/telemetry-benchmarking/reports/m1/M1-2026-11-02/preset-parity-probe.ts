import { readFileSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as wasmModule from '../../../../engine-wasm/aladyn_engine.js';
import { EngineBridgeClient } from '../../../../bridge/core/bindings/index.ts';

const here = dirname(fileURLToPath(import.meta.url));
const wasmPath = join(here, '../../../../engine-wasm/aladyn_engine_bg.wasm');

function capture(runtime: string) {
  const bridge = new EngineBridgeClient(512, 512, false, true);
  bridge.selectPreset('g-pen-ink');
  const snapshot = bridge.getSnapshot();
  const preset = snapshot.presets.find((item) => item.id === 'g-pen-ink');
  if (!preset) throw new Error('G-Pen preset is missing.');
  return {
    runtime,
    isWasmAccelerated: bridge.isWasmAccelerated,
    symmetryMode: snapshot.symmetryMode,
    pressureCalibration: bridge.getPressureCalibration(),
    activePresetId: snapshot.activePresetId,
    activePreset: {
      id: preset.id,
      engineType: preset.engineType,
      sizePx: preset.sizePx,
      minSizeRatio: preset.minSizeRatio,
      pressureSize: preset.pressureSize,
      pressureSizeCurve: preset.pressureSizeCurve ?? null,
      minOpacityRatio: preset.minOpacityRatio,
      pressureOpacity: preset.pressureOpacity,
      opacity: preset.opacity,
      flow: preset.flow,
      stabilizer: preset.stabilizer,
      stabilizerEnabled: preset.stabilizerEnabled,
      spacingRatio: preset.spacingRatio,
      roundness: preset.roundness,
      hardness: preset.hardness,
      tipShapeId: preset.tipShapeId ?? null,
      scatterCount: preset.scatterCount ?? null,
      endTaperMode: preset.endTaperMode ?? null,
    },
  };
}

const ts = capture('typescript');
const wasmBytes = readFileSync(wasmPath);
wasmModule.initSync({ module: wasmBytes });
const wasm = capture('wasm');
const result = {
  schema: 'aladyn-m1-preset-parity-probe/1.0',
  capturedUtc: new Date().toISOString(),
  typescript: ts,
  wasm,
};
writeFileSync(join(here, 'preset-parity-probe.json'), JSON.stringify(result, null, 2) + '\n');
process.stdout.write(JSON.stringify(result, null, 2) + '\n');
