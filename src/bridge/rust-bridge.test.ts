import { describe, it } from 'node:test';
import assert from 'node:assert';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

// Initialize Wasm synchronously for testing
const wasmPath = path.resolve(__dirname, '../engine-wasm/aladyn_engine_bg.wasm');
const wasmBytes = fs.readFileSync(wasmPath);

const wasmModule = await import('../engine-wasm/aladyn_engine.js');
wasmModule.initSync({ module: wasmBytes });

import { EngineBridgeClient } from './index';

describe('ARCcC Pillar 3 - EngineBridgeClient Integration with Rust Wasm Engine', () => {
  it('instantiates EngineBridgeClient and generates valid StudioStateSnapshot', () => {
    const client = new EngineBridgeClient(1024, 768, false, true);
    const snapshot = client.getSnapshot();

    assert.strictEqual(snapshot.hasOpenDocument, true);
    assert.strictEqual(snapshot.canvasWidth, 1024);
    assert.strictEqual(snapshot.canvasHeight, 768);
    assert.strictEqual(snapshot.activeTool, 'brush');
    assert.strictEqual(snapshot.activePresetId, 'g-pen-ink');
    assert.strictEqual(snapshot.layers.length, 1);
    assert.strictEqual(snapshot.layers[0].name, 'Layer 1');
    assert.strictEqual(snapshot.layers[0].uid, 1);
    assert.strictEqual(snapshot.canUndo, false);
    assert.strictEqual(snapshot.canRedo, false);

    const telemetryKeys = Object.keys(snapshot.telemetry).sort();
    assert.deepStrictEqual(telemetryKeys, [
      'activeTilesCount',
      'allocatedMemoryKiB',
      'avgMsPerDab',
      'canvasPixelHash',
      'cowDetachments',
      'lastCompositingMs',
      'lastStrokeMs',
      'totalDabs',
      'totalStrokes',
    ]);
    for (const field of [
      'totalStrokes',
      'totalDabs',
      'lastStrokeMs',
      'avgMsPerDab',
      'lastCompositingMs',
      'cowDetachments',
      'activeTilesCount',
      'allocatedMemoryKiB',
    ] as const) {
      assert.ok(Number.isFinite(snapshot.telemetry[field]), `telemetry.${field} must be finite`);
      assert.ok(snapshot.telemetry[field] >= 0, `telemetry.${field} must be non-negative`);
    }
    assert.match(snapshot.telemetry.canvasPixelHash, /^[0-9a-f]{8}$/i);
  });

  it('handles high-frequency stroke gesture with damage notification', () => {
    const client = new EngineBridgeClient(512, 512, false, true);
    let damageEmitted = 0;
    const unsubDamage = client.subscribeDamage(() => {
      damageEmitted++;
    });

    client.pointerDown({ x: 100, y: 100, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 1000 });
    client.pointerMove({ x: 120, y: 110, pressure: 0.7, tiltX: 0, tiltY: 0, timestampMs: 1016 });
    client.pointerMove({ x: 140, y: 120, pressure: 0.9, tiltX: 0, tiltY: 0, timestampMs: 1032 });
    client.pointerUp();

    assert.ok(damageEmitted >= 1, `Expected damage events, got ${damageEmitted}`);
    const snap = client.getSnapshot();
    assert.strictEqual(snap.canUndo, true);
    assert.strictEqual(snap.undoCount, 1);
    assert.ok(snap.telemetry.totalStrokes >= 1);
    assert.ok(snap.telemetry.totalDabs > 0);
    assert.ok(snap.telemetry.lastStrokeMs > 0);
    assert.ok(snap.telemetry.avgMsPerDab > 0);
    assert.ok(snap.telemetry.lastCompositingMs > 0);
    assert.notStrictEqual(snap.telemetry.lastStrokeMs, 0.05, 'stroke timing must not use the legacy sentinel');
    assert.notStrictEqual(snap.telemetry.lastCompositingMs, 0.05, 'compositing timing must not use the legacy sentinel');

    unsubDamage();
  });

  it('performs undo and redo cleanly through the bridge', () => {
    const client = new EngineBridgeClient(512, 512, false, true);
    client.pointerDown({ x: 50, y: 50, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 1000 });
    client.pointerUp();

    assert.strictEqual(client.getSnapshot().canUndo, true);
    client.undo();
    assert.strictEqual(client.getSnapshot().canUndo, false);
    assert.strictEqual(client.getSnapshot().canRedo, true);
    client.redo();
    assert.strictEqual(client.getSnapshot().canUndo, true);
  });

  it('computes 2D affine viewport transformations accurately', () => {
    const client = new EngineBridgeClient(1024, 768, false, true);
    const viewport = {
      panX: 50,
      panY: -30,
      zoom: 2.0,
      rotationDeg: 0,
      flipX: false,
    };

    const docPt = { x: 512, y: 384 }; // Center of document
    const scrPt = client.documentToScreenPoint(docPt.x, docPt.y, 400, 300, viewport);
    const docBack = client.screenToDocumentPoint(scrPt.x, scrPt.y, 400, 300, viewport);

    assert.ok(Math.abs(docBack.x - docPt.x) < 1e-4);
    assert.ok(Math.abs(docBack.y - docPt.y) < 1e-4);
  });

  it('handles Module 1: creates hierarchical layer tree with groups, parent assignments and cycle prevention', () => {
    const client = new EngineBridgeClient(512, 512, false, true);
    const grp1Uid = client.addGroup('Character Group');
    assert.ok(grp1Uid > 0);
    assert.strictEqual(client.isGroup(grp1Uid), true);

    const snap = client.getSnapshot();
    const grpMeta = snap.layers.find((l) => l.uid === grp1Uid);
    assert.ok(grpMeta);
    assert.strictEqual(grpMeta.nodeType, 'group');
    assert.strictEqual(grpMeta.passThrough, true);

    // Add drawing layer and reparent into group
    client.addLayer('Inks');
    const inkUid = client.getSnapshot().activeLayerUid;
    const reparentOk = client.setLayerParent(inkUid, grp1Uid);
    assert.strictEqual(reparentOk, true);

    const updatedSnap = client.getSnapshot();
    const inkMeta = updatedSnap.layers.find((l) => l.uid === inkUid);
    assert.strictEqual(inkMeta?.parentUid, grp1Uid);

    // Cycle prevention: cannot set group parent to itself
    const selfCycle = client.setLayerParent(grp1Uid, grp1Uid);
    assert.strictEqual(selfCycle, false);

    // Nested group
    const subGrpUid = client.addGroup('Details Subgroup', grp1Uid);
    assert.strictEqual(client.isGroup(subGrpUid), true);
    assert.strictEqual(client.getSnapshot().layers.find((l) => l.uid === subGrpUid)?.parentUid, grp1Uid);

    // Cycle prevention: cannot set parent of grp1 to subGrp
    const descCycle = client.setLayerParent(grp1Uid, subGrpUid);
    assert.strictEqual(descCycle, false);
  });

  it('handles Module 1: supports effective opacity and visibility inheritance across groups', () => {
    const client = new EngineBridgeClient(512, 512, false, true);
    const grpUid = client.addGroup('Color Folder');
    client.addLayer('Shadows');
    const shadowUid = client.getSnapshot().activeLayerUid;
    client.setLayerParent(shadowUid, grpUid);

    // Set group opacity to 50% and child opacity to 50%
    client.updateLayerProperties(grpUid, { opacity: 0.5 });
    client.updateLayerProperties(shadowUid, { opacity: 0.5 });

    const snap = client.getSnapshot();
    const grpMeta = snap.layers.find((l) => l.uid === grpUid);
    const shadowMeta = snap.layers.find((l) => l.uid === shadowUid);
    assert.strictEqual(grpMeta?.opacity, 0.5);
    assert.strictEqual(shadowMeta?.opacity, 0.5);

    // Set group collapsed
    client.setLayerCollapsed(grpUid, true);
    assert.strictEqual(client.getSnapshot().layers.find((l) => l.uid === grpUid)?.collapsed, true);

    // Set group pass-through
    client.setGroupPassThrough(grpUid, false);
    assert.strictEqual(client.getSnapshot().layers.find((l) => l.uid === grpUid)?.passThrough, false);
    client.setGroupPassThrough(grpUid, true);
    assert.strictEqual(client.getSnapshot().layers.find((l) => l.uid === grpUid)?.passThrough, true);
  });

  it('handles Module 1: deep duplicates groups and cascade deletes children', () => {
    const client = new EngineBridgeClient(512, 512, false, true);
    const grpUid = client.addGroup('Folder A');
    client.addLayer('Item 1');
    const item1Uid = client.getSnapshot().activeLayerUid;
    client.setLayerParent(item1Uid, grpUid);

    const countBeforeDup = client.getSnapshot().layers.length;
    client.duplicateLayer(grpUid);
    const snapAfterDup = client.getSnapshot();
    // Duplicated group + duplicated child
    assert.strictEqual(snapAfterDup.layers.length, countBeforeDup + 2);

    const dupGroupUid = snapAfterDup.activeLayerUid;
    assert.notStrictEqual(dupGroupUid, grpUid);
    assert.strictEqual(client.isGroup(dupGroupUid), true);

    // Cascade delete of original group
    client.deleteLayer(grpUid);
    const snapAfterDel = client.getSnapshot();
    assert.strictEqual(snapAfterDel.layers.some((l) => l.uid === grpUid), false);
    assert.strictEqual(snapAfterDel.layers.some((l) => l.uid === item1Uid), false);
  });

  it('handles Module 1: flattens groups cleanly back to raster drawing layer', () => {
    const client = new EngineBridgeClient(512, 512, false, true);
    const grpUid = client.addGroup('Folder to Flatten');
    client.addLayer('Sublayer 1');
    const sub1 = client.getSnapshot().activeLayerUid;
    client.setLayerParent(sub1, grpUid);

    client.addLayer('Sublayer 2');
    const sub2 = client.getSnapshot().activeLayerUid;
    client.setLayerParent(sub2, grpUid);

    assert.strictEqual(client.isGroup(grpUid), true);
    const preCount = client.getSnapshot().layers.length;

    const flattenOk = client.flattenGroup(grpUid);
    assert.strictEqual(flattenOk, true);

    const postSnap = client.getSnapshot();
    // Group became a drawing layer, its 2 children were merged and purged
    assert.strictEqual(postSnap.layers.length, preCount - 2);
    assert.strictEqual(client.isGroup(grpUid), false);
    const flattenedMeta = postSnap.layers.find((l) => l.uid === grpUid);
    assert.strictEqual(flattenedMeta?.nodeType, 'drawing');
  });

  it('handles recursive layer and subgroup creation when folder/group is selected', () => {
    const client = new EngineBridgeClient(512, 512, false, true);
    // 1. Add group at root -> active becomes group
    const mainFolderUid = client.addGroup('Main Folder');
    assert.strictEqual(client.getSnapshot().activeLayerUid, mainFolderUid);

    // 2. With folder selected, add layer -> automatically child of Main Folder!
    client.addLayer('Inks Inside Main');
    const inkUid = client.getSnapshot().activeLayerUid;
    const inkMeta = client.getSnapshot().layers.find((l) => l.uid === inkUid);
    assert.strictEqual(inkMeta?.parentUid, mainFolderUid);

    // 3. Select folder again, add group -> automatically SUBGROUP inside Main Folder!
    client.setActiveLayer(mainFolderUid);
    const subFolderUid = client.addGroup('Nested Subfolder');
    const subMeta = client.getSnapshot().layers.find((l) => l.uid === subFolderUid);
    assert.strictEqual(subMeta?.parentUid, mainFolderUid);

    // 4. With subfolder selected, add layer -> child of Nested Subfolder!
    client.addLayer('Deep Layer');
    const deepUid = client.getSnapshot().activeLayerUid;
    const deepMeta = client.getSnapshot().layers.find((l) => l.uid === deepUid);
    assert.strictEqual(deepMeta?.parentUid, subFolderUid);
  });
});
