import { readFileSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as wasmModule from '../../../../engine-wasm/aladyn_engine.js';
import { EngineBridgeClient } from '../../../../bridge/core/bindings/index.ts';
import { ColorEngine } from '../../../../engine/core/color/index.ts';

const here = dirname(fileURLToPath(import.meta.url));
const wasmPath = join(here, '../../../../engine-wasm/aladyn_engine_bg.wasm');
const wasmBytes = readFileSync(wasmPath);
wasmModule.initSync({ module: wasmBytes });

const client = new EngineBridgeClient(512, 512, false, true);
client.pointerDown({ x: 100, y: 100, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 1000 });
client.pointerMove({ x: 120, y: 110, pressure: 0.7, tiltX: 0, tiltY: 0, timestampMs: 1016 });
client.pointerMove({ x: 140, y: 120, pressure: 0.9, tiltX: 0, tiltY: 0, timestampMs: 1032 });
client.pointerUp();
const telemetry = client.getSnapshot().telemetry;

const forwardMismatches: Array<Record<string, number>> = [];
let maxForwardDelta = 0;
for (let channel = 0; channel <= 255; channel++) {
  const ts = ColorEngine.srgb8ToLinear(channel);
  const rustWasm = wasmModule.wasm_srgb8_to_linear(channel);
  const delta = Math.abs(ts - rustWasm);
  maxForwardDelta = Math.max(maxForwardDelta, delta);
  if (delta !== 0) forwardMismatches.push({ channel, typescript: ts, wasm: rustWasm, delta });
}

const inverseLutMismatches: Array<Record<string, number>> = [];
let maxInverseDelta = 0;
for (let index = 0; index < 4096; index++) {
  const linear = index / 4095;
  const ts = ColorEngine.linearToSrgb8(linear);
  const rustWasm = wasmModule.wasm_linear_to_srgb8(linear);
  const delta = Math.abs(ts - rustWasm);
  maxInverseDelta = Math.max(maxInverseDelta, delta);
  if (delta !== 0 && inverseLutMismatches.length < 100) {
    inverseLutMismatches.push({ index, linear, typescript: ts, wasm: rustWasm, delta });
  }
}

const denseInverseMismatches: Array<Record<string, number>> = [];
let denseInverseMismatchCount = 0;
let maxDenseInverseDelta = 0;
for (let sample = 0; sample <= 65535; sample++) {
  const linear = sample / 65535;
  const ts = ColorEngine.linearToSrgb8(linear);
  const rustWasm = wasmModule.wasm_linear_to_srgb8(linear);
  const delta = Math.abs(ts - rustWasm);
  maxDenseInverseDelta = Math.max(maxDenseInverseDelta, delta);
  if (delta !== 0) {
    denseInverseMismatchCount++;
    if (denseInverseMismatches.length < 100) {
      denseInverseMismatches.push({ sample, linear, typescript: ts, wasm: rustWasm, delta });
    }
  }
}

const result = {
  schema: 'aladyn-m1-telemetry-lut-probe/1.0',
  capturedUtc: new Date().toISOString(),
  wasm: {
    bytes: wasmBytes.byteLength,
    path: 'src/engine-wasm/aladyn_engine_bg.wasm',
  },
  telemetry: {
    ...telemetry,
    contractKeys: Object.keys(telemetry).sort(),
    contractKeyCount: Object.keys(telemetry).length,
    validCanvasHash: /^[0-9a-f]{8}$/i.test(telemetry.canvasPixelHash),
    allNumericFinite: [
      telemetry.totalStrokes,
      telemetry.totalDabs,
      telemetry.lastStrokeMs,
      telemetry.avgMsPerDab,
      telemetry.lastCompositingMs,
      telemetry.cowDetachments,
      telemetry.activeTilesCount,
      telemetry.allocatedMemoryKiB,
    ].every(Number.isFinite),
  },
  colorParity: {
    srgb8ToLinear: {
      sampleCount: 256,
      mismatchCount: forwardMismatches.length,
      maxAbsoluteDelta: maxForwardDelta,
      firstMismatches: forwardMismatches.slice(0, 20),
    },
    linearToSrgb8AtAll4096LutGridPoints: {
      sampleCount: 4096,
      mismatchCountWithinFirst100Stored: inverseLutMismatches.length,
      maxAbsoluteOutputDelta: maxInverseDelta,
      firstMismatches: inverseLutMismatches.slice(0, 30),
    },
    linearToSrgb8DenseDomain: {
      sampleCount: 65536,
      mismatchCount: denseInverseMismatchCount,
      maxAbsoluteOutputDelta: maxDenseInverseDelta,
      firstMismatches: denseInverseMismatches.slice(0, 50),
    },
  },
};
writeFileSync(join(here, 'M1-telemetry-and-lut-probe.json'), JSON.stringify(result, null, 2) + '\n');
process.stdout.write(JSON.stringify(result, null, 2) + '\n');
