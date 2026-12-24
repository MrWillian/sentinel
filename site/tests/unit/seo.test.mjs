import assert from 'node:assert/strict';
import { test } from 'node:test';
import { dist, files, read } from './helpers.mjs';

const root = 'https://mrwillian.github.io/sentinel/';
const pages = {
  pt: {
    file: 'index.html',
    lang: 'pt-BR',
    url: root,
    title: 'Sentinel: aprove as ações do seu agente de IA sem sair do que está fazendo',
    words: ['Claude Code', 'aprovar permissões', 'notificação', 'widget', 'Linux'],
  },
  en: {
    file: 'en/index.html',
    lang: 'en',
    url: `${root}en/`,
    title: "Sentinel: approve your AI agent's actions without leaving what you are doing",
    words: ['Claude Code', 'permission approval', 'desktop notifications', 'Linux'],
  },
};

const unescape = (text) =>
  text.replace(/&#39;|&#x27;/g, "'").replace(/&quot;|&#34;/g, '"').replace(/&amp;/g, '&');

/** The content of the one `<meta>` with this name or property. */
function meta(html, key) {
  const found = [...html.matchAll(/<meta (?:name|property)="([^"]*)" content="([^"]*)"/g)].filter(
    (m) => m[1] === key,
  );
  assert.equal(found.length, 1, key);
  return unescape(found[0][2]);
}

const each = async (check) => {
  for (const [name, page] of Object.entries(pages)) check(await read(dist, page.file), page, name);
};

test('title and description per language', async () => {
  await each((html, page) => {
    assert.equal(unescape(html.match(/<title>([^<]*)<\/title>/)[1]), page.title);
    const description = meta(html, 'description');
    for (const word of page.words) assert.ok(description.includes(word), `${word}: ${description}`);
  });
});

test('canonical and hreflang', async () => {
  await each((html, page) => {
    assert.deepEqual(
      [...html.matchAll(/<link rel="canonical" href="([^"]*)"/g)].map((m) => m[1]),
      [page.url],
    );
    assert.deepEqual(
      [...html.matchAll(/<link rel="alternate" hreflang="([^"]*)" href="([^"]*)"/g)].map((m) => [m[1], m[2]]),
      [['pt-BR', root], ['en', `${root}en/`], ['x-default', root]],
    );
  });
});

test('social card per language', async () => {
  await each((html, page, name) => {
    const description = meta(html, 'description');
    for (const prefix of ['og', 'twitter']) {
      assert.equal(meta(html, `${prefix}:title`), page.title);
      assert.equal(meta(html, `${prefix}:description`), description);
      assert.equal(meta(html, `${prefix}:image`), `${root}og-${name}.png`);
    }
    assert.equal(meta(html, 'og:url'), page.url);
    assert.equal(meta(html, 'og:type'), 'website');
    assert.equal(meta(html, 'twitter:card'), 'summary_large_image');
  });
});

test('sitemap and robots', async () => {
  const sitemap = await read(dist, 'sitemap.xml');
  const entries = [...sitemap.matchAll(/<url>([\s\S]*?)<\/url>/g)].map((m) => m[1]);
  assert.deepEqual(entries.map((e) => e.match(/<loc>([^<]*)<\/loc>/)[1]), [root, `${root}en/`]);
  for (const entry of entries) {
    assert.deepEqual(
      [...entry.matchAll(/hreflang="([^"]*)" href="([^"]*)"/g)].map((m) => [m[1], m[2]]),
      [['pt-BR', root], ['en', `${root}en/`]],
    );
  }
  assert.match(await read(dist, 'robots.txt'), new RegExp(`^Sitemap: ${root}sitemap\\.xml$`, 'm'));
});

test('software application data', async () => {
  await each((html, page) => {
    const data = JSON.parse(html.match(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/)[1]);
    assert.equal(data['@type'], 'SoftwareApplication');
    assert.equal(data.inLanguage, page.lang);
    assert.equal(data.operatingSystem, 'Linux');
    assert.equal(data.offers.price, 0);
    assert.equal(data.softwareVersion, 'v9.8.7');
    assert.equal(data.url, page.url);
  });
});

test('no web font is loaded', async () => {
  const built = await files(dist);
  assert.deepEqual(built.filter((f) => /\.(woff2?|ttf|otf|eot)$/.test(f)), []);
  let css = '';
  for (const file of built.filter((f) => /\.(css|html)$/.test(f))) {
    const text = await read(dist, file);
    assert.doesNotMatch(text, /@font-face|@import|fonts\.(googleapis|gstatic)|rel="preload"[^>]*as="font"/, file);
    css += text;
  }
  // The styles are really there, and they name the system font.
  assert.match(css, /font-family:\s*system-ui/);
});
