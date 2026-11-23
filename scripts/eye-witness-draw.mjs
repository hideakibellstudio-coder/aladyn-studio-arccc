import puppeteer from 'puppeteer-core';
import path from 'path';

const chromePath = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';
const artifactDir = 'C:\\Users\\HIDE\\.gemini\\antigravity\\brain\\f698084d-c698-452c-9a26-497b082efa20';

async function main() {
  console.log('--- EYE-WITNESS CHROMIUM ROBOT STARTING ---');
  const browser = await puppeteer.launch({
    executablePath: chromePath,
    headless: 'new',
    args: [
      '--no-sandbox',
      '--disable-setuid-sandbox',
      '--window-size=1600,1000',
    ],
    defaultViewport: { width: 1600, height: 1000, deviceScaleFactor: 1 },
  });

  const page = await browser.newPage();

  page.on('console', msg => console.log('PAGE LOG:', msg.type(), msg.text()));
  page.on('pageerror', err => console.error('PAGE ERROR:', err.message));

  console.log('1. Navigating to studio at http://127.0.0.1:3000/ ...');
  await page.goto('http://127.0.0.1:3000/', { waitUntil: 'networkidle0' });

  await page.screenshot({ path: path.join(artifactDir, 'eye_01_startup.png') });
  console.log('Captured eye_01_startup.png');

  console.log('2. Creating 4000x4000 300 DPI Document with G-Pen 200px...');
  await page.evaluate(() => {
    const bridge = window.__STUDIO_BRIDGE__;
    if (!bridge) throw new Error('__STUDIO_BRIDGE__ not found on window!');
    // Reset to 4000x4000 document
    bridge.resetNewDocument(4000, 4000, true);
    // Select brush and G-Pen
    bridge.setTool('brush');
    bridge.selectPreset('g-pen-ink');
    bridge.updateActivePreset({ sizePx: 200 });
    // Set color to high-contrast dark blue/black
    bridge.setColorRgba({ r: 20, g: 30, b: 60, a: 255 });
  });

  // Give React a frame to mount the CanvasViewport
  await new Promise(r => setTimeout(r, 200));

  await page.screenshot({ path: path.join(artifactDir, 'eye_02_4k_doc_ready.png') });
  console.log('Captured eye_02_4k_doc_ready.png');

  // Find canvas viewport bounding box
  const viewportBox = await page.evaluate(() => {
    const el = document.querySelector('[data-testid="studio-canvas-viewport"]');
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { x: r.x, y: r.y, width: r.width, height: r.height };
  });
  console.log('Viewport bounding box:', viewportBox);

  const centerX = viewportBox.x + viewportBox.width * 0.5;
  const centerY = viewportBox.y + viewportBox.height * 0.5;
  const radius = 180;

  console.log(`3. Starting rapid circular strokes around (${centerX}, ${centerY}) radius=${radius}...`);

  // Move to start point
  const startX = centerX + radius;
  const startY = centerY;
  await page.mouse.move(startX, startY);
  await page.mouse.down();

  // Circle 1: 36 steps
  const totalSteps = 48;
  for (let i = 1; i <= totalSteps; i++) {
    const theta = (i / totalSteps) * Math.PI * 2;
    const curX = centerX + Math.cos(theta) * radius;
    const curY = centerY + Math.sin(theta) * radius;
    await page.mouse.move(curX, curY);
    // Tiny delay between points simulating ~120Hz mouse move (8ms)
    await new Promise(r => setTimeout(r, 8));

    if (i === 16) {
      await page.screenshot({ path: path.join(artifactDir, 'eye_03_mid_stroke_1.png') });
      console.log('Captured eye_03_mid_stroke_1.png (mid stroke at 1/3 circle)');
    }
    if (i === 32) {
      await page.screenshot({ path: path.join(artifactDir, 'eye_04_mid_stroke_2.png') });
      console.log('Captured eye_04_mid_stroke_2.png (mid stroke at 2/3 circle)');
    }
  }

  // Circle 2 (spiral inward)
  const radius2 = 120;
  for (let i = 1; i <= totalSteps; i++) {
    const theta = (i / totalSteps) * Math.PI * 2;
    const curX = centerX + Math.cos(theta) * radius2;
    const curY = centerY + Math.sin(theta) * radius2;
    await page.mouse.move(curX, curY);
    await new Promise(r => setTimeout(r, 8));
  }

  await page.screenshot({ path: path.join(artifactDir, 'eye_05_mid_stroke_spiral.png') });
  console.log('Captured eye_05_mid_stroke_spiral.png (while mouse is STILL DOWN)');

  // Mouse up (liftoff)
  console.log('4. Mouse UP (liftoff)...');
  await page.mouse.up();

  await page.screenshot({ path: path.join(artifactDir, 'eye_06_liftoff_immediate.png') });
  console.log('Captured eye_06_liftoff_immediate.png');

  await new Promise(r => setTimeout(r, 300));

  await page.screenshot({ path: path.join(artifactDir, 'eye_07_settled.png') });
  console.log('Captured eye_07_settled.png');

  // Check state from bridge
  const engineState = await page.evaluate(() => {
    const bridge = window.__STUDIO_BRIDGE__;
    return {
      snapshot: {
        activeLayerUid: bridge.getSnapshot().activeLayerUid,
        hasOpenDocument: bridge.getSnapshot().hasOpenDocument,
        canvasWidth: bridge.getSnapshot().canvasWidth,
        canvasHeight: bridge.getSnapshot().canvasHeight,
        activePreset: bridge.getSnapshot().activePreset.name,
        sizePx: bridge.getSnapshot().activePreset.sizePx,
      },
      diagnostics: bridge.getDiagnostics?.() ?? null,
    };
  });
  console.log('Engine state after draw:', engineState);

  await browser.close();
  console.log('--- EYE-WITNESS ROBOT COMPLETE ---');
}

main().catch(err => {
  console.error('Fatal in eye-witness test:', err);
  process.exit(1);
});
