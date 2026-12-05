import { chromium } from '@playwright/test';
import bundled from '@sparticuz/chromium';
import assert from 'node:assert/strict';
const browser = await chromium.launch({ executablePath: await bundled.executablePath(), args: bundled.args, headless: true });
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 1100 }, acceptDownloads: true });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.goto(process.env.STUDIO_URL || 'http://127.0.0.1:8083/');
  await page.waitForSelector('#boot', { state: 'detached' });
  await page.waitForTimeout(600);
  await page.screenshot({ path: '/tmp/ascii-studio-desktop.png', fullPage: true });
  for (const view of ['reign', 'halftone', 'image', 'pfp', 'banner', 'shader', 'abyss']) {
    await page.locator(`.tab[data-view="${view}"]`).click();
    await page.waitForTimeout(400);
    assert.equal(await page.locator(`section[data-view="${view}"]`).isVisible(), true);
  }
  await page.locator('#pause-render').click();
  assert.match(await page.locator('#pause-render').innerText(), /Resume/);
  const download = page.waitForEvent('download');
  await page.locator('#export-frame').click();
  assert.match((await download).suggestedFilename(), /\.png$/);
  await page.locator('#pause-render').click();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.waitForTimeout(400);
  await page.screenshot({ path: '/tmp/ascii-studio-mobile.png', fullPage: true });
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true, 'mobile horizontal overflow');
  assert.deepEqual(errors, []);
  console.log('Browser smoke passed: seven views, pause/resume, PNG download, mobile overflow, no uncaught errors.');
} finally { await browser.close(); }
