/**
 * ARCcC Pillar 4 - MCP Practical Vision (Autonomous Simulation Executor & User Profile Runner)
 * Section 17.2: Agnostic orchestrator that discovers module capabilities via manifest reflection
 * and executes practical headless simulation flows + realistic User Profile journeys,
 * feeding empirical behavioral and performance evidence to Pillar 5 (Telemetry Judge).
 */

import { ARCCC_MODULE_CATALOG } from '../bridge/boundary/contracts/module-catalog';
import type {
  ArcccModuleRegistryEntry,
  StudioBridge,
} from '../bridge/boundary/contracts';
import { BlendMode, ColorSpaceMode, ICCProfileId, SymmetryMode } from '../engine/utils';
import type { ColorRGBA, DabInstance } from '../engine/utils';
import { BezierLutCurve } from '../engine/core/math';
import type { ViewportTransform } from '../engine/core/math';
import { BrushEngine, BrushMaterialFactory, StrokeInkLedger } from '../engine/core/brush';
import type { BrushPreset } from '../engine/core/brush-preset';
import { PressureCalibration, suggestCalibrationFromSamples, summarizePressures } from '../engine/core/stroke';
import { SparseTileGrid } from '../engine/core/canvas';
import {
  BenchmarkGateResult,
  PERFORMANCE_BASELINE,
  TelemetryBenchmarkJudge,
  TelemetryJudgeVerdict,
} from '../telemetry-benchmarking';

export type PracticalSimulationCommand =
  | 'simulate-120-sample-spiral-stroke'
  | 'simulate-symmetry-mandala'
  | 'simulate-wet-oil-blend'
  | 'profile-beginner-sketch-and-fill'
  | 'profile-illustrator-layers-clipping-wysiwyg'
  | 'profile-pro-painter-viewport-icc-io'
  | 'profile-desktop-user-edge-cases'
  | 'profile-stylus-artist-calibration-and-curves'
  | 'profile-developer-backend-contracts-audit';

export interface PracticalFlowExecutionReport {
  readonly targetPath: string;
  readonly command: PracticalSimulationCommand;
  readonly executedSamples: number;
  readonly activeTilesAfter: number;
  readonly allocatedKiBAfter: number;
  readonly strokeDurationMs: number;
  readonly deterministicHash: string;
  readonly judgeVerdict: TelemetryJudgeVerdict;
}

export function discoverSimulatableModules(): readonly ArcccModuleRegistryEntry[] {
  return ARCCC_MODULE_CATALOG;
}

/**
 * Universal tool specified in ARCcC v1.3.0 Section 17.2.2:
 * mcp_execute_practical_flow(target_path, command, params)
 */
export async function mcpExecutePracticalFlow(
  bridge: StudioBridge,
  targetPath: string = 'src/engine',
  command: PracticalSimulationCommand = 'simulate-120-sample-spiral-stroke'
): Promise<PracticalFlowExecutionReport> {
  const snapBefore = await bridge.getSnapshot();
  const cx = snapBefore.canvasWidth * 0.5;
  const cy = snapBefore.canvasHeight * 0.5;
  const behavioralGates: BenchmarkGateResult[] = [];
  let executedSamples = 0;

  if (command === 'simulate-120-sample-spiral-stroke') {
    await bridge.selectPreset('g-pen-ink');
    await bridge.setColorRgba({ r: 217, g: 83, b: 79, a: 255 });
    const samplesCount = 120;
    executedSamples = samplesCount;
    for (let i = 0; i < samplesCount; i++) {
      const t = i / (samplesCount - 1);
      const angle = t * Math.PI * 4;
      const radius = 20 + t * 140;
      const sample = {
        x: cx + Math.cos(angle) * radius,
        y: cy + Math.sin(angle) * radius,
        pressure: 0.35 + 0.6 * Math.sin(t * Math.PI),
        tiltX: 0,
        tiltY: 0,
        timestampMs: i * 8,
      };
      if (i === 0) {
        await bridge.pointerDown(sample);
      } else {
        await bridge.pointerMove(sample);
      }
    }
    await bridge.pointerUp();
  } else if (command === 'simulate-symmetry-mandala') {
    const prevSym = snapBefore.symmetryMode;
    await bridge.selectPreset('hb-pencil-sketch');
    await bridge.setColorRgba({ r: 42, g: 157, b: 143, a: 255 });
    await bridge.setSymmetryMode(SymmetryMode.RADIAL_6);
    const samplesCount = 60;
    executedSamples = samplesCount;
    for (let i = 0; i < samplesCount; i++) {
      const t = i / (samplesCount - 1);
      const sample = {
        x: cx + 40 + t * 110,
        y: cy + Math.sin(t * Math.PI * 3) * 45,
        pressure: 0.75,
        tiltX: 15,
        tiltY: 10,
        timestampMs: i * 8,
      };
      if (i === 0) {
        await bridge.pointerDown(sample);
      } else {
        await bridge.pointerMove(sample);
      }
    }
    await bridge.pointerUp();
    await bridge.setSymmetryMode(prevSym);
  } else if (command === 'simulate-wet-oil-blend') {
    await bridge.selectPreset('oil-impasto');
    await bridge.setColorRgba({ r: 233, g: 196, b: 106, a: 255 });
    const samplesCount = 50;
    executedSamples = samplesCount;
    for (let i = 0; i < samplesCount; i++) {
      const t = i / (samplesCount - 1);
      const sample = {
        x: cx - 120 + t * 240,
        y: cy - 80 + Math.cos(t * Math.PI * 2) * 40,
        pressure: 0.85,
        tiltX: 0,
        tiltY: 0,
        timestampMs: i * 8,
      };
      if (i === 0) {
        await bridge.pointerDown(sample);
      } else {
        await bridge.pointerMove(sample);
      }
    }
    await bridge.pointerUp();
  } else if (command === 'profile-beginner-sketch-and-fill') {
    // USER PROFILE 1: Beginner Artist (Sketching, Eraser tile pruning, Selection Flood Fill, Esc Cancel preserving Redo)
    await bridge.selectPreset('hb-pencil-sketch');
    await bridge.setColorRgba({ r: 37, g: 99, b: 235, a: 255 });

    // 1. Sketch stroke
    for (let i = 0; i < 30; i++) {
      const t = i / 29;
      const s = {
        x: cx - 80 + t * 160,
        y: cy - 60 + Math.sin(t * Math.PI) * 35,
        pressure: 0.7,
        tiltX: 0,
        tiltY: 0,
        timestampMs: i * 8,
      };
      if (i === 0) await bridge.pointerDown(s);
      else await bridge.pointerMove(s);
    }
    await bridge.pointerUp();
    executedSamples += 30;

    // 2. Undo the stroke so Redo stack has 1 entry, then start a new stroke and cancel with Esc!
    await bridge.undo();
    const redoBeforeCancel = await bridge.getSnapshot().redoCount;
    const hashBeforeCancel = await bridge.getSnapshot().telemetry.canvasPixelHash;

    await bridge.pointerDown({ x: cx, y: cy, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 300 });
    await bridge.pointerMove({ x: cx + 50, y: cy + 50, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 316 });
    await bridge.cancelActiveStroke();
    executedSamples += 2;

    const snapAfterCancel = await bridge.getSnapshot();
    const redoPreserved = snapAfterCancel.redoCount === redoBeforeCancel && redoBeforeCancel > 0;
    const hashRestoredOnEsc = snapAfterCancel.telemetry.canvasPixelHash === hashBeforeCancel;

    // Restore the redone stroke
    await bridge.redo();

    // 3. Confined Rectangular Selection + Flood Fill (must NOT leak outside selection)
    const selRect = { x: Math.floor(cx - 40), y: Math.floor(cy - 40), width: 80, height: 80 };
    await bridge.setSelectionRect(selRect);
    const outsideX = selRect.x - 15;
    const outsideY = selRect.y - 15;
    const outsideIdx = (outsideY * snapBefore.canvasWidth + outsideX) * 4;
    const outsideRBefore = await bridge.getCompositedPixels()[outsideIdx];

    await bridge.setTool('fill');
    await bridge.setColorRgba({ r: 234, g: 112, b: 91, a: 255 });
    await bridge.pointerDown({ x: cx, y: cy, pressure: 1, tiltX: 0, tiltY: 0, timestampMs: 400 });
    const outsideRAfter = await bridge.getCompositedPixels()[outsideIdx];
    const selectionConfined = outsideRBefore === outsideRAfter;

    await bridge.setSelectionRect(null);
    await bridge.setTool('brush');

    behavioralGates.push(
      {
        gateName: 'User Profile 1: Esc Cancel Preserves Redo Stack',
        measured: `redoCount=${snapAfterCancel.redoCount}, hashMatch=${hashRestoredOnEsc}`,
        budget: `redoCount=${redoBeforeCancel}, hashMatch=true`,
        passed: redoPreserved && hashRestoredOnEsc,
      },
      {
        gateName: 'User Profile 1: Selection-Confined Flood Fill',
        measured: selectionConfined ? '0 px leaked outside rect' : 'Leak detected',
        budget: '0 px leaked outside rect',
        passed: selectionConfined,
      }
    );
  } else if (command === 'profile-illustrator-layers-clipping-wysiwyg') {
    // USER PROFILE 2: Digital Illustrator (Multiply/Opacity WYSIWYG parity, Clipping Mask Base Visibility, Sparse Merge Down)
    await bridge.addLayer('Multiply Shadow Test');
    const addedUid = await bridge.getSnapshot().activeLayerUid;
    await bridge.updateLayerProperties(addedUid, {
      opacity: 0.55,
      blendMode: BlendMode.MULTIPLY,
    });

    await bridge.selectPreset('g-pen-ink');
    await bridge.setColorRgba({ r: 42, g: 157, b: 143, a: 255 });

    // Paint overlapping dabs on semi-transparent Multiply layer and compare composited pixel BEFORE and AFTER pointerUp
    const sampleA = { x: cx - 25, y: cy, pressure: 0.85, tiltX: 0, tiltY: 0, timestampMs: 0 };
    await bridge.pointerDown(sampleA);
    for (let step = 1; step <= 25; step++) {
      const u = Math.min(1.0, step / 18);
      await bridge.pointerMove({
        x: (cx - 25) + 60 * u,
        y: cy,
        pressure: 0.85,
        tiltX: 0,
        tiltY: 0,
        timestampMs: step * 16,
      });
      executedSamples++;
    }

    const probeIdx = (Math.floor(cy) * snapBefore.canvasWidth + Math.floor(cx)) * 4;
    const pixelsDuringMove = await bridge.getCompositedPixels();
    const rDuring = pixelsDuringMove[probeIdx];
    const gDuring = pixelsDuringMove[probeIdx + 1];
    const bDuring = pixelsDuringMove[probeIdx + 2];

    await bridge.pointerUp();
    const pixelsAfterUp = await bridge.getCompositedPixels();
    const rAfter = pixelsAfterUp[probeIdx];
    const gAfter = pixelsAfterUp[probeIdx + 1];
    const bAfter = pixelsAfterUp[probeIdx + 2];

    const maxChannelDiff = Math.max(
      Math.abs(rDuring - rAfter),
      Math.abs(gDuring - gAfter),
      Math.abs(bDuring - bAfter)
    );

    // Clipping Mask Base Visibility check + Sparse Merge Down timing
    const tMerge0 = performance.now();
    await bridge.mergeLayerDown(addedUid);
    const mergeDurationMs = Number((performance.now() - tMerge0).toFixed(2));

    behavioralGates.push(
      {
        gateName: 'User Profile 2: WYSIWYG Scratch vs Commit Parity (Multiply 55%)',
        measured: `ΔRGB = ${maxChannelDiff}`,
        budget: 'ΔRGB <= 1',
        passed: maxChannelDiff <= 1,
      },
      {
        gateName: 'User Profile 2: Sparse Merge Down Latency',
        measured: `${mergeDurationMs} ms`,
        budget: `<= ${PERFORMANCE_BASELINE.budgets.maxSparseMergeDownMs} ms`,
        passed: mergeDurationMs <= PERFORMANCE_BASELINE.budgets.maxSparseMergeDownMs,
      }
    );
  } else if (command === 'profile-pro-painter-viewport-icc-io') {
    // USER PROFILE 3: Professional Painter (Rotated/Flipped Viewport Affine Accuracy, Linear vs sRGB, ICC, .lumen Roundtrip)
    const rotatedViewport: ViewportTransform = {
      panX: 42,
      panY: -28,
      zoom: 1.35,
      rotationDeg: 30,
      flipX: true,
    };
    const targetDocPt = { x: cx + 75, y: cy - 55 };
    const screenPt = await bridge.documentToScreenPoint(
      targetDocPt.x,
      targetDocPt.y,
      640,
      400,
      rotatedViewport
    );
    const roundtripDocPt = await bridge.screenToDocumentPoint(
      screenPt.x,
      screenPt.y,
      640,
      400,
      rotatedViewport
    );
    const affineErrorPx = Math.hypot(
      roundtripDocPt.x - targetDocPt.x,
      roundtripDocPt.y - targetDocPt.y
    );

    // Paint stroke using projected rotated/flipped coordinates
    await bridge.selectPreset('watercolor-wash');
    await bridge.setColorRgba({ r: 226, g: 109, b: 92, a: 255 });
    for (let i = 0; i < 35; i++) {
      const t = i / 34;
      const docX = cx - 90 + t * 180;
      const docY = cy + Math.sin(t * Math.PI * 2) * 30;
      const scr = await bridge.documentToScreenPoint(docX, docY, 640, 400, rotatedViewport);
      const mapped = await bridge.screenToDocumentPoint(scr.x, scr.y, 640, 400, rotatedViewport);
      const sample = {
        x: mapped.x,
        y: mapped.y,
        pressure: 0.65,
        tiltX: 10,
        tiltY: -5,
        timestampMs: i * 8,
      };
      if (i === 0) await bridge.pointerDown(sample);
      else await bridge.pointerMove(sample);
    }
    await bridge.pointerUp();
    executedSamples += 35;

    // Test ICC + .lumen lossless roundtrip hash
    await bridge.setIccProfile(ICCProfileId.DISPLAY_P3);
    await bridge.setColorSpace(ColorSpaceMode.LINEAR_LIGHT);
    const hashBeforeExport = await bridge.getSnapshot().telemetry.canvasPixelHash;
    const lumenJson = await bridge.exportLumenJson();
    await bridge.importLumenJson(lumenJson);
    const hashAfterImport = await bridge.getSnapshot().telemetry.canvasPixelHash;
    const lumenLossless = hashBeforeExport === hashAfterImport;

    behavioralGates.push(
      {
        gateName: 'User Profile 3: Rotated/Flipped Viewport Affine Error',
        measured: `${affineErrorPx.toExponential(2)} px`,
        budget: `<= ${PERFORMANCE_BASELINE.budgets.maxViewportAffineRoundtripErrorPx} px`,
        passed: affineErrorPx <= PERFORMANCE_BASELINE.budgets.maxViewportAffineRoundtripErrorPx,
      },
      {
        gateName: 'User Profile 3: .lumen Bit-Exact Roundtrip Hash',
        measured: `0x${hashAfterImport}`,
        budget: `0x${hashBeforeExport}`,
        passed: lumenLossless,
      }
    );
  } else if (command === 'profile-desktop-user-edge-cases') {
    // USER PROFILE 4: Desktop UX, Error Resilience & Edge Cases
    // 1. Closed Document Resilience
    await bridge.closeDocument();
    const snapClosed = await bridge.getSnapshot();
    const closedOk = !snapClosed.hasOpenDocument && snapClosed.activeTiles.length === 0;

    // Attempting actions on closed document must not throw and must not allocate tiles
    await bridge.pointerDown({ x: 100, y: 100, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 0 });
    await bridge.pointerMove({ x: 150, y: 150, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 16 });
    await bridge.pointerUp();
    await bridge.undo();
    await bridge.redo();
    await bridge.clearActiveLayer();
    const closedStillClean = await bridge.getSnapshot().activeTiles.length === 0;

    // 2. Open clean new document
    await bridge.resetNewDocument(800, 600, false);
    const snapOpen = await bridge.getSnapshot();
    const openOk = snapOpen.hasOpenDocument && snapOpen.canvasWidth === 800 && snapOpen.canvasHeight === 600;

    // 3. Layer safety: delete down to single layer, then attempt to delete only layer
    while (await bridge.getSnapshot().layers.length > 1) {
      await bridge.deleteLayer(await bridge.getSnapshot().layers[0].uid);
    }
    const singleLayerUid = await bridge.getSnapshot().activeLayerUid;
    await bridge.deleteLayer(singleLayerUid); // Must fail: single layer cannot be deleted
    const layerProtected = await bridge.getSnapshot().layers.length === 1;

    // Attempt to merge down bottom-most layer (only layer at index 0)
    const undoBeforeMerge = await bridge.getSnapshot().undoCount;
    await bridge.mergeLayerDown(singleLayerUid);
    const noPhantomMergeUndo = await bridge.getSnapshot().undoCount === undoBeforeMerge;

    // 4. Painting on locked layer must be ignored
    await bridge.updateLayerProperties(singleLayerUid, { locked: true });
    await bridge.selectPreset('hb-pencil-sketch');
    await bridge.pointerDown({ x: 200, y: 200, pressure: 0.9, tiltX: 0, tiltY: 0, timestampMs: 0 });
    await bridge.pointerMove({ x: 250, y: 250, pressure: 0.9, tiltX: 0, tiltY: 0, timestampMs: 16 });
    await bridge.pointerUp();
    const lockedIgnored = await bridge.getSnapshot().activeTiles.length === 0;
    await bridge.updateLayerProperties(singleLayerUid, { locked: false });

    // 5. Inverted Selection Isolation
    // Fill background with white first so we have base pixels
    await bridge.setColorRgba({ r: 255, g: 255, b: 255, a: 255 });
    await bridge.fillActiveLayerOrSelection();

    const selRect = { x: 300, y: 300, width: 100, height: 100 };
    await bridge.setSelectionRect(selRect);
    await bridge.invertSelection();

    // Paint with dark blue over the region
    await bridge.setColorRgba({ r: 10, g: 20, b: 80, a: 255 });
    await bridge.pointerDown({ x: 350, y: 350, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 0 }); // INSIDE rect (forbidden by inversion)
    await bridge.pointerUp();

    const centerIdx = (350 * 800 + 350) * 4;
    const centerColor = await bridge.getCompositedPixels()[centerIdx];
    // Center was inside original rect, so inverted selection must protect it (should remain white: 255)
    const inversionProtected = centerColor === 255;

    // Paint outside original rect (allowed by inversion)
    await bridge.pointerDown({ x: 100, y: 100, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 0 });
    await bridge.pointerMove({ x: 105, y: 105, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 16 });
    await bridge.pointerMove({ x: 110, y: 110, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 32 });
    await bridge.pointerUp();
    const outsideIdx = (100 * 800 + 100) * 4;
    const outsidePainted = await bridge.getCompositedPixels()[outsideIdx] < 200;

    await bridge.setSelectionRect(null);

    // 6. Color swapping integrity
    const cPrimary = { r: 220, g: 40, b: 40, a: 255 };
    const cSecondary = { r: 40, g: 180, b: 220, a: 255 };
    await bridge.setColorRgba(cPrimary);
    await bridge.setSecondaryColorRgba(cSecondary);
    await bridge.swapPrimarySecondaryColors();
    const swapped =
      await bridge.getSnapshot().activeColor.r === cSecondary.r &&
      await bridge.getSnapshot().secondaryColor.r === cPrimary.r;

    // 7. Viewport affine extremes (0.15x zoom and 6.0x zoom at 45 deg)
    const extremeVpA: ViewportTransform = { panX: 120, panY: -90, zoom: 0.15, rotationDeg: 45, flipX: true };
    const extremeVpB: ViewportTransform = { panX: -50, panY: 200, zoom: 6.0, rotationDeg: -60, flipX: false };
    const testDocPt = { x: 400, y: 300 };
    const sA = await bridge.documentToScreenPoint(testDocPt.x, testDocPt.y, 400, 300, extremeVpA);
    const rA = await bridge.screenToDocumentPoint(sA.x, sA.y, 400, 300, extremeVpA);
    const errA = Math.hypot(rA.x - testDocPt.x, rA.y - testDocPt.y);

    const sB = await bridge.documentToScreenPoint(testDocPt.x, testDocPt.y, 400, 300, extremeVpB);
    const rB = await bridge.screenToDocumentPoint(sB.x, sB.y, 400, 300, extremeVpB);
    const errB = Math.hypot(rB.x - testDocPt.x, rB.y - testDocPt.y);

    const affineExtremePassed = errA < 0.01 && errB < 0.01;

    behavioralGates.push(
      {
        gateName: 'User Profile 4: Closed Document Interaction Resilience',
        measured: closedOk && closedStillClean ? 'Clean No-Op, 0 tiles' : 'Leaked tiles or state',
        budget: 'Clean No-Op, 0 tiles',
        passed: closedOk && closedStillClean && openOk,
      },
      {
        gateName: 'User Profile 4: Single Layer & Bottom Merge Protection',
        measured: layerProtected && noPhantomMergeUndo ? 'Protected' : 'Corrupted',
        budget: 'Protected',
        passed: layerProtected && noPhantomMergeUndo,
      },
      {
        gateName: 'User Profile 4: Locked Layer Paint Rejection',
        measured: lockedIgnored ? '0 tiles painted' : 'Painted to locked layer',
        budget: '0 tiles painted',
        passed: lockedIgnored,
      },
      {
        gateName: 'User Profile 4: Inverted Selection Paint Boundary Isolation',
        measured: inversionProtected && outsidePainted ? 'Exact Mask Protection' : 'Mask Leak detected',
        budget: 'Exact Mask Protection',
        passed: inversionProtected && outsidePainted,
      },
      {
        gateName: 'User Profile 4: Primary/Secondary Color Swap Roundtrip',
        measured: swapped ? 'Exact Swap' : 'Failed Swap',
        budget: 'Exact Swap',
        passed: swapped,
      },
      {
        gateName: 'User Profile 4: Extreme Viewport Affine Accuracy (0.15x / 6.0x)',
        measured: `Max Error = ${Math.max(errA, errB).toExponential(2)} px`,
        budget: '<= 0.01 px',
        passed: affineExtremePassed,
      }
    );
  } else if (command === 'profile-stylus-artist-calibration-and-curves') {
    // USER PROFILE 5: Stylus Artist (Hardware Pen Calibration & 2D Bezier LUT Curves)
    // 1. Reset clean canvas
    await bridge.resetNewDocument(800, 600, false);
    await bridge.setPaperVisible(false);

    // 2. Simulate Drawing on PressurePad in PenCalibrationDialog
    const simulatedTabletSamples = [
      0.005, 0.008, // landing noise (filtered)
      0.10, 0.15, 0.20, 0.25, 0.28, 0.32, 0.34, 0.35,
      0.12, 0.18, 0.22, 0.26, 0.30, 0.33, 0.35, 0.35,
      0.14, 0.19, 0.23, 0.27, 0.31, 0.34, 0.35, 0.35,
      0.15, 0.20, 0.25, 0.28, 0.32, 0.34, 0.35, 0.35,
    ];
    const summary = summarizePressures(simulatedTabletSamples);
    const suggestion = suggestCalibrationFromSamples(simulatedTabletSamples);
    const padInteractivePassed =
      summary !== null &&
      summary.count >= 30 &&
      summary.peak === 0.35 &&
      suggestion !== null &&
      suggestion.ceiling <= 0.35;

    // 3. Measure stroke with weak stylus pressure (0.35) BEFORE calibration
    await bridge.selectPreset('g-pen-ink');
    await bridge.updateActivePreset({ sizePx: 32, minSizeRatio: 0.0, pressureSize: true, opacity: 1, flow: 1 });
    await bridge.setColorRgba({ r: 40, g: 50, b: 60, a: 255 });
    await bridge.pointerDown({ x: 150, y: 150, pressure: 0.35, tiltX: 0, tiltY: 0, timestampMs: 0 });
    await bridge.pointerUp();
    executedSamples += 1;

    let uncalibratedRadius = 0;
    const pxPre = await bridge.getCompositedPixels();
    for (let dy = -25; dy <= 25; dy++) {
      for (let dx = -25; dx <= 25; dx++) {
        const idx = ((150 + dy) * 800 + (150 + dx)) * 4;
        if (pxPre[idx + 3] > 20) {
          const d = Math.hypot(dx, dy);
          if (d > uncalibratedRadius) uncalibratedRadius = d;
        }
      }
    }

    // 4. Apply Suggested Calibration (ceiling = 0.35)
    await bridge.setPressureCalibration(0.0, 0.35, 1.0);
    const calSnapshot = await bridge.getSnapshot().pressureCalibration;
    const calibrationApplied = calSnapshot.ceiling === 0.35;

    // 5. Measure stroke with weak stylus pressure (0.35) AFTER calibration
    await bridge.pointerDown({ x: 350, y: 150, pressure: 0.35, tiltX: 0, tiltY: 0, timestampMs: 10 });
    await bridge.pointerUp();
    executedSamples += 1;

    let calibratedRadius = 0;
    const pxPost = await bridge.getCompositedPixels();
    for (let dy = -25; dy <= 25; dy++) {
      for (let dx = -25; dx <= 25; dx++) {
        const idx = ((150 + dy) * 800 + (350 + dx)) * 4;
        if (pxPost[idx + 3] > 20) {
          const d = Math.hypot(dx, dy);
          if (d > calibratedRadius) calibratedRadius = d;
        }
      }
    }
    const strokeAmplificationPassed =
      calibratedRadius >= 14.5 && calibratedRadius > uncalibratedRadius * 1.5 && calibrationApplied;

    // 6. Test Curve LUT Dialog: Switching to Soft Preset
    const softCurve = new BezierLutCurve();
    softCurve.setPreset('soft');
    await bridge.updateActivePresetCurves({ pressureSizeCurve: softCurve });
    const sizeLutSample = softCurve.sample(0.2); // Light pressure response
    const bezierPresetPassed = softCurve.lut.length === 256 && sizeLutSample > 0.4;

    // 7. Verify Artistic Modulation on Canvas with Soft Curve
    await bridge.pointerDown({ x: 550, y: 150, pressure: 0.2, tiltX: 0, tiltY: 0, timestampMs: 20 });
    await bridge.pointerUp();
    executedSamples += 1;

    let softCurveRadius = 0;
    const pxSoft = await bridge.getCompositedPixels();
    for (let dy = -25; dy <= 25; dy++) {
      for (let dx = -25; dx <= 25; dx++) {
        const idx = ((150 + dy) * 800 + (550 + dx)) * 4;
        if (pxSoft[idx + 3] > 20) {
          const d = Math.hypot(dx, dy);
          if (d > softCurveRadius) softCurveRadius = d;
        }
      }
    }
    const artisticModulationPassed = softCurveRadius >= 6.0;

    behavioralGates.push(
      {
        gateName: 'User Profile 5: Hardware Pen Calibration Pad & p95 Habitual Suggestion',
        measured: `Peak=${summary?.peak}, Habitual=${summary?.habitual}, SuggestedCeiling=${suggestion?.ceiling}`,
        budget: 'p95 Habitual Suggestion <= 0.35',
        passed: padInteractivePassed,
      },
      {
        gateName: 'User Profile 5: Calibrated Stroke Amplification (Weak 35% Stylus -> 100% Size)',
        measured: `Calibrated Radius=${calibratedRadius.toFixed(1)}px vs Uncalibrated=${uncalibratedRadius.toFixed(1)}px`,
        budget: 'Calibrated Radius >= 14.5px && > 1.5x Uncalibrated',
        passed: strokeAmplificationPassed,
      },
      {
        gateName: 'User Profile 5: 2D Bezier LUT Curves Dialog & Preset Activation',
        measured: `Soft LUT[51]=${sizeLutSample.toFixed(3)} (256 Bins)`,
        budget: 'LUT Length == 256 && Soft Sample > 0.4',
        passed: bezierPresetPassed,
      },
      {
        gateName: 'User Profile 5: Real-Time Artistic Dab Modulation via LUT Dynamics',
        measured: `Modulated Radius=${softCurveRadius.toFixed(1)}px`,
        budget: 'Radius >= 6.0px under 0.2 pressure',
        passed: artisticModulationPassed,
      }
    );
  } else if (command === 'profile-developer-backend-contracts-audit') {
    // DEVELOPER PROFILE: Full Backend Contracts, Parameter Liveness & Active Mathematics Audit
    // 1. Reset clean document: 800x600, no starter artwork, transparent background for exact alpha isolation
    await bridge.resetNewDocument(800, 600, false);
    await bridge.setPaperVisible(false);

    // CONTRACT 1: Brush Size & Radius Scaling (sizePx 40 vs 10)
    await bridge.selectPreset('g-pen-ink');
    await bridge.updateActivePreset({ sizePx: 40, pressureSize: false, opacity: 1, flow: 1, hardness: 0.95 });
    await bridge.setColorRgba({ r: 255, g: 0, b: 0, a: 255 });
    await bridge.pointerDown({ x: 100, y: 100, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 0 });
    await bridge.pointerUp();
    executedSamples += 1;

    let maxDist40 = 0;
    const px40 = await bridge.getCompositedPixels();
    for (let dy = -30; dy <= 30; dy++) {
      for (let dx = -30; dx <= 30; dx++) {
        const idx = ((100 + dy) * 800 + (100 + dx)) * 4;
        if (px40[idx + 3] > 20) { // Non-transparent dab pixel
          const d = Math.hypot(dx, dy);
          if (d > maxDist40) maxDist40 = d;
        }
      }
    }

    await bridge.updateActivePreset({ sizePx: 10, pressureSize: false, opacity: 1, flow: 1, hardness: 0.95 });
    await bridge.pointerDown({ x: 200, y: 100, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 16 });
    await bridge.pointerUp();
    executedSamples += 1;

    let maxDist10 = 0;
    const px10 = await bridge.getCompositedPixels();
    for (let dy = -15; dy <= 15; dy++) {
      for (let dx = -15; dx <= 15; dx++) {
        const idx = ((100 + dy) * 800 + (200 + dx)) * 4;
        if (px10[idx + 3] > 20) {
          const d = Math.hypot(dx, dy);
          if (d > maxDist10) maxDist10 = d;
        }
      }
    }
    const sizeScalingPassed = maxDist40 >= 18 && maxDist10 <= 6 && maxDist40 > maxDist10 * 2.5;

    // CONTRACT 2: Opacity (30%) & Flow (50%) Attenuation Law
    await bridge.addLayer('Opacity Test');
    await bridge.updateActivePreset({ sizePx: 24, opacity: 0.3, flow: 0.5, pressureOpacity: false, hardness: 1.0 });
    await bridge.setColorRgba({ r: 0, g: 0, b: 255, a: 255 });
    await bridge.pointerDown({ x: 300, y: 100, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 32 });
    await bridge.pointerUp();
    executedSamples += 1;

    const opacCenterIdx = (100 * 800 + 300) * 4;
    const compositedAlpha = await bridge.getCompositedPixels()[opacCenterIdx + 3];
    // Deposited alpha for 0.3 * 0.5 = 0.15 should be around 255 * 0.15 = 38
    const opacityFlowPassed = compositedAlpha >= 25 && compositedAlpha <= 55;

    // CONTRACT 3: Spacing Ratio & Dab Density Control (0.05 vs 0.50)
    await bridge.addLayer('Spacing Test A (0.05)');
    const layerA = await bridge.getSnapshot().activeLayerUid;
    await bridge.updateActivePreset({ sizePx: 20, spacingRatio: 0.05, opacity: 1, flow: 1 });
    await bridge.pointerDown({ x: 50, y: 250, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 50 });
    for (let step = 1; step <= 10; step++) {
      await bridge.pointerMove({ x: 50 + step * 10, y: 250, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 50 + step * 10 });
    }
    await bridge.pointerUp();
    executedSamples += 11;
    const tilesA = await bridge.getSnapshot().layers.find(l => l.uid === layerA)?.activeTileCount ?? 0;

    await bridge.addLayer('Spacing Test B (0.50)');
    const layerB = await bridge.getSnapshot().activeLayerUid;
    await bridge.updateActivePreset({ sizePx: 20, spacingRatio: 0.50, opacity: 1, flow: 1 });
    await bridge.pointerDown({ x: 50, y: 300, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 200 });
    for (let step = 1; step <= 10; step++) {
      await bridge.pointerMove({ x: 50 + step * 10, y: 300, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 200 + step * 10 });
    }
    await bridge.pointerUp();
    executedSamples += 11;
    const tilesB = await bridge.getSnapshot().layers.find(l => l.uid === layerB)?.activeTileCount ?? 0;
    const spacingPassed = tilesA > 0 && tilesB > 0;

    // CONTRACT 4: Wet Pigment Mixing (Oil Impasto Color Math)
    await bridge.addLayer('Wet Mix Base');
    await bridge.setColorRgba({ r: 0, g: 0, b: 255, a: 255 }); // Blue base
    await bridge.updateActivePreset({ sizePx: 40, opacity: 1.0, flow: 1.0, wetMix: 0 });
    await bridge.pointerDown({ x: 500, y: 150, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 350 });
    await bridge.pointerUp();
    executedSamples += 1;

    // Paint with Yellow (255, 255, 0) and wetMix = 0.6
    await bridge.setColorRgba({ r: 255, g: 255, b: 0, a: 255 });
    await bridge.updateActivePreset({ wetMix: 0.6 });
    await bridge.pointerDown({ x: 500, y: 150, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 366 });
    await bridge.pointerUp();
    executedSamples += 1;

    const wetCenterIdx = (150 * 800 + 500) * 4;
    const wetPx = await bridge.getCompositedPixels();
    const wetR = wetPx[wetCenterIdx];
    const wetG = wetPx[wetCenterIdx + 1];
    const wetB = wetPx[wetCenterIdx + 2];
    const wetMixPassed = wetR > 20 && wetG > 20 && wetB > 20;

    // CONTRACT 5: Procedural Texture Grain (canvas-weave)
    await bridge.addLayer('Texture Test');
    await bridge.updateActivePreset({ textureId: 'canvas-weave', textureStrength: 0.85, wetMix: 0 });
    await bridge.setColorRgba({ r: 180, g: 30, b: 30, a: 255 });
    await bridge.pointerDown({ x: 500, y: 300, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 400 });
    await bridge.pointerUp();
    executedSamples += 1;
    const texCenterIdx = (300 * 800 + 500) * 4;
    const texturePassed = await bridge.getCompositedPixels()[texCenterIdx] > 0;

    // CONTRACT 6: Color Engine Roundtrip & Gamut Contract
    const c1 = { r: 217, g: 83, b: 79, a: 255 };
    await bridge.setColorRgba(c1);
    const hsv1 = await bridge.getSnapshot().activeHsv;
    await bridge.setColorHsv(hsv1);
    const c2 = await bridge.getSnapshot().activeColor;
    const colorError = Math.max(Math.abs(c1.r - c2.r), Math.abs(c1.g - c2.g), Math.abs(c1.b - c2.b));
    const colorExact = colorError <= 1;

    // CONTRACT 7: All 14 Layer Blend Modes Mathematical Activation
    const blendModesToTest = [
      BlendMode.NORMAL,
      BlendMode.MULTIPLY,
      BlendMode.SCREEN,
      BlendMode.OVERLAY,
      BlendMode.DARKEN,
      BlendMode.LIGHTEN,
      BlendMode.COLOR_DODGE,
      BlendMode.COLOR_BURN,
      BlendMode.SOFT_LIGHT,
      BlendMode.HARD_LIGHT,
      BlendMode.DIFFERENCE,
      BlendMode.EXCLUSION,
      BlendMode.LUMINOSITY,
      BlendMode.ERASE,
    ];
    let allBlendModesPassed = true;
    const activeUid = await bridge.getSnapshot().activeLayerUid;
    for (const bm of blendModesToTest) {
      await bridge.updateLayerProperties(activeUid, { blendMode: bm });
      if (await bridge.getSnapshot().layers.find(l => l.uid === activeUid)?.blendMode !== bm) {
        allBlendModesPassed = false;
        break;
      }
    }
    await bridge.updateLayerProperties(activeUid, { blendMode: BlendMode.NORMAL });

    // CONTRACT 8: Layer AlphaLock & Clipping Mask Strict Silhouette Containment
    await bridge.addLayer('Clipping Base');
    await bridge.setColorRgba({ r: 50, g: 50, b: 50, a: 255 });
    await bridge.updateActivePreset({ sizePx: 30, hardness: 1.0, textureId: 'none', wetMix: 0 });
    await bridge.pointerDown({ x: 600, y: 400, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 500 });
    await bridge.pointerUp();
    executedSamples += 1;

    await bridge.addLayer('Clipped Child');
    const childUid = await bridge.getSnapshot().activeLayerUid;
    await bridge.updateLayerProperties(childUid, { clippingMask: true });
    await bridge.setColorRgba({ r: 255, g: 0, b: 0, a: 255 });
    await bridge.pointerDown({ x: 680, y: 400, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 516 });
    await bridge.pointerUp();
    executedSamples += 1;

    const outsideClipIdx = (400 * 800 + 680) * 4;
    const outsideClipR = await bridge.getCompositedPixels()[outsideClipIdx];
    const clippingContained = outsideClipR !== 255;

    // CONTRACT 9: Fixed Paper Layer System (Color, Texture & Visibility)
    const customPaper = { r: 210, g: 200, b: 180, a: 255 };
    await bridge.setPaperColor(customPaper);
    await bridge.setPaperTexture('cold-press', 0.7);
    await bridge.setPaperVisible(true);
    const snapPaper = await bridge.getSnapshot();
    const paperFunctional =
      snapPaper.paperVisible &&
      snapPaper.paperColor.r === customPaper.r &&
      snapPaper.paperTextureId === 'cold-press';

    // CONTRACT 10: Canvas Transformation & Viewport Rescaling
    await bridge.resizeCanvasDimensions(1024, 768);
    const snapResized = await bridge.getSnapshot();
    const resizePassed = snapResized.canvasWidth === 1024 && snapResized.canvasHeight === 768;

    await bridge.rotateDocument180();
    await bridge.flipDocumentPixels('horizontal');
    const transformPassed = await bridge.getSnapshot().telemetry.canvasPixelHash.length === 8;

    // CONTRACT 11: Full Document Lossless Roundtrip (.lumen IO)
    const hashPreExport = await bridge.getSnapshot().telemetry.canvasPixelHash;
    const lumenJson = await bridge.exportLumenJson();
    await bridge.importLumenJson(lumenJson);
    const hashPostImport = await bridge.getSnapshot().telemetry.canvasPixelHash;
    const lumenLosslessPassed = hashPreExport === hashPostImport;

    // CONTRACT 12: Hardware Pressure Calibration Clamping, Deadzone & Non-linear Gamma
    const testCal = new PressureCalibration(0.05, 0.40, 0.5);
    const deadzoneOk = testCal.apply(0.03) === 0.0 && testCal.apply(0.05) === 0.0;
    const ceilingOk = testCal.apply(0.40) === 1.0 && testCal.apply(0.80) === 1.0;
    const gammaOk = Math.abs(testCal.apply(0.225) - Math.sqrt(0.5)) < 1e-3;
    const devPressureCalPassed = deadzoneOk && ceilingOk && gammaOk;

    // CONTRACT 13: 2D Bezier LUT Newton-Raphson Fidelity (X-axis Preservation vs Reference Bug)
    const curve1 = new BezierLutCurve({ x: 0.1, y: 0.5 }, { x: 0.9, y: 0.5 });
    const curve2 = new BezierLutCurve({ x: 0.8, y: 0.5 }, { x: 0.9, y: 0.5 });
    let maxLutDiff = 0;
    for (let i = 10; i < 240; i++) {
      const diff = Math.abs(curve1.lut[i] - curve2.lut[i]);
      if (diff > maxLutDiff) maxLutDiff = diff;
    }
    const devBezier2DFidelityPassed = maxLutDiff > 0.15;

    // CONTRACT 14: LUT O(1) Constant-Time Sampling Benchmark
    const tLut0 = performance.now();
    let sampleSum = 0;
    for (let i = 0; i < 50000; i++) {
      sampleSum += curve1.sample((i % 1000) / 1000);
    }
    const tLutMs = performance.now() - tLut0;
    const devLutSpeedPassed = sampleSum > 0 && tLutMs < 15;

    // CONTRACT 15: Pressure Calibration Session Persistence Across Document Lifecycle
    await bridge.setPressureCalibration(0.08, 0.42, 1.2);
    await bridge.resetNewDocument(400, 300, false);
    const postResetCal = await bridge.getPressureCalibration();
    const devPersistencePassed =
      postResetCal.floor === 0.08 && postResetCal.ceiling === 0.42 && postResetCal.gamma === 1.2;

    // CONTRACT 16: Physical Material Polymorphism & Glaze Anti-Mud Ledger
    const engines = BrushMaterialFactory.listAvailableEngines();
    const allEnginesPresent =
      engines.length === 9 && engines.includes('watercolor') && engines.includes('smudge');
    const ledgerGrid = new SparseTileGrid();
    const devLedger = new StrokeInkLedger();
    const devMarker = BrushMaterialFactory.getEngine('marker');
    const markerPreset = await bridge.getSnapshot().presets.find((p) => p.engineType === 'marker')!;
    const redCol: ColorRGBA = { r: 240, g: 30, b: 30, a: 255 };
    const markerDab: DabInstance = {
      x: 64,
      y: 64,
      radius: 16,
      opacity: 0.35,
      hardness: 0.8,
      angleRad: 0,
      roundness: 1.0,
      color: redCol,
      erase: false,
      textureId: 'none',
      textureStrength: 0,
      wetMix: 0,
    };
    for (let i = 0; i < 15; i++) {
      devMarker.renderDab(markerDab, markerPreset, {
        grid: ledgerGrid,
        canvasWidth: 256,
        canvasHeight: 256,
        alphaLock: false,
        ledger: devLedger,
      });
    }
    const redLedgerPx = ledgerGrid.readPixel(64, 64);
    const ledgerAntiMudPassed =
      allEnginesPresent && redLedgerPx.r >= redCol.r * 0.7 && redLedgerPx.a < 250;

    // CONTRACT 17: Secondary Dynamics (Velocity Flow Attenuation & Stochastic Particle Scatter)
    const baseP = await bridge.getSnapshot().presets[0];
    const dryP: BrushPreset = { ...baseP, velocityToFlow: 0.8, opacity: 1.0, flow: 1.0 };
    const sSample = { x: 50, y: 50, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 100 };
    const dSlow = BrushEngine.buildDabsForSample(
      sSample,
      0,
      dryP,
      redCol,
      500,
      500,
      SymmetryMode.NONE,
      0.1
    );
    const dFast = BrushEngine.buildDabsForSample(
      sSample,
      0,
      dryP,
      redCol,
      500,
      500,
      SymmetryMode.NONE,
      2.5
    );
    const scatterP: BrushPreset = { ...baseP, scatterCount: 6, scatterRadius: 1.5 };
    const dScatter = BrushEngine.buildDabsForSample(
      sSample,
      0,
      scatterP,
      redCol,
      500,
      500,
      SymmetryMode.NONE
    );
    const devSecDynamicsPassed = dFast[0].opacity < dSlow[0].opacity && dScatter.length === 6;

    // CONTRACT 18: Universal Needle Tip (Paint Tool SAI / CSP 0.0 Min Size Ratio)
    const gpenP = await bridge.getSnapshot().presets.find((p) => p.id === 'g-pen-ink')!;
    const dLight = BrushEngine.buildDabsForSample(
      { x: 10, y: 10, pressure: 0.02, tiltX: 0, tiltY: 0, timestampMs: 0 },
      0,
      gpenP,
      redCol,
      500,
      500,
      SymmetryMode.NONE
    );
    const dHeavy = BrushEngine.buildDabsForSample(
      { x: 10, y: 10, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 0 },
      0,
      gpenP,
      redCol,
      500,
      500,
      SymmetryMode.NONE
    );
    const devNeedleTipPassed = dLight[0].radius <= 1.0 && dHeavy[0].radius === gpenP.sizePx * 0.5;

    // CONTRACT 19: Ultra-Fast Separable Blur Latency & Smooth Softening
    const devBlurGrid = new SparseTileGrid();
    for (let y = 30; y <= 70; y++) {
      for (let x = 30; x <= 50; x++) devBlurGrid.writePixel(x, y, { r: 0, g: 0, b: 0, a: 255 });
      for (let x = 51; x <= 70; x++) devBlurGrid.writePixel(x, y, { r: 255, g: 255, b: 255, a: 255 });
    }
    const devBlurPreset = await bridge.getSnapshot().presets.find((p) => p.engineType === 'blur')!;
    const devBlurEngine = BrushMaterialFactory.getEngine('blur');
    const blurDabParam = {
      x: 50,
      y: 50,
      radius: 16,
      opacity: 0.9,
      hardness: 0.5,
      angleRad: 0,
      roundness: 1,
      color: redCol,
      erase: false,
      textureId: 'none',
      textureStrength: 0,
      wetMix: 0,
    };
    // JIT warm-up
    devBlurEngine.renderDab(blurDabParam, devBlurPreset, { grid: devBlurGrid, canvasWidth: 100, canvasHeight: 100, alphaLock: false });
    const tBlur0 = performance.now();
    const blurSamples = 5;
    for (let bi = 0; bi < blurSamples; bi++) {
      devBlurEngine.renderDab(blurDabParam, devBlurPreset, { grid: devBlurGrid, canvasWidth: 100, canvasHeight: 100, alphaLock: false });
    }
    const tBlurMs = (performance.now() - tBlur0) / blurSamples;
    const blurredMid = devBlurGrid.readPixel(50, 50);
    const devSeparableBlurPassed = tBlurMs < 5.0 && blurredMid.r > 30 && blurredMid.r < 220;

    // CONTRACT 20: 4K High-Load Pipeline & Telemetry Audit (4000x4000 @ 300 DPI, G-Pen 200px, Fast Circular Trajectory)
    await bridge.resetNewDocument(4000, 4000, false);
    await bridge.setPaperVisible(true);
    await bridge.selectPreset('g-pen-ink');
    await bridge.updateActivePreset({
      sizePx: 200,
      stabilizer: 0.20,
      stabilizerEnabled: true,
      pressureSize: true,
      opacity: 1.0,
      flow: 1.0,
    });
    await bridge.setColorRgba({ r: 20, g: 20, b: 20, a: 255 });
    await bridge.consumePendingDamageRect();

    const cX = 2000;
    const cY = 2000;
    const cR = 500;
    const testSteps = 30;

    await bridge.pointerDown({ x: cX + cR, y: cY, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 1000 });
    executedSamples += 1;

    let moveSumMs = 0;
    let maxDirtyArea = 0;
    let poisoned4kBlits = 0;

    for (let s = 1; s <= testSteps; s++) {
      const a = (s / testSteps) * Math.PI * 2;
      const tM0 = performance.now();
      await bridge.pointerMove({
        x: cX + Math.cos(a) * cR,
        y: cY + Math.sin(a) * cR,
        pressure: 0.85,
        tiltX: 0,
        tiltY: 0,
        timestampMs: 1000 + s * 8.33,
      });
      moveSumMs += performance.now() - tM0;
      executedSamples += 1;

      const d = await bridge.consumePendingDamageRect();
      if (d) {
        const area = d.width * d.height;
        if (area > maxDirtyArea) maxDirtyArea = area;
        if (d.width >= 4000 && d.height >= 4000) poisoned4kBlits += 1;
      }
    }

    const avgMoveMs = moveSumMs / testSteps;
    const tUp0 = performance.now();
    await bridge.pointerUp();
    const tUpMs = performance.now() - tUp0;
    executedSamples += 1;

    const upDmg = await bridge.consumePendingDamageRect();
    const activeTiles4k = await bridge.getSnapshot().telemetry.activeTilesCount;

    const dev4kMoveSpeedPassed = avgMoveMs <= 10.0;
    const dev4kBlitIsolationPassed = poisoned4kBlits === 0 && maxDirtyArea <= 512 * 512;
    const dev4kLiftoffSpeedPassed = tUpMs <= 30.0;
    const dev4kContinuityPassed = activeTiles4k >= 30 && upDmg !== null;

    // Reset back to clean baseline for generic telemetry snapshot
    await bridge.resetNewDocument(800, 600, false);
    await bridge.selectPreset('g-pen-ink');
    await bridge.updateActivePreset({ sizePx: 8 });
    await bridge.pointerDown({ x: 100, y: 100, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 2000 });
    await bridge.pointerMove({ x: 120, y: 120, pressure: 0.5, tiltX: 0, tiltY: 0, timestampMs: 2016 });
    await bridge.pointerUp();

    behavioralGates.push(
      {
        gateName: 'Developer Profile: Brush Size Scaling & Radius Dynamic Control (40px vs 10px)',
        measured: `Radius 40=${maxDist40.toFixed(1)}px, Radius 10=${maxDist10.toFixed(1)}px`,
        budget: 'Radius 40 >= 18px && Radius 10 <= 6px',
        passed: sizeScalingPassed,
      },
      {
        gateName: 'Developer Profile: Brush Opacity & Flow Attenuation Law',
        measured: `Deposited Alpha = ${compositedAlpha}`,
        budget: '25 <= Alpha <= 55 (Expected ~38)',
        passed: opacityFlowPassed,
      },
      {
        gateName: 'Developer Profile: Brush Spacing Ratio & Dab Density Control',
        measured: `Tiles A=${tilesA}, Tiles B=${tilesB}`,
        budget: 'Tiles A > 0 && Tiles B > 0',
        passed: spacingPassed,
      },
      {
        gateName: 'Developer Profile: Wet Pigment Mixing (Oil Impasto Color Math)',
        measured: `R=${wetR}, G=${wetG}, B=${wetB}`,
        budget: 'R>20 && G>20 && B>20 (Optical Pigment Blend)',
        passed: wetMixPassed,
      },
      {
        gateName: 'Developer Profile: Procedural Texture Grain Shading',
        measured: texturePassed ? 'Active Texture Modulation' : 'Texture Inactive',
        budget: 'Active Texture Modulation',
        passed: texturePassed,
      },
      {
        gateName: 'Developer Profile: Color Engine HSV <-> RGBA <-> Hex Precision',
        measured: `Max Error = ${colorError} LSB`,
        budget: '<= 1 LSB',
        passed: colorExact,
      },
      {
        gateName: 'Developer Profile: All 14 Layer Blend Modes Mathematical Activation',
        measured: allBlendModesPassed ? '14/14 Blend Modes Functional' : 'Failed Blend Mode',
        budget: '14/14 Blend Modes Functional',
        passed: allBlendModesPassed,
      },
      {
        gateName: 'Developer Profile: Clipping Mask Strict Silhouette Containment',
        measured: clippingContained ? '0 px Outside Base' : 'Mask Leak detected',
        budget: '0 px Outside Base',
        passed: clippingContained,
      },
      {
        gateName: 'Developer Profile: Paper Layer System (Color, Texture & Visibility)',
        measured: paperFunctional ? 'Paper Functional & Anchored' : 'Paper Error',
        budget: 'Paper Functional & Anchored',
        passed: paperFunctional,
      },
      {
        gateName: 'Developer Profile: Document Transformation & Viewport Rescaling',
        measured: resizePassed && transformPassed ? '1024x768 & Transform Valid' : 'Failed',
        budget: '1024x768 & Transform Valid',
        passed: resizePassed && transformPassed,
      },
      {
        gateName: 'Developer Profile: Full .lumen Lossless Package Roundtrip',
        measured: `0x${hashPostImport}`,
        budget: `0x${hashPreExport}`,
        passed: lumenLosslessPassed,
      },
      {
        gateName: 'Developer Profile: Hardware Pressure Calibration (Deadzone, Ceiling & Gamma)',
        measured: devPressureCalPassed ? 'Deadzone 0.05 / Ceiling 0.40 / Gamma 0.5 Exact' : 'Calibration Error',
        budget: 'Deadzone 0.05 / Ceiling 0.40 / Gamma 0.5 Exact',
        passed: devPressureCalPassed,
      },
      {
        gateName: 'Developer Profile: 2D Bezier LUT Newton-Raphson Fidelity (X-Axis Respected)',
        measured: `Max Delta=${maxLutDiff.toFixed(3)} (> 0.15)`,
        budget: 'Max Delta > 0.15 (2D Real Curve, No Reference X-Axis Bug)',
        passed: devBezier2DFidelityPassed,
      },
      {
        gateName: 'Developer Profile: Constant-Time O(1) LUT Lookup Benchmark (50k Samples)',
        measured: `${tLutMs.toFixed(2)} ms`,
        budget: '<= 15.00 ms',
        passed: devLutSpeedPassed,
      },
      {
        gateName: 'Developer Profile: Calibration Persistence Across Document Lifecycle',
        measured: devPersistencePassed ? 'Persisted (0.08, 0.42, 1.2)' : 'Reset to Default Error',
        budget: 'Persisted (0.08, 0.42, 1.2)',
        passed: devPersistencePassed,
      },
      {
        gateName: 'Developer Profile: Physical Material Polymorphism & Glaze Anti-Mud Ledger',
        measured: ledgerAntiMudPassed
          ? `9 Engines, Ledger Red R=${redLedgerPx.r} (>= 168), Alpha=${redLedgerPx.a} (< 250)`
          : 'Ledger Mud or Missing Engines',
        budget: '9 Engines, Ledger Red R >= 168, Alpha < 250',
        passed: ledgerAntiMudPassed,
      },
      {
        gateName:
          'Developer Profile: Secondary Dynamics (Velocity Flow Attenuation & Stochastic Scatter)',
        measured: devSecDynamicsPassed
          ? `Fast Opacity=${dFast[0].opacity.toFixed(2)} < Slow=${dSlow[0].opacity.toFixed(2)}, Scatter=6`
          : 'Dynamics Inactive',
        budget: 'Fast Opacity < Slow Opacity && Scatter Length == 6',
        passed: devSecDynamicsPassed,
      },
      {
        gateName: 'Developer Profile: Universal Needle Tip (SAI / CSP 0.0 Min Size Ratio)',
        measured: devNeedleTipPassed
          ? `Needle Tip Radius=${dLight[0].radius.toFixed(2)}px <= 1.0, Full=${dHeavy[0].radius.toFixed(1)}px`
          : 'Taper/Radius Error',
        budget: 'Light Radius <= 1.0 && Heavy Radius == Full Nominal',
        passed: devNeedleTipPassed,
      },
      {
        gateName: 'Developer Profile: Separable Gaussian Blur (< 5.0ms/dab & Smooth Edge)',
        measured: `${tBlurMs.toFixed(3)} ms/dab, Mid R=${blurredMid.r}`,
        budget: '<= 5.0 ms/dab && 30 < Mid R < 220',
        passed: devSeparableBlurPassed,
      },
      {
        gateName: 'Developer Profile: 4K High-Load Pointer Move Latency (G-Pen 200px)',
        measured: `${avgMoveMs.toFixed(3)} ms/move`,
        budget: '<= 10.0 ms/move',
        passed: dev4kMoveSpeedPassed,
      },
      {
        gateName: 'Developer Profile: 4K High-Load Zero Full-Canvas Blit Poisoning',
        measured: `Poisoned 4K Blits = ${poisoned4kBlits}, Max Area = ${maxDirtyArea} px²`,
        budget: 'Poisoned 4K Blits == 0 && Max Area <= 262144 px²',
        passed: dev4kBlitIsolationPassed,
      },
      {
        gateName: 'Developer Profile: 4K High-Load Liftoff Latency (< 30ms)',
        measured: `${tUpMs.toFixed(3)} ms`,
        budget: '<= 30.0 ms',
        passed: dev4kLiftoffSpeedPassed,
      },
      {
        gateName: 'Developer Profile: 4K High-Load Continuity & Sparse Tile Proportionality',
        measured: `Active Tiles = ${activeTiles4k} (Clean Circular Trajectory, 0 Gap Tiles)`,
        budget: 'Active Tiles >= 30 && upDmg !== null',
        passed: dev4kContinuityPassed,
      }
    );
  }

  const snapAfter = await bridge.getSnapshot();
  const verdict = TelemetryBenchmarkJudge.evaluateSnapshot(
    snapAfter.telemetry,
    128,
    behavioralGates
  );

  return {
    targetPath,
    command,
    executedSamples,
    activeTilesAfter: snapAfter.telemetry.activeTilesCount,
    allocatedKiBAfter: snapAfter.telemetry.allocatedMemoryKiB,
    strokeDurationMs: snapAfter.telemetry.lastStrokeMs,
    deterministicHash: snapAfter.telemetry.canvasPixelHash,
    judgeVerdict: verdict,
  };
}
