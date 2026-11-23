import { describe, it } from 'node:test';
import assert from 'node:assert';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

// Initialize Wasm synchronously
const wasmPath = path.resolve(__dirname, '../engine-wasm/aladyn_engine_bg.wasm');
const wasmBytes = fs.readFileSync(wasmPath);

const wasmModule = await import('../engine-wasm/aladyn_engine.js');
wasmModule.initSync({ module: wasmBytes });

describe('ARCcC Pillar 1 - Rust SSOT Engine Facade Verification', () => {
  it('instantiates WasmAladynEngineFacade with default 1024x768 starter document', () => {
    const facade = new wasmModule.WasmAladynEngineFacade(1024, 768, false, true);
    assert.strictEqual(facade.get_width(), 1024);
    assert.strictEqual(facade.get_height(), 768);
    assert.strictEqual(facade.has_open_document(), true);
    assert.strictEqual(facade.get_document_name(), 'Ilustração Estúdio');

    const metaJson = facade.get_layers_metadata_json();
    const meta = JSON.parse(metaJson);
    assert.strictEqual(meta.length, 1);
    assert.strictEqual(meta[0].name, 'Layer 1');
    assert.strictEqual(meta[0].uid, 1);

    // Check composited buffer pointer and length
    const ptr = facade.composited_buffer_ptr();
    const len = facade.composited_buffer_len();
    assert.ok(ptr > 0);
    assert.strictEqual(len, 1024 * 768 * 4);

    // Read paper background color from composited buffer
    const memBuffer = typeof wasmModule.initSync === 'function' ? (wasmModule as any).__wbindgen_wasm_module : null;
    // Inspect via eyedropper at (0, 0) - should be Paper Color (248, 246, 240, 255)
    const eyedropper = facade.sample_eyedropper_color(0, 0);
    assert.strictEqual(eyedropper[0], 248);
    assert.strictEqual(eyedropper[1], 246);
    assert.strictEqual(eyedropper[2], 240);
    assert.strictEqual(eyedropper[3], 255);
  });

  it('performs active stroke gesture and commits to history without bugs', () => {
    const facade = new wasmModule.WasmAladynEngineFacade(512, 512, false, true);
    assert.strictEqual(facade.can_undo(), false);

    facade.begin_stroke(100, 100, 0.5, 0, 0, 1000);
    facade.move_stroke(120, 110, 0.7, 0, 0, 1016, false);
    facade.move_stroke(140, 125, 0.9, 0, 0, 1032, false);
    facade.end_stroke();

    assert.strictEqual(facade.can_undo(), true);
    assert.strictEqual(facade.get_undo_count(), 1);

    // Undo restores cleanly
    const undoSuccess = facade.undo();
    assert.strictEqual(undoSuccess, true);
    assert.strictEqual(facade.can_redo(), true);

    // Redo restores cleanly
    const redoSuccess = facade.redo();
    assert.strictEqual(redoSuccess, true);
  });

  it('serializes and deserializes .lumen package atomically (Law 13)', () => {
    const facade = new wasmModule.WasmAladynEngineFacade(512, 512, true, true);
    const json = facade.export_lumen_package();
    assert.ok(json.includes('LUMENIA_OPEN_DOCUMENT'));

    const facade2 = new wasmModule.WasmAladynEngineFacade(256, 256, false, false);
    assert.strictEqual(facade2.has_open_document(), false);

    facade2.import_lumen_package(json);
    assert.strictEqual(facade2.has_open_document(), true);
    assert.strictEqual(facade2.get_width(), 512);
    assert.strictEqual(facade2.get_height(), 512);
  });
});
