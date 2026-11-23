import puppeteer from 'puppeteer-core';
import fs from 'fs';
import path from 'path';

const chromePath = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';

async function main() {
  console.log('Launching Chrome...');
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

  console.log('Navigating to http://127.0.0.1:3000/ ...');
  await page.goto('http://127.0.0.1:3000/', { waitUntil: 'networkidle0' });

  const webglInfo = await page.evaluate(() => {
    const c = document.createElement('canvas');
    const gl2 = c.getContext('webgl2');
    return {
      hasWebGL2: !!gl2,
      renderer: gl2 ? gl2.getParameter(gl2.RENDERER) : null,
      vendor: gl2 ? gl2.getParameter(gl2.VENDOR) : null,
    };
  });
  console.log('WebGL info in Chrome:', webglInfo);

  const screenshotPath = path.resolve('eye-test-start.png');
  await page.screenshot({ path: screenshotPath });
  console.log('Screenshot saved to', screenshotPath);

  await browser.close();
}

main().catch(err => {
  console.error('Fatal:', err);
  process.exit(1);
});
