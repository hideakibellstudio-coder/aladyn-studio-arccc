import { readFileSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const scenarios = ['single-dab', 'single-dab-low-pressure', 'single-dab-fixed-size-no-taper', 'single-dab-fixed-size-taper', 'straight-stroke', 'spiral-120'];
const width = 512;
const height = 512;
const pixelCount = width * height;

function compare(scenario) {
  const ts = readFileSync(join(here, `${scenario}-typescript-interpolated-lut-active-layer.rgba`));
  const wasm = readFileSync(join(here, `${scenario}-wasm-interpolated-lut-active-layer.rgba`));
  if (ts.length !== pixelCount * 4 || wasm.length !== pixelCount * 4) {
    throw new Error(`Invalid buffer dimensions for ${scenario}`);
  }

  let differingPixels = 0;
  let differingBytes = 0;
  let alphaDifferingPixels = 0;
  let maxDelta = 0;
  let minX = width;
  let minY = height;
  let maxX = -1;
  let maxY = -1;
  const firstDifferences = [];
  for (let pixel = 0; pixel < pixelCount; pixel++) {
    const offset = pixel * 4;
    const deltas = [];
    let differs = false;
    let alphaDiffers = false;
    for (let channel = 0; channel < 4; channel++) {
      const delta = Math.abs(ts[offset + channel] - wasm[offset + channel]);
      deltas.push(delta);
      maxDelta = Math.max(maxDelta, delta);
      if (delta > 0) {
        differs = true;
        differingBytes++;
        if (channel === 3) alphaDiffers = true;
      }
    }
    if (differs) {
      differingPixels++;
      if (alphaDiffers) alphaDifferingPixels++;
      const x = pixel % width;
      const y = Math.floor(pixel / width);
      minX = Math.min(minX, x);
      minY = Math.min(minY, y);
      maxX = Math.max(maxX, x);
      maxY = Math.max(maxY, y);
      if (firstDifferences.length < 20) {
        firstDifferences.push({
          x, y,
          ts: Array.from(ts.subarray(offset, offset + 4)),
          wasm: Array.from(wasm.subarray(offset, offset + 4)),
          deltas,
        });
      }
    }
  }

  return {
    scenario,
    dimensions: { width, height, pixels: pixelCount },
    differingPixels,
    differingPixelPercent: Number((differingPixels / pixelCount * 100).toFixed(6)),
    differingBytes,
    alphaDifferingPixels,
    maxAbsoluteChannelDelta: maxDelta,
    differingPixelBoundingBox: differingPixels ? {
      minX, minY, maxX, maxY,
      width: maxX - minX + 1,
      height: maxY - minY + 1,
    } : null,
    firstDifferences,
  };
}

const report = {
  schema: 'aladyn-m1-stroke-parity-interpolated-lut-comparison/1.0',
  capturedUtc: new Date().toISOString(),
  results: scenarios.map(compare),
};
writeFileSync(join(here, 'stroke-parity-interpolated-lut-comparison.json'), JSON.stringify(report, null, 2) + '\n');
process.stdout.write(JSON.stringify(report, null, 2) + '\n');
