import assert from 'node:assert/strict';
import { test } from 'node:test';
import { buildCopy, dist, files, read } from './helpers.mjs';

/** Every URL a built file points at: attributes in HTML, `<loc>` and alternates in XML. */
async function urls(root) {
  const found = [];
  for (const file of await files(root)) {
    if (!/\.(html|xml|txt|css)$/.test(file)) continue;
    const text = await read(root, file);
    for (const m of text.matchAll(
      /\b(?:href|src|srcset)="([^"]*)"|\bcontent="((?:https?:\/\/|\/)[^"]*)"|<loc>([^<]*)<\/loc>|url\(["']?([^)"']+)|^Sitemap: (\S+)/gm,
    )) {
      const value = m[1] ?? m[2] ?? m[3] ?? m[4] ?? m[5];
      for (const candidate of value.split(',')) found.push({ file, url: candidate.trim().split(' ')[0] });
    }
  }
  return found;
}

/** The URLs that belong to the site itself: root-relative, or on the configured origin. */
const own = (list, origin) =>
  list.filter(({ url }) => url.startsWith('/') || url.startsWith(origin));

test('site base is applied everywhere', async (t) => {
  const built = await buildCopy(t, { env: { SITE_URL: 'https://example.test', SITE_BASE: '/outra' } });
  assert.ok(built.ok, built.output);
  const list = await urls(built.dist);
  const mine = own(list, 'https://example.test');
  assert.ok(mine.length >= 4, JSON.stringify(list));
  for (const { file, url } of mine) {
    assert.match(url, /^(https:\/\/example\.test)?\/outra\//, `${file}: ${url}`);
  }
  assert.doesNotMatch(JSON.stringify(list), /mrwillian\.github\.io|"\/sentinel\//);
  const home = await read(built.dist, 'index.html');
  assert.match(home, /<link rel="canonical" href="https:\/\/example\.test\/outra\/"/);
  assert.match(home, /href="\/outra\/en\/"/);
  // The sitemap and the file that points to it follow the base too.
  const sitemap = await read(built.dist, 'sitemap.xml');
  assert.deepEqual(
    [...sitemap.matchAll(/<loc>([^<]*)<\/loc>/g)].map((m) => m[1]),
    ['https://example.test/outra/', 'https://example.test/outra/en/'],
  );
  assert.match(await read(built.dist, 'robots.txt'), /^Sitemap: https:\/\/example\.test\/outra\/sitemap\.xml$/m);
});

test('root base has no double slash', async (t) => {
  const built = await buildCopy(t, { env: { SITE_BASE: '/' } });
  assert.ok(built.ok, built.output);
  const mine = own(await urls(built.dist), 'https://mrwillian.github.io');
  assert.ok(mine.length >= 4);
  for (const { file, url } of mine) {
    assert.doesNotMatch(url.replace(/^https:\/\//, ''), /\/\//, `${file}: ${url}`);
  }
  assert.match(await read(built.dist, 'index.html'), /href="\/en\/"/);
});

test('default url and base', async () => {
  const pt = await read(dist, 'index.html');
  const en = await read(dist, 'en/index.html');
  assert.match(pt, /<link rel="canonical" href="https:\/\/mrwillian\.github\.io\/sentinel\/"/);
  assert.match(en, /<link rel="canonical" href="https:\/\/mrwillian\.github\.io\/sentinel\/en\/"/);
  assert.match(pt, /href="\/sentinel\/en\/"/);
  assert.match(en, /href="\/sentinel\/"/);
});

test('build is static with both pages', async () => {
  const built = await files(dist);
  assert.ok(built.includes('index.html') && built.includes('en/index.html'), built.join());
  // Nothing a server would have to run.
  assert.deepEqual(built.filter((f) => /\.(mjs|cjs)$|^(server|_worker)/.test(f)), []);
  assert.match(await read(dist, 'index.html'), /<html lang="pt-BR"/);
  assert.match(await read(dist, 'en/index.html'), /<html lang="en"/);
});
