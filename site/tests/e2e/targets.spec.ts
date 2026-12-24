import { expect, test } from '@playwright/test';

// WCAG 2.2 AA, 2.5.8. A link inside a sentence is exempt; everything else that can be
// pressed offers 24x24 px.
test('targets are at least 24 px', async ({ browser, baseURL }) => {
  for (const width of [1280, 360]) {
    for (const path of ['./', 'en/']) {
      // An english browser on a first visit also sees the language hint.
      const context = await browser.newContext({ baseURL, locale: 'en-US', viewport: { width, height: 800 } });
      const page = await context.newPage();
      await page.goto(path);
      await expect(page.locator('button.copy').first()).toBeVisible();
      await page.evaluate(() => document.querySelectorAll('details').forEach((d) => (d.open = true)));
      // The skip link only exists on screen while it has the focus.
      await page.keyboard.press('Tab');
      const measured = await page.evaluate(() =>
        [...document.querySelectorAll('a[href], button, summary')]
          .filter((e) => e.getClientRects().length)
          .filter((e) => {
            const paragraph = e.matches('a') ? e.closest('p') : null;
            // Running text: the paragraph says something besides its links.
            const others = paragraph && [...paragraph.childNodes].some(
              (node) => !(node instanceof HTMLAnchorElement) && node.textContent!.trim(),
            );
            return !others;
          })
          .map((e) => {
            const box = e.getBoundingClientRect();
            return { name: e.textContent!.trim(), width: box.width, height: box.height };
          }),
      );
      // Skip link, 4 sections, 2 languages, 2 hero buttons, copy buttons, FAQ and footer.
      expect(measured.length).toBeGreaterThan(25);
      for (const name of ['PT', 'EN', 'GitHub']) expect(measured.map((m) => m.name)).toContain(name);
      expect(
        measured.filter((m) => m.width < 24 || m.height < 24),
        `${path} at ${width}`,
      ).toEqual([]);
      await context.close();
    }
  }
});
