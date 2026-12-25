import assert from 'node:assert/strict';
import { test } from 'node:test';
import { dist, read } from './helpers.mjs';

test('javascript stays within 5 kb', async () => {
  for (const page of ['index.html', 'en/index.html']) {
    const html = await read(dist, page);
    let bytes = 0;
    let scripts = 0;
    for (const [, attributes, inline] of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/g)) {
      // Structured data is not JavaScript.
      if (attributes.includes('application/ld+json')) continue;
      scripts++;
      const src = attributes.match(/src="\/sentinel\/([^"]*)"/)?.[1];
      bytes += Buffer.byteLength(src ? await read(dist, src) : inline);
    }
    // The enhancement script is there and was counted.
    assert.ok(scripts >= 1 && bytes > 200, `${page}: ${scripts} scripts, ${bytes} bytes`);
    assert.ok(bytes <= 5 * 1024, `${page}: ${bytes} bytes of JavaScript`);
    // A module can pull in others: none may be loaded without being counted.
    assert.doesNotMatch(html, /rel="modulepreload"/);
  }
});
