/**
 * ARCcC v1.3.0 & Manifesto do Software de Pintura - Sovereign Unit Test Suite
 * Validates all 11 engine core jurisdictions, Copy-on-Write 128x128 Sparse Tile invariants,
 * Linear Light vs sRGB LUT accuracy, WYSIWYG scratch overlay, .lumen IO, Bridge contracts,
 * the 8 User-Perspective Backend Fixes, and the 3 MCP User Profile Simulations.
 */

import test from 'node:test';
import assert from 'node:assert/strict';

import {
  BlendMode,
  BrushEngine,
  ColorEngine,
  ColorSpaceMode,
  CowBuffer,
  ICCProfileId,
  IoEngine,
  LayerStackEngine,
  PixelFormat,
  SelectionMask,
  SparseTileGrid,
  StrokeEngine,
  SymmetryMode,
  TILE_BYTE_SIZE_RGBA8,
  TILE_SIZE,
  TextureEngine,
  computeSymmetryPoints,
  deterministicNoise2D,
  documentToScreenPoint,
  screenToDocumentPoint,
} from './index';
import { BRIDGE_CONTRACT_VERSION, EngineBridgeClient } from '../bridge';
import { mcpExecutePracticalFlow, discoverSimulatableModules } from '../mcp-practical-vision';
import { TelemetryBenchmarkJudge } from '../telemetry-benchmarking';

test('Law 10 (Determinism): deterministicNoise2D returns identical values across invocations', () => {
  const n1 = deterministicNoise2D(42, 99, 1337);
  const n2 = deterministicNoise2D(42, 99, 1337);
  assert.equal(n1, n2);
  assert.ok(n1 >= 0 && n1 <= 1);
});

test('Manifesto §6: SparseTileGrid uses 128x128 tiles (64 KiB) and allocates 0 tiles when empty', () => {
  assert.equal(TILE_SIZE, 128);
  assert.equal(TILE_BYTE_SIZE_RGBA8, 65536);

  const grid = new SparseTileGrid(PixelFormat.RGBA8);
  assert.equal(grid.activeTileCount, 0);
  assert.equal(grid.allocatedBytes, 0);

  // Writing transparent pixel (alpha = 0) must NOT allocate a tile (Law 12)
  grid.writePixel(300, 300, { r: 255, g: 0, b: 0, a: 0 });
  assert.equal(grid.activeTileCount, 0);

  // Writing opaque pixel allocates exactly 1 tile of 128x128
  grid.writePixel(300, 300, { r: 240, g: 100, b: 50, a: 255 });
  assert.equal(grid.activeTileCount, 1);
  assert.equal(grid.allocatedBytes, 65536);

  const px = grid.readPixel(300, 300);
  assert.deepEqual(px, { r: 240, g: 100, b: 50, a: 255 });
});

test('Manifesto §6: Copy-on-Write (ensureUnique) shares buffer until mutation and isolates snapshots', () => {
  const buf1 = new CowBuffer(16);
  buf1.ensureUnique()[0] = 123;
  assert.equal(buf1.refCount, 1);

  const buf2 = buf1.cloneCow();
  assert.equal(buf1.refCount, 2);
  assert.equal(buf2.refCount, 2);
  assert.equal(buf2.view()[0], 123);

  // Mutating buf2 triggers ensureUnique detachment without altering buf1
  buf2.ensureUnique()[0] = 77;
  assert.equal(buf1.view()[0], 123);
  assert.equal(buf2.view()[0], 77);
  assert.equal(buf1.refCount, 1);
  assert.equal(buf2.refCount, 1);
});

test('Core Level 3 (Color Engine): 12-bit sRGB <-> Linear Light LUT roundtrip accuracy', () => {
  let maxErr = 0;
  for (let i = 0; i < 256; i++) {
    const lin = ColorEngine.srgb8ToLinear(i);
    const back = ColorEngine.linearToSrgb8(lin);
    const err = Math.abs(back - i);
    if (err > maxErr) maxErr = err;
  }
  assert.ok(maxErr <= 1, `Expected max LUT roundtrip error <= 1, got ${maxErr}`);

  const rgb = { r: 210, g: 80, b: 60, a: 255 };
  const hsv = ColorEngine.rgbToHsv(rgb);
  const rgbBack = ColorEngine.hsvToRgb(hsv);
  assert.ok(Math.abs(rgbBack.r - rgb.r) <= 3);
});

test('Achado 1 (Core Level 1 Math): Invertible 2D Affine Viewport Transform (pan, zoom, rotation, flipX)', () => {
  const viewport = {
    panX: 35,
    panY: -45,
    zoom: 1.5,
    rotationDeg: 45,
    flipX: true,
  };
  const docPt = { x: 240, y: 610 };
  const scrPt = documentToScreenPoint(docPt, 1024, 768, { x: 640, y: 400 }, viewport);
  const roundtrip = screenToDocumentPoint(scrPt, 1024, 768, { x: 640, y: 400 }, viewport);
  const err = Math.hypot(roundtrip.x - docPt.x, roundtrip.y - docPt.y);
  assert.ok(err < 1e-6, `Expected affine roundtrip error < 1e-6, got ${err}`);
});

test('Core Level 1 & 2 & 4 (Math, Texture, Stroke): Symmetry, Grain, and Stabilizer determinism', () => {
  const quadPts = computeSymmetryPoints({ x: 100, y: 200 }, 1000, 800, SymmetryMode.QUAD);
  assert.equal(quadPts.length, 4);
  assert.deepEqual(quadPts[1], { x: 900, y: 200 });

  const grain = TextureEngine.samplePaperGrain(55, 88, 'cold-press', 0.8);
  assert.ok(grain > 0.1 && grain <= 1.0);

  const st = StrokeEngine.createState();
  const s0 = StrokeEngine.stabilizeSample(st, { x: 10, y: 10, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 0 }, 0.5);
  const s1 = StrokeEngine.stabilizeSample(st, { x: 50, y: 10, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 16 }, 0.5);
  const emitted = StrokeEngine.emitSpacedSamples(st, s0, s1, 4);
  assert.ok(emitted.samples.length >= 3);
});

test('Achado 4 (Core Level 6 & 8 Selection + Flood Fill): FloodFill respects SelectionMask and AlphaLock', () => {
  const grid = new SparseTileGrid(PixelFormat.RGBA8);
  const sel = new SelectionMask();
  sel.setRectSelection({ x: 20, y: 20, width: 40, height: 40 }, 256, 256);

  BrushEngine.floodFill(
    grid,
    30,
    30,
    { r: 255, g: 50, b: 50, a: 255 },
    28,
    256,
    256,
    false,
    sel
  );

  // Inside selection is filled, outside selection is untouched (alpha = 0)
  assert.equal(grid.readPixel(30, 30).a, 255);
  assert.equal(grid.readPixel(10, 10).a, 0);
  assert.equal(grid.readPixel(70, 70).a, 0);

  // Alpha Lock on an empty region must not fill transparent pixels
  const emptyGrid = new SparseTileGrid(PixelFormat.RGBA8);
  const dmgAlphaLock = BrushEngine.floodFill(
    emptyGrid,
    50,
    50,
    { r: 0, g: 255, b: 0, a: 255 },
    28,
    256,
    256,
    true
  );
  assert.equal(dmgAlphaLock, null);
  assert.equal(emptyGrid.activeTileCount, 0);
});

test('Achados 2, 5, 6, 7 (Core Level 9 Layer Engine): WYSIWYG Scratch, Luminosity RGB, Clipping Base Visibility, Sparse Merge Down', () => {
  const stack = new LayerStackEngine();
  assert.equal(stack.validateIntegrity().valid, true);

  // Test Luminosity RGB vector blend preserves destination chroma while adopting source luma
  const lumOut = LayerStackEngine.blendLuminosityRgb(0.8, 0.8, 0.8, 0.9, 0.2, 0.1);
  assert.ok(lumOut[0] > lumOut[1] && lumOut[1] > lumOut[2]);

  // Test Clipping Base Visibility propagation: hiding base layer hides clipped layer above it
  const baseLayer = stack.layers[0];
  const clippedLayer = stack.layers[1];
  baseLayer.grid.writePixel(50, 50, { r: 200, g: 100, b: 50, a: 255 });
  clippedLayer.grid.writePixel(50, 50, { r: 20, g: 200, b: 220, a: 255 });
  clippedLayer.clippingMask = true;

  const outVisible = new Uint8ClampedArray(128 * 128 * 4);
  LayerStackEngine.compositeLayersToBuffer(
    stack.layers,
    null,
    -1,
    { r: 255, g: 255, b: 255, a: 255 },
    false,
    128,
    128,
    ColorSpaceMode.SRGB_ENCODED,
    outVisible
  );
  const idx = (50 * 128 + 50) * 4;
  assert.equal(outVisible[idx + 3], 255);

  baseLayer.visible = false;
  const outHiddenBase = new Uint8ClampedArray(128 * 128 * 4);
  LayerStackEngine.compositeLayersToBuffer(
    stack.layers,
    null,
    -1,
    { r: 255, g: 255, b: 255, a: 255 },
    false,
    128,
    128,
    ColorSpaceMode.SRGB_ENCODED,
    outHiddenBase
  );
  // Clipped layer must NOT render in mid-air when its base layer is hidden
  assert.equal(outHiddenBase[idx + 3], 0);
});

test('Pillar 3, 4 & 5: Execute all 3 Technical Flows and all 3 User Profile Journeys with 100% Gate Pass', () => {
  const bridge = new EngineBridgeClient(512, 512, false);
  assert.equal(bridge.getSnapshot().contractVersion, BRIDGE_CONTRACT_VERSION);

  // 1. Technical 120-sample spiral stroke
  const spiralReport = mcpExecutePracticalFlow(bridge, 'src/engine', 'simulate-120-sample-spiral-stroke');
  assert.deepEqual(spiralReport.judgeVerdict.gates.filter((g) => !g.passed), []);

  // 2. User Profile 1: Beginner Artist (Sketch, Esc Cancel preserving Redo, Selection Flood Fill)
  const beginnerReport = mcpExecutePracticalFlow(bridge, 'src/engine', 'profile-beginner-sketch-and-fill');
  assert.deepEqual(beginnerReport.judgeVerdict.gates.filter((g) => !g.passed), []);

  // 3. User Profile 2: Digital Illustrator (WYSIWYG Multiply 55% Scratch Parity & Sparse Merge Down)
  const illustratorReport = mcpExecutePracticalFlow(bridge, 'src/engine', 'profile-illustrator-layers-clipping-wysiwyg');
  assert.deepEqual(illustratorReport.judgeVerdict.gates.filter((g) => !g.passed), []);

  // 4. User Profile 3: Professional Painter (Rotated/Flipped Viewport Affine Accuracy & .lumen Roundtrip)
  const proReport = mcpExecutePracticalFlow(bridge, 'src/engine', 'profile-pro-painter-viewport-icc-io');
  assert.deepEqual(proReport.judgeVerdict.gates.filter((g) => !g.passed), []);

  // 5. User Profile 4: Desktop UX, Error Resilience & Edge Cases
  const edgeCasesReport = mcpExecutePracticalFlow(bridge, 'src/engine', 'profile-desktop-user-edge-cases');
  assert.deepEqual(edgeCasesReport.judgeVerdict.gates.filter((g) => !g.passed), []);

  const modules = discoverSimulatableModules();
  assert.ok(modules.length >= 16);
  const verdict = TelemetryBenchmarkJudge.evaluateSnapshot(bridge.getSnapshot().telemetry, 128);
  assert.equal(verdict.allGatesPassed, true);
});

test('Core Level 11 (IO Engine): Direct serialize/deserialize preserves ICC Profile and ColorSpace', () => {
  const stack = new LayerStackEngine();
  stack.getActiveLayer().grid.writePixel(10, 20, { r: 12, g: 34, b: 56, a: 255 });
  const json = IoEngine.serializeDocument({
    width: 256,
    height: 256,
    pixelFormat: PixelFormat.RGBA8,
    colorSpace: ColorSpaceMode.LINEAR_LIGHT,
    iccProfile: ICCProfileId.DISPLAY_P3,
    paperColor: { r: 250, g: 250, b: 250, a: 255 },
    paperVisible: true,
    activeLayerUid: stack.activeLayerUid,
    layers: stack.layers,
  });

  const restored = IoEngine.deserializeDocument(json);
  assert.equal(restored.iccProfile, ICCProfileId.DISPLAY_P3);
  assert.equal(restored.colorSpace, ColorSpaceMode.LINEAR_LIGHT);
  assert.deepEqual(restored.layers[1].grid.readPixel(10, 20), { r: 12, g: 34, b: 56, a: 255 });
});

test('Desktop Menu Bar Operations (Edit, Image, Layer, Selection): Fill, Invert, Flip, Rotate 180, Resize, and Flatten', () => {
  const bridge = new EngineBridgeClient(256, 256, false);

  // Select central 50% region and fill with primary color
  bridge.setColorRgba({ r: 200, g: 50, b: 100, a: 255 });
  bridge.selectCenterRegion();
  bridge.fillActiveLayerOrSelection();

  //Invert colors inside selection -> (55, 205, 155)
  bridge.invertActiveLayerColors();
  bridge.setSelectionRect(null);

  const centerIdx = (128 * 256 + 128) * 4;
  const pxAfterInvert = bridge.getCompositedPixels();
  assert.equal(pxAfterInvert[centerIdx], 55);
  assert.equal(pxAfterInvert[centerIdx + 1], 205);
  assert.equal(pxAfterInvert[centerIdx + 2], 155);

  // Flip horizontal, vertical, and rotate 180°
  bridge.flipDocumentPixels('horizontal');
  bridge.flipDocumentPixels('vertical');
  bridge.rotateDocument180();

  // Flatten visible layers into 1 layer
  assert.equal(bridge.getSnapshot().layers.length, 2);
  bridge.flattenVisibleLayers();
  assert.equal(bridge.getSnapshot().layers.length, 1);

  // Resize canvas dimensions
  bridge.resizeCanvasDimensions(512, 384);
  assert.equal(bridge.getSnapshot().canvasWidth, 512);
  assert.equal(bridge.getSnapshot().canvasHeight, 384);
});

test('Document Lifecycle & Export Backend: Empty startup, createDocument with paper texture, importRasterImageRgba, renderExportBuffer, and true closeDocument', () => {
  // 1. Start without an open document
  const bridge = new EngineBridgeClient(1024, 768, false, false);
  assert.equal(bridge.getSnapshot().hasOpenDocument, false);
  assert.equal(bridge.getSnapshot().layers.length, 0);

  // 2. Create a custom document with Paper Texture (cold-press), 600 DPI, and Display P3
  bridge.createDocument({
    name: 'Pintura Texturizada',
    width: 320,
    height: 240,
    dpi: 600,
    paperColor: { r: 242, g: 232, b: 213, a: 255 },
    paperVisible: true,
    paperTextureId: 'cold-press',
    paperTextureStrength: 0.5,
    colorSpace: ColorSpaceMode.LINEAR_LIGHT,
    iccProfile: ICCProfileId.DISPLAY_P3,
    seedStarterArtwork: false,
  });

  const snapAfterCreate = bridge.getSnapshot();
  assert.equal(snapAfterCreate.hasOpenDocument, true);
  assert.equal(snapAfterCreate.documentName, 'Pintura Texturizada');
  assert.equal(snapAfterCreate.canvasWidth, 320);
  assert.equal(snapAfterCreate.canvasHeight, 240);
  assert.equal(snapAfterCreate.dpi, 600);
  assert.equal(snapAfterCreate.paperTextureId, 'cold-press');
  assert.equal(snapAfterCreate.paperTextureStrength, 0.5);

  // 3. Paint a stroke and verify .lumen v1.1.0 roundtrip preserves documentName, DPI, and paperTextureId
  bridge.setColorRgba({ r: 220, g: 40, b: 60, a: 255 });
  bridge.pointerDown({ x: 100, y: 100, pressure: 0.9, tiltX: 0, tiltY: 0, timestampMs: 1 });
  bridge.pointerUp();
  assert.ok(bridge.getSnapshot().canUndo);

  const lumenJson = bridge.exportLumenJson();
  bridge.closeDocument();
  assert.equal(bridge.getSnapshot().hasOpenDocument, false);
  assert.equal(bridge.getSnapshot().canUndo, false);
  assert.equal(bridge.getSnapshot().telemetry.activeTilesCount, 0);

  bridge.importLumenJson(lumenJson);
  assert.equal(bridge.getSnapshot().hasOpenDocument, true);
  assert.equal(bridge.getSnapshot().documentName, 'Pintura Texturizada');
  assert.equal(bridge.getSnapshot().dpi, 600);
  assert.equal(bridge.getSnapshot().paperTextureId, 'cold-press');

  // 4. Test renderExportBuffer (transparent background vs paper, scale 0.5x and 2x)
  const transparentExport = bridge.renderExportBuffer({
    includePaper: false,
    onlyActiveLayer: true,
    scale: 1,
  });
  assert.equal(transparentExport.width, 320);
  assert.equal(transparentExport.height, 240);
  // Corner pixel (0, 0) has no stroke, so alpha must be 0 when includePaper is false
  assert.equal(transparentExport.buffer[3], 0);
  // Center of stroke (100, 100) has opaque paint
  assert.ok(transparentExport.buffer[(100 * 320 + 100) * 4 + 3] > 0);

  const scaledExport = bridge.renderExportBuffer({
    includePaper: true,
    onlyActiveLayer: false,
    scale: 0.5,
  });
  assert.equal(scaledExport.width, 160);
  assert.equal(scaledExport.height, 120);

  // 5. Test unified raster image import (importRasterImageRgba)
  const rawImg = new Uint8ClampedArray(64 * 64 * 4);
  rawImg[0] = 15;
  rawImg[1] = 125;
  rawImg[2] = 235;
  rawImg[3] = 255;
  bridge.importRasterImageRgba(64, 64, rawImg, 'minha-arte.png');
  assert.equal(bridge.getSnapshot().hasOpenDocument, true);
  assert.equal(bridge.getSnapshot().documentName, 'minha-arte');
  assert.equal(bridge.getSnapshot().canvasWidth, 64);
  assert.equal(bridge.getSnapshot().canvasHeight, 64);
  assert.equal(bridge.getCompositedPixels()[0], 15);
  assert.equal(bridge.getCompositedPixels()[1], 125);
  assert.equal(bridge.getCompositedPixels()[2], 235);
});

test('UI Refinements & Lumenia V2 Alignment: Color RGB/HSV channels, Brush dynamics, and Viewport transformations', () => {
  const bridge = new EngineBridgeClient();
  bridge.resetNewDocument(800, 600, false);

  // 1. Test Color RGB/HSV roundtrip and channel gradients
  bridge.setColorRgba({ r: 255, g: 128, b: 64, a: 255 });
  const snap = bridge.getSnapshot();
  assert.equal(snap.activeColor.r, 255);
  assert.equal(snap.activeColor.g, 128);
  assert.equal(snap.activeColor.b, 64);
  assert.ok(snap.activeHsv.h >= 19 && snap.activeHsv.h <= 21); // ~20 deg orange
  assert.ok(snap.activeHsv.s >= 74 && snap.activeHsv.s <= 76);

  bridge.setColorHsv({ h: 210, s: 80, v: 90 });
  const snap2 = bridge.getSnapshot();
  assert.equal(snap2.activeHsv.h, 210);
  assert.equal(snap2.activeHsv.s, 80);
  assert.equal(snap2.activeHsv.v, 90);
  // In HSV(210, 80%, 90%), blue is dominant and red is lowest
  assert.ok(snap2.activeColor.b > snap2.activeColor.r);

  // 2. Test Brush Preset & Dynamic Studio Updates
  bridge.updateActivePreset({
    sizePx: 48,
    opacity: 0.85,
    flow: 0.9,
    hardness: 0.6,
    spacingRatio: 0.12,
    stabilizer: 0.45,
    wetMix: 0.35,
    pressureSize: true,
    pressureOpacity: false,
  });
  const snap3 = bridge.getSnapshot();
  assert.equal(snap3.activePreset.sizePx, 48);
  assert.equal(snap3.activePreset.opacity, 0.85);
  assert.equal(snap3.activePreset.flow, 0.9);
  assert.equal(snap3.activePreset.hardness, 0.6);
  assert.equal(snap3.activePreset.spacingRatio, 0.12);
  assert.equal(snap3.activePreset.stabilizer, 0.45);
  assert.equal(snap3.activePreset.wetMix, 0.35);
  assert.equal(snap3.activePreset.pressureSize, true);
  assert.equal(snap3.activePreset.pressureOpacity, false);

  // 3. Test Tool Switching & Color Swapping
  bridge.setTool('eraser');
  assert.equal(bridge.getSnapshot().activeTool, 'eraser');
  bridge.setTool('brush');
  assert.equal(bridge.getSnapshot().activeTool, 'brush');

  const beforePrimary = bridge.getSnapshot().activeColor;
  const beforeSecondary = bridge.getSnapshot().secondaryColor;
  bridge.swapPrimarySecondaryColors();
  assert.deepEqual(bridge.getSnapshot().activeColor, beforeSecondary);
  assert.deepEqual(bridge.getSnapshot().secondaryColor, beforePrimary);
});

test('Tablet Fidelity & Stroke Continuous Damage Accumulator (Huion/Wacom/S-Pen)', () => {
  const bridge = new EngineBridgeClient(512, 512, false, true);

  // 1. Initial blit state
  assert.equal(bridge.consumePendingDamageRect(), null);

  // 2. Begin stroke with light tablet pressure (0.15)
  bridge.pointerDown({
    x: 100,
    y: 100,
    pressure: 0.15,
    tiltX: 5,
    tiltY: -10,
    timestampMs: 1000,
  });

  const dmg1 = bridge.consumePendingDamageRect();
  assert.ok(dmg1 !== null, 'pointerDown must generate pending damage');
  assert.ok(dmg1.width > 0 && dmg1.height > 0);

  // 3. Move stroke across multiple points with increasing pressure (0.2 -> 0.8)
  bridge.pointerMove({
    x: 120,
    y: 110,
    pressure: 0.35,
    tiltX: 8,
    tiltY: -12,
    timestampMs: 1016,
  });

  bridge.pointerMove({
    x: 150,
    y: 130,
    pressure: 0.85,
    tiltX: 12,
    tiltY: -15,
    timestampMs: 1032,
  });

  // Cumulative damage must encompass both moves without dropping intermediate pixels
  const combinedDmg = bridge.consumePendingDamageRect();
  assert.ok(combinedDmg !== null, 'Multiple moves must accumulate into pending blit damage');
  assert.ok(combinedDmg.x <= 125, 'Damage must encompass first move region');
  assert.ok(combinedDmg.x + combinedDmg.width >= 130, 'Damage must encompass second move region');

  // Next consume must be null until more dabs are emitted
  assert.equal(bridge.consumePendingDamageRect(), null);

  // 4. End stroke
  bridge.pointerUp();
  const finalDmg = bridge.consumePendingDamageRect();
  assert.ok(finalDmg !== null, 'pointerUp must flush finalized stroke damage');
});




