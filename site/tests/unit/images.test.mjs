import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import sharp from 'sharp';
import { section, text } from './html.mjs';
import { buildCopy, dist, read, site } from './helpers.mjs';

const pt = await read(dist, 'index.html');
const en = await read(dist, 'en/index.html');
const both = [['pt', pt], ['en', en]];
const file = (url) => join(dist, url.split(' ')[0].replace('/sentinel/', ''));
const attributes = (tag) => Object.fromEntries([...tag.matchAll(/([\w-]+)="([^"]*)"/g)].map((m) => [m[1], m[2]]));
const tags = (html, name) => [...html.matchAll(new RegExp(`<${name}\\b[^>]*>`, 'g'))].map((m) => attributes(m[0]));
const pixels = (input) => sharp(input).resize(34, 60, { fit: 'fill' }).removeAlpha().raw().toBuffer();
const distance = (a, b) => a.reduce((sum, value, i) => sum + Math.abs(value - b[i]), 0) / a.length;

test('hero has its parts and button targets', () => {
  for (const [lang, html, expected] of [
    ['pt', pt, ['Para Claude Code no Linux', 'Seu agente de IA pede permissão. Você responde sem sair do que está fazendo.', 'Você aprova ou nega com um clique.', 'v9.8.7 · gratuito · código aberto (Apache-2.0)']],
    ['en', en, ['For Claude Code on Linux', 'Your AI agent asks for permission. You answer without leaving what you are doing.', 'You approve or deny with one click.', 'v9.8.7 · free · open source (Apache-2.0)']],
  ]) {
    const hero = section(html, 'hero');
    for (const part of expected) assert.ok(text(hero).includes(part), `${lang}: ${part}`);
    assert.deepEqual(
      [...hero.matchAll(/<a class="button [a-z]+" href="([^"]*)"[^>]*>([^<]*)<\/a>/g)].map((m) => [m[2], m[1]]),
      lang === 'pt'
        ? [['Instalar no Linux', '#download'], ['Ver no GitHub', 'https://github.com/MrWillian/sentinel']]
        : [['Install on Linux', '#download'], ['View on GitHub', 'https://github.com/MrWillian/sentinel']],
    );
    assert.equal(tags(hero, 'picture').length, 1);
  }
});

test('widget image has a localized alt', () => {
  for (const [html, alt] of [
    [pt, 'Widget do Sentinel com uma sessão pedindo permissão para um git push, uma rodando e três terminadas.'],
    [en, 'Sentinel widget, in Portuguese, with one session asking permission for a git push, one running and three finished.'],
  ]) {
    assert.equal(tags(section(html, 'hero'), 'img')[0].alt, alt);
  }
});

test('picture picks the capture by color scheme', async () => {
  const dark = await pixels(join(site, 'src/assets/widget-dark.png'));
  const light = await pixels(join(site, 'src/assets/widget-light.png'));
  assert.ok(distance(dark, light) > 60, 'the two captures differ');
  for (const [lang, html] of both) {
    const hero = section(html, 'hero');
    const candidates = [...tags(hero, 'source'), ...tags(hero, 'img')];
    for (const tag of candidates) {
      const shown = await pixels(file(tag.srcset));
      const isDark = tag.media === '(prefers-color-scheme: dark)';
      assert.ok(distance(shown, isDark ? dark : light) < 10, `${lang} ${tag.srcset}`);
    }
    // The browser takes the first source that matches: the dark ones come first.
    assert.deepEqual(tags(hero, 'source').map((s) => Boolean(s.media)), [true, true, false]);
  }
});

test('images are avif and webp with dimensions', async () => {
  for (const [lang, html] of both) {
    const hero = section(html, 'hero');
    for (const tag of [...tags(hero, 'source'), ...tags(hero, 'img')]) {
      for (const [density, url] of tag.srcset.split(', ').entries()) {
        const meta = await sharp(file(url)).metadata();
        const format = meta.format === 'heif' ? 'avif' : meta.format;
        assert.ok(['avif', 'webp'].includes(format), url);
        if (tag.type) assert.equal(`image/${format}`, tag.type);
        assert.deepEqual([meta.width, meta.height], [340 * (density + 1), 595 * (density + 1)], `${lang} ${url}`);
      }
    }
    for (const img of tags(html, 'img')) assert.ok(img.width && img.height, `${lang} ${img.src}`);
  }
  for (const lang of ['pt', 'en']) {
    const meta = await sharp(join(dist, `og-${lang}.png`)).metadata();
    assert.deepEqual([meta.format, meta.width, meta.height], ['png', 1200, 630]);
  }
});

test('static image fills the demo box', async (t) => {
  for (const [, html] of both) {
    const box = section(html, 'hero').match(/<div class="shot"[^>]*>([\s\S]*?)<\/div>/)[1];
    const [img] = tags(box, 'img');
    assert.deepEqual([img.width, img.height], ['340', '595']);
    assert.match(img.src, /\/_astro\/widget-light\./);
  }
  // A demonstration named in product.json takes the same box.
  const built = await buildCopy(t, {
    mutate: async (root) => {
      const path = join(root, 'src/data/product.json');
      const product = JSON.parse(await readFile(path, 'utf8'));
      await writeFile(path, JSON.stringify({ ...product, demo: 'demo.gif' }));
    },
  });
  assert.ok(built.ok, built.output);
  const box = section(await read(built.dist, 'index.html'), 'hero').match(/<div class="shot"[^>]*>([\s\S]*?)<\/div>/)[1];
  assert.deepEqual(tags(box, 'img').map((i) => [i.src, i.width, i.height]), [['/sentinel/demo.gif', '340', '595']]);
  assert.doesNotMatch(box, /<picture/);
});

test('webp fallback follows avif', () => {
  for (const [lang, html] of both) {
    const hero = section(html, 'hero');
    const order = [...tags(hero, 'source'), ...tags(hero, 'img')].map((t) => [
      t.media ? 'dark' : 'light',
      t.srcset.split(' ')[0].split('.').pop(),
    ]);
    assert.deepEqual(order, [['dark', 'avif'], ['dark', 'webp'], ['light', 'avif'], ['light', 'webp']], lang);
  }
});
