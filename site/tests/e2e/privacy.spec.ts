import { expect, test } from '@playwright/test';

test('no third party request and no cookie', async ({ browser, baseURL }) => {
  const origin = new URL(baseURL!).origin;
  for (const colorScheme of ['light', 'dark'] as const) {
    for (const path of ['./', 'en/']) {
      const context = await browser.newContext({ baseURL, colorScheme, locale: 'en-US' });
      const page = await context.newPage();
      const requests: string[] = [];
      context.on('request', (request) => requests.push(request.url()));
      await page.goto(path, { waitUntil: 'networkidle' });
      await page.evaluate(() => scrollTo(0, document.body.scrollHeight));
      await page.locator('button.copy').first().click();
      await page.waitForLoadState('networkidle');
      expect(requests.length).toBeGreaterThan(1);
      expect(requests.filter((url) => new URL(url).origin !== origin)).toEqual([]);
      expect(await context.cookies()).toEqual([]);
      expect(await page.evaluate(() => document.cookie)).toBe('');
      await context.close();
    }
  }
});
