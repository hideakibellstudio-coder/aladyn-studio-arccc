import { writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { BezierLutCurve } from '../../../../engine/core/math/index.ts';

const here = dirname(fileURLToPath(import.meta.url));
const curve = new BezierLutCurve({ x: 0.33, y: 0.33 }, { x: 0.66, y: 0.66 }, true);
const lut = curve.lut;
let maxFloorError = 0;
let maxInterpolatedError = 0;
let maxFloorErrorPressure = 0;
let maxInterpolatedErrorPressure = 0;

for (let sample = 0; sample <= 65536; sample++) {
  const pressure = sample / 65536;
  const floored = curve.sample(pressure);
  const position = pressure * (BezierLutCurve.LUT_SIZE - 1);
  const lower = Math.floor(position);
  const upper = Math.min(BezierLutCurve.LUT_SIZE - 1, lower + 1);
  const fraction = position - lower;
  const interpolated = lut[lower] + (lut[upper] - lut[lower]) * fraction;
  const floorError = Math.abs(floored - pressure);
  const interpolatedError = Math.abs(interpolated - pressure);
  if (floorError > maxFloorError) {
    maxFloorError = floorError;
    maxFloorErrorPressure = pressure;
  }
  if (interpolatedError > maxInterpolatedError) {
    maxInterpolatedError = interpolatedError;
    maxInterpolatedErrorPressure = pressure;
  }
}

const pressure = 0.72;
const idx = Math.floor(pressure * (BezierLutCurve.LUT_SIZE - 1));
const position = pressure * (BezierLutCurve.LUT_SIZE - 1);
const lower = Math.floor(position);
const upper = Math.min(BezierLutCurve.LUT_SIZE - 1, lower + 1);
const fraction = position - lower;
const interpolatedAt072 = lut[lower] + (lut[upper] - lut[lower]) * fraction;
const result = {
  schema: 'aladyn-m1-pressure-lut-quantization/1.0',
  capturedUtc: new Date().toISOString(),
  curve: { p1: { x: 0.33, y: 0.33 }, p2: { x: 0.66, y: 0.66 }, enabled: true, lutSize: BezierLutCurve.LUT_SIZE },
  grid: { samples: 65537, domain: [0, 1] },
  originalFloorSample: {
    maxAbsoluteErrorAgainstIdentity: maxFloorError,
    atPressure: maxFloorErrorPressure,
    quantizationStep: 1 / (BezierLutCurve.LUT_SIZE - 1),
  },
  linearInterpolatedSample: {
    maxAbsoluteErrorAgainstIdentity: maxInterpolatedError,
    atPressure: maxInterpolatedErrorPressure,
  },
  pressure072: {
    input: pressure,
    floorIndex: idx,
    floorSample: curve.sample(pressure),
    interpolatedSample: interpolatedAt072,
    rawPressureUsedByRustWhenCurveIsNull: pressure,
  },
  conclusion: 'The enabled default linear TS curve floor-samples a 256-entry LUT. Rust has no curve and uses raw pressure. Interpolation makes the TS default curve agree with the raw-pressure identity path within the measured interpolation error.',
};
writeFileSync(join(here, 'pressure-lut-quantization-probe.json'), JSON.stringify(result, null, 2) + '\n');
process.stdout.write(JSON.stringify(result, null, 2) + '\n');
