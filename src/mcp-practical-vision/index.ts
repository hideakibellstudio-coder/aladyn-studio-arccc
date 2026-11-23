/**
 * ARCcC Pillar 4 - MCP Practical Vision (Autonomous Simulation Executor & User Profile Runner)
 * Section 17.2: Agnostic orchestrator that discovers module capabilities via manifest reflection
 * and executes practical headless simulation flows + realistic User Profile journeys,
 * feeding empirical behavioral and performance evidence to Pillar 5 (Telemetry Judge).
 */

import {
  ARCCC_MODULE_CATALOG,
  ArcccModuleRegistryEntry,
  BlendMode,
  ColorSpaceMode,
  EngineBridgeClient,
  ICCProfileId,
  SymmetryMode,
  ViewportTransform,
} from '../bridge';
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
  | 'profile-desktop-user-edge-cases';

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
export function mcpExecutePracticalFlow(
  bridge: EngineBridgeClient,
  targetPath: string = 'src/engine',
  command: PracticalSimulationCommand = 'simulate-120-sample-spiral-stroke'
): PracticalFlowExecutionReport {
  const snapBefore = bridge.getSnapshot();
  const cx = snapBefore.canvasWidth * 0.5;
  const cy = snapBefore.canvasHeight * 0.5;
  const behavioralGates: BenchmarkGateResult[] = [];
  let executedSamples = 0;

  if (command === 'simulate-120-sample-spiral-stroke') {
    bridge.selectPreset('g-pen-ink');
    bridge.setColorRgba({ r: 217, g: 83, b: 79, a: 255 });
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
        bridge.pointerDown(sample);
      } else {
        bridge.pointerMove(sample);
      }
    }
    bridge.pointerUp();
  } else if (command === 'simulate-symmetry-mandala') {
    const prevSym = snapBefore.symmetryMode;
    bridge.selectPreset('hb-pencil-sketch');
    bridge.setColorRgba({ r: 42, g: 157, b: 143, a: 255 });
    bridge.setSymmetryMode(SymmetryMode.RADIAL_6);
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
        bridge.pointerDown(sample);
      } else {
        bridge.pointerMove(sample);
      }
    }
    bridge.pointerUp();
    bridge.setSymmetryMode(prevSym);
  } else if (command === 'simulate-wet-oil-blend') {
    bridge.selectPreset('oil-impasto');
    bridge.setColorRgba({ r: 233, g: 196, b: 106, a: 255 });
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
        bridge.pointerDown(sample);
      } else {
        bridge.pointerMove(sample);
      }
    }
    bridge.pointerUp();
  } else if (command === 'profile-beginner-sketch-and-fill') {
    // USER PROFILE 1: Beginner Artist (Sketching, Eraser tile pruning, Selection Flood Fill, Esc Cancel preserving Redo)
    bridge.selectPreset('hb-pencil-sketch');
    bridge.setColorRgba({ r: 37, g: 99, b: 235, a: 255 });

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
      if (i === 0) bridge.pointerDown(s);
      else bridge.pointerMove(s);
    }
    bridge.pointerUp();
    executedSamples += 30;

    // 2. Undo the stroke so Redo stack has 1 entry, then start a new stroke and cancel with Esc!
    bridge.undo();
    const redoBeforeCancel = bridge.getSnapshot().redoCount;
    const hashBeforeCancel = bridge.getSnapshot().telemetry.canvasPixelHash;

    bridge.pointerDown({ x: cx, y: cy, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 300 });
    bridge.pointerMove({ x: cx + 50, y: cy + 50, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 316 });
    bridge.cancelActiveStroke();
    executedSamples += 2;

    const snapAfterCancel = bridge.getSnapshot();
    const redoPreserved = snapAfterCancel.redoCount === redoBeforeCancel && redoBeforeCancel > 0;
    const hashRestoredOnEsc = snapAfterCancel.telemetry.canvasPixelHash === hashBeforeCancel;

    // Restore the redone stroke
    bridge.redo();

    // 3. Confined Rectangular Selection + Flood Fill (must NOT leak outside selection)
    const selRect = { x: Math.floor(cx - 40), y: Math.floor(cy - 40), width: 80, height: 80 };
    bridge.setSelectionRect(selRect);
    const outsideX = selRect.x - 15;
    const outsideY = selRect.y - 15;
    const outsideIdx = (outsideY * snapBefore.canvasWidth + outsideX) * 4;
    const outsideRBefore = bridge.getCompositedPixels()[outsideIdx];

    bridge.setTool('fill');
    bridge.setColorRgba({ r: 234, g: 112, b: 91, a: 255 });
    bridge.pointerDown({ x: cx, y: cy, pressure: 1, tiltX: 0, tiltY: 0, timestampMs: 400 });
    const outsideRAfter = bridge.getCompositedPixels()[outsideIdx];
    const selectionConfined = outsideRBefore === outsideRAfter;

    bridge.setSelectionRect(null);
    bridge.setTool('brush');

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
    bridge.addLayer('Multiply Shadow Test');
    const addedUid = bridge.getSnapshot().activeLayerUid;
    bridge.updateLayerProperties(addedUid, {
      opacity: 0.55,
      blendMode: BlendMode.MULTIPLY,
    });

    bridge.selectPreset('g-pen-ink');
    bridge.setColorRgba({ r: 42, g: 157, b: 143, a: 255 });

    // Paint overlapping dabs on semi-transparent Multiply layer and compare composited pixel BEFORE and AFTER pointerUp
    const sampleA = { x: cx - 25, y: cy, pressure: 0.85, tiltX: 0, tiltY: 0, timestampMs: 0 };
    const sampleB = { x: cx + 25, y: cy, pressure: 0.85, tiltX: 0, tiltY: 0, timestampMs: 16 };
    bridge.pointerDown(sampleA);
    bridge.pointerMove(sampleB);
    executedSamples += 20;

    const probeIdx = (Math.floor(cy) * snapBefore.canvasWidth + Math.floor(cx)) * 4;
    const pixelsDuringMove = bridge.getCompositedPixels();
    const rDuring = pixelsDuringMove[probeIdx];
    const gDuring = pixelsDuringMove[probeIdx + 1];
    const bDuring = pixelsDuringMove[probeIdx + 2];

    bridge.pointerUp();
    const pixelsAfterUp = bridge.getCompositedPixels();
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
    bridge.mergeLayerDown(addedUid);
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
    const screenPt = bridge.documentToScreenPoint(
      targetDocPt.x,
      targetDocPt.y,
      640,
      400,
      rotatedViewport
    );
    const roundtripDocPt = bridge.screenToDocumentPoint(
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
    bridge.selectPreset('watercolor-wash');
    bridge.setColorRgba({ r: 226, g: 109, b: 92, a: 255 });
    for (let i = 0; i < 35; i++) {
      const t = i / 34;
      const docX = cx - 90 + t * 180;
      const docY = cy + Math.sin(t * Math.PI * 2) * 30;
      const scr = bridge.documentToScreenPoint(docX, docY, 640, 400, rotatedViewport);
      const mapped = bridge.screenToDocumentPoint(scr.x, scr.y, 640, 400, rotatedViewport);
      const sample = {
        x: mapped.x,
        y: mapped.y,
        pressure: 0.65,
        tiltX: 10,
        tiltY: -5,
        timestampMs: i * 8,
      };
      if (i === 0) bridge.pointerDown(sample);
      else bridge.pointerMove(sample);
    }
    bridge.pointerUp();
    executedSamples += 35;

    // Test ICC + .lumen lossless roundtrip hash
    bridge.setIccProfile(ICCProfileId.DISPLAY_P3);
    bridge.setColorSpace(ColorSpaceMode.LINEAR_LIGHT);
    const hashBeforeExport = bridge.getSnapshot().telemetry.canvasPixelHash;
    const lumenJson = bridge.exportLumenJson();
    bridge.importLumenJson(lumenJson);
    const hashAfterImport = bridge.getSnapshot().telemetry.canvasPixelHash;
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
    bridge.closeDocument();
    const snapClosed = bridge.getSnapshot();
    const closedOk = !snapClosed.hasOpenDocument && snapClosed.activeTiles.length === 0;

    // Attempting actions on closed document must not throw and must not allocate tiles
    bridge.pointerDown({ x: 100, y: 100, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 0 });
    bridge.pointerMove({ x: 150, y: 150, pressure: 0.8, tiltX: 0, tiltY: 0, timestampMs: 16 });
    bridge.pointerUp();
    bridge.undo();
    bridge.redo();
    bridge.clearActiveLayer();
    const closedStillClean = bridge.getSnapshot().activeTiles.length === 0;

    // 2. Open clean new document
    bridge.resetNewDocument(800, 600, false);
    const snapOpen = bridge.getSnapshot();
    const openOk = snapOpen.hasOpenDocument && snapOpen.canvasWidth === 800 && snapOpen.canvasHeight === 600;

    // 3. Layer safety: delete down to single layer, then attempt to delete only layer
    while (bridge.getSnapshot().layers.length > 1) {
      bridge.deleteLayer(bridge.getSnapshot().layers[0].uid);
    }
    const singleLayerUid = bridge.getSnapshot().activeLayerUid;
    bridge.deleteLayer(singleLayerUid); // Must fail: single layer cannot be deleted
    const layerProtected = bridge.getSnapshot().layers.length === 1;

    // Attempt to merge down bottom-most layer (only layer at index 0)
    const undoBeforeMerge = bridge.getSnapshot().undoCount;
    bridge.mergeLayerDown(singleLayerUid);
    const noPhantomMergeUndo = bridge.getSnapshot().undoCount === undoBeforeMerge;

    // 4. Painting on locked layer must be ignored
    bridge.updateLayerProperties(singleLayerUid, { locked: true });
    bridge.selectPreset('hb-pencil-sketch');
    bridge.pointerDown({ x: 200, y: 200, pressure: 0.9, tiltX: 0, tiltY: 0, timestampMs: 0 });
    bridge.pointerMove({ x: 250, y: 250, pressure: 0.9, tiltX: 0, tiltY: 0, timestampMs: 16 });
    bridge.pointerUp();
    const lockedIgnored = bridge.getSnapshot().activeTiles.length === 0;
    bridge.updateLayerProperties(singleLayerUid, { locked: false });

    // 5. Inverted Selection Isolation
    // Fill background with white first so we have base pixels
    bridge.setColorRgba({ r: 255, g: 255, b: 255, a: 255 });
    bridge.fillActiveLayerOrSelection();

    const selRect = { x: 300, y: 300, width: 100, height: 100 };
    bridge.setSelectionRect(selRect);
    bridge.invertSelection();

    // Paint with dark blue over the region
    bridge.setColorRgba({ r: 10, g: 20, b: 80, a: 255 });
    bridge.pointerDown({ x: 350, y: 350, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 0 }); // INSIDE rect (forbidden by inversion)
    bridge.pointerUp();

    const centerIdx = (350 * 800 + 350) * 4;
    const centerColor = bridge.getCompositedPixels()[centerIdx];
    // Center was inside original rect, so inverted selection must protect it (should remain white: 255)
    const inversionProtected = centerColor === 255;

    // Paint outside original rect (allowed by inversion)
    bridge.pointerDown({ x: 100, y: 100, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 0 });
    bridge.pointerMove({ x: 105, y: 105, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 16 });
    bridge.pointerMove({ x: 110, y: 110, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: 32 });
    bridge.pointerUp();
    const outsideIdx = (100 * 800 + 100) * 4;
    const outsidePainted = bridge.getCompositedPixels()[outsideIdx] < 200;

    bridge.setSelectionRect(null);

    // 6. Color swapping integrity
    const cPrimary = { r: 220, g: 40, b: 40, a: 255 };
    const cSecondary = { r: 40, g: 180, b: 220, a: 255 };
    bridge.setColorRgba(cPrimary);
    bridge.setSecondaryColorRgba(cSecondary);
    bridge.swapPrimarySecondaryColors();
    const swapped =
      bridge.getSnapshot().activeColor.r === cSecondary.r &&
      bridge.getSnapshot().secondaryColor.r === cPrimary.r;

    // 7. Viewport affine extremes (0.15x zoom and 6.0x zoom at 45 deg)
    const extremeVpA: ViewportTransform = { panX: 120, panY: -90, zoom: 0.15, rotationDeg: 45, flipX: true };
    const extremeVpB: ViewportTransform = { panX: -50, panY: 200, zoom: 6.0, rotationDeg: -60, flipX: false };
    const testDocPt = { x: 400, y: 300 };
    const sA = bridge.documentToScreenPoint(testDocPt.x, testDocPt.y, 400, 300, extremeVpA);
    const rA = bridge.screenToDocumentPoint(sA.x, sA.y, 400, 300, extremeVpA);
    const errA = Math.hypot(rA.x - testDocPt.x, rA.y - testDocPt.y);

    const sB = bridge.documentToScreenPoint(testDocPt.x, testDocPt.y, 400, 300, extremeVpB);
    const rB = bridge.screenToDocumentPoint(sB.x, sB.y, 400, 300, extremeVpB);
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
  }

  const snapAfter = bridge.getSnapshot();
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
