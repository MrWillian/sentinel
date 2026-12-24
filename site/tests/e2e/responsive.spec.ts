import { expect, test } from '@playwright/test';

test.use({ viewport: { width: 360, height: 740 } });

test('no horizontal scroll at 360 px', async ({ page }) => {
  for (const path of ['./', 'en/']) {
    await page.goto(path);
    await page.evaluate(() => document.querySelectorAll('details').forEach((d) => (d.open = true)));
    const size = await page.evaluate(() => ({
      page: document.documentElement.scrollWidth,
      view: document.documentElement.clientWidth,
      // Anything past the edge, unless a block of its own scrolls or clips it.
      outside: [...document.querySelectorAll('body *:not(code, .skip, .visually-hidden)')]
        .filter((e) => e.getBoundingClientRect().right > 360.5)
        .map((e) => e.outerHTML.slice(0, 60)),
    }));
    expect(size, path).toEqual({ page: 360, view: 360, outside: [] });
    // A long command scrolls inside its block.
    const code = page.locator('#download .command code').first();
    expect(await code.evaluate((e) => e.scrollWidth > e.clientWidth)).toBe(true);
  }
});
