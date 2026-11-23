import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { deterministicNoise2D, fnv1aHashBytes } from './utils';
import { ColorEngine } from './core/color';

// Import ESM web package from wasm-bindgen
import init, {
  initSync,
  wasm_deterministic_noise_2d,
  wasm_fnv1a_hash_bytes,
  wasm_srgb8_to_linear,
  wasm_linear_to_srgb8,
} from '../../crates/aladyn-engine/pkg-web/aladyn_engine.js';

// Synchronously load the wasm binary in Node.js test environment
const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const wasmPath = path.resolve(__dirname, '../../crates/aladyn-engine/pkg-web/aladyn_engine_bg.wasm');
const wasmBytes = fs.readFileSync(wasmPath);
initSync(wasmBytes);

test('PARITY GATE 1: Deterministic Noise 2D (Rust Wasm vs TypeScript)', () => {
  const seeds = [101, 202, 1337, 404, 505];
  for (const seed of seeds) {
    for (let x = -50; x <= 50; x += 5) {
      for (let y = -50; y <= 50; y += 5) {
        const tsVal = deterministicNoise2D(x, y, seed);
        const rustVal = wasm_deterministic_noise_2d(x, y, seed);
        assert.equal(
          rustVal,
          tsVal,
          `Noise mismatch at (${x}, ${y}) with seed ${seed}: Rust=${rustVal}, TS=${tsVal}`
        );
      }
    }
  }
});

test('PARITY GATE 2: FNV-1a Hash of Pixel Buffers (Rust Wasm vs TypeScript)', () => {
  const buffer1 = new Uint8Array([10, 20, 30, 255, 100, 200, 50, 255]);
  const tsHash1 = fnv1aHashBytes(buffer1);
  const rustHash1 = wasm_fnv1a_hash_bytes(buffer1);
  assert.equal(rustHash1, tsHash1);

  // Large buffer (100,000 bytes)
  const buffer2 = new Uint8Array(100000);
  for (let i = 0; i < buffer2.length; i++) {
    buffer2[i] = (i * 37) & 0xff;
  }
  const tsHash2 = fnv1aHashBytes(buffer2);
  const rustHash2 = wasm_fnv1a_hash_bytes(buffer2);
  assert.equal(rustHash2, tsHash2);
});

test('PARITY GATE 3: 12-bit sRGB <-> Linear Light LUT (Rust Wasm vs TypeScript)', () => {
  for (let b = 0; b < 256; b++) {
    const tsLin = ColorEngine.srgb8ToLinear(b);
    const rustLin = wasm_srgb8_to_linear(b);
    assert.ok(
      Math.abs(rustLin - tsLin) < 1e-6,
      `srgb8ToLinear mismatch at ${b}: Rust=${rustLin}, TS=${tsLin}`
    );
  }

  for (let j = 0; j < 4096; j++) {
    const lin = j / 4095.0;
    const tsSrgb = ColorEngine.linearToSrgb8(lin);
    const rustSrgb = wasm_linear_to_srgb8(lin);
    assert.equal(
      rustSrgb,
      tsSrgb,
      `linearToSrgb8 mismatch at linear=${lin} (step ${j}): Rust=${rustSrgb}, TS=${tsSrgb}`
    );
  }
});
