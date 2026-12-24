// Draws the two share images (public/og-*.png) from the texts and the dark capture.
// `npm run capture` runs it; after a text change alone: node scripts/og.mjs
import { chromium } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { t } from '../src/i18n/index.mjs';

const data = async (path, type) =>
  `data:${type};base64,${(await readFile(new URL(path, import.meta.url))).toString('base64')}`;
const icon = await data('../public/favicon.svg', 'image/svg+xml');
const widget = await data('../src/assets/widget-dark.png', 'image/png');

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1200, height: 630 } });
for (const lang of ['pt', 'en']) {
  await page.setContent(`<!doctype html><style>
    body { margin: 0; width: 1200px; height: 630px; overflow: hidden; background: #120a26;
      color: #efecff; font: 24px/1.4 system-ui, sans-serif; }
    .brand { position: absolute; left: 72px; top: 64px; display: flex; gap: 16px; align-items: center;
      font-size: 34px; font-weight: 700; }
    h1 { position: absolute; left: 72px; top: 160px; width: 670px; margin: 0; font-size: 56px;
      line-height: 1.12; letter-spacing: -1px; }
    em { font-style: normal; color: #ffb648; }
    p { position: absolute; left: 72px; bottom: 56px; margin: 0; color: #5ad1ff; font-weight: 700; }
    .widget { position: absolute; right: 72px; top: 56px; width: 340px; border-radius: 22px;
      border: 1px solid #9fb3ff2b; }
  </style>
  <div class="brand"><img src="${icon}" width="56" height="56">${t(lang, 'nav.brand')}</div>
  <h1>${t(lang, 'hero.titleStart')}<em>${t(lang, 'hero.titleEm')}</em>${t(lang, 'hero.titleEnd')}</h1>
  <p>${t(lang, 'hero.label')}</p>
  <img class="widget" src="${widget}">`);
  await page.screenshot({ path: new URL(`../public/og-${lang}.png`, import.meta.url).pathname });
}
await browser.close();
