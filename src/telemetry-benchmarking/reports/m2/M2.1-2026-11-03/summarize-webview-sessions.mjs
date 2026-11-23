import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = path.dirname(fileURLToPath(import.meta.url));
const run1 = JSON.parse(fs.readFileSync(path.join(dir, 'tauri-webview-ipc-results-run1.json'), 'utf8'));
const run2 = JSON.parse(fs.readFileSync(path.join(dir, 'tauri-webview-ipc-results-run2.json'), 'utf8'));

function percentile(values, p) {
  const sorted = [...values].sort((a, b) => a - b);
  if (!sorted.length) return null;
  const index = (sorted.length - 1) * p;
  const lower = Math.floor(index);
  const upper = Math.ceil(index);
  if (lower === upper) return sorted[lower];
  return sorted[lower] + (sorted[upper] - sorted[lower]) * (index - lower);
}
function stats(values) {
  if (!values.length) return { n: 0, min: null, median: null, p95: null, max: null };
  return {
    n: values.length,
    min: Math.min(...values),
    median: percentile(values, 0.5),
    p95: percentile(values, 0.95),
    max: Math.max(...values),
  };
}
function seriesSummary(name, selector) {
  const runValues = [run1, run2].map((report) =>
    selector.call(report)
      .filter((sample) => sample.phase === 'measured')
      .map((sample) => selector.value(sample))
  );
  const combined = runValues.flat();
  return {
    name,
    run1: stats(runValues[0]),
    run2: stats(runValues[1]),
    combined: stats(combined),
  };
}

const reports = [run1, run2];
const chunkSizes = [2, 4, 8, 16];
const chunks = chunkSizes.map((batchSize) => {
  const perRun = reports.map((report) => {
    const chunk = report.nativeChunkedIpc.find((item) => item.batchSize === batchSize);
    return chunk.samples
      .filter((sample) => sample.phase === 'measured')
      .map((sample) => sample.webviewRoundTripWallMs);
  });
  return {
    batchSize,
    ipcRequestsPerStroke: Math.ceil(120 / batchSize),
    run1: stats(perRun[0]),
    run2: stats(perRun[1]),
    combined: stats([...perRun[0], ...perRun[1]]),
  };
});

const result = {
  schema: 'aladyn.m2.1-webview-session-aggregate/1.0',
  generatedAt: new Date().toISOString(),
  sessionCount: 2,
  measurementsPerRun: 10,
  runs: [
    { id: 'run1', capturedAt: run1.capturedAt },
    { id: 'run2', capturedAt: run2.capturedAt },
  ],
  workload: run2.workload,
  runtimeComparisons: [
    seriesSummary('production-ui-singleton-typescript', {
      value: (sample) => sample.wallMs,
      call: (report) => report.productionUiSingleton.samples,
    }),
    seriesSummary('fresh-wasm-bridge-in-webview', {
      value: (sample) => sample.wallMs,
      call: (report) => report.wasmWebView.samples,
    }),
    seriesSummary('native-host-one-batch-120', {
      value: (sample) => sample.webviewRoundTripWallMs,
      call: (report) => report.nativeBatch.samples,
    }),
    seriesSummary('native-host-one-ipc-per-sample', {
      value: (sample) => sample.webviewRoundTripWallMs,
      call: (report) => report.nativePerSampleIpc.samples,
    }),
  ],
  nativeChunkedIpc: chunks,
  readbackByRun: reports.map((report, index) => ({
    run: index + 1,
    capturedAt: report.capturedAt,
    metricsRoundTripMs: report.nativeReadback.metricsRoundTripMs,
    fullRgba3MiBRoundTripMs: report.nativeReadback.pixelBufferRoundTripMs,
    rgbaBytes: report.nativeReadback.rgbaBytes,
  })),
  pixelParity: reports.map((report, index) => ({
    run: index + 1,
    tsVsWasmExact: report.singletonVsWasmParity.exactByteParity,
    tsVsWasmDifferingBytes: report.singletonVsWasmParity.differingBytes,
    wasmVsNativeExact: report.pixelParity.exactByteParity,
    wasmVsNativeDifferingBytes: report.pixelParity.differingBytes,
    rgbaSha256: report.pixelParity.wasmSha256,
    fnv1a: report.nativeReadback.calculatedPixelHash,
  })),
  ownership: reports.map((report, index) => ({
    run: index + 1,
    productionSingletonRuntime: report.productionUiSingleton.runtimeAtSingletonConstruction,
    wasmMemoryAvailableBeforeExplicitWait:
      report.initializationEvidence?.wasmMemoryAvailableAtSingletonProbeStart ??
      report.productionUiSingleton?.wasmMemoryAvailableAtSingletonProbeStart ??
      report.productionUiSingleton?.wasmMemoryAvailableAfterModuleInitialization ??
      null,
    wasmInitializationWaitMs:
      report.initializationEvidence?.wasmInitializationWaitMs ??
      report.wasmWebView?.initializationWaitMs ??
      null,
    wasmMemoryAvailableAfterWait:
      report.initializationEvidence?.wasmMemoryAvailableAfterWait ??
      report.uiHostOwnershipSnapshot?.wasmModuleMemoryAvailableAfterInitialization ??
      null,
    freshBridgeRuntime: report.uiHostOwnershipSnapshot.freshProbeBridgeRuntime,
    hostRuntime: report.uiHostOwnershipSnapshot.hostRuntime,
  })),
  limitations: [
    'Two independent packaged-WebView sessions; each runtime series has 10 measured samples after 2 warmups.',
    'Runtime order is fixed within each session: production singleton TypeScript, fresh WASM, native batch, per-sample IPC, then chunked IPC. Run-to-run differences must not be mistaken for randomized A/B evidence.',
    'Pointer samples are delivered in a burst with no physical stylus timing delays. Chunk-size results measure accumulated IPC roundtrips, not real requestAnimationFrame scheduling.',
    'No physical pen hardware, GPU dirty-region upload, or real UI stroke routing to native AppState was exercised.',
  ],
};

const output = path.join(dir, 'M2.1-WEBVIEW-SESSION-AGGREGATE.json');
fs.writeFileSync(output, JSON.stringify(result, null, 2) + '\n', 'utf8');
console.log(JSON.stringify(result, null, 2));
