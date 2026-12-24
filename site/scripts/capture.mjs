// Takes the widget pictures of the site from the package of a published release, never from a
// local build: the page must not show what nobody can download.
//   npm run capture              the latest release
//   npm run capture -- v0.5.0    that release
// Needs Docker and the Playwright Chromium. Writes src/assets/widget-*.png and public/og-*.png.
import { execFile } from 'node:child_process';
import { chmod, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import product from '../src/data/product.json' with { type: 'json' };
import { loadRelease } from '../src/data/release.mjs';
import { assertChecksum, assertTag, cropWindow } from './capture-steps.mjs';

const run = promisify(execFile);
const path = (relative) => fileURLToPath(new URL(relative, import.meta.url));
// The libraries of an Ubuntu 24.04 desktop (dev/perf/Dockerfile.noble).
const IMAGE = 'sentinel-perf:noble';
const SCENES = { dark: 'v3-expandido-escuro', light: 'v3-expandido-claro' };

const tag = process.argv[2] ?? (await loadRelease({ GITHUB_TOKEN: process.env.GITHUB_TOKEN }, fetch)).tag;
assertTag(tag);

async function download(name) {
  const url = `${product.links.releases}/download/${tag}/${name}`;
  const response = await fetch(url);
  if (!response.ok) throw new Error(`capture: HTTP ${response.status} for ${url}`);
  return Buffer.from(await response.arrayBuffer());
}

// The download is untrusted until checked, and its binary only ever runs in the container.
const work = await mkdtemp(join(tmpdir(), 'sentinel-capture-'));
try {
  const name = `sentinel-${tag}-x86_64-linux.tar.gz`;
  const tarball = await download(name);
  assertChecksum((await download('SHA256SUMS')).toString(), name, tarball);
  const pack = join(work, 'pack');
  const out = join(work, 'out');
  await mkdir(pack);
  await mkdir(out);
  await writeFile(join(work, name), tarball);
  await run('tar', ['-xzf', join(work, name), '-C', pack, 'sentinel-widget']);
  await chmod(join(pack, 'sentinel-widget'), 0o755);

  await run('docker', ['image', 'inspect', IMAGE]).catch(() => {
    console.log(`Building ${IMAGE}, once`);
    const context = path('../../dev/perf/');
    return run('docker', ['build', '-q', '-t', IMAGE, '-f', join(context, 'Dockerfile.noble'), context]);
  });

  const pictures = {};
  for (const [theme, scene] of Object.entries(SCENES)) {
    // Its own X server and session bus, no network: the desktop of who runs this is not touched.
    const container = `sentinel-capture-${process.pid}-${theme}`;
    // `--init`: as PID 1, `xvfb-run` never gets the signal it waits for and hangs.
    await run(
      'docker',
      [
        'run', '--rm', '--init', '--name', container, '--network', 'none',
        '-u', `${process.getuid()}:${process.getgid()}`,
        '-e', 'HOME=/tmp', '-e', 'XDG_RUNTIME_DIR=/tmp', '-e', 'GDK_SCALE=2',
        '-v', `${pack}:/pack:ro`, '-v', `${out}:/out`, IMAGE,
        'xvfb-run', '-a', '-s', '-screen 0 1920x1600x24', 'dbus-run-session', '--',
        'timeout', '60', '/pack/sentinel-widget', '--capture', scene, `/out/${theme}.png`,
      ],
      { timeout: 120_000 },
    ).catch(async (error) => {
      // The client dying does not stop the container.
      await run('docker', ['rm', '-f', container]).catch(() => {});
      throw error;
    });
    pictures[theme] = await cropWindow(await readFile(join(out, `${theme}.png`)));
  }
  // Both are good before either file changes.
  for (const [theme, data] of Object.entries(pictures)) {
    await writeFile(path(`../src/assets/widget-${theme}.png`), data);
  }
  await writeFile(path('../src/assets/widget-release.txt'), `${tag}\n`);
} finally {
  await rm(work, { recursive: true, force: true });
}

// The share images carry the dark capture.
await import('./og.mjs');
console.log(`Captured the widget of ${tag}. Look at the pictures before committing them.`);
