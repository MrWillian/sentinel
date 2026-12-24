import { execFile } from 'node:child_process';
import { cp, mkdtemp, readdir, readFile, rm, symlink } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { basename, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

export const site = fileURLToPath(new URL('../../', import.meta.url));
export const fixture = join(site, 'tests/fixtures/release.json');
/** The build that `npm run test:unit` makes before the tests run: default URL and base. */
export const dist = join(site, 'dist');

/** Every file under `root`, as sorted paths relative to it. */
export async function files(root) {
  const entries = await readdir(root, { recursive: true, withFileTypes: true });
  return entries
    .filter((e) => e.isFile())
    .map((e) => relative(root, join(e.parentPath, e.name)))
    .sort();
}

export const read = (root, path) => readFile(join(root, path), 'utf8');

/**
 * Builds a throwaway copy of the project, so that a test can change its files or its
 * environment without touching `dist/`. The copy is removed when the test ends.
 */
export async function buildCopy(t, { env = {}, mutate } = {}) {
  const root = await mkdtemp(join(tmpdir(), 'sentinel-site-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  await cp(site, root, {
    recursive: true,
    filter: (src) => !['node_modules', 'dist', '.astro'].includes(basename(src)),
  });
  await symlink(join(site, 'node_modules'), join(root, 'node_modules'));
  await mutate?.(root);

  const clean = { ...process.env };
  for (const name of ['SITE_URL', 'SITE_BASE', 'SITE_DEPLOY']) delete clean[name];
  const run = promisify(execFile);
  const bin = join(root, 'node_modules/astro/bin/astro.mjs');
  try {
    const { stdout, stderr } = await run(process.execPath, [bin, 'build'], {
      cwd: root,
      env: { ...clean, SITE_RELEASE_FIXTURE: fixture, ...env },
    });
    return { ok: true, output: stdout + stderr, dist: join(root, 'dist') };
  } catch (error) {
    return { ok: false, output: error.stdout + error.stderr, dist: join(root, 'dist') };
  }
}
