import { expect, test } from '@playwright/test';

const install = 'wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh';
const pages = [
  { path: './', button: 'Copiar', done: 'Copiado' },
  { path: 'en/', button: 'Copy', done: 'Copied' },
];

test.describe('with the clipboard allowed', () => {
  test.use({ permissions: ['clipboard-read', 'clipboard-write'] });

  test('copy writes the command and announces it', async ({ page }) => {
    for (const { path, button, done } of pages) {
      await page.goto(path);
      await page.evaluate(() => navigator.clipboard.writeText('before'));
      const block = page.locator('#download .command').first();
      await block.getByRole('button', { name: button }).click();
      await expect(page.locator('[aria-live="polite"]')).toHaveText(done);
      await expect(block.getByRole('button')).toHaveText(done);
      expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(install);
      await expect(block.getByRole('button')).toHaveText(button);
    }
  });
});

test('denied clipboard selects the command', async ({ browser, baseURL }) => {
  const broken = [
    // Denied by the browser.
    () => {
      navigator.clipboard.writeText = () => Promise.reject(new DOMException('denied', 'NotAllowedError'));
    },
    // Not there at all, as on a plain http origin.
    () => Object.defineProperty(navigator, 'clipboard', { value: undefined }),
  ];
  for (const init of broken) {
    const context = await browser.newContext({ baseURL });
    const page = await context.newPage();
    await page.addInitScript(init);
    await page.goto('./');
    const block = page.locator('#download .command').first();
    await block.getByRole('button', { name: 'Copiar' }).click();
    await expect.poll(() => page.evaluate(() => getSelection()!.toString())).toBe(install);
    await expect(page.locator('[aria-live="polite"]')).toHaveText('');
    await expect(block.getByRole('button')).toHaveText('Copiar');
    await context.close();
  }
});

test.describe('without javascript', () => {
  test.use({ javaScriptEnabled: false });

  test('without javascript commands show and copy is hidden', async ({ page }) => {
    for (const { path } of pages) {
      await page.goto(path);
      const commands = page.locator('.command code');
      expect(await commands.count()).toBe(8);
      for (const command of await commands.all()) await expect(command).toBeVisible();
      await expect(commands.first()).toHaveText(install);
      for (const button of await page.locator('button.copy').all()) await expect(button).toBeHidden();
      await expect(page.getByRole('link', { name: 'View in English' })).toBeHidden();
      // The language switch is a plain link.
      await page.locator('.languages a:not([aria-current])').click();
      await expect(page.locator('h1')).toBeVisible();
    }
  });
});
