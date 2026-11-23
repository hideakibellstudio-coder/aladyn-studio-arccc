import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const dir = path.dirname(fileURLToPath(import.meta.url));
const readJson = (name) => JSON.parse(fs.readFileSync(path.join(dir, name), 'utf8'));
const sessions = {
  run1: readJson('M2.3-webview-session-run1.json'),
  run2: readJson('M2.3-webview-session-run2.json'),
};

function stat(values) {
  const data = values.filter((value) => Number.isFinite(value)).sort((a, b) => a - b);
  if (!data.length) return { n: 0, median: 0, p95: 0, mean: 0, max: 0 };
  const quantile = (p) => {
    const index = (data.length - 1) * p;
    const lower = Math.floor(index);
    const upper = Math.ceil(index);
    return lower === upper
      ? data[lower]
      : data[lower] + (data[upper] - data[lower]) * (index - lower);
  };
  return {
    n: data.length,
    median: quantile(0.5),
    p95: quantile(0.95),
    mean: data.reduce((sum, value) => sum + value, 0) / data.length,
    max: data[data.length - 1],
  };
}

const runtimes = ['wasm', 'native'];
const aggregate = {
  schema: 'aladyn.m2.3-aggregate.v1',
  generatedAt: new Date().toISOString(),
  sourceSessions: ['M2.3-webview-session-run1.json', 'M2.3-webview-session-run2.json'],
  sessionValidity: {},
  runtimes: {},
  comparison: {},
  limitations: [
    'The two corrected sessions follow alternating runtime order; preliminary initial-damage runs are excluded.',
    'Input is synthetic at an 8 ms target interval; no physical stylus was used.',
    'WebGL timing is CPU-side submission timing, not GPU completion timing.',
    'The production CanvasViewport handlers were not redirected; ARC-09 and ARC-12 remain unapproved.',
  ],
};

for (const [name, report] of Object.entries(sessions)) {
  const native = report.native;
  const nativeMeasurements = native.fullMeasurements;
  aggregate.sessionValidity[name] = {
    success: report.success,
    order: report.order,
    benchmarkPixelParityExact: report.benchmarkPixelParity?.exact === true,
    lifecyclePixelParityExact: report.lifecyclePixelParity?.exact === true,
    wasmLifecyclePassed: report.wasm?.lifecycle?.lifecyclePassed === true,
    nativeLifecyclePassed: report.native?.lifecycle?.lifecyclePassed === true,
    productionSingletonRuntime: report.ownership?.productionSingletonRuntime,
    productionSingletonHasOpenDocument: report.ownership?.productionSingletonHasOpenDocument,
    firstNativeMeasuredFrameDirtyBytes:
      report.native.fullMeasurements?.[0]?.frames?.[0]?.dirtyBytes ?? null,
  };
  if (!report.success || !report.benchmarkPixelParity?.exact ||
      !report.lifecyclePixelParity?.exact ||
      !report.wasm.lifecycle.lifecyclePassed ||
      !report.native.lifecycle.lifecyclePassed) {
    throw new Error('Corrected session failed a required evidence gate: ' + name);
  }
  if (nativeMeasurements.some((measurement) => measurement.processedSamples !== 120 ||
      measurement.lostSamples !== 0 || !measurement.orderingPreserved ||
      !measurement.success)) {
    throw new Error('Native frame batch integrity failed in ' + name);
  }
}

for (const runtime of runtimes) {
  const reports = [sessions.run1[runtime], sessions.run2[runtime]];
  const measurements = reports.flatMap((report) => report.fullMeasurements);
  const frames = measurements.flatMap((measurement) => measurement.frames);
  const allSamples = measurements.flatMap((measurement) => measurement.inputIntervalMs);
  const rafIntervals = measurements.flatMap((measurement) => measurement.frameIntervalMs);
  const metrics = {
    wallMs: stat(measurements.map((measurement) => measurement.wallMs)),
    producerDurationMs: stat(measurements.map((measurement) => measurement.producerDurationMs)),
    engineStrokeTelemetryMs: stat(measurements.map((measurement) => measurement.engineStrokeMs ?? 0)),
    hostCoreFrameSumMsPerStroke: stat(measurements.map((measurement) => measurement.totalHostCoreMs)),
    dirtyRegionCopyMsPerStroke: stat(measurements.map((measurement) => measurement.totalDirtyCopyMs)),
    webglSubmitCpuMsPerStroke: stat(measurements.map((measurement) => measurement.totalWebglSubmitCpuMs)),
    dirtyBytesPerStroke: stat(measurements.map((measurement) => measurement.totalDirtyBytes)),
    responseBytesPerStroke: stat(measurements.map((measurement) => measurement.totalResponseBytes)),
    frameCountPerStroke: stat(measurements.map((measurement) => measurement.frameCount)),
    samplesPerFrame: stat(frames.map((frame) => frame.sampleCount)),
    inputSampleIntervalMs: stat(allSamples),
    requestAnimationFrameIntervalMs: stat(rafIntervals),
    frameQueueWaitMs: stat(frames.map((frame) => frame.queueWaitMs)),
    frameIpcRoundTripMs: stat(frames.map((frame) => frame.ipcRoundTripMs)),
    frameHostCoreMs: stat(frames.map((frame) => frame.hostCoreMs)),
    frameMutexWaitMs: stat(frames.map((frame) => frame.mutexWaitMs)),
    frameDirtyCopyMs: stat(frames.map((frame) => frame.dirtyCopyMs)),
    frameWebglSubmitCpuMs: stat(frames.map((frame) => frame.webglSubmitCpuMs)),
    dirtyBytesPerFrame: stat(frames.map((frame) => frame.dirtyBytes)),
    ipcResponseBytesPerFrame: stat(frames.map((frame) => frame.responseBytes)),
    maxOutstandingFrameRequests: Math.max(...measurements.map((measurement) => measurement.maxBacklogFrames)),
    lostSamples: measurements.reduce((sum, measurement) => sum + measurement.lostSamples, 0),
    processedSamples: measurements.reduce((sum, measurement) => sum + measurement.processedSamples, 0),
    orderingPreserved: measurements.every((measurement) => measurement.orderingPreserved),
    allTrialsSuccessful: measurements.every((measurement) => measurement.success),
    finalPixelHashes: [...new Set(reports.map((report) => report.finalPixelHash))],
    finalRgbaSha256: [...new Set(reports.map((report) => report.finalRgbaSha256))],
    firstNativeMeasuredFrameDirtyBytes: null,
  };
  aggregate.runtimes[runtime] = metrics;
}

aggregate.sessionValidity.run1.firstNativeMeasuredFrameDirtyBytes =
  sessions.run1.native.fullMeasurements[0].frames[0].dirtyBytes;
aggregate.sessionValidity.run2.firstNativeMeasuredFrameDirtyBytes =
  sessions.run2.native.fullMeasurements[0].frames[0].dirtyBytes;

const wasmWall = aggregate.runtimes.wasm.wallMs.median;
const nativeWall = aggregate.runtimes.native.wallMs.median;
const delta = nativeWall - wasmWall;
aggregate.comparison = {
  nativeMinusWasmWallMedianMs: delta,
  nativeWallMedianRelativeToWasmPercent: (delta / wasmWall) * 100,
  nativeHasLowerMedianWallTime: nativeWall < wasmWall,
  nativeHasLowerP95WallTime:
    aggregate.runtimes.native.wallMs.p95 < aggregate.runtimes.wasm.wallMs.p95,
  exactBenchmarkPixelParity:
    sessions.run1.benchmarkPixelParity.exact && sessions.run2.benchmarkPixelParity.exact,
  exactLifecyclePixelParity:
    sessions.run1.lifecyclePixelParity.exact && sessions.run2.lifecyclePixelParity.exact,
  allTwentyMeasurementsPerRuntimeProcessed120Samples:
    aggregate.runtimes.wasm.processedSamples === 20 * 120 &&
    aggregate.runtimes.native.processedSamples === 20 * 120,
  zeroLostSamples:
    aggregate.runtimes.wasm.lostSamples === 0 &&
    aggregate.runtimes.native.lostSamples === 0,
  architectureApproved: false,
  arc09Approved: false,
  arc12Approved: false,
  reason: 'The probe compares isolated owners; production pointer input and document ownership have not been cut over.',
};

const output = path.join(dir, 'M2.3-AGGREGATE.json');
fs.writeFileSync(output, JSON.stringify(aggregate, null, 2) + '\n', 'utf8');
console.log(JSON.stringify({
  output,
  sessions: aggregate.sessionValidity,
  runtimes: {
    wasm: {
      wallMs: aggregate.runtimes.wasm.wallMs,
      engineStrokeTelemetryMs: aggregate.runtimes.wasm.engineStrokeTelemetryMs,
      webglSubmitCpuMsPerStroke: aggregate.runtimes.wasm.webglSubmitCpuMsPerStroke,
      dirtyBytesPerStroke: aggregate.runtimes.wasm.dirtyBytesPerStroke,
      frameQueueWaitMs: aggregate.runtimes.wasm.frameQueueWaitMs,
      lostSamples: aggregate.runtimes.wasm.lostSamples,
    },
    native: {
      wallMs: aggregate.runtimes.native.wallMs,
      engineStrokeTelemetryMs: aggregate.runtimes.native.engineStrokeTelemetryMs,
      webglSubmitCpuMsPerStroke: aggregate.runtimes.native.webglSubmitCpuMsPerStroke,
      dirtyBytesPerStroke: aggregate.runtimes.native.dirtyBytesPerStroke,
      responseBytesPerStroke: aggregate.runtimes.native.responseBytesPerStroke,
      frameIpcRoundTripMs: aggregate.runtimes.native.frameIpcRoundTripMs,
      frameQueueWaitMs: aggregate.runtimes.native.frameQueueWaitMs,
      maxOutstandingFrameRequests: aggregate.runtimes.native.maxOutstandingFrameRequests,
      lostSamples: aggregate.runtimes.native.lostSamples,
    },
  },
  comparison: aggregate.comparison,
}, null, 2));
