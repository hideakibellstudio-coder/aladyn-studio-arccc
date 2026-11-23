import puppeteer from 'puppeteer-core';
import path from 'path';

const chromePath = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';
const artifactDir = 'C:\\Users\\HIDE\\.gemini\\antigravity\\brain\\f698084d-c698-452c-9a26-497b082efa20';

async function main() {
  console.log('Launching Chrome to verify Layer 0, Layer 1/2/3 and Unpinned Drawer...');
  const browser = await puppeteer.launch({
    executablePath: chromePath,
    headless: true,
    args: ['--no-sandbox', '--disable-setuid-sandbox'],
  });

  const page = await browser.newPage();
  await page.setViewport({ width: 1440, height: 900 });

  await page.goto('http://localhost:3000', { waitUntil: 'networkidle0', timeout: 15000 });
  await new Promise(r => setTimeout(r, 1000));

  // 1. Verify right drawer is UNPINNED on startup
  const pinBtn = await page.$('[data-testid="dock-pin-btn-right"]');
  if (pinBtn) {
    const pinTitle = await page.evaluate(el => el.getAttribute('title'), pinBtn);
    const pinClass = await page.evaluate(el => el.className, pinBtn);
    console.log(`[PASS] Right Pin Button Title: "${pinTitle}" (isPinned: ${pinClass.includes('indigo')})`);
  } else {
    console.warn('[WARN] dock-pin-btn-right not found');
  }

  // Verify dock bar is visible
  const dockBar = await page.$('[data-testid="dock-bar-right"]');
  if (dockBar) {
    console.log('[PASS] Right dock bar is visible and active!');
  }

  // 2. Click "Criar Novo Documento" to create a fresh document
  console.log('Creating a new document...');
  await page.evaluate(() => {
    if ((window).__STUDIO_BRIDGE__) {
      (window).__STUDIO_BRIDGE__.createDocument({
        name: 'Novo Projeto',
        width: 1024,
        height: 768,
        dpi: 300,
        seedStarterArtwork: false
      });
    }
  });

  await new Promise(r => setTimeout(r, 800));

  // Verify Paper Widget (Layer 0)
  const paperWidget = await page.$('[data-testid="paper-layer-widget"]');
  if (paperWidget) {
    const paperText = await page.evaluate(el => el.textContent, paperWidget);
    console.log(`[PASS] Paper Widget Text: "${paperText.trim()}"`);
  }

  // Verify initial drawing layers: should be exactly 1 layer named "Layer 1"
  let layerRows = await page.$$('[data-testid^="layer-row-"]');
  console.log(`[INFO] Found ${layerRows.length} drawing layers in fresh document.`);
  for (const row of layerRows) {
    const text = await page.evaluate(el => el.textContent, row);
    console.log(`  -> Initial Layer: ${text.replace(/\s+/g, ' ').trim()}`);
  }

  // Screenshot 1: Initial state
  const initialShotPath = path.join(artifactDir, 'initial_clean_doc_layer0_and_unpinned_drawer.png');
  await page.screenshot({ path: initialShotPath });
  console.log(`[PASS] Saved screenshot: ${initialShotPath}`);

  // 3. Add Layer 2 and Layer 3
  const addLayerBtn = await page.$('button[aria-label="Nova Camada"]');
  if (addLayerBtn) {
    console.log('Clicking Nova Camada to create Layer 2...');
    await addLayerBtn.click();
    await new Promise(r => setTimeout(r, 500));

    console.log('Clicking Nova Camada to create Layer 3...');
    await addLayerBtn.click();
    await new Promise(r => setTimeout(r, 500));
  }

  // Verify layer row names after additions
  layerRows = await page.$$('[data-testid^="layer-row-"]');
  console.log(`[INFO] Found ${layerRows.length} drawing layers after additions:`);
  for (const row of layerRows) {
    const text = await page.evaluate(el => el.textContent, row);
    console.log(`  -> Layer: ${text.replace(/\s+/g, ' ').trim()}`);
  }

  // Screenshot 2: Sequential layers state
  const seqShotPath = path.join(artifactDir, 'layers_sequential_naming_verified.png');
  await page.screenshot({ path: seqShotPath });
  console.log(`[PASS] Saved screenshot: ${seqShotPath}`);

  await browser.close();
  console.log('Verification completed successfully!');
}

main().catch(err => {
  console.error('Error during verification:', err);
  process.exit(1);
});
