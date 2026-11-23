import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';

const dir = path.dirname(fileURLToPath(import.meta.url));
const readJson = (name) => JSON.parse(fs.readFileSync(path.join(dir, name), 'utf8'));
const sha256 = (buffer) => createHash('sha256').update(buffer).digest('hex');
const wasm = readJson('wasm-core-benchmark.json');
const native = readJson('native-core-benchmark.json');

const wasmRgba = fs.readFileSync(path.join(dir, 'wasm-core-golden.rgba'));
const nativeRgba = fs.readFileSync(path.join(dir, 'native-core-golden.rgba'));
let differingBytes = 0;
let differingPixels = 0;
let maxChannelDelta = 0;
for (let i = 0; i < Math.min(wasmRgba.length, nativeRgba.length); i++) {
  if (wasmRgba[i] !== nativeRgba[i]) {
    differingBytes++;
    maxChannelDelta = Math.max(maxChannelDelta, Math.abs(wasmRgba[i] - nativeRgba[i]));
  }
}
for (let i = 0; i < Math.min(wasmRgba.length, nativeRgba.length); i += 4) {
  if (
    wasmRgba[i] !== nativeRgba[i] ||
    wasmRgba[i + 1] !== nativeRgba[i + 1] ||
    wasmRgba[i + 2] !== nativeRgba[i + 2] ||
    wasmRgba[i + 3] !== nativeRgba[i + 3]
  ) differingPixels++;
}

const lumenWasm = fs.readFileSync(path.join(dir, 'wasm-core-lifecycle.lumen'), 'utf8');
const lumenNative = fs.readFileSync(path.join(dir, 'native-core-lifecycle.lumen'), 'utf8');
const jsonWasm = JSON.parse(lumenWasm);
const jsonNative = JSON.parse(lumenNative);
const packageDiffs = [];
function compareJson(a, b, currentPath = '$') {
  if (packageDiffs.length >= 100) return;
  if (a === b) return;
  if (typeof a !== typeof b || a === null || b === null) {
    packageDiffs.push({ path: currentPath, wasm: a, native: b });
    return;
  }
  if (Array.isArray(a) || Array.isArray(b)) {
    if (!Array.isArray(a) || !Array.isArray(b) || a.length !== b.length) {
      packageDiffs.push({
        path: currentPath,
        wasm: Array.isArray(a) ? 'array length ' + a.length : typeof a,
        native: Array.isArray(b) ? 'array length ' + b.length : typeof b,
      });
      return;
    }
    for (let i = 0; i < a.length; i++) compareJson(a[i], b[i], currentPath + '[' + i + ']');
    return;
  }
  if (typeof a === 'object') {
    const keys = [...new Set([...Object.keys(a), ...Object.keys(b)])].sort();
    for (const key of keys) {
      if (!(key in a) || !(key in b)) {
        packageDiffs.push({ path: currentPath + '.' + key, wasm: a[key] ?? '<missing>', native: b[key] ?? '<missing>' });
      } else compareJson(a[key], b[key], currentPath + '.' + key);
    }
    return;
  }
  if (typeof a === 'string' && typeof b === 'string' && (a.length > 256 || b.length > 256)) {
    packageDiffs.push({
      path: currentPath,
      wasm: { length: a.length, sha256: sha256(Buffer.from(a, 'utf8')) },
      native: { length: b.length, sha256: sha256(Buffer.from(b, 'utf8')) },
    });
    return;
  }
  packageDiffs.push({ path: currentPath, wasm: a, native: b });
}

function canonicalizeDocument(document) {
  const clone = JSON.parse(JSON.stringify(document));
  if (Array.isArray(clone.layers)) {
    clone.layers.sort((a, b) => (a.uid ?? 0) - (b.uid ?? 0));
    for (const layer of clone.layers) {
      if (Array.isArray(layer.tiles)) {
        layer.tiles.sort((a, b) =>
          (a.ty ?? 0) - (b.ty ?? 0) || (a.tx ?? 0) - (b.tx ?? 0)
        );
      }
    }
  }
  return clone;
}

compareJson(canonicalizeDocument(jsonWasm), canonicalizeDocument(jsonNative));

const wasmStroke = wasm.statistics.engineStrokeMs;
const nativeStroke = native.statistics.engineStrokeMs;
const wasmComposite = wasm.statistics.compositingMs;
const nativeComposite = native.statistics.compositingMs;
const result = {
  schema: 'aladyn.m2.1-core-runtime-comparison/1.0',
  capturedAt: new Date().toISOString(),
  workload: wasm.workload,
  pixelParity: {
    wasmBytes: wasmRgba.length,
    nativeBytes: nativeRgba.length,
    lengthsEqual: wasmRgba.length === nativeRgba.length,
    wasmSha256: sha256(wasmRgba),
    nativeSha256: sha256(nativeRgba),
    differingBytes,
    differingPixels,
    maxChannelDelta,
    exactByteParity: wasmRgba.length === nativeRgba.length && differingBytes === 0,
  },
  engineMetrics: {
    wasm: {
      strokeMedianMs: wasmStroke.median,
      strokeP95Ms: wasmStroke.p95,
      compositingMedianMs: wasmComposite.median,
      dabs: wasm.statistics.totalDabs,
      activeTiles: wasm.statistics.activeTiles,
      allocatedKiB: wasm.statistics.allocatedKiB,
      pixelHash: wasm.statistics.pixelHash,
    },
    native: {
      strokeMedianMs: nativeStroke.median,
      strokeP95Ms: nativeStroke.p95,
      compositingMedianMs: nativeComposite.median,
      dabs: native.statistics.totalDabs,
      activeTiles: native.statistics.activeTiles,
      allocatedKiB: native.statistics.allocatedKiB,
      pixelHash: native.statistics.pixelHash,
    },
    nativeStrokeMedianImprovementPercent: (1 - nativeStroke.median / wasmStroke.median) * 100,
    nativeStrokeP95ImprovementPercent: (1 - nativeStroke.p95 / wasmStroke.p95) * 100,
    nativeCompositingMedianImprovementPercent: (1 - nativeComposite.median / wasmComposite.median) * 100,
    directWallTimeComparable: false,
    directWallTimeReason: 'WASM wall time includes EngineBridgeClient and mcpExecutePracticalFlow; native wall time calls AladynPaintingEngineFacade directly. Use engine-internal telemetry for the core comparison.',
  },
  lifecycle: {
    wasm: wasm.lifecycle,
    native: native.lifecycle,
    allChecksPassed:
      wasm.lifecycle.allLifecycleChecksPassed === true &&
      native.lifecycle.allLifecycleChecksPassed === true,
    sameBeforeCancelHash: wasm.lifecycle.beforeCancelHash === native.lifecycle.beforeCancelHash,
    sameCommittedHash: wasm.lifecycle.committedHash === native.lifecycle.committedHash,
    sameUndoHash: wasm.lifecycle.undoneHash === native.lifecycle.undoneHash,
    sameRedoHash: wasm.lifecycle.redoneHash === native.lifecycle.redoneHash,
  },
  lumenPackage: {
    wasmBytes: Buffer.byteLength(lumenWasm, 'utf8'),
    nativeBytes: Buffer.byteLength(lumenNative, 'utf8'),
    byteIdentical: lumenWasm === lumenNative,
    canonicalizedSemanticEqual: packageDiffs.length === 0,
    canonicalization: 'Sort layers by uid and tiles by (ty, tx) before structured comparison.',
    rawWasmTileOrder: jsonWasm.layers.map((layer) => ({
      uid: layer.uid,
      tiles: layer.tiles.map((tile) => [tile.tx, tile.ty]),
    })),
    rawNativeTileOrder: jsonNative.layers.map((layer) => ({
      uid: layer.uid,
      tiles: layer.tiles.map((tile) => [tile.tx, tile.ty]),
    })),
    differences: packageDiffs,
  },
  architectureLimits: [
    'This compares the WebAssembly Rust core in a Node harness with the native AladynPaintingEngineFacade used by Tauri AppState.',
    'It does not execute the UI in WebView2 or exercise Tauri command dispatch/IPC.',
    'The observed core-runtime advantage cannot decide ownership/cutover without transport, UI scheduling, WebView/GPU, cold-start and full-document lifecycle measurements.',
  ],
};
fs.writeFileSync(path.join(dir, 'core-runtime-comparison.json'), JSON.stringify(result, null, 2) + '\n');
console.log(JSON.stringify(result, null, 2));
