// What spatie/browsershot does under the hood: puppeteer + headless Chromium.
import puppeteer from 'puppeteer-core';

const [, , input, output] = process.argv;
const browser = await puppeteer.launch({
  executablePath: process.env.PUPPETEER_EXECUTABLE_PATH,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--disable-gpu'],
});
const page = await browser.newPage();
await page.goto('file://' + input, { waitUntil: 'networkidle0' });
await page.pdf({ path: output, format: 'A4', printBackground: true, preferCSSPageSize: true });
await browser.close();
