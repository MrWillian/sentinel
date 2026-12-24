/** The little HTML reading the tests need, over the output of the build. */
import assert from 'node:assert/strict';

/** What Astro writes for this text. */
export const escape = (value) =>
  value.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');

/** The visible text: no tags, entities decoded, one space between words. */
export const text = (html) =>
  html
    .replace(/<(script|style)[\s\S]*?<\/\1>/g, '')
    // A tag that only formats a word must not split it from its punctuation.
    .replace(/<\/?(code|em|span|a)\b[^>]*>/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;|&#34;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ')
    .trim();

/** The markup of the `<section id>`; sections of the page are not nested. */
export function section(html, id) {
  const found = html.match(new RegExp(`<section id="${id}"[\\s\\S]*?</section>`));
  assert.ok(found, `section #${id}`);
  return found[0];
}
