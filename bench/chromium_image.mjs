// What spatie/browsershot does for screenshots: puppeteer + headless Chromium.
import puppeteer from 'puppeteer-core';

const [, , input, output] = process.argv;
const browser = await puppeteer.launch({
  executablePath: process.env.PUPPETEER_EXECUTABLE_PATH,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--disable-gpu'],
});
const page = await browser.newPage();
await page.setViewport({ width: 1024, height: 768 });
await page.goto('file://' + input, { waitUntil: 'networkidle0' });
await page.screenshot({ path: output, fullPage: true });
await browser.close();
