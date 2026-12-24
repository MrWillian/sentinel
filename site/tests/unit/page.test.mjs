import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import { buildCopy, dist, read } from './helpers.mjs';
import { escape, section, text } from './html.mjs';

const pt = await read(dist, 'index.html');
const en = await read(dist, 'en/index.html');
const count = (haystack, needle) => haystack.split(needle).length - 1;

test('english state names carry the portuguese original once', () => {
  const body = text(en.slice(en.indexOf('<body')));
  for (const [english, original] of [
    ['Asking permission', 'Pede permissão'],
    ['Waiting for you', 'Esperando você'],
    ['Running', 'Rodando'],
    ['Finished', 'Terminou'],
  ]) {
    assert.ok(body.includes(`${english} (${original})`), english);
    assert.equal(count(body, original), 1, original);
  }
  assert.doesNotMatch(text(section(pt, 'sessions')), /\(/);
});

test('language switch is a labelled nav of plain links', () => {
  for (const [html, label, current] of [[pt, 'Idioma', 'pt-BR'], [en, 'Language', 'en']]) {
    const nav = html.match(new RegExp(`<nav class="languages" aria-label="${label}"[^>]*>([\\s\\S]*?)</nav>`))[1];
    const links = [...nav.matchAll(/<a ([^>]*)>/g)].map((m) =>
      Object.fromEntries([...m[1].matchAll(/([\w-]+)="([^"]*)"/g)].map((a) => [a[1], a[2]])),
    );
    assert.deepEqual(
      links.map((l) => [l.href, l.hreflang, l.lang, l['aria-current']]),
      [
        ['/sentinel/', 'pt-BR', 'pt-BR', current === 'pt-BR' ? 'page' : undefined],
        ['/sentinel/en/', 'en', 'en', current === 'en' ? 'page' : undefined],
      ],
    );
    assert.doesNotMatch(nav, /onclick|button/);
  }
});

test('markup in a text is escaped', async (t) => {
  const payload = '<img src=x onerror=alert(1)>';
  const built = await buildCopy(t, {
    mutate: async (root) => {
      const path = join(root, 'src/i18n/pt.json');
      const texts = JSON.parse(await readFile(path, 'utf8'));
      texts['hero.label'] = payload;
      texts['security.network'] = `${payload} {cmd.version} {cmd.update}`;
      await writeFile(path, JSON.stringify(texts));
    },
  });
  assert.ok(built.ok, built.output);
  const html = await read(built.dist, 'index.html');
  assert.doesNotMatch(html, /<img src=x/);
  // A plain text and one rendered in parts, around a command.
  assert.equal(count(html, '&lt;img src=x onerror=alert(1)&gt;'), 2);
});

test('checksum warning says there is no signature', () => {
  for (const [html, detects, unsigned] of [
    [pt, 'O checksum detecta arquivo corrompido, mas não prova quem publicou', 'ainda não há assinatura'],
    [en, 'The checksum detects a corrupted file, but it does not prove who published it', 'there is no signature yet'],
  ]) {
    const security = text(section(html, 'security'));
    assert.ok(security.includes(`${detects}: ${unsigned}.`), security);
  }
});

test('confirmed security sentences are verbatim', () => {
  const sentences = {
    pt: [
      'Sem telemetria. O Sentinel só acessa o GitHub quando você instala, consulta a versão ou atualiza.',
      'O daemon só escuta em 127.0.0.1 (porta 7777, configurável) e exige um token local.',
      'Se o Sentinel estiver parado, o Claude Code funciona como sempre: o pedido de permissão aparece no terminal e nada é aprovado sozinho.',
    ],
    en: [
      'No telemetry. Sentinel only reaches GitHub when you install, check the version or update.',
      'The daemon listens only on 127.0.0.1 (port 7777, configurable) and requires a local token.',
      'If Sentinel is stopped, Claude Code works as usual: the permission prompt shows in the terminal and nothing is approved on its own.',
    ],
  };
  for (const [html, list] of [[pt, sentences.pt], [en, sentences.en]]) {
    for (const sentence of list) assert.ok(section(html, 'security').includes(`>${escape(sentence)}<`), sentence);
  }
});
