import assert from 'node:assert/strict';
import test from 'node:test';
import { loadApplicationAfterWasmInitialization } from '../wasm-bootstrap';

test('loads the UI module only after WASM initialization resolves', async () => {
  const events: string[] = [];
  let resolveInitialization!: (value: unknown) => void;

  const initializeWasm = () => {
    events.push('wasm:start');
    return new Promise<unknown>((resolve) => {
      resolveInitialization = (value) => {
        events.push('wasm:ready');
        resolve(value);
      };
    });
  };

  const loadApplication = async () => {
    events.push('app:import');
    return { default: 'application-module' };
  };

  const pending = loadApplicationAfterWasmInitialization(
    initializeWasm,
    loadApplication
  );

  await Promise.resolve();
  assert.deepEqual(events, ['wasm:start']);

  resolveInitialization({ exports: true });
  const application = await pending;

  assert.deepEqual(events, ['wasm:start', 'wasm:ready', 'app:import']);
  assert.equal(application.default, 'application-module');
});

test('loads the UI module with fallback available when WASM initialization fails', async () => {
  const events: string[] = [];
  const initializationError = new Error('WASM unavailable');

  const application = await loadApplicationAfterWasmInitialization(
    async () => {
      events.push('wasm:start');
      throw initializationError;
    },
    async () => {
      events.push('app:import');
      return { default: 'typescript-fallback-module' };
    },
    (error) => {
      assert.equal(error, initializationError);
      events.push('wasm:fallback');
    }
  );

  assert.deepEqual(events, ['wasm:start', 'wasm:fallback', 'app:import']);
  assert.equal(application.default, 'typescript-fallback-module');
});

test('continues to fallback if the WASM initializer throws synchronously', async () => {
  const events: string[] = [];

  const application = await loadApplicationAfterWasmInitialization(
    () => {
      events.push('wasm:start');
      throw new Error('synchronous WASM startup failure');
    },
    async () => {
      events.push('app:import');
      return 'fallback-loaded';
    },
    () => events.push('wasm:error')
  );

  assert.deepEqual(events, ['wasm:start', 'wasm:error', 'app:import']);
  assert.equal(application, 'fallback-loaded');
});
