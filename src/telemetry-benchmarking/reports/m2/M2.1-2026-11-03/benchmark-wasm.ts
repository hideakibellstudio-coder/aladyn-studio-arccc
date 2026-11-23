import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { performance } from 'node:perf_hooks';
import { initSync, getWasmMemory } from '../../../../engine-wasm/aladyn_engine.js';
import { EngineBridgeClient } from '../../../../bridge/core/bindings/index.ts';
import { mcpExecutePracticalFlow } from '../../../../mcp-practical-vision/index.ts';

const here = dirname(fileURLToPath(import.meta.url));
const wasmPath = join(here, '../../../../engine-wasm/aladyn_engine_bg.wasm');
const wasmBytes = readFileSync(wasmPath);

const wasmInitStarted = performance.now();
initSync({ module: wasmBytes });
const wasmInitMs = performance.now() - wasmInitStarted;
const memory = getWasmMemory();
if (!memory) throw new Error('WASM initialization did not expose WebAssembly.Memory.');

const WARMUPS = 2;
const MEASURED = 10;
const bridgeConstructStarted = performance.now();
const bridge = new EngineBridgeClient(1024, 768, false, true);
const bridgeConstructMs = performance.now() - bridgeConstructStarted;
if (!bridge.isWasmAccelerated) throw new Error('Expected EngineBridgeClient to select Rust/WASM.');

function percentile(values: number[], p: number): number {
  const sorted = [...values].sort((a, b) => a - b);
  if (sorted.length === 0) return 0;
  const index = (sorted.length - 1) * p;
  const lower = Math.floor(index);
  const upper = Math.ceil(index);
  if (lower === upper) return sorted[lower];
  return sorted[lower] + (sorted[upper] - sorted[lower]) * (index - lower);
}

function median(values: number[]): number {
  return percentile(values, 0.5);
}

const samples: Record<string, unknown>[] = [];
const wallValues: number[] = [];
const strokeValues: number[] = [];
const compositingValues: number[] = [];
let finalRgba = new Uint8Array();
let finalTelemetry: ReturnType<typeof bridge.getSnapshot>['telemetry'] | null = null;

for (let iteration = 0; iteration < WARMUPS + MEASURED; iteration++) {
  // Same as M1: new blank 1024x768 document before the timed reference flow.
  bridge.resetNewDocument(1024, 768, false);
  const before = bridge.getSnapshot().telemetry;
  const started = performance.now();
  const report = await mcpExecutePracticalFlow(
    bridge,
    'src/engine',
    'simulate-120-sample-spiral-stroke'
  );
  const bridgeFlowWallMs = performance.now() - started;
  const snapshot = bridge.getSnapshot();
  const telemetry = snapshot.telemetry;
  const phase = iteration < WARMUPS ? 'warmup' : 'measured';

  samples.push({
    iteration: iteration + 1,
    phase,
    bridgeFlowWallMs,
    engineStrokeMs: telemetry.lastStrokeMs,
    averageMsPerDab: telemetry.avgMsPerDab,
    compositingMs: telemetry.lastCompositingMs,
    totalDabsDelta: telemetry.totalDabs - before.totalDabs,
    totalStrokesDelta: telemetry.totalStrokes - before.totalStrokes,
    activeTiles: snapshot.activeTiles.length,
    allocatedKiB: telemetry.allocatedMemoryKiB,
    pixelHash: telemetry.canvasPixelHash,
    judgePassed: report.judgeVerdict.allGatesPassed,
  });

  if (iteration >= WARMUPS) {
    wallValues.push(bridgeFlowWallMs);
    strokeValues.push(telemetry.lastStrokeMs);
    compositingValues.push(telemetry.lastCompositingMs);
  }

  if (iteration === WARMUPS + MEASURED - 1) {
    finalRgba = Uint8Array.from(bridge.getCompositedPixels());
    finalTelemetry = telemetry;
  }
}

function runLifecycleScenario() {
  const client = new EngineBridgeClient(1024, 768, false, true);
  if (!client.isWasmAccelerated) throw new Error('Lifecycle probe did not select WASM.');
  client.createDocument({
    name: 'M2.1 Core Runtime Benchmark',
    width: 1024,
    height: 768,
    dpi: 300,
    seedStarterArtwork: false,
  });

  const beforeCancelHash = client.getSnapshot().telemetry.canvasPixelHash;
  client.pointerDown({ x: 180, y: 180, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 0 });
  client.pointerMove({ x: 230, y: 215, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 16 });
  client.cancelActiveStroke();
  const afterCancelHash = client.getSnapshot().telemetry.canvasPixelHash;
  const cancelRestored = beforeCancelHash === afterCancelHash;

  client.selectPreset('g-pen-ink');
  client.setColorRgba({ r: 217, g: 83, b: 79, a: 255 });
  client.pointerDown({ x: 240, y: 260, pressure: 0.72, tiltX: 0, tiltY: 0, timestampMs: 0 });
  for (let i = 1; i < 32; i++) {
    client.pointerMove({
      x: 240 + i * 5,
      y: 260 + Math.sin(i * 0.7) * 12,
      pressure: 0.72,
      tiltX: 0,
      tiltY: 0,
      timestampMs: i * 8,
    });
  }
  client.pointerUp();
  const committedHash = client.getSnapshot().telemetry.canvasPixelHash;

  client.undo();
  const undoneHash = client.getSnapshot().telemetry.canvasPixelHash;
  const undoRestored = undoneHash === beforeCancelHash;
  const undoSucceeded = client.getSnapshot().canRedo;

  client.redo();
  const redoneHash = client.getSnapshot().telemetry.canvasPixelHash;
  const redoRestored = redoneHash === committedHash;
  const redoSucceeded = client.getSnapshot().canUndo;

  const lumen = client.exportLumenJson();
  const lumenPath = join(here, 'wasm-core-lifecycle.lumen');
  writeFileSync(lumenPath, lumen, 'utf8');
  client.closeDocument();
  const closedAfterClose = !client.getSnapshot().hasOpenDocument;
  client.importLumenJson(lumen);
  const reopened = client.getSnapshot();
  const reopenedHash = reopened.telemetry.canvasPixelHash;
  const reopenRestored = reopened.hasOpenDocument && reopenedHash === committedHash;

  return {
    runtime: 'rust-wasm',
    beforeCancelHash,
    afterCancelHash,
    cancelRestored,
    committedHash,
    undoSucceeded,
    undoneHash,
    undoRestored,
    redoSucceeded,
    redoneHash,
    redoRestored,
    exportBytes: Buffer.byteLength(lumen, 'utf8'),
    exportPath: 'wasm-core-lifecycle.lumen',
    closedAfterClose,
    reopenSucceeded: reopenRestored,
    reopenedHash,
    reopenRestored,
    allLifecycleChecksPassed:
      cancelRestored && undoSucceeded && undoRestored &&
      redoSucceeded && redoRestored && closedAfterClose && reopenRestored,
  };
}

if (!finalTelemetry) throw new Error('No final WASM telemetry sample was captured.');

const rgbaPath = join(here, 'wasm-core-golden.rgba');
writeFileSync(rgbaPath, finalRgba);

const output = {
  schema: 'aladyn.m2.1-core-runtime-benchmark/1.0',
  runtime: 'rust-wasm',
  execution: {
    node: process.version,
    platform: process.platform,
    architecture: process.arch,
    wasmArtifact: 'src/engine-wasm/aladyn_engine_bg.wasm',
    wasmBytes: wasmBytes.byteLength,
    wasmMemoryBytes: memory.buffer.byteLength,
    processMemory: process.memoryUsage(),
  },
  workload: {
    id: 'technical-spiral-stroke-120',
    description: 'M1 reference G-Pen spiral via EngineBridgeClient and mcpExecutePracticalFlow',
    canvasWidth: 1024,
    canvasHeight: 768,
    warmupIterations: WARMUPS,
    measuredIterations: MEASURED,
    strokeSamples: 120,
    colorRgba: [217, 83, 79, 255],
    presetId: 'g-pen-ink',
  },
  initialization: {
    wasmInitMs,
    bridgeConstructMs,
    documentCreateTimed: false,
  },
  statistics: {
    bridgeFlowWallMs: {
      min: Math.min(...wallValues),
      median: median(wallValues),
      p95: percentile(wallValues, 0.95),
      max: Math.max(...wallValues),
    },
    engineStrokeMs: {
      min: Math.min(...strokeValues),
      median: median(strokeValues),
      p95: percentile(strokeValues, 0.95),
      max: Math.max(...strokeValues),
    },
    compositingMs: {
      min: Math.min(...compositingValues),
      median: median(compositingValues),
      p95: percentile(compositingValues, 0.95),
      max: Math.max(...compositingValues),
    },
    totalDabs: samples.length
      ? (samples[WARMUPS + MEASURED - 1].totalDabsDelta as number)
      : 0,
    totalStrokes: 1,
    activeTiles: bridge.getSnapshot().activeTiles.length,
    allocatedKiB: finalTelemetry.allocatedMemoryKiB,
    pixelHash: finalTelemetry.canvasPixelHash,
    rgbaBytes: finalRgba.byteLength,
    rgbaFile: 'wasm-core-golden.rgba',
    rgbaSha256: createHash('sha256').update(finalRgba).digest('hex'),
    allHashesIdentical: new Set(samples.map((sample) => sample.pixelHash)).size === 1,
    allGatesPassed: samples.slice(WARMUPS).every((sample) => sample.judgePassed === true),
  },
  samples,
  lifecycle: runLifecycleScenario(),
  limitations: [
    'Measures the same Rust/WASM core used by the UI, via EngineBridgeClient in a standalone Node process.',
    'Does not measure WebView2 runtime, Tauri IPC, UI event scheduling, WebGL upload, or desktop cold start.',
    'Bridge flow wall time is not directly comparable to the native facade direct-call wall time; engine-internal telemetry and pixel parity are the main comparisons.',
    'WASM linear memory size is reported separately from Node process memory and sparse tile allocation.',
  ],
};

const reportPath = join(here, 'wasm-core-benchmark.json');
writeFileSync(reportPath, JSON.stringify(output, null, 2) + '\n', 'utf8');
process.stdout.write(JSON.stringify({
  reportPath,
  runtime: output.runtime,
  initialization: output.initialization,
  statistics: output.statistics,
  lifecycle: output.lifecycle,
}, null, 2) + '\n');
