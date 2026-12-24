/** What the site's workflow may do, read from the file and, for its scripts, run. */
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { parse } from 'yaml';
import { site } from './helpers.mjs';

const repository = join(site, '..');
const source = await readFile(join(repository, '.github/workflows/site.yml'), 'utf8');
const workflow = parse(source);
const { jobs } = workflow;
const step = (job, name) => jobs[job].steps.find((s) => s.name === name || s.uses?.startsWith(`${name}@`));
const onMain = "github.ref == 'refs/heads/main'";

/**
 * Whether an `if:` of this workflow holds; only `==`, `!=` and `&&` are used in them.
 * Actions compares strings ignoring case, so both sides are lowercased here.
 */
function holds(condition, { event, ref = 'refs/heads/main', publish = '' }) {
  return new Function('github', 'vars', `return ${condition.replace(/'[^']*'/g, (text) => text.toLowerCase())};`)(
    { event_name: event.toLowerCase(), ref: ref.toLowerCase() },
    { SITE_PUBLISH: publish.toLowerCase() },
  );
}

/** Runs the `run:` of a step as the runner does, and says whether it passed. */
function shell(script, env, cwd) {
  try {
    execFileSync('bash', ['-e', '-o', 'pipefail', '-c', script], { env: { ...process.env, ...env }, cwd, stdio: 'pipe' });
    return true;
  } catch {
    return false;
  }
}

/**
 * The `site` output of the `changes` job for a pull request that writes `paths`, deletes
 * `remove` and renames `move`, on top of a base commit that holds `existing`.
 */
async function changes(t, event, paths, { existing = [], remove = [], move = [], base: from } = {}) {
  const root = await mkdtemp(join(tmpdir(), 'sentinel-changes-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const git = (...args) =>
    execFileSync('git', ['-C', root, '-c', 'user.email=t@t', '-c', 'user.name=t', ...args], { stdio: 'pipe' })
      .toString()
      .trim();
  const write = async (path, content) => {
    await mkdir(dirname(join(root, path)), { recursive: true });
    await writeFile(join(root, path), content);
  };
  git('init', '-q');
  // Long enough, and different per file, for git to see a move as a rename.
  for (const path of existing) await write(path, `${path}\n`.repeat(20));
  git('add', '-A');
  git('commit', '-q', '--allow-empty', '-m', 'base');
  const base = git('rev-parse', 'HEAD');
  for (const path of paths) await write(path, 'x');
  for (const path of remove) await rm(join(root, path));
  for (const [from, to] of move) {
    await mkdir(dirname(join(root, to)), { recursive: true });
    git('mv', from, to);
  }
  git('add', '-A');
  git('commit', '-q', '--allow-empty', '-m', 'change');
  const output = join(root, 'output');
  assert.ok(shell(step('changes', 'Does this run build the site?').run, { EVENT: event, BASE: from ?? base, GITHUB_OUTPUT: output }, root));
  return (await readFile(output, 'utf8')).trim();
}

test('pull requests build and never deploy', async (t) => {
  assert.deepEqual(workflow.on.pull_request, { branches: ['main'] });
  for (const path of ['site/src/i18n/pt.json', '.github/workflows/site.yml']) {
    assert.equal(await changes(t, 'pull_request', [path]), 'site=true', path);
  }
  // A pull request that leaves the site alone skips the build, and with it the release API.
  for (const path of ['src/main.rs', 'docs/site/x.md', '.github/workflows/ci.yml']) {
    assert.equal(await changes(t, 'pull_request', [path]), 'site=false', path);
  }
  assert.equal(jobs.build.if, "needs.changes.outputs.site == 'true'");
  for (const condition of [jobs.deploy.if, step('build', 'actions/upload-pages-artifact').if]) {
    assert.equal(holds(condition, { event: 'pull_request', publish: 'true' }), false, condition);
    assert.equal(holds(condition, { event: 'pull_request', ref: 'refs/pull/1/merge', publish: 'true' }), false);
  }
});

test('moves and unusual names still build the site', async (t) => {
  const inside = 'site/src/i18n/en.json';
  const outside = 'docs/en.json';
  const cases = {
    'moved out of site/': { existing: [inside], move: [[inside, outside]] },
    'moved into site/': { existing: [outside], move: [[outside, inside]] },
    'workflow renamed': { existing: ['.github/workflows/site.yml'], move: [['.github/workflows/site.yml', 'docs/site.yml']] },
  };
  // git quotes these in its plain output, so the path no longer starts with `site/`.
  for (const name of ['site/ação.md', 'site/with space.md', 'site/"quoted".md']) {
    cases[`created ${name}`] = { paths: [name] };
    cases[`edited ${name}`] = { existing: [name], paths: [name] };
    cases[`deleted ${name}`] = { existing: [name], remove: [name] };
  }
  for (const [label, { paths = [], ...change }] of Object.entries(cases)) {
    assert.equal(await changes(t, 'pull_request', paths, change), 'site=true', label);
  }
  assert.equal(await changes(t, 'pull_request', [], { existing: ['docs/ação.md'], move: [['docs/ação.md', 'docs/b.md']] }), 'site=false');
  // A diff that fails proves nothing about site/, so it builds.
  assert.equal(await changes(t, 'pull_request', [], { base: '0'.repeat(40) }), 'site=true');
});

test('release workflow dispatches the site on main', async () => {
  const release = parse(await readFile(join(repository, '.github/workflows/release.yml'), 'utf8'));
  const job = release.jobs.site;
  assert.equal(job.needs, 'publish');
  assert.deepEqual(job.permissions, { actions: 'write' });
  assert.equal(job.steps.length, 1);
  assert.equal(job.steps[0].uses, undefined, 'no checkout');
  assert.deepEqual(job.steps[0].env, { GH_TOKEN: '${{ github.token }}' });
  assert.equal(job.steps[0].run, 'gh workflow run site.yml --repo "$GITHUB_REPOSITORY" --ref main');
  assert.ok('workflow_dispatch' in workflow.on);
});

test('main push and manual run deploy when allowed', async (t) => {
  assert.deepEqual(workflow.on.push, { branches: ['main'], paths: ['site/**', '.github/workflows/site.yml'] });
  for (const event of ['push', 'workflow_dispatch']) {
    assert.equal(await changes(t, event, []), 'site=true', event);
    assert.equal(holds(jobs.deploy.if, { event, publish: 'true' }), true, event);
    assert.equal(holds(step('build', 'actions/upload-pages-artifact').if, { event }), true, event);
  }
  assert.ok(step('deploy', 'actions/deploy-pages'));
  assert.equal(step('build', 'actions/upload-pages-artifact').with.path, 'site/dist');
});

test('a published release redispatches on main', async (t) => {
  assert.deepEqual(workflow.on.release, { types: ['published'] });
  assert.equal(await changes(t, 'release', ['site/a']), 'site=false');
  assert.equal(jobs.redispatch.if, "github.event_name == 'release'");
  assert.deepEqual(jobs.redispatch.permissions, { actions: 'write' });
  assert.deepEqual(jobs.redispatch.steps.map((s) => [s.env, s.run]), [
    [{ GH_TOKEN: '${{ github.token }}' }, 'gh workflow run site.yml --repo "$GITHUB_REPOSITORY" --ref main'],
  ]);
});

test('deploy needs SITE_PUBLISH', () => {
  for (const publish of ['', 'false', 'TRUE ', '1']) {
    assert.equal(holds(jobs.deploy.if, { event: 'push', publish }), false, JSON.stringify(publish));
  }
  for (const publish of ['true', 'TRUE']) {
    assert.equal(holds(jobs.deploy.if, { event: 'push', publish }), true, publish);
  }
  // Only the deploy reads it: the rest of the workflow passes without it.
  assert.equal(source.split('vars.SITE_PUBLISH').length - 1, 1);
});

test('deploy only from main', () => {
  for (const ref of ['refs/heads/other', 'refs/tags/v9.8.7']) {
    assert.equal(holds(jobs.deploy.if, { event: 'workflow_dispatch', ref, publish: 'true' }), false, ref);
  }
  assert.ok(jobs.deploy.if.startsWith(onMain));
});

test('deploy depends on a green build', () => {
  assert.equal(jobs.deploy.needs, 'build');
  // A status function in the condition would let it run after a failed build.
  assert.doesNotMatch(jobs.deploy.if, /always|failure|cancelled|success/);
  for (const s of jobs.build.steps) assert.equal(s['continue-on-error'], undefined);
});

test('site gate always reports', () => {
  const gate = jobs['site-gate'];
  assert.equal(gate.if, 'always()');
  assert.deepEqual(gate.needs, ['changes', 'build']);
  const run = (CHANGES, SITE, BUILD) => shell(gate.steps[0].run, { CHANGES, SITE, BUILD });
  assert.equal(run('success', 'true', 'success'), true);
  assert.equal(run('success', 'false', 'skipped'), true, 'a pull request that leaves the site alone');
  for (const build of ['failure', 'cancelled', 'skipped']) assert.equal(run('success', 'true', build), false, build);
  for (const result of ['failure', 'cancelled']) assert.equal(run(result, '', 'skipped'), false, result);
});

test('site actions are pinned and least privileged', () => {
  const uses = [...source.matchAll(/uses: (\S+)/g)].map((m) => m[1]);
  assert.ok(uses.length >= 5);
  for (const action of uses) assert.match(action, /@[0-9a-f]{40}$/);
  assert.deepEqual(workflow.permissions, { contents: 'read' });
  assert.deepEqual(
    Object.fromEntries(Object.entries(jobs).filter(([, j]) => j.permissions).map(([name, j]) => [name, j.permissions])),
    { deploy: { pages: 'write', 'id-token': 'write' }, redispatch: { actions: 'write' } },
  );
  assert.equal(jobs.deploy.environment.name, 'github-pages');
  assert.deepEqual(jobs.deploy.concurrency, { group: 'pages', 'cancel-in-progress': false });
});

test('the published build refuses the test fixture', () => {
  const { steps } = jobs.build;
  const upload = steps.findIndex((s) => s.uses?.startsWith('actions/upload-pages-artifact@'));
  // The last thing to write dist/ before it is uploaded is this build.
  const published = steps[upload - 1];
  assert.equal(published.run, 'npm run build');
  assert.equal(published.env.SITE_DEPLOY, '1');
  for (const env of [workflow.env, jobs.build.env, published.env]) assert.equal(env?.SITE_RELEASE_FIXTURE, undefined);
  assert.doesNotMatch(source, /GITHUB_ENV/);
});

test('package script and cargo workspace ignore the site', async () => {
  const read = (path) => readFile(join(repository, path), 'utf8');
  assert.match(await read('Cargo.toml'), /members = \[(?![^\]]*site)/);
  assert.doesNotMatch(await read('dev/package.sh'), /\bsite\b/);
});
