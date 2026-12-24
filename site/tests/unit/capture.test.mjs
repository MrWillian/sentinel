import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { test } from 'node:test';
import sharp from 'sharp';
import { assertChecksum, assertTag, cropWindow } from '../../scripts/capture-steps.mjs';
import { read, site } from './helpers.mjs';

const canvas = (width, height, window) =>
  sharp({ create: { width: 776, height: 1230, channels: 3, background: '#ffffff' } })
    .composite([
      { input: { create: { width, height, channels: 3, background: window } }, left: 48, top: 20 },
    ])
    .png()
    .toBuffer();

test('capture takes only a checked release package', () => {
  const bytes = Buffer.from('package');
  const sum = createHash('sha256').update(bytes).digest('hex');
  assertChecksum(`${sum}  a.tar.gz\n`, 'a.tar.gz', bytes);
  assertChecksum(`${sum} *a.tar.gz\n`, 'a.tar.gz', bytes);
  assert.throws(() => assertChecksum(`${sum}  a.tar.gz\n`, 'a.tar.gz', Buffer.from('other')), /does not match/);
  assert.throws(() => assertChecksum(`${sum}  b.tar.gz\n`, 'a.tar.gz', bytes), /no line for a\.tar\.gz/);
  assertTag('v0.5.0');
  for (const bad of ['0.5.0', 'main', 'v0.5.0-rc1', '../v0.5.0']) assert.throws(() => assertTag(bad), /not a vX\.Y\.Z/);
});

test('capture keeps the window and drops the white canvas', async () => {
  // The light window is close to white: it must survive the crop.
  for (const colour of ['#f6f4ff', '#1b1035']) {
    const meta = await sharp(await cropWindow(await canvas(680, 1190, colour))).metadata();
    assert.deepEqual([meta.width, meta.height], [680, 1190], colour);
  }
  await assert.rejects(cropWindow(await canvas(680, 1000, '#1b1035')), /window is 680x1000, not 680x1190/);
});

test('capture script reads a release, not the local build', async () => {
  const script = await read(site, 'scripts/capture.mjs');
  assert.doesNotMatch(script, /target\/|cargo/);
  assert.match(script, /links\.releases\}\/download\/\$\{tag\}/);
  assert.equal(JSON.parse(await read(site, 'package.json')).scripts.capture, 'node scripts/capture.mjs');
  assert.match(await read(site, 'src/assets/widget-release.txt'), /^v\d+\.\d+\.\d+\n$/);
});
