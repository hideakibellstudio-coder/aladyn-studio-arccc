/**
 * ARCcC v1.3.0 & Manifesto do Software de Pintura - Sovereign Unit Test Suite
 * Validates all 11 engine core jurisdictions, Copy-on-Write 128x128 Sparse Tile invariants,
 * Linear Light vs sRGB LUT accuracy, WYSIWYG scratch overlay, .lumen IO, Bridge contracts,
 * the 8 User-Perspective Backend Fixes, and the 3 MCP User Profile Simulations.
 */

import test from 'node:test';
import assert from 'node:assert/strict';

import {
  BEZIER_CURVE_PRESETS,
  BezierLutCurve,
  BlendMode,
  BrushEngine,
  ColorEngine,
  ColorSpaceMode,
  CowBuffer,
  ICCProfileId,
  IoEngine,
  LayerStackEngine,
  PixelFormat,
  PressureCalibration,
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
  suggestCalibrationFromSamples,
  summarizePressures,
  BrushMaterialFactory,
  StrokeInkLedger,
  DEFAULT_BRUSH_PRESETS,
  BrushPreset,
  TipShapeEngine,
  BUILTIN_TIP_SHAPES,
} from './index';
import { ColorRGBA, DabInstance, PointerSample } from './utils';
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
  const s1 = StrokeEngine.stabilizeSample(st, { x: 50, y: 10, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 80 }, 0.5);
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
  const clippedLayer = stack.addLayer('Clipped Layer');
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

test('Pillar 3, 4 & 5: Execute all 3 Technical Flows and all 3 User Profile Journeys with 100% Gate Pass', async () => {
  const bridge = new EngineBridgeClient(512, 512, false);
  assert.equal(bridge.getSnapshot().contractVersion, BRIDGE_CONTRACT_VERSION);

  // 1. Technical 120-sample spiral stroke
  const spiralReport = await mcpExecutePracticalFlow(bridge, 'src/engine', 'simulate-120-sample-spiral-stroke');
  assert.deepEqual(spiralReport.judgeVerdict.gates.filter((g) => !g.passed), []);

  // 2. User Profile 1: Beginner Artist (Sketch, Esc Cancel preserving Redo, Selection Flood Fill)
  const beginnerReport = await mcpExecutePracticalFlow(bridge, 'src/engine', 'profile-beginner-sketch-and-fill');
  assert.deepEqual(beginnerReport.judgeVerdict.gates.filter((g) => !g.passed), []);

  // 3. User Profile 2: Digital Illustrator (WYSIWYG Multiply 55% Scratch Parity & Sparse Merge Down)
  const illustratorReport = await mcpExecutePracticalFlow(bridge, 'src/engine', 'profile-illustrator-layers-clipping-wysiwyg');
  assert.deepEqual(illustratorReport.judgeVerdict.gates.filter((g) => !g.passed), []);

  // 4. User Profile 3: Professional Painter (Rotated/Flipped Viewport Affine Accuracy & .lumen Roundtrip)
  const proReport = await mcpExecutePracticalFlow(bridge, 'src/engine', 'profile-pro-painter-viewport-icc-io');
  assert.deepEqual(proReport.judgeVerdict.gates.filter((g) => !g.passed), []);

  // 5. User Profile 4: Desktop UX, Error Resilience & Edge Cases
  const edgeCasesReport = await mcpExecutePracticalFlow(bridge, 'src/engine', 'profile-desktop-user-edge-cases');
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
  assert.deepEqual(restored.layers[0].grid.readPixel(10, 20), { r: 12, g: 34, b: 56, a: 255 });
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
  bridge.addLayer('Layer 2');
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

test('Fase 0 Core: Pressure Calibration (Deadzone, Ceiling p95, Gamma Curve) and 2D Bezier LUT (Newton-Raphson O(1))', () => {
  // 1. Validate PressureCalibration Math
  const defaultCal = new PressureCalibration();
  assert.ok(defaultCal.isIdentity());
  assert.equal(defaultCal.apply(0.35), 0.35);

  // Weak Windows Ink stylus: maxes out at 0.35, deadzone at 0.05
  const stylusCal = new PressureCalibration(0.05, 0.35, 1.0);
  assert.ok(!stylusCal.isIdentity());
  assert.equal(stylusCal.apply(0.02), 0.0); // Inside deadzone -> 0
  assert.equal(stylusCal.apply(0.05), 0.0);
  assert.equal(stylusCal.apply(0.35), 1.0); // Natural ceiling -> 100%
  assert.equal(stylusCal.apply(0.50), 1.0); // Clamped ceiling
  // Midpoint: (0.20 - 0.05) / (0.35 - 0.05) = 0.15 / 0.30 = 0.5
  assert.ok(Math.abs(stylusCal.apply(0.20) - 0.5) < 1e-4);

  // Non-linear gamma curve: gamma < 1 boosts light touch
  const softCal = new PressureCalibration(0.0, 1.0, 0.5);
  // 0.25 ^ 0.5 = 0.5
  assert.ok(Math.abs(softCal.apply(0.25) - 0.5) < 1e-4);

  // 2. Statistical Assistant p95 Habitual Calculation
  const sampleData = [
    0.005, 0.008, // landing noise (filtered out)
    0.10, 0.12, 0.15, 0.18, 0.20, 0.22, 0.25, 0.28, 0.30, 0.32,
    0.15, 0.18, 0.20, 0.22, 0.25, 0.28, 0.30, 0.32, 0.34, 0.35,
    0.15, 0.18, 0.20, 0.22, 0.25, 0.28, 0.30, 0.32, 0.34, 0.35,
  ];
  const summary = summarizePressures(sampleData);
  assert.ok(summary !== null);
  assert.equal(summary.peak, 0.35);
  assert.ok(summary.habitual >= 0.34 && summary.habitual <= 0.35);

  const suggested = suggestCalibrationFromSamples(sampleData);
  assert.ok(suggested !== null);
  assert.equal(suggested.floor, 0.0);
  assert.ok(suggested.ceiling >= 0.34 && suggested.ceiling <= 0.35);

  // 3. Validate 2D Bezier LUT Newton-Raphson Accuracy & O(1) Lookups
  const linearCurve = new BezierLutCurve({ x: 0.33, y: 0.33 }, { x: 0.66, y: 0.66 });
  assert.equal(linearCurve.lut.length, 256);
  assert.ok(Math.abs(linearCurve.sample(0.0) - 0.0) < 1e-6);
  assert.ok(Math.abs(linearCurve.sample(0.5) - 0.5) < 1e-5);
  assert.equal(linearCurve.sample(0.72), 0.72, 'identity pressure curve must preserve the raw pressure value exactly');
  assert.ok(Math.abs(linearCurve.sample(1.0) - 1.0) < 1e-6);

  // Interpolated LUT sampling must preserve identity semantics across the pressure domain.
  let maxLinearCurveError = 0;
  for (let i = 0; i <= 4096; i++) {
    const pressure = i / 4096;
    maxLinearCurveError = Math.max(maxLinearCurveError, Math.abs(linearCurve.sample(pressure) - pressure));
  }
  assert.equal(maxLinearCurveError, 0, 'identity pressure curve must remain exact over the complete sampled domain');

  // Soft preset: p1=(0.12, 0.52), p2=(0.50, 0.88)
  const softCurve = new BezierLutCurve();
  softCurve.setPreset('soft');
  // High response for light touch: at 0.2 pressure, response is already ~0.46 (more than double linear)
  assert.ok(softCurve.sample(0.2) > 0.4);
  assert.ok(softCurve.sample(0.25) > 0.5);

  // Invariant check: changing P1.x MUST change the LUT values
  // (Testing that the reference bug of ignoring X is definitively eradicated)
  const curveX1 = new BezierLutCurve({ x: 0.1, y: 0.5 }, { x: 0.9, y: 0.5 });
  const curveX2 = new BezierLutCurve({ x: 0.8, y: 0.5 }, { x: 0.9, y: 0.5 });
  let hasDifference = false;
  for (let i = 20; i < 200; i++) {
    if (Math.abs(curveX1.lut[i] - curveX2.lut[i]) > 0.05) {
      hasDifference = true;
      break;
    }
  }
  assert.ok(hasDifference, '2D Bezier LUT must respect X axis coordinates via Newton-Raphson');

  // Benchmark O(1) sampling speed: 100,000 samples
  const tStart = performance.now();
  let dummySum = 0;
  for (let i = 0; i < 100000; i++) {
    dummySum += softCurve.sample((i % 1000) / 1000);
  }
  const tElapsed = performance.now() - tStart;
  assert.ok(dummySum > 0);
  assert.ok(tElapsed < 15, `100,000 LUT samples took ${tElapsed.toFixed(2)}ms, expected < 15ms`);

  // 4. End-to-End Bridge Verification: Stylus Calibration in Stroke Rendering
  const bridge = new EngineBridgeClient(256, 256, false);
  bridge.resetNewDocument(256, 256, false);
  bridge.setPaperVisible(false);

  // Default calibration: weak 0.2 pressure yields weak size
  bridge.updateActivePreset({ sizePx: 30, minSizeRatio: 0.0, pressureSize: true });
  bridge.pointerDown({ x: 50, y: 50, pressure: 0.2, tiltX: 0, tiltY: 0, timestampMs: 1 });
  bridge.pointerUp();
  const uncalibratedSnapshot = bridge.getCompositedPixels();
  let uncalibratedPixelCount = 0;
  for (let i = 3; i < uncalibratedSnapshot.length; i += 4) {
    if (uncalibratedSnapshot[i] > 0) uncalibratedPixelCount++;
  }

  // Now calibrate stylus so that 0.2 is the ceiling (100% force)
  bridge.setPressureCalibration(0.0, 0.2, 1.0);
  bridge.resetNewDocument(256, 256, false);
  bridge.setPaperVisible(false);
  bridge.updateActivePreset({ sizePx: 30, minSizeRatio: 0.0, pressureSize: true });
  bridge.pointerDown({ x: 50, y: 50, pressure: 0.2, tiltX: 0, tiltY: 0, timestampMs: 2 });
  bridge.pointerUp();
  const calibratedSnapshot = bridge.getCompositedPixels();
  let calibratedPixelCount = 0;
  for (let i = 3; i < calibratedSnapshot.length; i += 4) {
    if (calibratedSnapshot[i] > 0) calibratedPixelCount++;
  }

  // Calibrated dab with 0.2 pressure is at full diameter (30px), covering significantly more area
  assert.ok(
    calibratedPixelCount > uncalibratedPixelCount * 1.5,
    `Calibrated dab area (${calibratedPixelCount} px) must be substantially larger than uncalibrated (${uncalibratedPixelCount} px)`
  );
});

test('Velocity-to-size curve combines with pressure, applies its own floor, and supports inversion', () => {
  const linear = new BezierLutCurve(
    { x: 0.33, y: 0.33 },
    { x: 0.66, y: 0.66 },
    true,
  );
  const base = DEFAULT_BRUSH_PRESETS.find((preset) => preset.id === 'g-pen-ink')!;
  const velocityPreset: BrushPreset = {
    ...base,
    pressureSize: false,
    velocitySizeCurve: linear,
    minVelocitySizeRatio: 0.25,
  };

  assert.ok(Math.abs(BrushEngine.calculateSizeFactor(1, 0.4, velocityPreset) - 0.25) < 1e-6);
  assert.ok(Math.abs(BrushEngine.calculateSizeFactor(1, 2.6, velocityPreset) - 1.0) < 1e-6);
  assert.equal(BrushEngine.calculateSizeFactor(1, undefined, velocityPreset), 1.0);

  const invertedPreset: BrushPreset = {
    ...velocityPreset,
    velocitySizeCurve: new BezierLutCurve(
      { x: 0.33, y: 0.33 },
      { x: 0.66, y: 0.66 },
      true,
      true,
    ),
  };
  assert.ok(Math.abs(BrushEngine.calculateSizeFactor(1, 0.4, invertedPreset) - 1.0) < 1e-6);
  assert.ok(Math.abs(BrushEngine.calculateSizeFactor(1, 2.6, invertedPreset) - 0.25) < 1e-6);

  const combinedPreset: BrushPreset = {
    ...velocityPreset,
    pressureSize: true,
    minSizeRatio: 0.4,
    velocitySizeCurve: linear,
  };
  assert.ok(Math.abs(BrushEngine.calculateSizeFactor(0, 0.4, combinedPreset) - 0.1) < 1e-6);

  const disabledPreset: BrushPreset = {
    ...velocityPreset,
    velocitySizeCurve: new BezierLutCurve(
      { x: 0.33, y: 0.33 },
      { x: 0.66, y: 0.66 },
      false,
    ),
  };
  assert.equal(BrushEngine.calculateSizeFactor(1, 0.4, disabledPreset), 1.0);
});

test('Bezier inversion preserves its shape and reverses sensor output without moving control points', () => {
  const curve = new BezierLutCurve(
    { x: 0.18, y: 0.08 },
    { x: 0.82, y: 0.92 },
    true,
  );
  const normalSamples = [0.1, 0.25, 0.5, 0.75, 0.9].map((value) => curve.sample(value));
  const inverted = new BezierLutCurve(curve.p1, curve.p2, true, true);
  const invertedSamples = [0.1, 0.25, 0.5, 0.75, 0.9].map((value) => inverted.sample(value));

  assert.deepEqual(inverted.p1, curve.p1);
  assert.deepEqual(inverted.p2, curve.p2);
  for (let index = 0; index < normalSamples.length; index++) {
    assert.ok(Math.abs(invertedSamples[index] - (1 - normalSamples[index])) < 1e-6);
  }

  const disabledInverted = new BezierLutCurve(curve.p1, curve.p2, false, true);
  assert.equal(disabledInverted.sample(0.3), 0.3);
});

test('Fase 1 Core: Physical Material Mini-Engines, StrokeInkLedger Glaze & Universal Needle Tip', () => {
  // 1. Factory Registry: Verify all 9 polymorphic mini-engines are present
  const engines = BrushMaterialFactory.listAvailableEngines();
  assert.equal(engines.length, 9);
  assert.ok(engines.includes('standard'));
  assert.ok(engines.includes('inker'));
  assert.ok(engines.includes('pencil'));
  assert.ok(engines.includes('marker'));
  assert.ok(engines.includes('watercolor'));
  assert.ok(engines.includes('oil_impasto'));
  assert.ok(engines.includes('eraser'));
  assert.ok(engines.includes('smudge'));
  assert.ok(engines.includes('blur'));

  // 2. StrokeInkLedger Glaze Anti-Mud Guarantee
  // Overlapping 15 dabs in the same stroke with translucent ink must not compound exponentially into black
  const grid = new SparseTileGrid();
  const ledger = new StrokeInkLedger();
  const markerPreset = DEFAULT_BRUSH_PRESETS.find((p) => p.id === 'copic-marker')!;
  const redColor: ColorRGBA = { r: 240, g: 30, b: 30, a: 255 };

  const dab: DabInstance = {
    x: 64,
    y: 64,
    radius: 16,
    opacity: 0.35,
    hardness: 0.8,
    angleRad: 0,
    roundness: 1.0,
    color: redColor,
    erase: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
  };

  const markerEngine = BrushMaterialFactory.getEngine('marker');

  // Render 1st dab in Stroke 1
  markerEngine.renderDab(dab, markerPreset, {
    grid,
    canvasWidth: 256,
    canvasHeight: 256,
    alphaLock: false,
    ledger,
  });
  const pixelAfter1Dab = grid.readPixel(64, 64);

  // Render 14 more dabs over the exact same pixel in the SAME stroke
  for (let i = 0; i < 14; i++) {
    markerEngine.renderDab(dab, markerPreset, {
      grid,
      canvasWidth: 256,
      canvasHeight: 256,
      alphaLock: false,
      ledger,
    });
  }
  const pixelAfter15DabsInSameStroke = grid.readPixel(64, 64);

  // Without ledger, 15 dabs at 0.35 opacity would compound to 1 - (1 - 0.35)^15 = 99.8% alpha and turn muddy black.
  // With StrokeInkLedger, the red remains pure, vibrant, and does NOT degrade below the 70% luminance floor!
  assert.ok(
    pixelAfter15DabsInSameStroke.r >= redColor.r * 0.7,
    `Red channel (${pixelAfter15DabsInSameStroke.r}) must stay vibrant above 70% floor (${redColor.r * 0.7}) without turning into black mud`
  );
  assert.ok(
    pixelAfter15DabsInSameStroke.a < 250,
    `Alpha in a single translucent stroke (${pixelAfter15DabsInSameStroke.a}) must not saturate to 255`
  );

  // 3. PointerUp Glaze Layering: Clear ledger to start Stroke 2
  ledger.clear();
  markerEngine.renderDab(dab, markerPreset, {
    grid,
    canvasWidth: 256,
    canvasHeight: 256,
    alphaLock: false,
    ledger,
  });
  const pixelAfterStroke2 = grid.readPixel(64, 64);

  // Stroke 2 now sees Stroke 1 as its base, legitimately glazing on top like real paper!
  assert.ok(
    pixelAfterStroke2.a > pixelAfter15DabsInSameStroke.a,
    `Stroke 2 must deposit new glaze on top of Stroke 1 (${pixelAfterStroke2.a} > ${pixelAfter15DabsInSameStroke.a})`
  );

  // 4. Universal Min Size Needle Tip (Paint Tool SAI / CSP standard)
  const gPenPreset = DEFAULT_BRUSH_PRESETS.find((p) => p.id === 'g-pen-ink')!;
  assert.equal(gPenPreset.minSizeRatio, 0.0);

  // Lightest pressure release (0.02)
  const dabsLight = BrushEngine.buildDabsForSample(
    { x: 10, y: 10, pressure: 0.02, tiltX: 0, tiltY: 0, timestampMs: 0 },
    0,
    gPenPreset,
    { r: 0, g: 0, b: 0, a: 255 },
    512,
    512,
    SymmetryMode.NONE
  );
  // Full pressure (1.0)
  const dabsHeavy = BrushEngine.buildDabsForSample(
    { x: 10, y: 10, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 0 },
    0,
    gPenPreset,
    { r: 0, g: 0, b: 0, a: 255 },
    512,
    512,
    SymmetryMode.NONE
  );

  assert.ok(
    dabsLight[0].radius <= 1.0,
    `G-Pen needle tip under near-zero pressure must reach needle point (radius=${dabsLight[0].radius} <= 1.0)`
  );
  assert.equal(
    dabsHeavy[0].radius,
    gPenPreset.sizePx * 0.5,
    `G-Pen at full pressure must reach full radius (${gPenPreset.sizePx * 0.5})`
  );

  // 5. Optical Smudge Transport
  const smudgeGrid = new SparseTileGrid();
  // Fill blue patch at (50, 50)
  smudgeGrid.writePixel(50, 50, { r: 0, g: 100, b: 240, a: 255 });
  const smudgePreset = DEFAULT_BRUSH_PRESETS.find((p) => p.id === 'studio-smudge')!;
  const smudgeEngine = BrushMaterialFactory.getEngine('smudge');

  smudgeEngine.onBeginStroke?.(smudgePreset, {
    grid: smudgeGrid,
    canvasWidth: 100,
    canvasHeight: 100,
    alphaLock: false,
  });

  // Pick up color at (50, 50)
  smudgeEngine.renderDab(
    { ...dab, x: 50, y: 50, radius: 8, opacity: 0.8 },
    smudgePreset,
    { grid: smudgeGrid, canvasWidth: 100, canvasHeight: 100, alphaLock: false }
  );
  // Drag to (54, 50)
  smudgeEngine.renderDab(
    { ...dab, x: 54, y: 50, radius: 8, opacity: 0.8 },
    smudgePreset,
    { grid: smudgeGrid, canvasWidth: 100, canvasHeight: 100, alphaLock: false }
  );

  const smudgedPixel = smudgeGrid.readPixel(54, 50);
  assert.ok(
    smudgedPixel.b > 50 && smudgedPixel.a > 50,
    `Smudge must transport blue pigment into destination pixel (B=${smudgedPixel.b}, A=${smudgedPixel.a})`
  );
});

test('Fase 2 Core: Secondary Dynamics (Velocity Flow Attenuation & Stochastic Particle Scatter)', () => {
  const basePreset = DEFAULT_BRUSH_PRESETS[0];

  // 1. Velocity-to-Flow Dry Oriental Brush Attenuation
  const dryOrientalPreset: BrushPreset = {
    ...basePreset,
    velocityToFlow: 0.8,
    opacity: 1.0,
    flow: 1.0,
  };

  const sample = { x: 50, y: 50, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 100 };
  const dabsSlow = BrushEngine.buildDabsForSample(
    sample,
    0,
    dryOrientalPreset,
    { r: 0, g: 0, b: 0, a: 255 },
    500,
    500,
    SymmetryMode.NONE,
    0.1 // 0.1 px/ms slow gesture
  );
  const dabsFast = BrushEngine.buildDabsForSample(
    sample,
    0,
    dryOrientalPreset,
    { r: 0, g: 0, b: 0, a: 255 },
    500,
    500,
    SymmetryMode.NONE,
    2.5 // 2.5 px/ms fast flick gesture
  );

  assert.ok(
    dabsFast[0].opacity < dabsSlow[0].opacity,
    `Fast stroke flick must attenuate ink flow for dry oriental effect (fast=${dabsFast[0].opacity} < slow=${dabsSlow[0].opacity})`
  );

  // 2. Stochastic Particle Scatter
  const scatterPreset: BrushPreset = {
    ...basePreset,
    scatterCount: 8,
    scatterRadius: 1.5,
  };

  const scatteredDabs = BrushEngine.buildDabsForSample(
    sample,
    0,
    scatterPreset,
    { r: 255, g: 100, b: 50, a: 255 },
    500,
    500,
    SymmetryMode.NONE
  );

  assert.equal(scatteredDabs.length, 8, `Preset with scatterCount=8 must emit 8 scattered particle dabs`);

  // Verify particles are distributed across different coordinates
  const uniqueX = new Set(scatteredDabs.map((d) => Math.round(d.x * 10)));
  const uniqueY = new Set(scatteredDabs.map((d) => Math.round(d.y * 10)));
  assert.ok(uniqueX.size > 1 && uniqueY.size > 1, `Scatter particles must be spatially dispersed`);
});

test('Fase 3 Core: Stabilizer Drain on Lift & Ultra-Fast Separable Gaussian Blur', () => {
  // 1. Stabilizer Drain on Lift Taper
  const stabilizer = StrokeEngine.createState();
  StrokeEngine.stabilizeSample(
    stabilizer,
    { x: 10, y: 10, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 0 },
    0.5
  );
  StrokeEngine.stabilizeSample(
    stabilizer,
    { x: 30, y: 30, pressure: 0.6, tiltX: 0, tiltY: 0, timestampMs: 16 },
    0.5
  );
  StrokeEngine.stabilizeSample(
    stabilizer,
    { x: 60, y: 60, pressure: 0.4, tiltX: 0, tiltY: 0, timestampMs: 32 },
    0.5
  );

  const drainSamples = StrokeEngine.drainStabilizer(stabilizer, 2.0);
  assert.ok(drainSamples.length > 0, 'Draining lagging stabilizer must emit catchup samples');
  const finalDrainSample = drainSamples[drainSamples.length - 1];
  assert.equal(finalDrainSample.pressure, 0.0, 'Final drained sample must taper pressure down to 0.0');
  assert.ok(
    Math.hypot(finalDrainSample.x - 60, finalDrainSample.y - 60) < 0.1,
    'Final sample must reach the exact raw release coordinate (60, 60)'
  );

  // High-speed sweep test: 150px lag with 0.35px step must generate dense continuous samples (>= 100 samples),
  // proving mathematically that the 10-step pearl-string defect is permanently eradicated!
  const fastStabilizer = StrokeEngine.createState();
  StrokeEngine.stabilizeSample(fastStabilizer, { x: 0, y: 0, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 0 }, 0.5);
  StrokeEngine.stabilizeSample(fastStabilizer, { x: 200, y: 0, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 16 }, 0.5);
  const fastDrainSamples = StrokeEngine.drainStabilizer(fastStabilizer, 0.35);
  assert.ok(
    fastDrainSamples.length >= 100,
    `High-speed sweep drain must emit dense continuous dabs (emitted ${fastDrainSamples.length} samples), NEVER a 10-step dotted line`
  );

  // 2. Ultra-Fast Separable Blur Benchmark
  const blurGrid = new SparseTileGrid();
  // Fill sharp edge: black on left half (x <= 50), white on right half (x > 50)
  for (let y = 30; y <= 70; y++) {
    for (let x = 30; x <= 50; x++) {
      blurGrid.writePixel(x, y, { r: 0, g: 0, b: 0, a: 255 });
    }
    for (let x = 51; x <= 70; x++) {
      blurGrid.writePixel(x, y, { r: 255, g: 255, b: 255, a: 255 });
    }
  }

  const blurPreset = DEFAULT_BRUSH_PRESETS.find((p) => p.engineType === 'blur')!;
  const blurEngine = BrushMaterialFactory.getEngine('blur');
  const t0 = performance.now();
  const blurDab: DabInstance = {
    x: 50,
    y: 50,
    radius: 16,
    opacity: 0.9,
    hardness: 0.5,
    angleRad: 0,
    roundness: 1.0,
    color: { r: 0, g: 0, b: 0, a: 255 },
    erase: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
  };

  blurEngine.renderDab(blurDab, blurPreset, {
    grid: blurGrid,
    canvasWidth: 100,
    canvasHeight: 100,
    alphaLock: false,
  });
  const blurDurationMs = performance.now() - t0;

  assert.ok(
    blurDurationMs < 15.0,
    `Separable Gaussian blur dab must complete in < 15ms (actual: ${blurDurationMs.toFixed(2)}ms)`
  );

  // Verify softening: pixel at the boundary (50, 50) must have blended grey value (between 30 and 220)
  const blurredBoundary = blurGrid.readPixel(50, 50);
  assert.ok(
    blurredBoundary.r > 30 && blurredBoundary.r < 220,
    `Separable blur must soften edge between black and white (measured R=${blurredBoundary.r})`
  );
});

test('Fase 4 Core (Material 1 - G-Pen / Nanquim): Arte-Final Subpixel Anti-Aliasing, SDF Band and MAX Coverage Protection', () => {
  const inkerEngine = BrushMaterialFactory.getEngine('inker');
  const inkerPreset = DEFAULT_BRUSH_PRESETS.find((p) => p.engineType === 'inker')!;
  const grid = new SparseTileGrid();
  const inkColor: ColorRGBA = { r: 15, g: 23, b: 42, a: 255 };

  // 1. Single Dab Subpixel Hermite Edge Profile (Radius = 4.0px centered at (50.5, 50.5))
  const dab1: DabInstance = {
    x: 50.5,
    y: 50.5,
    radius: 4.0,
    opacity: 1.0,
    hardness: 0.98,
    angleRad: 0,
    roundness: 1.0,
    color: inkColor,
    erase: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
  };

  inkerEngine.renderDab(dab1, inkerPreset, {
    grid,
    canvasWidth: 100,
    canvasHeight: 100,
    alphaLock: false,
  });

  // Center core is 100% solid ink
  const centerPixel = grid.readPixel(50, 50);
  assert.equal(centerPixel.r, inkColor.r);
  assert.equal(centerPixel.a, 255);

  // Subpixel border at dist = 3.0px (inside r - 0.5px = 3.5px) is 100% solid core
  const innerRim = grid.readPixel(53, 50); // dist = 3.0px
  assert.equal(innerRim.a, 255);

  // Subpixel transition at dist = 4.0px (exact geometric radius) has exactly 50% Hermite anti-aliasing (A=128)
  const subpixelEdge = grid.readPixel(54, 50); // dist = 4.0px
  assert.ok(
    subpixelEdge.a >= 120 && subpixelEdge.a <= 136,
    `Subpixel edge at exact geometric boundary must have ~50% Hermite coverage (measured: ${subpixelEdge.a})`
  );

  // Completely outside the subpixel band at dist = 5.0px (> 4.5px) is pure transparent
  const outsidePixel = grid.readPixel(55, 50); // dist = 5.0px
  assert.equal(outsidePixel.a, 0);

  // 2. MAX Coverage Anti-Crush Lineart Guarantee:
  // Stamp 15 closely overlapping dabs moving along the horizontal stroke axis (x = 50.5 -> 54.25).
  // On the longitudinal edge perpendicular to the stroke (y = 54, dist = 4.0px),
  // standard alpha blending would compound alpha to 255 and destroy the anti-aliased edge.
  // Inker MAX coverage MUST preserve the subpixel alpha (~128, <= 180) on the boundary!
  for (let step = 1; step <= 15; step++) {
    const multiDab: DabInstance = {
      ...dab1,
      x: 50.5 + step * 0.25, // fine adaptive spacing along X
    };
    inkerEngine.renderDab(multiDab, inkerPreset, {
      grid,
      canvasWidth: 100,
      canvasHeight: 100,
      alphaLock: false,
    });
  }
  const edgeAlongStroke = grid.readPixel(52, 54); // y-dist = 4.0px from horizontal stroke axis
  assert.ok(
    edgeAlongStroke.a >= 100 && edgeAlongStroke.a <= 180,
    `MAX coverage must prevent overlapping dabs from crushing anti-aliasing on the stroke edge (measured: ${edgeAlongStroke.a})`
  );

  // 3. Subpixel Needle Tip Hairline Taper (Radius = 0.3px < 0.5px)
  const needleGrid = new SparseTileGrid();
  const needleDab: DabInstance = {
    ...dab1,
    x: 50.0,
    y: 50.0,
    radius: 0.3,
  };
  inkerEngine.renderDab(needleDab, inkerPreset, {
    grid: needleGrid,
    canvasWidth: 100,
    canvasHeight: 100,
    alphaLock: false,
  });
  const needleCenter = needleGrid.readPixel(50, 50);
  assert.ok(
    needleCenter.a > 0 && needleCenter.a <= 200,
    `Needle tip (< 0.5px) must scale down peak coverage proportionally to prevent pixel popping (measured: ${needleCenter.a})`
  );
});

test('Fase 5 Core (Material 3 - Flat Oil Impasto): Anti-Moiré Longitudinal Bristles, MAX Thickness Equilibrium & World-Frame Lighting', async () => {
  const { OilImpastoMaterial } = await import('./core/brush/materials/oil-material');
  const { StrokeInkLedger } = await import('./core/brush/materials/stroke-ink-ledger');

  const oilEngine = new OilImpastoMaterial();
  const grid = new SparseTileGrid();
  const ledger = new StrokeInkLedger();

  const oilPreset: BrushPreset = {
    id: 'oil-impasto',
    nameKey: 'brush.oilImpasto',
    defaultName: 'Flat Oil Bristle',
    category: 'paint',
    engineType: 'oil_impasto',
    sizePx: 28,
    minSizeRatio: 0.55,
    minOpacityRatio: 0.4,
    opacity: 0.92,
    flow: 0.85,
    hardness: 0.78,
    spacingRatio: 0.08,
    stabilizer: 0.25,
    roundness: 0.55,
    angleDeg: 0,
    followTrajectory: true,
    pressureSize: true,
    pressureOpacity: true,
    textureId: 'canvas-weave',
    textureStrength: 0.5,
    wetMix: 0.45,
    isEraser: false,
    oilParams: {
      impastoDepth: 0.65,
      bristleGrooves: 0.55,
      specularBrilliance: 0.45,
      viscosity: 0.7,
      paintDepletion: 0.0,
    },
  };

  // 1. Render a continuous curved spiral stroke (40 dabs)
  for (let i = 0; i < 40; i++) {
    const theta = (i / 15.0) * Math.PI * 2.0;
    const radius = 20.0 + (i / 40.0) * 30.0;
    const x = 256 + Math.cos(theta) * radius;
    const y = 256 + Math.sin(theta) * radius;
    const dab: DabInstance = {
      x,
      y,
      radius: 14.0,
      opacity: 0.92,
      hardness: 0.78,
      angleRad: theta + Math.PI / 2,
      roundness: 0.55,
      color: { r: 50, g: 120, b: 220, a: 255 },
      erase: false,
      textureId: 'none',
      textureStrength: 0,
      wetMix: 0,
    };
    oilEngine.renderDab(dab, oilPreset, {
      grid,
      canvasWidth: 512,
      canvasHeight: 512,
      alphaLock: false,
      selection: undefined,
      ledger,
    });
  }

  // 2. Anti-Moiré Verification: compute mean gradient variance across overlapping region
  let totalVar = 0;
  let count = 0;
  for (let y = 250; y < 265; y++) {
    for (let x = 270; x < 285; x++) {
      const p = grid.readPixel(x, y);
      const right = grid.readPixel(x + 1, y);
      const down = grid.readPixel(x, y + 1);
      if (right.a > 100) {
        totalVar += Math.pow(p.r - right.r, 2);
        count++;
      }
      if (down.a > 100) {
        totalVar += Math.pow(p.r - down.r, 2);
        count++;
      }
    }
  }
  const meanGradSq = totalVar / Math.max(1, count);
  assert.ok(
    meanGradSq < 45.0,
    `Anti-moiré longitudinal bristles must maintain smooth gradient variance (< 45.0, measured: ${meanGradSq.toFixed(2)})`
  );

  // 3. Wet-on-Wet Paint Drag & Blending
  const wetGrid = new SparseTileGrid();
  // Pre-seed canvas with a solid red base
  const redTile = wetGrid.getOrCreateMutableTile(0, 0);
  redTile.fill(0);
  for (let p = 0; p < 128 * 128 * 4; p += 4) {
    redTile[p] = 220; // R
    redTile[p + 1] = 20; // G
    redTile[p + 2] = 20; // B
    redTile[p + 3] = 255; // A
  }

  const yellowDab: DabInstance = {
    x: 64,
    y: 64,
    radius: 14.0,
    opacity: 0.95,
    hardness: 0.8,
    angleRad: 0,
    roundness: 0.55,
    color: { r: 255, g: 255, b: 0, a: 255 }, // Yellow
    erase: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0.5,
  };

  oilEngine.renderDab(yellowDab, oilPreset, {
    grid: wetGrid,
    canvasWidth: 128,
    canvasHeight: 128,
    alphaLock: false,
    selection: undefined,
  });

  const mixedCenter = wetGrid.readPixel(64, 64);
  assert.ok(
    mixedCenter.r > 150 && mixedCenter.g > 60,
    `Wet-on-wet impasto must optically mix dragged red and deposited yellow (measured R=${mixedCenter.r}, G=${mixedCenter.g})`
  );
});

test('Fase 6 Core (Material 4 - Graphite Pencil): Micro-Tooth Contrast Retention, MAX Equilibrium & Stylus Tilt Shading', async () => {
  const { PencilMaterial } = await import('./core/brush/materials/pencil-material');
  const { StrokeInkLedger } = await import('./core/brush/materials/stroke-ink-ledger');

  const pencilEngine = new PencilMaterial();
  const grid = new SparseTileGrid();
  const ledger = new StrokeInkLedger();

  const pencilPreset: BrushPreset = {
    id: 'hb-pencil-sketch',
    nameKey: 'brush.hbPencil',
    defaultName: 'HB Artist Pencil',
    category: 'sketch',
    engineType: 'pencil',
    sizePx: 16,
    minSizeRatio: 0.35,
    minOpacityRatio: 0.2,
    opacity: 0.85,
    flow: 0.8,
    hardness: 0.75,
    spacingRatio: 0.08,
    stabilizer: 0.15,
    roundness: 0.85,
    angleDeg: 35,
    followTrajectory: true,
    pressureSize: true,
    pressureOpacity: true,
    textureId: 'charcoal-tooth',
    textureStrength: 0.65,
    wetMix: 0,
    isEraser: false,
    pencilParams: {
      graphiteHardness: 0.5,
      tiltShadingEnabled: true,
    },
  };

  // 1. Simulate a slow shaded pencil stroke: 25 heavily overlapping dabs at 0.45 light sketching opacity
  for (let i = 0; i < 25; i++) {
    const dab: DabInstance = {
      x: 100 + i * 1.2,
      y: 100,
      radius: 8.0,
      opacity: 0.45,
      hardness: 0.75,
      angleRad: 0,
      roundness: 0.85,
      color: { r: 35, g: 35, b: 40, a: 255 },
      erase: false,
      textureId: 'charcoal-tooth',
      textureStrength: 0.65,
      wetMix: 0,
    };
    pencilEngine.renderDab(dab, pencilPreset, {
      grid,
      canvasWidth: 256,
      canvasHeight: 256,
      alphaLock: false,
      selection: undefined,
      ledger,
    });
  }

  // Measure tooth contrast across the stroke centerline (peaks vs valleys)
  let peakAlpha = 0;
  let valleyAlpha = 255;
  for (let x = 105; x <= 120; x++) {
    const p = grid.readPixel(x, 100);
    peakAlpha = Math.max(peakAlpha, p.a);
    valleyAlpha = Math.min(valleyAlpha, p.a);
  }

  const toothContrast = peakAlpha - valleyAlpha;
  assert.ok(
    toothContrast >= 60,
    `Graphite equilibrium must preserve paper tooth contrast across overlapping dabs (measured contrast: ${toothContrast}, peak=${peakAlpha}, valley=${valleyAlpha})`
  );
  assert.ok(
    valleyAlpha < 40,
    `Under light pressure, paper valleys must not be obliterated by overlapping dabs (measured valley alpha: ${valleyAlpha})`
  );

  // 2. Stylus Tilt Shading Test (BrushEngine dynamics)
  const uprightSample = {
    x: 50,
    y: 50,
    pressure: 0.5,
    tiltX: 0,
    tiltY: 0,
    timestampMs: 0,
  };
  const uprightDabs = BrushEngine.buildDabsForSample(
    uprightSample,
    0,
    pencilPreset,
    { r: 35, g: 35, b: 40, a: 255 },
    500,
    500,
    SymmetryMode.NONE
  );

  const tiltedSample = {
    x: 50,
    y: 50,
    pressure: 0.5,
    tiltX: 45, // Tilted stylus 45 degrees
    tiltY: 10,
    timestampMs: 0,
  };
  const tiltedDabs = BrushEngine.buildDabsForSample(
    tiltedSample,
    0,
    pencilPreset,
    { r: 35, g: 35, b: 40, a: 255 },
    500,
    500,
    SymmetryMode.NONE
  );

  assert.ok(
    tiltedDabs[0].radius > uprightDabs[0].radius * 1.5,
    `Tilted stylus must widen pencil contact radius for side-shading (tilted: ${tiltedDabs[0].radius.toFixed(1)}px vs upright: ${uprightDabs[0].radius.toFixed(1)}px)`
  );
  assert.ok(
    tiltedDabs[0].roundness < uprightDabs[0].roundness * 0.85,
    `Tilted stylus must flatten roundness into side-shading contact oval (tilted: ${tiltedDabs[0].roundness.toFixed(2)} vs upright: ${uprightDabs[0].roundness.toFixed(2)})`
  );

  // 3. Multi-Pass Cross-Hatching Tone Deepening
  const hatchLedger = new StrokeInkLedger();
  // Stroke 2 crosses over Stroke 1 at (110, 100)
  for (let i = 0; i < 20; i++) {
    const dabCross: DabInstance = {
      x: 110,
      y: 90 + i * 1.2,
      radius: 8.0,
      opacity: 0.45,
      hardness: 0.75,
      angleRad: Math.PI / 2,
      roundness: 0.85,
      color: { r: 35, g: 35, b: 40, a: 255 },
      erase: false,
      textureId: 'charcoal-tooth',
      textureStrength: 0.65,
      wetMix: 0,
    };
    pencilEngine.renderDab(dabCross, pencilPreset, {
      grid,
      canvasWidth: 256,
      canvasHeight: 256,
      alphaLock: false,
      selection: undefined,
      ledger: hatchLedger,
    });
  }

  const crossPixel = grid.readPixel(110, 100);
  assert.ok(
    crossPixel.a > peakAlpha * 0.8,
    `Cross-hatching second pass must deepen tone at intersection (measured alpha: ${crossPixel.a})`
  );
});

test('Fase 7 Core (Material 5 - Watercolor Wash): Liquid Puddle MAX Equilibrium, Coffee Ring Perimeter & Multi-Pass Glazing', async () => {
  const { WatercolorMaterial } = await import('./core/brush/materials/watercolor-material');
  const { StrokeInkLedger } = await import('./core/brush/materials/stroke-ink-ledger');

  const watercolorEngine = new WatercolorMaterial();
  const grid = new SparseTileGrid();
  const ledger = new StrokeInkLedger();

  const watercolorPreset: BrushPreset = {
    id: 'watercolor-wash',
    nameKey: 'brush.watercolorWash',
    defaultName: 'Watercolor Wash',
    category: 'paint',
    engineType: 'watercolor',
    sizePx: 32,
    minSizeRatio: 0.4,
    minOpacityRatio: 0.1,
    opacity: 0.65,
    flow: 0.6,
    hardness: 0.4,
    spacingRatio: 0.1,
    stabilizer: 0.2,
    roundness: 0.9,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: true,
    pressureOpacity: true,
    textureId: 'cold-press',
    textureStrength: 0.6,
    wetMix: 0.35,
    isEraser: false,
    watercolorParams: {
      waterLevel: 0.7,
      fringeIntensity: 0.65,
      granulation: 0.55,
      pigmentBleed: 0.4,
    },
  };

  // 1. Render a dense circular scribble wash (30 overlapping dabs)
  for (let i = 0; i < 30; i++) {
    const theta = (i / 30.0) * Math.PI * 2.0;
    const x = 128 + Math.cos(theta) * 15.0;
    const y = 128 + Math.sin(theta) * 15.0;
    const dab: DabInstance = {
      x,
      y,
      radius: 16.0,
      opacity: 0.65,
      hardness: 0.4,
      angleRad: 0,
      roundness: 0.9,
      color: { r: 40, g: 100, b: 220, a: 255 },
      erase: false,
      textureId: 'cold-press',
      textureStrength: 0.6,
      wetMix: 0.35,
    };
    watercolorEngine.renderDab(dab, watercolorPreset, {
      grid,
      canvasWidth: 256,
      canvasHeight: 256,
      alphaLock: false,
      selection: undefined,
      ledger,
    });
  }

  // Verify puddle equilibrium: center core remains luminous and does not turn into black mud (alpha < 200)
  const centerAlphas: number[] = [];
  for (let x = 120; x <= 124; x++) {
    centerAlphas.push(grid.readPixel(x, 128).a);
  }
  const maxCenterAlpha = Math.max(...centerAlphas);
  assert.ok(
    maxCenterAlpha < 185,
    `Liquid pool MAX equilibrium must prevent overlapping dabs from darkening into mud (measured: ${maxCenterAlpha})`
  );

  // 2. Multi-Pass Watercolor Glazing (velatura sobreposta)
  const glazeLedger = new StrokeInkLedger();
  const glazeDab: DabInstance = {
    x: 122,
    y: 128,
    radius: 16.0,
    opacity: 0.60,
    hardness: 0.4,
    angleRad: 0,
    roundness: 0.9,
    color: { r: 220, g: 40, b: 60, a: 255 }, // Red glaze over blue wash
    erase: false,
    textureId: 'cold-press',
    textureStrength: 0.6,
    wetMix: 0.35,
  };
  watercolorEngine.renderDab(glazeDab, watercolorPreset, {
    grid,
    canvasWidth: 256,
    canvasHeight: 256,
    alphaLock: false,
    selection: undefined,
    ledger: glazeLedger,
  });

  const glazedPixel = grid.readPixel(122, 128);
  assert.ok(
    glazedPixel.a > maxCenterAlpha,
    `Multi-pass watercolor glazing must increase coverage subtractively (glazed A=${glazedPixel.a} > base A=${maxCenterAlpha})`
  );
  assert.ok(
    glazedPixel.r > 30 && glazedPixel.b > 30,
    `Subtractive watercolor glaze must optically mix red and blue with luminous depth (R=${glazedPixel.r}, B=${glazedPixel.b})`
  );
});

test('Fase 8 Core (Material 6 - Smudge / Esfuminho): 2D Spatial Tip Reservoir Transport, Conveyor Dilution & Pressure Invariance', () => {
  const grid = new SparseTileGrid();
  // Fill background with green (0, 200, 0, 255)
  for (let y = 30; y <= 70; y++) {
    for (let x = 30; x <= 90; x++) {
      grid.writePixel(x, y, { r: 0, g: 200, b: 0, a: 255 });
    }
  }

  // Draw a sharp vertical red stripe at x in [45, 50]
  for (let y = 35; y <= 65; y++) {
    for (let x = 45; x <= 50; x++) {
      grid.writePixel(x, y, { r: 240, g: 20, b: 20, a: 255 });
    }
  }

  const smudgePreset = DEFAULT_BRUSH_PRESETS.find((p) => p.id === 'studio-smudge')!;
  const smudgeEngine = BrushMaterialFactory.getEngine('smudge');

  smudgeEngine.onBeginStroke?.(smudgePreset, {
    grid,
    canvasWidth: 128,
    canvasHeight: 128,
    alphaLock: false,
    selection: undefined,
  });

  const tStart = performance.now();

  // Dab 1: placed at center of red stripe (x=48, y=50) with a pressure-derived small radius (r=6) -> seeds reservoir
  smudgeEngine.renderDab(
    {
      x: 48,
      y: 50,
      radius: 6,
      opacity: 0.85,
      hardness: 0.5,
      roundness: 1.0,
      angleRad: 0,
      color: { r: 0, g: 0, b: 0, a: 255 },
      erase: false,
      textureId: 'none',
      textureStrength: 0,
      wetMix: 0,
    },
    smudgePreset,
    { grid, canvasWidth: 128, canvasHeight: 128, alphaLock: false, selection: undefined }
  );

  // Dab 2: moved to x=56, y=50 with a pressure-derived large radius (r=12) -> tests reservoir scaling without wiping
  smudgeEngine.renderDab(
    {
      x: 56,
      y: 50,
      radius: 12,
      opacity: 0.85,
      hardness: 0.5,
      roundness: 1.0,
      angleRad: 0,
      color: { r: 0, g: 0, b: 0, a: 255 },
      erase: false,
      textureId: 'none',
      textureStrength: 0,
      wetMix: 0,
    },
    smudgePreset,
    { grid, canvasWidth: 128, canvasHeight: 128, alphaLock: false, selection: undefined }
  );

  // Dab 3: moved to x=64, y=50 with a medium pressure-derived radius (r=8) -> dragged red pigment deep into green
  smudgeEngine.renderDab(
    {
      x: 64,
      y: 50,
      radius: 8,
      opacity: 0.85,
      hardness: 0.5,
      roundness: 1.0,
      angleRad: 0,
      color: { r: 0, g: 0, b: 0, a: 255 },
      erase: false,
      textureId: 'none',
      textureStrength: 0,
      wetMix: 0,
    },
    smudgePreset,
    { grid, canvasWidth: 128, canvasHeight: 128, alphaLock: false, selection: undefined }
  );

  const tEnd = performance.now();
  smudgeEngine.onEndStroke?.(smudgePreset, {
    grid,
    canvasWidth: 128,
    canvasHeight: 128,
    alphaLock: false,
    selection: undefined,
  });

  // Verify pigment transport: pixel at (60, 50) was originally solid green (R=0, G=200, B=0)
  // Smudge must have transported red pigment forward into this position
  const draggedPixel = grid.readPixel(60, 50);
  assert.ok(
    draggedPixel.r > 80,
    `Smudge 2D reservoir must transport red pigment into green territory (dragged R=${draggedPixel.r} > 80)`
  );
  assert.ok(
    draggedPixel.g > 40,
    `Conveyor dilution must smoothly blend dragged red with green (G=${draggedPixel.g} > 40)`
  );

  // Execution budget: 3 dabs with 64x64 reservoir must execute in < 15ms
  const strokeDuration = tEnd - tStart;
  assert.ok(
    strokeDuration < 15.0,
    `2D spatial smudge stroke must complete within performance budget (measured ${strokeDuration.toFixed(2)}ms < 15.0ms)`
  );
});

test('Smudge Anti-Aliasing & Two-Pass Continuity: Diagonal strokes exhibit zero checkerboard/moiré aliasing (smooth C1 gradient)', () => {
  const grid = new SparseTileGrid();
  const paperColor = { r: 255, g: 255, b: 255, a: 255 };

  // Fill canvas with white paper
  for (let y = 0; y < 128; y += 4) {
    for (let x = 0; x < 128; x += 4) {
      grid.writePixel(x, y, paperColor);
    }
  }

  // Draw dark navy patch at (30..50, 30..50)
  for (let y = 30; y <= 50; y++) {
    for (let x = 30; x <= 50; x++) {
      grid.writePixel(x, y, { r: 20, g: 30, b: 80, a: 255 });
    }
  }

  const smudgePreset = DEFAULT_BRUSH_PRESETS.find((p) => p.id === 'studio-smudge')!;
  const smudgeEngine = BrushMaterialFactory.getEngine('smudge');

  smudgeEngine.onBeginStroke?.(smudgePreset, {
    grid,
    canvasWidth: 128,
    canvasHeight: 128,
    alphaLock: false,
    paperColor,
  });

  // Render 30 dabs along diagonal from (45, 45) to (85, 85)
  const steps = 30;
  for (let s = 0; s < steps; s++) {
    const t = s / (steps - 1);
    const px = 45 + t * 40;
    const py = 45 + t * 40;
    smudgeEngine.renderDab(
      {
        x: px,
        y: py,
        radius: 12,
        opacity: 0.8,
        hardness: 0.4,
        roundness: 1.0,
        angleRad: 0,
        color: { r: 0, g: 0, b: 0, a: 255 },
        erase: false,
        textureId: 'none',
        textureStrength: 0,
        wetMix: 0,
      },
      smudgePreset,
      {
        grid,
        canvasWidth: 128,
        canvasHeight: 128,
        alphaLock: false,
        paperColor,
      }
    );
  }

  smudgeEngine.onEndStroke?.(smudgePreset, {
    grid,
    canvasWidth: 128,
    canvasHeight: 128,
    alphaLock: false,
    paperColor,
  });

  // Sample consecutive diagonal pixels from (55, 55) to (75, 75)
  const bValues: number[] = [];
  for (let i = 55; i <= 75; i++) {
    const px = grid.readPixel(i, i);
    bValues.push(px.b);
  }

  // Calculate 2nd difference (curvature/jitter) along diagonal
  let sumCurv = 0;
  let maxCurv = 0;
  for (let i = 1; i < bValues.length - 1; i++) {
    const curv = Math.abs(bValues[i + 1] - 2 * bValues[i] + bValues[i - 1]);
    sumCurv += curv;
    if (curv > maxCurv) maxCurv = curv;
  }
  const meanCurv = sumCurv / (bValues.length - 2);

  // Discrete moiré produces sudden step jumps (meanCurv > 10, maxCurv > 25)
  // Continuous bilinear anti-aliased advection guarantees meanCurv < 3.0 and maxCurv < 6.0
  assert.ok(
    meanCurv < 3.0,
    `Smudge diagonal streak must be continuous without grid moiré (mean second difference=${meanCurv.toFixed(2)} < 3.0)`
  );
  assert.ok(
    maxCurv < 6.0,
    `Smudge diagonal streak must have no step discontinuities (max second difference=${maxCurv.toFixed(2)} < 6.0)`
  );
});

test('Fase 9 Core (Material 7 - Dual-Filtering Pyramid Blur): Creamy optical defocus & cumulative multi-dab softening', () => {
  const grid = new SparseTileGrid();
  // Fill sharp red rectangle (x <= 50) and sharp blue rectangle (x > 50)
  for (let y = 30; y <= 70; y++) {
    for (let x = 30; x <= 50; x++) {
      grid.writePixel(x, y, { r: 240, g: 20, b: 20, a: 255 });
    }
    for (let x = 51; x <= 70; x++) {
      grid.writePixel(x, y, { r: 20, g: 20, b: 240, a: 255 });
    }
  }

  const blurPreset = DEFAULT_BRUSH_PRESETS.find((p) => p.engineType === 'blur')!;
  const blurEngine = BrushMaterialFactory.getEngine('blur');

  // Perform 4 progressive softening dabs across boundary at (50, 50)
  for (let p = 0; p < 4; p++) {
    blurEngine.renderDab(
      {
        x: 50,
        y: 50,
        radius: 20,
        opacity: 0.85,
        hardness: 0.25,
        angleRad: 0,
        roundness: 1.0,
        color: { r: 0, g: 0, b: 0, a: 255 },
        erase: false,
        textureId: 'none',
        textureStrength: 0,
        wetMix: 0,
      },
      blurPreset,
      {
        grid,
        canvasWidth: 100,
        canvasHeight: 100,
        alphaLock: false,
      }
    );
  }

  // Verify boundary pixel (50, 50): Red and blue have blended into smooth purple
  const midPx = grid.readPixel(50, 50);
  assert.ok(
    midPx.r > 50 && midPx.b > 50,
    `Dual-filtering blur must mix red and blue into purple (measured R=${midPx.r}, B=${midPx.b})`
  );
  assert.ok(
    midPx.a === 255,
    `Opaque pixels must retain full opacity during optical blur (measured A=${midPx.a})`
  );

  // Verify smooth monotonic gradient across boundary
  const rCurve: number[] = [];
  for (let x = 45; x <= 55; x++) {
    rCurve.push(grid.readPixel(x, 50).r);
  }
  for (let i = 0; i < rCurve.length - 1; i++) {
    assert.ok(
      rCurve[i] >= rCurve[i + 1],
      `Red gradient must decrease monotonically across boundary without oscillation (R[${i}]=${rCurve[i]} >= R[${i+1}]=${rCurve[i+1]})`
    );
  }
});

test('Fase 10 Core (Material 8 - Premium Artistic Eraser): Razor-sharp subpixel anti-aliasing, RGB preservation & Law 12 tile pruning', () => {
  const grid = new SparseTileGrid();
  // 1. Fill a square patch of vivid cobalt blue: (20..60, 20..60)
  for (let y = 20; y <= 60; y++) {
    for (let x = 20; x <= 60; x++) {
      grid.writePixel(x, y, { r: 30, g: 70, b: 220, a: 255 });
    }
  }
  assert.equal(grid.activeTileCount, 1, 'Initial tile count must be 1');

  const eraserPreset = DEFAULT_BRUSH_PRESETS.find((p) => p.engineType === 'eraser')!;
  const eraserEngine = BrushMaterialFactory.getEngine('eraser');

  // 2. Erase with Hard Vinyl Eraser (r=12, hardness=0.9) centered at (30, 40)
  const dmg = eraserEngine.renderDab(
    {
      x: 30,
      y: 40,
      radius: 12,
      opacity: 1.0,
      hardness: 0.9,
      angleRad: 0,
      roundness: 1.0,
      color: { r: 0, g: 0, b: 0, a: 255 },
      erase: true,
      textureId: 'none',
      textureStrength: 0,
      wetMix: 0,
    },
    eraserPreset,
    {
      grid,
      canvasWidth: 128,
      canvasHeight: 128,
      alphaLock: false,
    }
  );
  assert.ok(dmg !== null, 'Dab must produce damage rect');

  // Verify center of eraser: Alpha must be completely 0
  const centerPx = grid.readPixel(30, 40);
  assert.equal(centerPx.a, 0, 'Center of full-opacity hard eraser must be completely erased (A=0)');

  // Verify RGB preservation: Original cobalt blue hue must NOT be clobbered to black
  assert.equal(centerPx.r, 30, 'Erased pixel must retain R channel pigment');
  assert.equal(centerPx.g, 70, 'Erased pixel must retain G channel pigment');
  assert.equal(centerPx.b, 220, 'Erased pixel must retain B channel pigment');

  // Verify subpixel anti-aliased edge: at the perimeter (x = 30 + 12 = 42), alpha drops smoothly
  const edgeInner = grid.readPixel(40, 40); // inside circle (r=10 < 12)
  const edgeMid = grid.readPixel(42, 40);   // on boundary (r=12)
  const edgeOuter = grid.readPixel(44, 40); // outside circle (r=14 > 12)
  assert.ok(edgeInner.a < edgeOuter.a, 'Inner alpha must be lower than outer un-erased alpha');
  assert.equal(edgeOuter.a, 255, 'Outside circle must remain completely untouched (A=255)');

  // 3. Manifesto §16.9: Eraser on Alpha Lock must do nothing
  const lockedDmg = eraserEngine.renderDab(
    {
      x: 50,
      y: 50,
      radius: 10,
      opacity: 1.0,
      hardness: 0.9,
      angleRad: 0,
      roundness: 1.0,
      color: { r: 0, g: 0, b: 0, a: 255 },
      erase: true,
      textureId: 'none',
      textureStrength: 0,
      wetMix: 0,
    },
    eraserPreset,
    {
      grid,
      canvasWidth: 128,
      canvasHeight: 128,
      alphaLock: true,
    }
  );
  assert.equal(lockedDmg, null, 'Eraser on AlphaLocked layer must return null');
  assert.equal(grid.readPixel(50, 50).a, 255, 'AlphaLocked pixel must not be erased');

  // 4. Law 12: Sparse Tile Pruning when fully cleared
  // Completely wipe the remaining pixels in the tile
  for (let y = 20; y <= 60; y++) {
    for (let x = 20; x <= 60; x++) {
      grid.writePixel(x, y, { r: 0, g: 0, b: 0, a: 0 });
    }
  }
  eraserEngine.onEndStroke?.(eraserPreset, {
    grid,
    canvasWidth: 128,
    canvasHeight: 128,
    alphaLock: false,
  });
  assert.equal(grid.activeTileCount, 0, 'Completely erased tiles must be pruned (Law 12 activeTileCount = 0)');
});

test('Fase 11 Core (Material 9 - Standard & Soft Studio Airbrush): Asymptotic Opacity Ceiling, Quintic Atomization & Multi-Pass Glazing', () => {
  const airbrushPreset = DEFAULT_BRUSH_PRESETS.find((p) => p.id === 'soft-airbrush')!;
  assert.ok(airbrushPreset, 'Soft Studio Airbrush preset must be defined');
  assert.equal(airbrushPreset.engineType, 'standard', 'Soft Airbrush must use standard material engine');

  const standardEngine = BrushMaterialFactory.getEngine('standard');
  const grid = new SparseTileGrid(PixelFormat.RGBA8);
  const ledger = new StrokeInkLedger();

  const airbrushColor: ColorRGBA = { r: 30, g: 120, b: 240, a: 255 };
  const baseDab: DabInstance = {
    x: 64,
    y: 64,
    radius: 32,
    opacity: airbrushPreset.opacity, // 0.45
    hardness: airbrushPreset.hardness, // 0.15
    angleRad: 0,
    roundness: 1.0,
    color: airbrushColor,
    erase: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
  };

  // 1. Asymptotic Opacity Ceiling: Apply 35 overlapping dabs within the same stroke
  for (let i = 0; i < 35; i++) {
    standardEngine.renderDab(baseDab, airbrushPreset, {
      grid,
      canvasWidth: 128,
      canvasHeight: 128,
      alphaLock: false,
      ledger,
    });
  }

  // Under naive per-dab blending: 1 - (1 - 0.45)^35 = 99.999% (Alpha = 255).
  // Under Asymptotic Ceiling: coverage strictly converges to 0.45 (Alpha = round(0.45 * 255) = 115).
  const centerPx = grid.readPixel(64, 64);
  assert.ok(
    centerPx.a <= 115,
    `Overlapping dabs in single stroke must NEVER exceed opacity ceiling (got ${centerPx.a}, expected <= 115)`
  );
  assert.ok(
    centerPx.a >= 110,
    `Continuous spray dabs must asymptotically saturate near ceiling (got ${centerPx.a}, expected >= 110)`
  );
  assert.equal(centerPx.r, 30, 'RGB pigment must match active paint color');
  assert.equal(centerPx.g, 120);
  assert.equal(centerPx.b, 240);

  // 2. Smooth Quintic Atomization Falloff (Zero flat core discs for hardness < 0.5)
  // Tested on a fresh single airbrush spray dab before ceiling saturation
  const sprayGrid = new SparseTileGrid(PixelFormat.RGBA8);
  const sprayLedger = new StrokeInkLedger();
  standardEngine.renderDab(baseDab, airbrushPreset, {
    grid: sprayGrid,
    canvasWidth: 128,
    canvasHeight: 128,
    alphaLock: false,
    ledger: sprayLedger,
  });

  // Check radial gradient continuity at r = 0, 8, 16, 22, 26 px
  const a0 = sprayGrid.readPixel(64, 64).a;
  const a8 = sprayGrid.readPixel(64 + 8, 64).a;
  const a16 = sprayGrid.readPixel(64 + 16, 64).a;
  const a22 = sprayGrid.readPixel(64 + 22, 64).a;
  const a26 = sprayGrid.readPixel(64 + 26, 64).a;

  assert.ok(a0 > a8, `Alpha at center (${a0}) must be strictly higher than at r=8px (${a8}) - zero flat core`);
  assert.ok(a8 > a16, `Alpha at r=8px (${a8}) must be strictly higher than at r=16px (${a16})`);
  assert.ok(a16 > a22, `Alpha at r=16px (${a16}) must be strictly higher than at r=22px (${a22})`);
  assert.ok(a22 > a26, `Alpha at r=22px (${a22}) must be strictly higher than at r=26px (${a26})`);
  assert.ok(a26 > 0, `Perimeter alpha at r=26px (${a26}) must softly feather above zero`);

  // 3. Multi-Stroke Glazing: Stylus lift commits stroke 1; stroke 2 glazes on top
  standardEngine.onEndStroke?.(airbrushPreset, {
    grid,
    canvasWidth: 128,
    canvasHeight: 128,
    alphaLock: false,
    ledger,
  });
  assert.equal(ledger.activePlanesCount, 0, 'Ledger must be cleared on stroke end');

  // Second stroke over the same center pixel
  for (let i = 0; i < 35; i++) {
    standardEngine.renderDab(baseDab, airbrushPreset, {
      grid,
      canvasWidth: 128,
      canvasHeight: 128,
      alphaLock: false,
      ledger,
    });
  }

  // Second pass glazes: outA = 0.45 + (115/255) * (1 - 0.45) = ~0.698 -> Alpha ~178
  const glazedPx = grid.readPixel(64, 64);
  assert.ok(
    glazedPx.a >= 170 && glazedPx.a <= 182,
    `Second stroke must glaze over dried base layer up to ~70% opacity (got ${glazedPx.a}, expected 170..182)`
  );

  // 4. Manga Screentone / Hard Round Brush (hardness >= 0.5): Crisp core with subpixel Hermite edge
  const mangaPreset = DEFAULT_BRUSH_PRESETS.find((p) => p.id === 'manga-halftone')!;
  const hardPreset: BrushPreset = {
    ...mangaPreset,
    opacity: 1.0,
    flow: 1.0,
  };
  const hardGrid = new SparseTileGrid(PixelFormat.RGBA8);
  const hardLedger = new StrokeInkLedger();
  const hardDab: DabInstance = {
    x: 64,
    y: 64,
    radius: 20,
    opacity: 1.0,
    hardness: 0.85,
    angleRad: 0,
    roundness: 1.0,
    color: { r: 15, g: 23, b: 42, a: 255 },
    erase: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
  };

  standardEngine.renderDab(hardDab, hardPreset, {
    grid: hardGrid,
    canvasWidth: 128,
    canvasHeight: 128,
    alphaLock: false,
    ledger: hardLedger,
  });

  // At hardness 0.85, r = 20, subpixelBand = max(1.0, 0.15 * 40) = 6.0px. hardSpan = 14.0px.
  // Within 10px, alpha must be solid 255 (full opacity + flow = 1.0)
  const hardCore = hardGrid.readPixel(64 + 10, 64);
  assert.equal(hardCore.a, 255, 'Hard brush core within hardSpan must be solid 255');
  // At 18px (in the Hermite transition band), alpha should be smoothly decreasing
  const hardRim = hardGrid.readPixel(64 + 18, 64);
  assert.ok(hardRim.a > 0 && hardRim.a < 255, `Hard brush edge must feature smooth Hermite falloff (got ${hardRim.a})`);
});

test('Manifesto da Geometria de Pontas: TipShapeEngine procedural sampling, superellipses & organic alpha matrices', () => {
  // 1. Catalog Verification
  assert.equal(BUILTIN_TIP_SHAPES.length, 10, 'Must have exactly 10 built-in tip shapes');
  const ids = BUILTIN_TIP_SHAPES.map((s) => s.id);
  assert.ok(ids.includes('round'));
  assert.ok(ids.includes('chisel'));
  assert.ok(ids.includes('flat'));
  assert.ok(ids.includes('ink-splatter'));
  assert.ok(ids.includes('organic-stain'));
  assert.ok(ids.includes('rough-bristle'));
  assert.ok(ids.includes('sponge-pore'));
  assert.ok(ids.includes('charcoal-grain'));
  assert.ok(ids.includes('rake-comb'));
  assert.ok(ids.includes('grunge-blot'));

  // 2. Round fast-path
  assert.equal(TipShapeEngine.sampleTip('round', 0, 0), 1.0);
  assert.equal(TipShapeEngine.sampleTip('round', 0.5, 0.5), 1.0);
  assert.equal(TipShapeEngine.sampleTip('round', 1.05, 0), 0.0);

  // 3. Parametric Superellipses
  // Chisel (L4): at (0.8, 0), (0.8^4)^0.25 = 0.8 <= hardness 0.8 -> 1.0
  assert.equal(TipShapeEngine.sampleTip('chisel', 0.7, 0, 0.8), 1.0);
  assert.equal(TipShapeEngine.sampleTip('chisel', 1.05, 0, 0.8), 0.0);

  // Flat (L8): at (0.9, 0), (0.9^8)^0.125 = 0.9 <= hardness 0.95 -> 1.0
  assert.equal(TipShapeEngine.sampleTip('flat', 0.9, 0, 0.95), 1.0);
  assert.equal(TipShapeEngine.sampleTip('flat', 1.05, 0, 0.95), 0.0);

  // 4. Organic Alpha Matrices & Bilinear Sampling
  const organicShapes = [
    'ink-splatter',
    'organic-stain',
    'rough-bristle',
    'sponge-pore',
    'charcoal-grain',
    'rake-comb',
    'grunge-blot',
  ] as const;

  for (const shapeId of organicShapes) {
    const buf = TipShapeEngine.getMaskBuffer(shapeId);
    assert.ok(buf !== null, `Mask buffer for ${shapeId} must not be null`);
    assert.equal(buf!.length, 128 * 128, `Mask buffer for ${shapeId} must be 128x128 = 16384 bytes`);

    // Center value must be in valid normalized range
    const centerSample = TipShapeEngine.sampleTip(shapeId, 0, 0);
    assert.ok(centerSample >= 0.0 && centerSample <= 1.0, `Center sample for ${shapeId} must be in [0, 1]`);

    // Outside unit circle must return strictly 0.0
    assert.equal(TipShapeEngine.sampleTip(shapeId, 1.1, 0), 0.0);
    assert.equal(TipShapeEngine.sampleTip(shapeId, 0, 1.1), 0.0);
    assert.equal(TipShapeEngine.sampleTip(shapeId, -1.2, -1.2), 0.0);
  }

  // 5. Rake Comb Distinct Tines Verification
  // Tines at ny = -0.64, -0.32, 0.0, 0.32, 0.64
  const tineCenter = TipShapeEngine.sampleTip('rake-comb', 0, 0);
  assert.ok(tineCenter > 0.5, 'Center tine of rake-comb must deposit strong pigment');
  // Between tines (e.g. ny = 0.16) there should be a trough
  const tineTrough = TipShapeEngine.sampleTip('rake-comb', 0, 0.16);
  assert.ok(tineTrough < tineCenter * 0.4, 'Trough between comb tines must have low pigment');

  // 6. Full BrushEngine Dab Rasterization with Organic Tip Shape
  const grid = new SparseTileGrid(PixelFormat.RGBA8);
  const ledger = new StrokeInkLedger();
  const standardEngine = BrushMaterialFactory.getEngine('standard');

  const rakeDab: DabInstance = {
    x: 64,
    y: 64,
    radius: 30,
    opacity: 1.0,
    hardness: 0.8,
    angleRad: 0,
    roundness: 1.0,
    color: { r: 255, g: 100, b: 0, a: 255 },
    erase: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    tipShapeId: 'rake-comb',
  };

  const preset: BrushPreset = {
    id: 'test-rake',
    nameKey: 'test.rake',
    defaultName: 'Test Rake',
    category: 'paint',
    engineType: 'standard',
    tipShapeId: 'rake-comb',
    sizePx: 60,
    minSizeRatio: 0.2,
    opacity: 1.0,
    flow: 1.0,
    hardness: 0.8,
    spacingRatio: 0.1,
    stabilizer: 0,
    roundness: 1.0,
    angleDeg: 0,
    followTrajectory: false,
    pressureSize: false,
    pressureOpacity: false,
    textureId: 'none',
    textureStrength: 0,
    wetMix: 0,
    isEraser: false,
  };

  const damage = standardEngine.renderDab(rakeDab, preset, {
    grid,
    canvasWidth: 128,
    canvasHeight: 128,
    alphaLock: false,
    ledger,
  });

  assert.ok(damage !== null, 'Dab must produce valid damage rect');
  assert.ok(grid.activeTileCount > 0, 'Grid must have active tiles');

  // Peak pixel at dab center (ny = 0) must have high alpha
  const peakPx = grid.readPixel(64, 64);
  assert.ok(peakPx.a > 180, `Peak pixel under tine should have high alpha (got ${peakPx.a})`);
});

test('Estabilizador Padrão ON 20%, Arremate OFF (none) & Spline C1 1-Knot Lookahead', () => {
  // 1. All default brush presets must default to stabilizer: 0.20, stabilizerEnabled: true (ON), and endTaperMode: 'none' (OFF)
  for (const preset of DEFAULT_BRUSH_PRESETS) {
    assert.equal(
      preset.stabilizer,
      0.20,
      `Preset ${preset.id} must default to stabilizer: 0.20 (got ${preset.stabilizer})`
    );
    assert.equal(
      preset.stabilizerEnabled,
      true,
      `Preset ${preset.id} must default to stabilizerEnabled: true (got ${preset.stabilizerEnabled})`
    );
    assert.equal(
      preset.endTaperMode ?? 'none',
      'none',
      `Preset ${preset.id} must default to endTaperMode: 'none' (got ${preset.endTaperMode})`
    );
  }

  // 2. Active stroke with stabilizer ON (20%) produces active tip with 1-knot lookahead
  const bridge = new EngineBridgeClient(256, 256, false);
  bridge.createDocument({ name: 'Test Doc', width: 256, height: 256, dpi: 300 });
  const snap = bridge.getSnapshot();
  assert.equal(snap.activePreset.stabilizer, 0.20);
  assert.equal(snap.activePreset.stabilizerEnabled, true);
  assert.equal(snap.activePreset.endTaperMode ?? 'none', 'none');

  bridge.pointerDown({ x: 50, y: 50, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 0 });
  bridge.pointerMove({ x: 80, y: 50, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 16 });
  const tipPos = bridge.getActiveStrokeTipPos();
  assert.ok(tipPos !== null, 'Stabilizer ON must report stabilized tip position');
  bridge.pointerUp();

  // 3. User can toggle stabilizer OFF for raw 1:1 input without latency
  bridge.updateActivePreset({ stabilizerEnabled: false });
  const snapDisabled = bridge.getSnapshot();
  assert.equal(snapDisabled.activePreset.stabilizerEnabled, false);
  assert.equal(snapDisabled.activePreset.stabilizer, 0.20);

  bridge.pointerDown({ x: 10, y: 10, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 0 });
  bridge.pointerMove({ x: 40, y: 10, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 16 });
  assert.equal(bridge.getActiveStrokeTipPos(), null, 'Stabilizer OFF must bypass tip lag completely');
  bridge.pointerUp();

  // 4. Mathematical verification of 1-knot lookahead spline for rapid mouse circles:
  // Circle R=80px, 30 points at 60Hz. Max radial deformation error must be < 0.5px (vs 14.50px in 0-lookahead)
  const state = StrokeEngine.createState();
  const R = 80;
  const cx = 200;
  const cy = 200;
  const totalPoints = 30;
  const allDabs: PointerSample[] = [];

  for (let i = 0; i <= totalPoints; i++) {
    const theta = (i / totalPoints) * 2 * Math.PI;
    const pt: PointerSample = {
      x: cx + R * Math.cos(theta),
      y: cy + R * Math.sin(theta),
      pressure: 0.5,
      tiltX: 0,
      tiltY: 0,
      timestampMs: i * 16.67,
    };
    const { samples } = StrokeEngine.emitSpacedSamples(state, null, pt, 2.0, true);
    allDabs.push(...samples);
  }
  const flush = StrokeEngine.flushLookaheadRemaining(state, 2.0);
  allDabs.push(...flush.samples);

  assert.ok(allDabs.length >= 200, `Circle must emit continuous dabs (got ${allDabs.length})`);

  let maxErr = 0;
  for (const dab of allDabs) {
    const r = Math.hypot(dab.x - cx, dab.y - cy);
    const err = Math.abs(r - R);
    if (err > maxErr) maxErr = err;
  }

  assert.ok(
    maxErr < 0.5,
    `1-knot lookahead spline must keep circle deformation error under 0.5px (got ${maxErr.toFixed(4)}px)`
  );
});













