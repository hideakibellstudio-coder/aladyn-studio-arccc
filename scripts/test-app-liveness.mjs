import puppeteer from 'puppeteer-core';
import path from 'path';

const chromePath = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';
const artifactDir = 'C:\\Users\\HIDE\\.gemini\\antigravity\\brain\\f698084d-c698-452c-9a26-497b082efa20';

async function main() {
  console.log('[TEST] Launching Chrome...');
  const browser = await puppeteer.launch({
    executablePath: chromePath,
    headless: 'new',
    args: ['--no-sandbox', '--window-size=1600,1000'],
    defaultViewport: { width: 1600, height: 1000, deviceScaleFactor: 1 },
  });

  const page = await browser.newPage();

  page.on('console', msg => {
    console.log(`[BROWSER CONSOLE ${msg.type()}]:`, msg.text());
  });

  page.on('requestfailed', request => {
    console.log(`[REQUEST FAILED]: ${request.url()} - ${request.failure()?.errorText}`);
  });

  page.on('response', response => {
    if (response.status() >= 400) {
      console.log(`[RESPONSE ${response.status()}]: ${response.url()}`);
    }
  });

  page.on('pageerror', err => {
    console.error('[BROWSER UNCAUGHT ERROR]:', err);
  });

  page.on('error', err => {
    console.error('[BROWSER CRASH]:', err);
  });

  console.log('[TEST] Navigating to http://localhost:3000/ ...');
  await page.goto('http://localhost:3000/', { waitUntil: 'networkidle0', timeout: 15000 });
  console.log('[TEST] Page loaded.');

  // Give React a moment to render
  await new Promise(r => setTimeout(r, 1000));

  // Create document if empty
  console.log('[TEST] Creating new document...');
  await page.evaluate(() => {
    const bridge = window.__STUDIO_BRIDGE__;
    bridge.resetNewDocument(1024, 768, true);
  });

  await new Promise(r => setTimeout(r, 500));

  // Check state of bridge
  const state = await page.evaluate(() => {
    const bridge = window.__STUDIO_BRIDGE__;
    const snap = bridge.getSnapshot();
    return {
      hasOpenDoc: snap.hasOpenDocument,
      width: snap.canvasWidth,
      height: snap.canvasHeight,
      layerCount: snap.layers.length,
      layers: snap.layers.map(l => ({ uid: l.uid, name: l.name, nodeType: l.nodeType, blendMode: l.blendMode })),
      activeLayerUid: snap.activeLayerUid,
    };
  });
  console.log('[TEST] Bridge State After New Doc:', JSON.stringify(state, null, 2));

  // Click Add Group
  console.log('[TEST] Calling addGroup on bridge...');
  const addGroupRes = await page.evaluate(() => {
    try {
      const bridge = window.__STUDIO_BRIDGE__;
      const grpUid = bridge.addGroup('Pasta de Teste');
      return { success: true, grpUid, layers: bridge.getSnapshot().layers.map(l => ({ uid: l.uid, name: l.name, nodeType: l.nodeType, blendMode: l.blendMode })) };
    } catch (e) {
      return { success: false, error: String(e) };
    }
  });
  console.log('[TEST] Add Group Result:', JSON.stringify(addGroupRes, null, 2));

  await new Promise(r => setTimeout(r, 500));

  const outPath = path.join(artifactDir, 'app_liveness_check.png');
  await page.screenshot({ path: outPath });
  console.log('[TEST] Screenshot saved to:', outPath);

  await browser.close();
  console.log('[TEST] Done.');
}

main().catch(err => {
  console.error('[TEST FATAL]:', err);
  process.exit(1);
});
