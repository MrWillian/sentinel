import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import { buildCopy, dist, files, read } from './helpers.mjs';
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
      const faq = join(root, 'src/content/pt/faq.md');
      await writeFile(faq, (await readFile(faq, 'utf8')).replace('Hoje só no Linux.', payload));
    },
  });
  assert.ok(built.ok, built.output);
  const html = await read(built.dist, 'index.html');
  assert.doesNotMatch(html, /<img src=x/);
  // A plain text, one rendered in parts around a command, and a FAQ answer.
  assert.equal(count(html, '&lt;img src=x onerror=alert(1)&gt;'), 3);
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
      'Se o Sentinel estiver parado, o agente funciona como sempre e segue as próprias regras de permissão; o Sentinel não aprova nada sozinho.',
    ],
    en: [
      'No telemetry. Sentinel only reaches GitHub when you install, check the version or update.',
      'The daemon listens only on 127.0.0.1 (port 7777, configurable) and requires a local token.',
      'If Sentinel is stopped, your agent works as usual and follows its own permission rules; Sentinel approves nothing on its own.',
    ],
  };
  for (const [html, list] of [[pt, sentences.pt], [en, sentences.en]]) {
    for (const sentence of list) assert.ok(section(html, 'security').includes(`>${escape(sentence)}<`), sentence);
  }
});

const both = [['pt', pt], ['en', en]];
const commands = (html) => [...html.matchAll(/<div class="command"[^>]*>\s*<code[^>]*>([\s\S]*?)<\/code>/g)].map((m) => text(m[1]));
const install = 'wget -qO- https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh | sh';
const beforeFaq = (html) => text(html.slice(html.indexOf('<body')).replace(/<section id="faq"[\s\S]*?<\/section>/, ''));

test('nine parts in order in both languages', () => {
  for (const [lang, html] of both) {
    const parts = [...html.matchAll(/<(header)\b|<section id="([a-z]+)"|<(footer)\b/g)].map((m) => m[1] ?? m[2] ?? m[3]);
    assert.deepEqual(
      parts,
      ['header', 'hero', 'problem', 'how', 'sessions', 'security', 'download', 'faq', 'footer'],
      lang,
    );
  }
});

test('main install command is exact in both languages', () => {
  for (const [lang, html] of both) assert.equal(commands(section(html, 'download'))[0], install, lang);
});

test('curl and pinned version notes use the release tag', () => {
  for (const [lang, html] of both) {
    const download = text(section(html, 'download'));
    assert.ok(download.includes('curl -fsSL'), lang);
    assert.ok(download.includes('SENTINEL_VERSION=v9.8.7 sh'), lang);
  }
});

test('read before running is open with manual check', () => {
  for (const [lang, html] of both) {
    const block = section(html, 'download').match(/<details open[^>]*>([\s\S]*?)<\/details>/)[1];
    assert.deepEqual(commands(block), [
      'wget -qO install-release.sh https://raw.githubusercontent.com/MrWillian/sentinel/main/install-release.sh',
      'less install-release.sh',
      'sh install-release.sh',
    ], lang);
    assert.ok(text(block).includes('sha256sum -c --ignore-missing SHA256SUMS'), lang);
  }
});

test('opening a session is promised only where it works', () => {
  for (const [html, step, answer] of [
    [
      pt,
      'Aprove, negue ou abra a sessão: no Orca, o Sentinel vai direto ao workspace; fora dele, tenta trazer o terminal para a frente.',
      'Como funciona o botão Abrir? No Orca, abre o workspace da sessão. Fora do Orca, no X11, traz o terminal para a frente, exceto em sessões dentro do tmux ou do GNU screen reanexado. No Wayland, o Sentinel não consegue trazer a janela para a frente. Se a sessão já fechou, abre um gnome-terminal com ela retomada. Com o opencode fora do Orca, mostra a pasta e o comando para retomar.',
    ],
    [
      en,
      'Approve, deny, or open the session: in Orca, Sentinel goes straight to the workspace; elsewhere, it tries to bring the terminal to the front.',
      "How does the Open button work? In Orca, it opens the session's workspace. Outside Orca, on X11, it brings the terminal to the front, except for sessions inside tmux or a reattached GNU screen. On Wayland, Sentinel cannot bring the window to the front. If the session already closed, it opens gnome-terminal with it resumed. With opencode outside Orca, it shows the folder and the command to resume.",
    ],
  ]) {
    assert.ok(text(section(html, 'how')).includes(step), text(section(html, 'how')));
    assert.ok(text(section(html, 'faq')).includes(answer), text(section(html, 'faq')));
  }
});

test('requirements list the supported system', () => {
  const shared = ['Linux x86_64', 'systemctl --user', 'D-Bus', 'wget', 'curl', 'tar', 'gzip', 'sha256sum', 'gnome-terminal', 'GTK 4.8', 'libadwaita 1.2', 'XWayland', 'Claude Code 2.1.326', 'Ubuntu 24.04', 'Debian 12', 'Ubuntu 22.04', 'Fedora', 'Arch', 'KDE'];
  for (const [lang, html] of both) {
    const table = text(section(html, 'download').match(/<table[\s\S]*?<\/table>/)[0]);
    for (const item of shared) assert.ok(table.includes(item), `${lang}: ${item}`);
  }
  assert.ok(text(section(pt, 'download')).includes('gnome-terminal (só para abrir uma sessão já fechada)'));
  assert.ok(text(section(en, 'download')).includes('gnome-terminal (only to open a session that already closed)'));
  assert.match(text(section(pt, 'download')), /Ubuntu 22\.04 não é suportado\. Fedora, Arch e KDE não foram testados/);
  assert.match(text(section(en, 'download')), /Ubuntu 22\.04 is not supported\. Fedora, Arch and KDE have not been tested/);
});

test('installer effects and sentinel commands are listed', () => {
  for (const [lang, html] of both) {
    const download = text(section(html, 'download'));
    for (const item of ['~/.local/bin', '~/.claude/settings.json', '~/.config/opencode/plugins/sentinel.js', '~/.cursor/hooks.json', 'autostart']) assert.ok(download.includes(item), `${lang}: ${item}`);
    const list = commands(section(html, 'download'));
    for (const command of ['sentinel update --check', 'sentinel update', 'sentinel uninstall']) assert.ok(list.includes(command), `${lang}: ${command}`);
    assert.ok(list.some((c) => c.endsWith('&& sentinel status')), lang);
  }
});

test('uninstall names what it removes from each agent', () => {
  assert.ok(text(section(pt, 'download')).includes('Desinstalar remove os hooks do Claude Code, o plugin do opencode, as entradas do Cursor, o serviço, o autostart, os ícones e os binários'));
  assert.ok(text(section(en, 'download')).includes('Uninstalling removes the Claude Code hooks, the opencode plugin, the Cursor entries, the service, autostart, icons and binaries'));
});

test('long requests say where they can be approved', () => {
  assert.ok(text(section(pt, 'sessions')).includes('comando longo só se aprova no widget, ou no terminal acima de 4.000 caracteres'));
  assert.ok(text(section(en, 'sessions')).includes('long commands are approved only in the widget, or in the terminal above 4,000 characters'));
});

test('both pages show the release version and link', () => {
  const link = 'href="https://github.com/MrWillian/sentinel/releases/download/v9.8.7/sentinel-v9.8.7-x86_64-linux.tar.gz"';
  for (const [html, version, date] of [
    [pt, 'Versão atual: v9.8.7.', 'Publicada em 4 de março de 2026.'],
    [en, 'Current version: v9.8.7.', 'Released on March 4, 2026.'],
  ]) {
    assert.ok(text(section(html, 'hero')).includes('v9.8.7 ·'));
    assert.ok(text(section(html, 'download')).includes(version));
    assert.ok(text(section(html, 'download')).includes(date), text(section(html, 'download')).slice(0, 300));
    assert.ok(section(html, 'download').includes(link));
  }
});

test('forbidden sentences are absent', () => {
  for (const [lang, html] of both) {
    assert.doesNotMatch(html, /nada sai da sua máquina|nothing leaves your machine|fail[- ]open/i, lang);
  }
});

test('no unsupported promises', () => {
  const forbidden = /\bmac(os)?\b|windows|aarch64|arm64|\bapt\b|flatpak|\bsnap\b|\.deb\b|\brpm\b|pacotes? assinados?|signed package|atualiza(ção)? automátic|auto(matic)?[- ]updat|\bpremium\b|\bpaid\b|\bpago\b|usuários|\busers\b|\d[\d.,]*\+? (downloads|installs|installations|instalações)|parceri|partner|endorse|apoiado por|backed by/i;
  // The FAQ is the one place that names Mac and Windows, to say they are not supported.
  for (const [lang, html] of both) assert.doesNotMatch(beforeFaq(html), forbidden, lang);
  assert.ok(text(section(pt, 'faq')).includes('Funciona no Mac ou no Windows? Hoje só no Linux.'));
  assert.ok(text(section(en, 'faq')).includes('Does it work on Mac or Windows? Today, Linux only.'));
});

test('other agents are named with what each can do', () => {
  for (const [html, entry, requirement] of [
    [
      pt,
      'Com quais agentes funciona? Com o Claude Code e o opencode v2 você aprova e nega pelo Sentinel. Com o Cursor CLI, o Sentinel só acompanha as sessões: mostra quando rodam e terminam, mas não aprova nem nega.',
      'Claude Code 2.1.326 ou mais novo; opencode v2 e Cursor CLI, opcionais',
    ],
    [
      en,
      'Which agents does it work with? With Claude Code and opencode v2 you approve and deny from Sentinel. With the Cursor CLI, Sentinel only follows your sessions: it shows when they run and finish, but does not approve or deny.',
      'Claude Code 2.1.326 or newer; opencode v2 and Cursor CLI, optional',
    ],
  ]) {
    const faq = text(section(html, 'faq'));
    assert.ok(faq.includes(entry), faq);
    assert.ok(text(section(html, 'download')).includes(requirement), requirement);
    // Only where the limits of each agent are told: head and structured data name none.
    const rest = html.replace(section(html, 'faq'), '').replace(section(html, 'download'), '');
    assert.doesNotMatch(rest, /cursor(?!:)|opencode/i);
  }
});

test('only own images are shipped', async () => {
  const own = /^(favicon\.svg|og-(pt|en)\.png|_astro\/widget-(dark|light)\.[\w-]+\.(avif|webp))$/;
  for (const file of (await files(dist)).filter((f) => /\.(png|jpe?g|gif|svg|webp|avif|ico)$/.test(f))) {
    assert.match(file, own);
  }
  for (const [lang, html] of both) {
    assert.doesNotMatch(html, /<svg|<iframe|<object|<embed|data:image/, lang);
    for (const [, value] of html.matchAll(/<(?:img|source)\b[^>]*?\bsrc(?:set)?="([^"]*)"/g)) {
      assert.match(value.split(' ')[0].replace('/sentinel/', ''), own, lang);
    }
  }
});

test('footer has links contact and trademark note', () => {
  const repo = 'https://github.com/MrWillian/sentinel';
  for (const [html, note] of [
    [pt, 'Claude Code é marca da Anthropic. Os nomes dos demais agentes pertencem aos seus donos. O Sentinel é um projeto independente.'],
    [en, 'Claude Code is a trademark of Anthropic. The names of the other agents belong to their owners. Sentinel is an independent project.'],
  ]) {
    const footer = html.match(/<footer[\s\S]*?<\/footer>/)[0];
    assert.deepEqual([...footer.matchAll(/href="([^"]*)"/g)].map((m) => m[1]), [
      repo,
      `${repo}/blob/main/LICENSE`,
      `${repo}/releases`,
      'mailto:williansoares.dev@gmail.com',
      `${repo}/issues`,
    ]);
    assert.ok(text(footer).includes(note), text(footer));
  }
});

test('faq has the six questions', () => {
  const summaries = (html) => [...section(html, 'faq').matchAll(/<summary[^>]*>([\s\S]*?)<\/summary>/g)].map((m) => text(m[1]));
  assert.deepEqual(summaries(pt), [
    'Funciona no Mac ou no Windows?',
    'Com quais agentes funciona?',
    'Como funciona o botão Abrir?',
    'Preciso de conta ou pago algo?',
    'Funciona na minha distribuição?',
    'Como desinstalo?',
  ]);
  assert.deepEqual(summaries(en), [
    'Does it work on Mac or Windows?',
    'Which agents does it work with?',
    'How does the Open button work?',
    'Do I need an account or to pay?',
    'Does it work on my distribution?',
    'How do I uninstall it?',
  ]);
});
