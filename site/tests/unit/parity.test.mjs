import assert from 'node:assert/strict';
import { readFile, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import product from '../../src/data/product.json' with { type: 'json' };
import en from '../../src/i18n/en.json' with { type: 'json' };
import { checkParity, t as text } from '../../src/i18n/index.mjs';
import pt from '../../src/i18n/pt.json' with { type: 'json' };
import { buildCopy, files, read, site } from './helpers.mjs';

const md = { pt: { 'faq.md': '## P\n\nR' }, en: { 'faq.md': '## Q\n\nA' } };

async function dropKey(root, file, key) {
  const path = join(root, 'src/i18n', file);
  const data = JSON.parse(await readFile(path, 'utf8'));
  delete data[key];
  await writeFile(path, JSON.stringify(data));
}

test('parity fails on a missing or extra key', async (t) => {
  assert.deepEqual(checkParity(pt, en, md), []);
  assert.deepEqual(checkParity({ a: 'x', b: 'y' }, { a: 'x' }, md), ['key "b" is missing in en.json']);
  assert.deepEqual(checkParity({ a: 'x' }, { a: 'x', c: 'z' }, md), ['key "c" is missing in pt.json']);

  const built = await buildCopy(t, { mutate: (root) => dropKey(root, 'en.json', 'hero.label') });
  assert.equal(built.ok, false);
  assert.match(built.output, /key "hero\.label" is missing in en\.json/);
});

test('parity fails on empty values, placeholders and blocks', async (t) => {
  assert.deepEqual(checkParity({ a: 'x' }, { a: '  ' }, md), ['key "a" is empty in en.json']);
  assert.match(
    checkParity({ a: '{version} {cmd.update}' }, { a: '{version}' }, md).join(),
    /^key "a" has different placeholders/,
  );
  // The order of the placeholders is free: sentences differ between languages.
  assert.deepEqual(checkParity({ a: '{x} {y}' }, { a: '{y} {x}' }, md), []);
  assert.deepEqual(checkParity({}, {}, { pt: md.pt, en: {} }), ['block "faq.md" is missing or empty in content/en']);
  assert.deepEqual(checkParity({}, {}, { pt: {}, en: md.en }), ['block "faq.md" is missing or empty in content/pt']);

  const built = await buildCopy(t, { mutate: (root) => rm(join(root, 'src/content/en/faq.md')) });
  assert.equal(built.ok, false);
  assert.match(built.output, /block "faq\.md" is missing or empty in content\/en/);
});

test('texts contain no command or url', async () => {
  const forbidden =
    /https?:|github\.com|@gmail|\bwget\b|\bcurl\b|\bsha256sum\b|\bsystemctl\b|\bless install|sentinel (status|version|update|uninstall)|SENTINEL_|SHA256SUMS|install-release|\.json\b|\.tar\b|~\//;
  const texts = [];
  for (const file of await files(join(site, 'src'))) {
    if (/^(i18n\/.*\.json|content\/.*\.md)$/.test(file)) texts.push(file);
  }
  assert.ok(texts.length >= 4, texts.join());
  for (const file of texts) {
    // A placeholder is the reference to product.json, not the command written by hand.
    const source = (await read(join(site, 'src'), file)).replace(/\{[A-Za-z][\w.]*\}/g, '{}');
    assert.doesNotMatch(source, forbidden, file);
  }
  // Every command and file the texts name resolves from product.json.
  for (const lang of ['pt', 'en']) {
    for (const key of Object.keys(pt)) {
      assert.doesNotMatch(text(lang, key, { version: 'v1.2.3' }), /\{[A-Za-z]/, `${lang} ${key}`);
    }
    assert.ok(text(lang, 'footer.contact').endsWith(product.contact));
  }
  assert.equal(product.contact, 'williansoares.dev@gmail.com');
  assert.equal(product.cmd.install, 'wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh');
  assert.match(text('pt', 'download.step1Note', { version: 'v1.2.3' }), /SENTINEL_VERSION=v1\.2\.3 sh\.$/);
});
