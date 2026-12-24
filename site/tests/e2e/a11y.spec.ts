import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

const paths = ['./', 'en/'];
const themes = ['light', 'dark'] as const;

async function open(page: Page, path: string, colorScheme: 'light' | 'dark') {
  await page.emulateMedia({ colorScheme });
  await page.goto(path);
  // The script has run, so the copy buttons are part of what is checked.
  await expect(page.locator('button.copy').first()).toBeVisible();
}

test('axe finds no violation', async ({ page }) => {
  for (const path of paths) {
    for (const theme of themes) {
      await open(page, path, theme);
      // Closed answers are not judged: open them all.
      await page.evaluate(() => document.querySelectorAll('details').forEach((d) => (d.open = true)));
      const { violations } = await new AxeBuilder({ page })
        .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
        .analyze();
      expect(
        violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`),
        `${path} ${theme}`,
      ).toEqual([]);
    }
  }
});

test('first tab is the skip link', async ({ page }) => {
  for (const [path, name] of [['./', 'Pular para o conteúdo'], ['en/', 'Skip to content']]) {
    await page.goto(path);
    const skip = page.getByRole('link', { name });
    await expect(skip).not.toBeInViewport();
    await page.keyboard.press('Tab');
    await expect(skip).toBeFocused();
    await expect(skip).toBeInViewport({ ratio: 1 });
    await page.keyboard.press('Enter');
    await expect(page.locator('main')).toBeFocused();
  }
});

test('every focusable shows focus', async ({ page }) => {
  for (const path of paths) {
    for (const theme of themes) {
      await open(page, path, theme);
      const total = await page.locator('a[href], button:not([hidden]), summary, [tabindex="0"]').filter({ visible: true }).count();
      expect(total).toBeGreaterThan(20);
      const reached = new Set<string>();
      for (let i = 0; i < total + 5; i++) {
        await page.keyboard.press('Tab');
        const focus = await page.evaluate(() => {
          const element = document.activeElement as HTMLElement;
          if (element === document.body) return null;
          const style = getComputedStyle(element);
          const all = [...document.querySelectorAll('*')];
          return {
            id: `${all.indexOf(element)}`,
            html: element.outerHTML.slice(0, 80),
            outline: style.outlineStyle,
            width: parseFloat(style.outlineWidth),
          };
        });
        if (!focus) break;
        reached.add(focus.id);
        expect(focus.outline, `${path} ${theme} ${focus.html}`).not.toBe('none');
        expect(focus.width, focus.html).toBeGreaterThanOrEqual(2);
      }
      // The loop really went through the whole page.
      expect(reached.size, `${path} ${theme}`).toBeGreaterThanOrEqual(total);
    }
  }
});

test('reduced motion has no animation', async ({ page }) => {
  const motion = () =>
    page.evaluate(() => ({
      scroll: getComputedStyle(document.documentElement).scrollBehavior,
      running: document.getAnimations().length,
      timed: [...document.querySelectorAll('*')].filter((e) => {
        const style = getComputedStyle(e);
        return style.animationName !== 'none' || style.transitionDuration.split(', ').some((d) => d !== '0s');
      }).length,
    }));
  await page.goto('./');
  // Without the preference the page does scroll smoothly: the rule below is what turns it off.
  expect((await motion()).scroll).toBe('smooth');
  await page.emulateMedia({ reducedMotion: 'reduce' });
  for (const path of paths) {
    await page.goto(path);
    expect(await motion(), path).toEqual({ scroll: 'auto', running: 0, timed: 0 });
  }
});
