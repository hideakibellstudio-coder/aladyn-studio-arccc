import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const directory = dirname(fileURLToPath(import.meta.url));
const width = 1024;
const height = 768;
const pixelCount = width * height;
const ts = readFileSync(join(directory, 'typescript-active-layer-golden.rgba'));
const wasm = readFileSync(join(directory, 'wasm-active-layer-golden.rgba'));

if (ts.length !== pixelCount * 4 || wasm.length !== pixelCount * 4) {
  throw new Error(`Unexpected golden RGBA lengths: TS=${ts.length}, WASM=${wasm.length}`);
}

let differingPixels = 0;
let differingBytes = 0;
let alphaDifferingPixels = 0;
let maxChannelDelta = 0;
let absoluteChannelError = 0;
const differingChannelBytes = [0, 0, 0, 0];
let minX = width;
let minY = height;
let maxX = -1;
let maxY = -1;
let firstDifferences = [];

for (let pixel = 0; pixel < pixelCount; pixel++) {
  const offset = pixel * 4;
  let pixelDiffers = false;
  let alphaDiffers = false;
  const pixelDeltas = [];

  for (let channel = 0; channel < 4; channel++) {
    const a = ts[offset + channel];
    const b = wasm[offset + channel];
    const delta = Math.abs(a - b);
    pixelDeltas.push(delta);
    if (delta !== 0) {
      differingBytes++;
      differingChannelBytes[channel]++;
      pixelDiffers = true;
      if (channel === 3) alphaDiffers = true;
    }
    if (delta > maxChannelDelta) maxChannelDelta = delta;
    absoluteChannelError += delta;
  }

  if (pixelDiffers) {
    differingPixels++;
    if (alphaDiffers) alphaDifferingPixels++;
    const x = pixel % width;
    const y = Math.floor(pixel / width);
    minX = Math.min(minX, x);
    minY = Math.min(minY, y);
    maxX = Math.max(maxX, x);
    maxY = Math.max(maxY, y);
    if (firstDifferences.length < 30) {
      firstDifferences.push({
        x,
        y,
        typescriptRgba: Array.from(ts.subarray(offset, offset + 4)),
        wasmRgba: Array.from(wasm.subarray(offset, offset + 4)),
        absoluteChannelDeltas: pixelDeltas,
      });
    }
  }
}

const report = {
  schema: 'aladyn-active-layer-parity-report/1.0',
  capturedUtc: new Date().toISOString(),
  dimensions: { width, height, pixels: pixelCount },
  inputs: {
    typescript: {
      file: 'typescript-active-layer-golden.rgba',
      sha256: createHash('sha256').update(ts).digest('hex'),
    },
    wasm: {
      file: 'wasm-active-layer-golden.rgba',
      sha256: createHash('sha256').update(wasm).digest('hex'),
    },
  },
  comparison: {
    exactByteParity: differingBytes === 0,
    differingBytes,
    totalBytes: ts.length,
    differingPixels,
    totalPixels: pixelCount,
    differingPixelPercent: Number((differingPixels / pixelCount * 100).toFixed(6)),
    differingPixelBoundingBox: differingPixels ? {
      minX, minY, maxX, maxY,
      width: maxX - minX + 1,
      height: maxY - minY + 1,
    } : null,
    differingChannelBytesByRgba: {
      red: differingChannelBytes[0],
      green: differingChannelBytes[1],
      blue: differingChannelBytes[2],
      alpha: differingChannelBytes[3],
    },
    alphaDifferingPixels,
    maxAbsoluteChannelDelta: maxChannelDelta,
    meanAbsoluteChannelErrorPerChannel: Number((absoluteChannelError / (pixelCount * 4)).toFixed(6)),
    meanAbsoluteChannelErrorPerPixel: Number((absoluteChannelError / pixelCount).toFixed(6)),
    firstDifferences,
  },
};

const outputPath = join(directory, 'active-layer-parity-report.json');
writeFileSync(outputPath, JSON.stringify(report, null, 2) + '\n', 'utf8');
process.stdout.write(JSON.stringify({
  outputPath,
  dimensions: report.dimensions,
  comparison: {
    exactByteParity: report.comparison.exactByteParity,
    differingPixels: report.comparison.differingPixels,
    differingPixelPercent: report.comparison.differingPixelPercent,
    alphaDifferingPixels: report.comparison.alphaDifferingPixels,
    maxAbsoluteChannelDelta: report.comparison.maxAbsoluteChannelDelta,
    meanAbsoluteChannelErrorPerChannel: report.comparison.meanAbsoluteChannelErrorPerChannel,
    meanAbsoluteChannelErrorPerPixel: report.comparison.meanAbsoluteChannelErrorPerPixel,
  },
}, null, 2) + '\n');
