import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import puppeteer from "puppeteer-core";

const here = path.dirname(fileURLToPath(import.meta.url));
const reportPath = path.join(here, "M2.4-CHROMIUM-PRODUCTION-UI-RESULT.json");
const browser = await puppeteer.connect({ browserURL: "http://127.0.0.1:9225" });
const page = (await browser.pages()).find((candidate) => candidate.url() === "http://127.0.0.1:4317/");

if (!page) {
  await browser.disconnect();
  throw new Error("Production preview page was not found on the debugging endpoint.");
}

const pageErrors = [];
page.on("pageerror", (error) => pageErrors.push(error.message));
page.on("console", (message) => {
  if (message.type() === "error") pageErrors.push(message.text());
});

await page.reload({ waitUntil: "networkidle2" });

await page.waitForSelector('[data-testid="studio-canvas-viewport"]', { timeout: 15000 });
await page.waitForFunction(() => {
  const bridge = window.__STUDIO_BRIDGE__;
  return !!bridge && typeof bridge.getSnapshot === "function" &&
    typeof bridge.createDocument === "function";
}, { timeout: 15000 });

const result = await page.evaluate(async () => {
  const bridge = window.__STUDIO_BRIDGE__;
  const viewport = document.querySelector('[data-testid="studio-canvas-viewport"]');
  const paintingCanvas = document.querySelector('[data-testid="painting-surface-canvas"]');
  if (!bridge || !viewport || !paintingCanvas) {
    throw new Error("Production CanvasViewport or StudioBridge singleton is missing.");
  }

  const runtime = bridge.isWasmAccelerated ? "rust-wasm" : "typescript-fallback";
  bridge.createDocument({
    name: "M2.4 Real CanvasViewport",
    width: 1024,
    height: 768,
    dpi: 300,
    seedStarterArtwork: false,
  });
  bridge.setTool("brush");
  bridge.selectPreset("g-pen-ink");
  bridge.setColorRgba({ r: 217, g: 83, b: 79, a: 255 });

  await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const initialSnapshot = bridge.getSnapshot();
  if (!initialSnapshot.hasOpenDocument) {
    throw new Error("Production bridge did not open the M2.4 document.");
  }

  async function rgbaSha256() {
    const pixels = bridge.getCompositedPixels();
    const buffer = pixels.buffer.slice(
      pixels.byteOffset,
      pixels.byteOffset + pixels.byteLength,
    );
    const digest = await crypto.subtle.digest("SHA-256", buffer);
    return Array.from(new Uint8Array(digest))
      .map((value) => value.toString(16).padStart(2, "0"))
      .join("");
  }

  const initialHash = initialSnapshot.telemetry.canvasPixelHash;
  const initialRgbaSha256 = await rgbaSha256();
  const bounds = viewport.getBoundingClientRect();
  const centerX = bounds.left + bounds.width / 2;
  const centerY = bounds.top + bounds.height / 2;
  const startX = centerX - 54;
  const startY = centerY - 28;

  const calls = {
    pointerDown: [],
    pointerMove: [],
    pointerUp: 0,
    cancel: 0,
    damageNotifications: 0,
    glSubImageUploads: 0,
  };

  const originalDown = bridge.pointerDown.bind(bridge);
  const originalMove = bridge.pointerMove.bind(bridge);
  const originalUp = bridge.pointerUp.bind(bridge);
  const originalCancel = bridge.cancelActiveStroke.bind(bridge);

  bridge.pointerDown = (sample) => {
    calls.pointerDown.push({ ...sample });
    return originalDown(sample);
  };
  bridge.pointerMove = (sample, defer) => {
    calls.pointerMove.push({ ...sample, deferRecomposite: !!defer });
    return originalMove(sample, defer);
  };
  bridge.pointerUp = () => {
    calls.pointerUp++;
    return originalUp();
  };
  bridge.cancelActiveStroke = () => {
    calls.cancel++;
    return originalCancel();
  };

  const unsubscribeDamage = bridge.subscribeDamage(() => {
    calls.damageNotifications++;
  });

  const glPrototype = WebGL2RenderingContext.prototype;
  const originalTexSubImage2D = glPrototype.texSubImage2D;
  glPrototype.texSubImage2D = function (...args) {
    calls.glSubImageUploads++;
    return originalTexSubImage2D.apply(this, args);
  };

  const makePointer = (type, id, x, y, pressure, timestamp, buttons) =>
    new PointerEvent(type, {
      bubbles: true,
      cancelable: true,
      pointerId: id,
      pointerType: "pen",
      isPrimary: true,
      clientX: x,
      clientY: y,
      pressure,
      tiltX: 14,
      tiltY: -9,
      button: type === "pointerdown" ? 0 : -1,
      buttons,
    });

  const beforeUploadCount = calls.glSubImageUploads;
  const down = makePointer("pointerdown", 31, startX, startY, 0.42, 0, 1);
  viewport.dispatchEvent(down);

  const coalesced = [
    makePointer("pointermove", 31, startX + 0.10, startY + 0.08, 0.51, 0, 1),
    makePointer("pointermove", 31, startX + 0.19, startY + 0.08, 0.73, 0, 1),
    makePointer("pointermove", 31, startX + 0.19, startY + 0.17, 0.84, 0, 1),
  ];
  const dispatchedMove = makePointer(
    "pointermove", 31, startX + 0.19, startY + 0.17, 0.91, 0, 1,
  );
  Object.defineProperty(dispatchedMove, "getCoalescedEvents", {
    configurable: true,
    value: () => coalesced,
  });
  viewport.dispatchEvent(dispatchedMove);
  viewport.dispatchEvent(makePointer(
    "pointerup", 31, startX + 0.19, startY + 0.17, 0, 0, 0,
  ));

  await new Promise((resolve) => setTimeout(resolve, 80));
  await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));

  const committedSnapshot = bridge.getSnapshot();
  const committedHash = committedSnapshot.telemetry.canvasPixelHash;
  const committedRgbaSha256 = await rgbaSha256();
  const movedSamples = calls.pointerMove.length;
  const subImageUploadsForStroke = calls.glSubImageUploads - beforeUploadCount;
  const horizontalSubpixelDelta = calls.pointerMove.length === 4
    ? Math.abs(calls.pointerMove[1].x - calls.pointerMove[0].x)
    : 0;
  const verticalSubpixelDelta = calls.pointerMove.length === 4
    ? Math.abs(calls.pointerMove[2].y - calls.pointerMove[1].y)
    : 0;
  const pressureOnlySamplePreserved = calls.pointerMove.length === 4 &&
    calls.pointerMove[2].x === calls.pointerMove[3].x &&
    calls.pointerMove[2].y === calls.pointerMove[3].y &&
    calls.pointerMove[2].pressure !== calls.pointerMove[3].pressure;
  const pointerInputEvidence = {
    expectedCoalescedSamples: 3,
    expectedParentSample: 1,
    forwardedMoveSamples: movedSamples,
    forwardedDocumentPoints: calls.pointerMove.map((sample) => [sample.x, sample.y]),
    forwardedPressures: calls.pointerMove.map((sample) => sample.pressure),
    forwardedTilt: calls.pointerMove.map((sample) => [sample.tiltX, sample.tiltY]),
    horizontalSubpixelDelta,
    verticalSubpixelDelta,
    pressureOnlySamplePreserved,
    allSamplesPreserveSubpixelCoordinates: calls.pointerMove.length === 4 &&
      horizontalSubpixelDelta > 0 && horizontalSubpixelDelta < 0.25 &&
      verticalSubpixelDelta > 0 && verticalSubpixelDelta < 0.25 &&
      pressureOnlySamplePreserved,
    pointerDownCount: calls.pointerDown.length,
    pointerUpCount: calls.pointerUp,
    damageNotifications: calls.damageNotifications,
    dirtyWebglUploadCalls: subImageUploadsForStroke,
  };

  const undoBaseline = (() => {
    bridge.undo();
    return bridge.getSnapshot().telemetry.canvasPixelHash;
  })();
  const undoRestored = undoBaseline === initialHash;
  bridge.redo();
  const redoHash = bridge.getSnapshot().telemetry.canvasPixelHash;
  const redoRestored = redoHash === committedHash;

  const lumen = bridge.exportLumenJson();
  bridge.closeDocument();
  const closedSnapshot = bridge.getSnapshot();
  bridge.importLumenJson(lumen);
  await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const reopenedSnapshot = bridge.getSnapshot();
  const reopenedRgbaSha256 = await rgbaSha256();
  const reopenRestored = reopenedSnapshot.hasOpenDocument &&
    reopenedSnapshot.telemetry.canvasPixelHash === committedHash &&
    reopenedRgbaSha256 === committedRgbaSha256;

  const cancelBaselineHash = reopenedSnapshot.telemetry.canvasPixelHash;
  const cancelStartX = startX + 115;
  const cancelStartY = startY + 30;
  viewport.dispatchEvent(makePointer(
    "pointerdown", 32, cancelStartX, cancelStartY, 0.6, 0, 1,
  ));
  viewport.dispatchEvent(makePointer(
    "pointermove", 32, cancelStartX + 12, cancelStartY + 5, 0.7, 0, 1,
  ));
  viewport.dispatchEvent(makePointer(
    "pointercancel", 32, cancelStartX + 12, cancelStartY + 5, 0, 0, 0,
  ));
  await new Promise((resolve) => setTimeout(resolve, 40));
  const afterCancelHash = bridge.getSnapshot().telemetry.canvasPixelHash;
  const cancelRestored = afterCancelHash === cancelBaselineHash;

  viewport.dispatchEvent(makePointer(
    "pointerdown", 33, cancelStartX, cancelStartY, 0.6, 0, 1,
  ));
  viewport.dispatchEvent(makePointer(
    "pointermove", 33, cancelStartX + 13, cancelStartY + 7, 0.7, 0, 1,
  ));
  viewport.dispatchEvent(makePointer(
    "lostpointercapture", 33, cancelStartX + 13, cancelStartY + 7, 0, 0, 0,
  ));
  await new Promise((resolve) => setTimeout(resolve, 40));
  const afterLostCaptureHash = bridge.getSnapshot().telemetry.canvasPixelHash;
  const lostPointerCaptureRestored = afterLostCaptureHash === cancelBaselineHash;

  const report = {
    runtime,
    document: {
      initialOpen: initialSnapshot.hasOpenDocument,
      width: initialSnapshot.canvasWidth,
      height: initialSnapshot.canvasHeight,
      initialHash,
      initialRgbaSha256,
    },
    pointerInputEvidence,
    pixels: {
      committedHash,
      committedRgbaSha256,
      bytes: bridge.getCompositedPixels().byteLength,
    },
    lifecycle: {
      undoRestored,
      redoRestored,
      closed: closedSnapshot.hasOpenDocument === false,
      reopened: reopenedSnapshot.hasOpenDocument,
      reopenedRgbaSha256,
      reopenRestored,
    },
    cancellation: {
      cancelCalls: calls.cancel,
      pointerCancelRestored: cancelRestored,
      lostPointerCaptureRestored,
      finalHashAfterPointerCancel: afterCancelHash,
      finalHashAfterLostPointerCapture: afterLostCaptureHash,
    },
    renderFeedback: {
      canvasConnected: paintingCanvas.isConnected,
      webgl2Supported: !!paintingCanvas.getContext("webgl2"),
      dirtyWebglUploadCalls: subImageUploadsForStroke,
      damageNotifications: calls.damageNotifications,
    },
  };

  unsubscribeDamage();
  glPrototype.texSubImage2D = originalTexSubImage2D;
  bridge.pointerDown = originalDown;
  bridge.pointerMove = originalMove;
  bridge.pointerUp = originalUp;
  bridge.cancelActiveStroke = originalCancel;

  return report;
});

const checks = {
  runtimeIsRustWasm: result.runtime === "rust-wasm",
  realCanvasElementsPresent: result.renderFeedback.canvasConnected && result.renderFeedback.webgl2Supported,
  pointerDownForwarded: result.pointerInputEvidence.pointerDownCount === 1,
  everyCoalescedAndParentSampleForwarded: result.pointerInputEvidence.forwardedMoveSamples === 4,
  subpixelPointsNotDropped: result.pointerInputEvidence.allSamplesPreserveSubpixelCoordinates,
  pressureOnlySampleNotDropped: result.pointerInputEvidence.pressureOnlySamplePreserved,
  pointerUpForwarded: result.pointerInputEvidence.pointerUpCount === 1,
  pixelsChanged: result.pixels.committedHash !== result.document.initialHash,
  realWebglUploadObserved: result.renderFeedback.dirtyWebglUploadCalls > 0,
  undoRestored: result.lifecycle.undoRestored,
  redoRestored: result.lifecycle.redoRestored,
  closeReopenRestored: result.lifecycle.closed && result.lifecycle.reopenRestored,
  pointerCancelRestored: result.cancellation.pointerCancelRestored,
  lostCaptureRestored: result.cancellation.lostPointerCaptureRestored,
};

const report = {
  schemaVersion: 1,
  stage: "M2.4",
  testedAt: new Date().toISOString(),
  target: "Production Vite bundle served locally in Chrome; real React CanvasViewport handlers and WebGL2 renderer",
  packagedWebView2: false,
  syntheticPointerEvents: true,
  physicalStylusTested: false,
  checks,
  result,
  pageErrors,
  passed: Object.values(checks).every(Boolean) && pageErrors.length === 0,
};

fs.writeFileSync(reportPath, JSON.stringify(report, null, 2) + "\n");
await browser.disconnect();
console.log(JSON.stringify(report, null, 2));

assert.deepEqual(
  Object.entries(checks).filter(([, value]) => !value).map(([key]) => key),
  [],
  "M2.4 production CanvasViewport check failures",
);
assert.equal(pageErrors.length, 0, "Browser console/page errors were observed");
