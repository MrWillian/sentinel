import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import { loadRelease, parseRelease } from '../../src/data/release.mjs';
import { buildCopy, dist, fixture, read } from './helpers.mjs';

const body = JSON.parse(await readFile(fixture, 'utf8'));
const API = 'https://api.github.com/repos/MrWillian/sentinel/releases/latest';
const answer = (value, status = 200) => async () =>
  new Response(typeof value === 'string' ? value : JSON.stringify(value), { status });
const without = (name) => ({ ...body, assets: body.assets.filter((a) => a.name !== name) });

test('release gives tag date and tarball', async () => {
  const expected = {
    tag: 'v9.8.7',
    date: '2026-03-04T12:00:00Z',
    tarballUrl:
      'https://github.com/MrWillian/sentinel/releases/download/v9.8.7/sentinel-v9.8.7-x86_64-linux.tar.gz',
  };
  assert.deepEqual(parseRelease(body), expected);

  const asked = [];
  const fetch = async (url, init) => {
    asked.push({ url, authorization: init.headers.Authorization });
    return answer(body)();
  };
  assert.deepEqual(await loadRelease({ GITHUB_TOKEN: 'abc' }, fetch), expected);
  assert.deepEqual(await loadRelease({}, fetch), expected);
  assert.deepEqual(asked, [
    { url: API, authorization: 'Bearer abc' },
    { url: API, authorization: undefined },
  ]);
  // The build itself reads the release: a page carries its tag.
  assert.match(await read(dist, 'index.html'), /v9\.8\.7/);
});

test('bad release responses fail the build', async (t) => {
  const cases = [
    [answer({ message: 'boom' }, 500), /HTTP 500/],
    [answer('<html>'), /not valid JSON/],
    [answer({ ...body, tag_name: '9.8.7' }), /tag "9\.8\.7" is not vX\.Y\.Z/],
    [answer({ ...body, tag_name: 'v9.8.7-rc1' }), /is not vX\.Y\.Z/],
    [answer({ ...body, published_at: null }), /no publication date/],
    [answer(without('sentinel-v9.8.7-x86_64-linux.tar.gz')), /has no sentinel-v9\.8\.7-x86_64-linux\.tar\.gz/],
    [answer(without('SHA256SUMS')), /has no SHA256SUMS/],
    [async () => { throw new TypeError('fetch failed'); }, /request failed: fetch failed/],
  ];
  for (const [fetch, cause] of cases) {
    await assert.rejects(loadRelease({}, fetch), cause);
  }

  // A server that never answers: still waiting just before 10 s, failed at 10 s.
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const silent = (_url, { signal }) =>
    new Promise((_resolve, reject) => signal.addEventListener('abort', () => reject(signal.reason)));
  let settled = false;
  const pending = loadRelease({}, silent).finally(() => (settled = true));
  const rejected = assert.rejects(pending, /no answer in 10 s/);
  t.mock.timers.tick(9999);
  await new Promise(setImmediate);
  assert.equal(settled, false);
  t.mock.timers.tick(1);
  await rejected;
  t.mock.timers.reset();

  // The same answer through a real build stops it, with the cause.
  const built = await buildCopy(t, {
    env: { SITE_RELEASE_FIXTURE: 'bad.json' },
    mutate: (root) => writeFile(join(root, 'bad.json'), JSON.stringify(without('SHA256SUMS'))),
  });
  assert.equal(built.ok, false, built.output);
  assert.match(built.output, /release: v9\.8\.7 has no SHA256SUMS/);
});

test('fixture is refused on a deploy build', async (t) => {
  const never = () => assert.fail('the fixture path must not fetch');
  await assert.rejects(
    loadRelease({ SITE_DEPLOY: '1', SITE_RELEASE_FIXTURE: fixture }, never),
    /SITE_RELEASE_FIXTURE is refused on a deploy build/,
  );
  const built = await buildCopy(t, { env: { SITE_DEPLOY: '1' } });
  assert.equal(built.ok, false);
  assert.match(built.output, /SITE_RELEASE_FIXTURE is refused on a deploy build/);
});
