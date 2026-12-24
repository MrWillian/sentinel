import { expect, test } from '@playwright/test';

test('each language has its own url and lang', async ({ page }) => {
  await page.goto('./');
  await expect(page.locator('html')).toHaveAttribute('lang', 'pt-BR');
  await expect(page.locator('h1')).toContainText('Você responde');
  await page.getByRole('navigation', { name: 'Idioma' }).getByRole('link', { name: 'EN' }).click();
  await expect(page).toHaveURL(/\/sentinel\/en\/$/);
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await expect(page.locator('h1')).toContainText('You answer');
  await page.getByRole('navigation', { name: 'Language' }).getByRole('link', { name: 'PT' }).click();
  await expect(page).toHaveURL(/\/sentinel\/$/);
});

test.describe('an english browser', () => {
  test.use({ locale: 'en-US' });

  test('no redirect for an english browser', async ({ page }) => {
    const redirects: string[] = [];
    page.on('framenavigated', (frame) => frame === page.mainFrame() && redirects.push(frame.url()));
    await page.goto('./');
    // The script has run: the hint is on screen, and the address did not change.
    await expect(page.getByRole('link', { name: 'View in English' })).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', 'pt-BR');
    expect(redirects).toEqual([expect.stringMatching(/\/sentinel\/$/)]);
  });
});

test('language switch keeps the anchor', async ({ page }) => {
  await page.goto('./#security');
  await page.getByRole('link', { name: 'EN', exact: true }).click();
  await expect(page).toHaveURL(/\/sentinel\/en\/#security$/);
  // An anchor chosen on the page counts too.
  await page.locator('.sections a[href="#download"]').click();
  await page.getByRole('link', { name: 'PT', exact: true }).click();
  await expect(page).toHaveURL(/\/sentinel\/#download$/);
});

const hint = (page: import('@playwright/test').Page) => page.getByRole('link', { name: 'View in English' });

test('language hint only on a first non portuguese visit', async ({ browser, baseURL }) => {
  const visit = async (locale: string, init?: () => void) => {
    const context = await browser.newContext({ locale, baseURL });
    const page = await context.newPage();
    const errors: Error[] = [];
    page.on('pageerror', (error) => errors.push(error));
    if (init) await page.addInitScript(init);
    await page.goto('./');
    // The copy buttons show once the script ran to the end of its work.
    await expect(page.locator('button.copy').first()).toBeVisible();
    return { context, page, errors };
  };

  const first = await visit('en-US');
  await expect(hint(first.page)).toBeVisible();
  await expect(hint(first.page)).toHaveAttribute('href', '/sentinel/en/');
  await first.page.reload();
  await expect(first.page.locator('button.copy').first()).toBeVisible();
  await expect(hint(first.page)).toBeHidden();
  await first.context.close();

  const chosen = await visit('en-US', () => localStorage.setItem('sentinel.lang', 'pt-BR'));
  await expect(hint(chosen.page)).toBeHidden();
  await chosen.context.close();

  const portuguese = await visit('pt-PT');
  await expect(hint(portuguese.page)).toBeHidden();
  await portuguese.context.close();

  const blocked = await visit('en-US', () =>
    Object.defineProperty(window, 'localStorage', {
      get: () => {
        throw new DOMException('blocked', 'SecurityError');
      },
    }),
  );
  await expect(hint(blocked.page)).toBeHidden();
  expect(blocked.errors).toEqual([]);
  await blocked.context.close();

  // Someone who came through the english page has already made the choice.
  const context = await browser.newContext({ locale: 'en-US', baseURL });
  const page = await context.newPage();
  await page.goto('en/');
  await page.goto('./');
  await expect(page.locator('button.copy').first()).toBeVisible();
  await expect(hint(page)).toBeHidden();
  await context.close();
});
