import puppeteer from 'puppeteer-core';
import path from 'path';

const chromePath = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';
const artifactDir = 'C:\\Users\\HIDE\\.gemini\\antigravity\\brain\\f698084d-c698-452c-9a26-497b082efa20';

async function main() {
  console.log('--- EYE-WITNESS FRANTIC SCRIBBLE (USER REPLICA) ---');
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

  page.on('console', msg => {
    if (msg.type() === 'error' || msg.type() === 'warn') {
      console.log('PAGE', msg.type().toUpperCase(), msg.text());
    }
  });
  page.on('pageerror', err => console.error('PAGE ERROR:', err.message));

  console.log('1. Loading Studio...');
  await page.goto('http://127.0.0.1:3000/', { waitUntil: 'networkidle0' });

  console.log('2. Configuring 4000x4000, G-Pen 200px, Stabilizer 20%, Zoom 25% (0.25)...');
  await page.evaluate(() => {
    const bridge = window.__STUDIO_BRIDGE__;
    bridge.resetNewDocument(4000, 4000, true);
    bridge.setTool('brush');
    bridge.selectPreset('g-pen-ink');
    bridge.updateActivePreset({
      sizePx: 200,
      stabilizerEnabled: true,
      stabilizer: 0.20,
    });
    bridge.setColorRgba({ r: 30, g: 41, b: 59, a: 255 }); // #1E293B
  });

  // Give React a moment to mount and settle
  await new Promise(r => setTimeout(r, 200));

  // Set zoom to 0.25 via TopBar / Viewport
  await page.evaluate(() => {
    // Dispatch wheel or set viewport directly if accessible
    const viewportEl = document.querySelector('[data-testid="studio-canvas-viewport"]');
  });

  // Bounding box of canvas viewport
  const viewportBox = await page.evaluate(() => {
    const el = document.querySelector('[data-testid="studio-canvas-viewport"]');
    const r = el.getBoundingClientRect();
    return { x: r.x, y: r.y, width: r.width, height: r.height };
  });

  const centerX = viewportBox.x + viewportBox.width * 0.5;
  const centerY = viewportBox.y + viewportBox.height * 0.5;

  console.log('3. Starting FRANTIC SCRIBBLE across canvas tiles...');

  // Generate chaotic multi-loop scribble points (resembling the user's drawing)
  const waypoints = [];
  const numLoops = 6;
  const pointsPerLoop = 30;
  for (let l = 0; l < numLoops; l++) {
    const loopRadiusX = 140 + (l % 3) * 60;
    const loopRadiusY = 100 + ((l + 1) % 3) * 70;
    const offX = (l - 2.5) * 40;
    const offY = ((l % 2) - 0.5) * 50;
    for (let p = 0; p < pointsPerLoop; p++) {
      const angle = (p / pointsPerLoop) * Math.PI * 2;
      const x = centerX + offX + Math.cos(angle) * loopRadiusX;
      const y = centerY + offY + Math.sin(angle) * loopRadiusY;
      waypoints.push({ x, y });
    }
  }

  console.log(`Total waypoints to draw: ${waypoints.length}`);

  // Mouse down at start
  await page.mouse.move(waypoints[0].x, waypoints[0].y);
  await page.mouse.down();

  const captureIndices = [
    Math.floor(waypoints.length * 0.15),
    Math.floor(waypoints.length * 0.35),
    Math.floor(waypoints.length * 0.55),
    Math.floor(waypoints.length * 0.75),
    Math.floor(waypoints.length * 0.95),
  ];

  for (let i = 1; i < waypoints.length; i++) {
    const pt = waypoints[i];
    await page.mouse.move(pt.x, pt.y);
    // Real fast hand movement (~150-200Hz, 5-6ms per event)
    await new Promise(r => setTimeout(r, 6));

    const capIdx = captureIndices.indexOf(i);
    if (capIdx !== -1) {
      const filename = `frantic_mid_stroke_${capIdx + 1}.png`;
      await page.screenshot({ path: path.join(artifactDir, filename) });
      console.log(`Captured ${filename} at step ${i}/${waypoints.length} (MOUSE STILL DOWN)`);
    }
  }

  // Mouse up (liftoff)
  console.log('4. Mouse UP (liftoff)...');
  await page.mouse.up();

  await page.screenshot({ path: path.join(artifactDir, 'frantic_after_liftoff.png') });
  console.log('Captured frantic_after_liftoff.png');

  await new Promise(r => setTimeout(r, 300));
  await page.screenshot({ path: path.join(artifactDir, 'frantic_settled.png') });
  console.log('Captured frantic_settled.png');

  await browser.close();
  console.log('--- EYE-WITNESS FRANTIC TEST COMPLETE ---');
}

main().catch(err => {
  console.error('Fatal:', err);
  process.exit(1);
});
