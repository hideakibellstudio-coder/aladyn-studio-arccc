import puppeteer from 'puppeteer-core';
import path from 'path';

const chromePath = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';
const artifactDir = 'C:\\Users\\HIDE\\.gemini\\antigravity\\brain\\f698084d-c698-452c-9a26-497b082efa20';

async function main() {
  const browser = await puppeteer.launch({
    executablePath: chromePath,
    headless: 'new',
    args: ['--no-sandbox', '--window-size=1600,1000'],
    defaultViewport: { width: 1600, height: 1000, deviceScaleFactor: 1 },
  });

  const page = await browser.newPage();
  await page.goto('http://127.0.0.1:3000/', { waitUntil: 'networkidle0' });

  // Create document and set zoom to 0.25 (25%)
  await page.evaluate(() => {
    const bridge = window.__STUDIO_BRIDGE__;
    bridge.resetNewDocument(4000, 4000, true);
  });

  // Give React a moment to render CanvasViewport
  await new Promise(r => setTimeout(r, 200));

  // Dispatch wheel events on the canvas viewport to zoom out to 0.25
  const viewportBox = await page.evaluate(() => {
    const el = document.querySelector('[data-testid="studio-canvas-viewport"]');
    const r = el.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  });

  for (let i = 0; i < 8; i++) {
    await page.mouse.move(viewportBox.x, viewportBox.y);
    await page.mouse.wheel({ deltaY: 100 });
    await new Promise(r => setTimeout(r, 50));
  }

  await new Promise(r => setTimeout(r, 300));

  const outPath = path.join(artifactDir, 'canvas_clean_flat_dark_workspace.png');
  await page.screenshot({ path: outPath });
  console.log('Saved to', outPath);

  await browser.close();
}

main().catch(err => {
  console.error(err);
  process.exit(1);
});
