import assert from 'node:assert/strict';
import test from 'node:test';
import {
  queryNativePenInventory,
  type NativeTabletDevice,
} from './tauri';

const huionInventoryEntry: NativeTabletDevice = {
  device_name: 'Huion Tablet_GS1331',
  device_type: 'integrated_pen',
  max_active_contacts: 1,
  pressure_range: { min: 0, max: 8191 },
  has_tilt_x: true,
  has_tilt_y: true,
  has_twist: false,
  capabilities_available: true,
  is_attached: true,
};

test('does not report native devices outside the Tauri runtime', async () => {
  let invoked = false;
  const result = await queryNativePenInventory(false, async () => {
    invoked = true;
    return [huionInventoryEntry];
  });

  assert.deepEqual(result, []);
  assert.equal(invoked, false);
});

test('returns the exact inventory supplied by the native host', async () => {
  const expected = [huionInventoryEntry];
  const commands: string[] = [];
  const result = await queryNativePenInventory(true, async (command) => {
    commands.push(command);
    return expected;
  });

  assert.strictEqual(result, expected);
  assert.deepEqual(commands, ['query_tablets']);
});

test('does not synthesize a device when the Tauri invoke API is missing', async () => {
  await assert.rejects(
    queryNativePenInventory(true),
    /Tauri invoke API is unavailable/,
  );
});

test('preserves native inventory query failures instead of fabricating a fallback', async () => {
  await assert.rejects(
    queryNativePenInventory(true, async () => {
      throw new Error('Windows pointer inventory query failed');
    }),
    /Windows pointer inventory query failed/,
  );
});
