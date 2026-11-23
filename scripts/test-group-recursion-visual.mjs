import puppeteer from 'puppeteer-core';

const chromePath = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';

async function main() {
  console.log('Launching browser to verify recursive group hierarchy...');
  const browser = await puppeteer.launch({
    executablePath: chromePath,
    headless: true,
    args: ['--no-sandbox', '--disable-setuid-sandbox'],
  });

  const page = await browser.newPage();
  await page.setViewport({ width: 1440, height: 900 });

  await page.goto('http://localhost:3000', { waitUntil: 'networkidle0', timeout: 15000 });

  console.log('Page loaded. Opening demonstration artwork document...');
  // Click on "Abrir Ilustração Demonstrativa" or "Criar Novo Documento..."
  const buttons = await page.$$('button');
  for (const btn of buttons) {
    const text = await page.evaluate(el => el.textContent, btn);
    if (text && text.includes('Ilustração Demonstrativa')) {
      console.log('Found Demo button! Clicking...');
      await btn.click();
      break;
    }
  }

  // Wait for document to load and layers panel to populate
  await new Promise(r => setTimeout(r, 1200));

  // Verify layers secondary bar
  await page.waitForSelector('[data-testid="layers-secondary-bar"]', { timeout: 8000 });
  console.log('Layers secondary bar active!');

  // Click on FolderPlus to create Folder 1
  const folderBtn = await page.$('button[aria-label="Nova Pasta"]');
  if (folderBtn) {
    console.log('Clicking Nova Pasta...');
    await folderBtn.click();
    await new Promise((r) => setTimeout(r, 600));
  }

  // Now Folder 1 is active. Click Nova Camada to create a layer inside Folder 1
  const addLayerBtn = await page.$('button[aria-label="Nova Camada"]');
  if (addLayerBtn) {
    console.log('Clicking Nova Camada (with Folder active)...');
    await addLayerBtn.click();
    await new Promise((r) => setTimeout(r, 600));
  }

  // Select the Folder again
  const groupRows = await page.$$('span');
  for (const span of groupRows) {
    const text = await page.evaluate(el => el.textContent, span);
    if (text && (text.includes('Group') || text.includes('Pasta'))) {
      await span.click();
      break;
    }
  }
  await new Promise((r) => setTimeout(r, 400));

  // Click Nova Pasta to create a nested subfolder
  if (folderBtn) {
    console.log('Clicking Nova Pasta to create nested subfolder...');
    await folderBtn.click();
    await new Promise((r) => setTimeout(r, 600));
  }

  // Click Nova Camada inside nested subfolder
  if (addLayerBtn) {
    console.log('Clicking Nova Camada inside nested subfolder...');
    await addLayerBtn.click();
    await new Promise((r) => setTimeout(r, 600));
  }

  const expandedScreenshot = 'C:/Users/HIDE/.gemini/antigravity/brain/f698084d-c698-452c-9a26-497b082efa20/recursive_group_hierarchy_expanded.png';
  await page.screenshot({ path: expandedScreenshot });
  console.log('Saved expanded hierarchy screenshot:', expandedScreenshot);

  // Now click on the Chevron of the top-most folder to test collapse
  const chevrons = await page.$$('button[aria-label*="Toggle Expand"]');
  if (chevrons.length > 0) {
    console.log('Clicking collapse chevron on root group...');
    await chevrons[0].click();
    await new Promise((r) => setTimeout(r, 600));
  }

  const collapsedScreenshot = 'C:/Users/HIDE/.gemini/antigravity/brain/f698084d-c698-452c-9a26-497b082efa20/recursive_group_hierarchy_collapsed.png';
  await page.screenshot({ path: collapsedScreenshot });
  console.log('Saved collapsed hierarchy screenshot:', collapsedScreenshot);

  await browser.close();
  console.log('Visual test completed successfully!');
}

main().catch((err) => {
  console.error('Test failed:', err);
  process.exit(1);
});
