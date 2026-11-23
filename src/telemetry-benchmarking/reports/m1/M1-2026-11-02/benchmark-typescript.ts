import { writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { writeRgbaPngArtifacts } from './png-artifact-helper.ts';
import { EngineBridgeClient } from '../../../../bridge/core/bindings/index.ts';
import { mcpExecutePracticalFlow } from '../../../../mcp-practical-vision/index.ts';

type Sample = {
  iteration: number;
  phase: 'warmup' | 'measured';
  wallMs: number;
  engineStrokeMs: number;
  averageMsPerDab: number;
  compositingMs: number;
  activeTiles: number;
  allocatedKiB: number;
  pixelHash: string;
  gatePass: boolean;
};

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

const warmupCount = 2;
const measuredCount = 10;
const bridge = new EngineBridgeClient(1024, 768, false, true);
const runtime = bridge.isWasmAccelerated ? 'rust-wasm' : 'typescript-fallback';
const samples: Sample[] = [];

for (let iteration = 0; iteration < warmupCount + measuredCount; iteration++) {
  bridge.resetNewDocument(1024, 768, false);
  const started = performance.now();
  const report = await mcpExecutePracticalFlow(
    bridge,
    'src/engine',
    'simulate-120-sample-spiral-stroke'
  );
  const wallMs = performance.now() - started;
  const telemetry = bridge.getSnapshot().telemetry;

  samples.push({
    iteration: iteration + 1,
    phase: iteration < warmupCount ? 'warmup' : 'measured',
    wallMs: Number(wallMs.toFixed(4)),
    engineStrokeMs: Number(report.strokeDurationMs.toFixed(4)),
    averageMsPerDab: Number(telemetry.avgMsPerDab.toFixed(6)),
    compositingMs: Number(telemetry.lastCompositingMs.toFixed(4)),
    activeTiles: report.activeTilesAfter,
    allocatedKiB: report.allocatedKiBAfter,
    pixelHash: report.deterministicHash,
    gatePass: report.judgeVerdict.allGatesPassed,
  });
}

const measured = samples.filter((sample) => sample.phase === 'measured');
const wall = measured.map((sample) => sample.wallMs);
const stroke = measured.map((sample) => sample.engineStrokeMs);
const perDab = measured.map((sample) => sample.averageMsPerDab);
const compositing = measured.map((sample) => sample.compositingMs);
const hashes = [...new Set(measured.map((sample) => sample.pixelHash))];
const internalEngine = (bridge as unknown as { _engine?: { context: { compositedBuffer: Uint8ClampedArray } } })._engine;
if (!internalEngine) throw new Error('TypeScript fallback engine buffer is unavailable.');
const goldenArtifacts = writeRgbaPngArtifacts(
  'typescript',
  Uint8Array.from(internalEngine.context.compositedBuffer),
  1024,
  768
);
const activeLayerExport = bridge.renderExportBuffer({ includePaper: false, onlyActiveLayer: true, scale: 1 });
const activeLayerArtifacts = writeRgbaPngArtifacts(
  'typescript-active-layer',
  Uint8Array.from(activeLayerExport.buffer),
  activeLayerExport.width,
  activeLayerExport.height
);
const output = {
  schema: 'aladyn-m1-runtime-benchmark/1.0',
  capturedUtc: new Date().toISOString(),
  workload: {
    id: 'technical-spiral-stroke-120',
    description: 'Deterministic 120-sample G-Pen spiral stroke',
    canvasWidth: 1024,
    canvasHeight: 768,
    warmupIterations: warmupCount,
    measuredIterations: measuredCount,
    strokeSamples: 120,
  },
  runtime: {
    selected: runtime,
    isWasmAccelerated: bridge.isWasmAccelerated,
    node: process.version,
    platform: process.platform,
    architecture: process.arch,
  },
  artifacts: goldenArtifacts,
  activeLayerArtifacts,
  statistics: {
    wallMs: {
      min: Number(Math.min(...wall).toFixed(4)),
      median: Number(median(wall).toFixed(4)),
      p95: Number(percentile(wall, 0.95).toFixed(4)),
      max: Number(Math.max(...wall).toFixed(4)),
    },
    engineStrokeMs: {
      min: Number(Math.min(...stroke).toFixed(4)),
      median: Number(median(stroke).toFixed(4)),
      p95: Number(percentile(stroke, 0.95).toFixed(4)),
      max: Number(Math.max(...stroke).toFixed(4)),
    },
    averageMsPerDab: {
      min: Number(Math.min(...perDab).toFixed(6)),
      median: Number(median(perDab).toFixed(6)),
      p95: Number(percentile(perDab, 0.95).toFixed(6)),
      max: Number(Math.max(...perDab).toFixed(6)),
    },
    compositingMs: {
      min: Number(Math.min(...compositing).toFixed(4)),
      median: Number(median(compositing).toFixed(4)),
      p95: Number(percentile(compositing, 0.95).toFixed(4)),
      max: Number(Math.max(...compositing).toFixed(4)),
    },
    deterministicHashes: hashes,
    allHashesIdentical: hashes.length === 1,
    allGatesPassed: measured.every((sample) => sample.gatePass),
  },
  samples,
  limitations: [
    'This is the TypeScript bridge runtime selected by EngineBridgeClient in a fresh Node process.',
    'It does not measure Rust/WASM or the Tauri native host.',
    'Cold process startup is excluded; two in-process warmups precede ten measured runs.',
    'Results are specific to the captured host and are not cross-machine performance claims.',
  ],
};

const outputPath = join(dirname(fileURLToPath(import.meta.url)), 'typescript-benchmark.json');
writeFileSync(outputPath, JSON.stringify(output, null, 2) + '\n', 'utf8');
process.stdout.write(JSON.stringify({
  outputPath,
  runtime: output.runtime,
  statistics: output.statistics,
}, null, 2) + '\n');
