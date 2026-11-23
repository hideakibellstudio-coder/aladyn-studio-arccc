import puppeteer from 'puppeteer-core';
import path from 'path';

const chromePath = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';
const artifactDir = 'C:\\Users\\HIDE\\.gemini\\antigravity\\brain\\f698084d-c698-452c-9a26-497b082efa20';

async function main() {
  console.log('[TEST] Starting Instant Viewport Visibility Verification (Olhos Chromium)...');
  const browser = await puppeteer.launch({
    executablePath: chromePath,
    headless: 'new',
    args: ['--no-sandbox', '--window-size=1440,900'],
    defaultViewport: { width: 1440, height: 900, deviceScaleFactor: 1 },
  });

  const page = await browser.newPage();

  page.on('console', msg => {
    if (msg.type() === 'error') {
      console.error(`[BROWSER ERROR]: ${msg.text()}`);
    }
  });

  await page.goto('http://localhost:3000/', { waitUntil: 'networkidle0', timeout: 15000 });
  await new Promise(r => setTimeout(r, 1000));

  // 1. Create a fresh document
  console.log('[TEST] Creating fresh document (1024x768)...');
  await page.evaluate(() => {
    const bridge = window.__STUDIO_BRIDGE__;
    if (bridge) {
      bridge.createDocument({
        name: 'Teste Visibilidade Imediata',
        width: 1024,
        height: 768,
        dpi: 300,
        seedStarterArtwork: false,
      });
    }
  });

  await new Promise(r => setTimeout(r, 500));

  // Open right drawer to access Layers panel
  console.log('[TEST] Expanding right drawer to access Layers panel...');
  const layersTabBtn = await page.$('button[title="Camadas (Ctrl+L)"]');
  if (layersTabBtn) {
    await layersTabBtn.click();
    await new Promise(r => setTimeout(r, 400));
  }

  // Draw a bold spiral on Layer 1
  console.log('[TEST] Drawing test strokes on Layer 1...');
  await page.evaluate(() => {
    const bridge = window.__STUDIO_BRIDGE__;
    if (!bridge) throw new Error('Bridge not found');

    // Pick a vibrant color (bright red)
    bridge.setColorRgba({ r: 230, g: 30, b: 30, a: 255 });
    bridge.updateActivePreset({ size: 50 });

    // Draw a prominent thick stroke
    bridge.pointerDown({ x: 300, y: 300, pressure: 1.0, tiltX: 0, tiltY: 0, timestampMs: Date.now() });
    for (let i = 0; i <= 30; i++) {
      const angle = (i / 30) * Math.PI * 4;
      const radius = 50 + i * 5;
      const x = 512 + Math.cos(angle) * radius;
      const y = 384 + Math.sin(angle) * radius;
      bridge.pointerMove({ x, y, pressure: 0.9, tiltX: 0, tiltY: 0, timestampMs: Date.now() + i * 10 });
    }
    bridge.pointerUp();
  });

  await new Promise(r => setTimeout(r, 300));

  // Helper to read WebGL canvas pixel hash/stats
  const getCanvasStats = async () => {
    return await page.evaluate(() => {
      const canvas = document.querySelector('canvas[data-testid="webgl-canvas"]') || document.querySelector('canvas');
      if (!canvas) return { error: 'canvas not found' };
      const bridge = window.__STUDIO_BRIDGE__;
      const snap = bridge ? bridge.getSnapshot() : null;
      return {
        canvasWidth: canvas.width,
        canvasHeight: canvas.height,
        pixelHash: snap?.telemetry?.canvasPixelHash || null,
      };
    });
  };

  const initialStats = await getCanvasStats();
  console.log('[TEST] Initial Drawn State Canvas Stats:', initialStats);

  // Capture Screenshot 1: Drawing visible
  const shot1Path = path.join(artifactDir, 'viewport_visibility_01_drawing_visible.png');
  await page.screenshot({ path: shot1Path });
  console.log(`[PASS] Saved screenshot 1: ${shot1Path}`);

  // 2. Hide Layer 1 by clicking the Eye icon in the Layers panel
  console.log('[TEST] Clicking Eye button to hide Layer 1...');
  const eyeBtn = await page.$('button[aria-label="Toggle Visibility Layer 1"]') || await page.$('button[aria-label^="Toggle Visibility"]');
  if (!eyeBtn) {
    throw new Error('Eye button for Layer 1 not found!');
  }

  // Click the eye button directly (do NOT touch the canvas!)
  await eyeBtn.click();

  // Wait just 100ms (roughly 6 RAF frames at 60Hz) - strictly NO CANVAS POINTER EVENTS
  await new Promise(r => setTimeout(r, 100));

  const hiddenStats = await getCanvasStats();
  console.log('[TEST] State immediately after Eye toggle (no canvas mouse event):', hiddenStats);

  // Capture Screenshot 2: Immediately hidden
  const shot2Path = path.join(artifactDir, 'viewport_visibility_02_instantly_hidden_zero_delay.png');
  await page.screenshot({ path: shot2Path });
  console.log(`[PASS] Saved screenshot 2: ${shot2Path}`);

  // Check that pixel hashes differ
  if (initialStats.pixelHash === hiddenStats.pixelHash) {
    throw new Error(`FAIL: Canvas pixel hash did not change after hiding layer! Old: ${initialStats.pixelHash}, New: ${hiddenStats.pixelHash}`);
  }
  console.log(`[SUCCESS] Hash verified changed immediately: ${initialStats.pixelHash} -> ${hiddenStats.pixelHash}`);

  // 3. Click Eye button again to restore visibility
  console.log('[TEST] Clicking Eye button again to restore Layer 1 visibility...');
  await eyeBtn.click();
  await new Promise(r => setTimeout(r, 100));

  const restoredStats = await getCanvasStats();
  console.log('[TEST] State immediately after restoring Eye (no canvas mouse event):', restoredStats);

  const shot3Path = path.join(artifactDir, 'viewport_visibility_03_instantly_restored.png');
  await page.screenshot({ path: shot3Path });
  console.log(`[PASS] Saved screenshot 3: ${shot3Path}`);

  if (restoredStats.pixelHash !== initialStats.pixelHash) {
    throw new Error(`FAIL: Restored pixel hash does not match original drawing! Expected: ${initialStats.pixelHash}, Got: ${restoredStats.pixelHash}`);
  }
  console.log(`[SUCCESS] Hash verified restored perfectly to original: ${restoredStats.pixelHash}`);

  await browser.close();
  console.log('[ALL VERIFIED] Viewport latency test PASSED with 100% empirical evidence!');
}

main().catch(err => {
  console.error('[FATAL ERROR]:', err);
  process.exit(1);
});
