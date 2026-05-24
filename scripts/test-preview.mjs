import { chromium } from 'playwright';
import { preview } from 'vite';

(async () => {
  // Start the vite preview server
  const previewServer = await preview({
    root: 'apps/hiveplane-web',
    preview: { port: 4173 }
  });
  
  previewServer.printUrls();

  const browser = await chromium.launch();
  const page = await browser.newPage();
  
  // Capture console logs from the browser
  page.on('console', msg => console.log('BROWSER CONSOLE:', msg.type(), msg.text()));
  page.on('pageerror', err => console.log('BROWSER ERROR:', err.message));

  console.log('Navigating to http://localhost:4173/llm ...');
  await page.goto('http://localhost:4173/llm', { waitUntil: 'networkidle' });
  
  const content = await page.content();
  console.log('Page loaded. Body length:', content.length);
  
  // Check if there is any content inside the root div
  const rootContent = await page.$eval('#root', el => el.innerHTML);
  console.log('#root length:', rootContent.length);
  if (rootContent.length < 50) {
     console.log('Root content is very small (blank page):', rootContent);
  }

  await browser.close();
  previewServer.httpServer.close();
})();