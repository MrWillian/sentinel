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
  const cases = [
    { path: './', button: 'Copiar', message: 'Não foi possível copiar; selecione o comando' },
    { path: 'en/', button: 'Copy', message: 'Could not copy; select the command' },
  ];
  // The permission denied by the browser itself, and no clipboard at all (plain http).
  for (const absent of [false, true]) {
    for (const { path, button, message } of cases) {
      const context = await browser.newContext({ baseURL });
      const page = await context.newPage();
      if (absent) {
        await page.addInitScript(() => Object.defineProperty(navigator, 'clipboard', { value: undefined }));
      } else {
        // Only the browser session makes the permission `denied`; a page session leaves `prompt`.
        const own = await (await context.newCDPSession(page)).send('Target.getTargetInfo');
        await (await browser.newBrowserCDPSession()).send('Browser.setPermission', {
          permission: { name: 'clipboard-write', allowWithoutSanitization: false },
          setting: 'denied',
          origin: new URL(baseURL!).origin,
          browserContextId: own.targetInfo.browserContextId,
        });
      }
      await page.goto(path);
      if (!absent) {
        const state = await page.evaluate(async () => (await navigator.permissions.query({ name: 'clipboard-write' as PermissionName })).state);
        expect(state).toBe('denied');
      }
      const block = page.locator('#download .command').first();
      await block.getByRole('button', { name: button }).click();
      await expect(page.locator('[aria-live="polite"]')).toHaveText(message);
      await expect.poll(() => page.evaluate(() => getSelection()!.toString())).toBe(install);
      await expect(block.getByRole('button')).toHaveText(button);
      // A second click empties the region and writes it again, or it is not read out twice.
      await page.evaluate(() => {
        const region = document.querySelector('[aria-live="polite"]')!;
        const seen: string[] = ((window as any).seen = []);
        new MutationObserver(() => seen.push(region.textContent!)).observe(region, { childList: true });
      });
      await block.getByRole('button', { name: button }).click();
      await expect.poll(() => page.evaluate(() => (window as any).seen)).toEqual(['', message]);
      await context.close();
    }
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
