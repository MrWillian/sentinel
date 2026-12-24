/** The texts of the two languages, the parity check that stops a build and `t()`. */
import { readdirSync, readFileSync } from 'node:fs';
import product from '../data/product.json' with { type: 'json' };
import en from './en.json' with { type: 'json' };
import pt from './pt.json' with { type: 'json' };

const texts = { pt, en };
/** The language tag each locale publishes, in `lang` and `hreflang`. */
export const htmlLang = { pt: 'pt-BR', en: 'en' };
const MARKER = /\{([A-Za-z][\w.]*)\}/g;
/** The values a page provides itself; every other placeholder comes from product.json. */
const PAGE_VARS = ['version', 'date'];

/** Whether something can fill `{name}`. */
const known = (name, source) => {
  const [group, item, ...rest] = name.split('.');
  if (item === undefined) return name === 'contact' || PAGE_VARS.includes(name);
  return (group === 'cmd' || group === 'file') && !rest.length && Object.hasOwn(source[group], item);
};

/**
 * The entries of a Markdown block written as `## question` + paragraphs.
 * @param {string} markdown
 * @returns {{ question: string, answer: string[] }[]}
 */
export function questions(markdown) {
  return markdown
    .split(/^## /m)
    .slice(1)
    .map((chunk) => {
      const [question, ...body] = chunk.split('\n');
      const answer = body.join('\n').split(/\n\s*\n/).map((p) => p.trim().replace(/\s*\n\s*/g, ' '));
      return { question: question.trim(), answer: answer.filter(Boolean) };
    });
}

const markers = (value) =>
  [...value.matchAll(MARKER)]
    .map((m) => m[0])
    .sort()
    .join(' ');

/**
 * What differs between the two languages, one message per problem.
 * `mdFiles` is `{ pt: { 'faq.md': content }, en: { ... } }`.
 */
export function checkParity(pt, en, mdFiles) {
  const errors = [];
  for (const key of new Set([...Object.keys(pt), ...Object.keys(en)])) {
    if (!(key in pt)) errors.push(`key "${key}" is missing in pt.json`);
    else if (!(key in en)) errors.push(`key "${key}" is missing in en.json`);
    else {
      let empty = false;
      for (const [lang, value] of [['pt', pt[key]], ['en', en[key]]]) {
        if (typeof value !== 'string' || !value.trim()) {
          errors.push(`key "${key}" is empty in ${lang}.json`);
          empty = true;
        }
      }
      if (!empty && markers(pt[key]) !== markers(en[key])) {
        errors.push(`key "${key}" has different placeholders: pt [${markers(pt[key])}], en [${markers(en[key])}]`);
      }
    }
  }
  for (const name of new Set([...Object.keys(mdFiles.pt), ...Object.keys(mdFiles.en)])) {
    const missing = ['pt', 'en'].filter((lang) => !mdFiles[lang][name]?.trim());
    for (const lang of missing) errors.push(`block "${name}" is missing or empty in content/${lang}`);
    if (!missing.length) errors.push(...checkBlock(name, mdFiles.pt[name], mdFiles.en[name]));
  }
  return errors;
}

/** The two languages of a block ask the same number of questions, with the same placeholders. */
function checkBlock(name, ptText, enText) {
  const errors = [];
  for (const [lang, text] of [['pt', ptText], ['en', enText]]) {
    // Text outside a question would be dropped from the page without a word.
    if (text.split(/^## /m)[0].trim()) errors.push(`block "${name}" has text before the first question in content/${lang}`);
  }
  const [a, b] = [questions(ptText), questions(enText)];
  if (a.length !== b.length) {
    errors.push(`block "${name}" has ${a.length} questions in pt and ${b.length} in en`);
    return errors;
  }
  a.forEach((entry, i) => {
    const other = b[i];
    for (const [lang, side] of [['pt', entry], ['en', other]]) {
      if (!side.answer.length) errors.push(`block "${name}" question ${i + 1} has no answer in ${lang}`);
    }
    const of = (side) => markers([side.question, ...side.answer].join(' '));
    if (of(entry) !== of(other)) {
      errors.push(`block "${name}" question ${i + 1} has different placeholders: pt [${of(entry)}], en [${of(other)}]`);
    }
  });
  return errors;
}

/**
 * Every placeholder that nothing can fill, even when both languages share the mistake. A value
 * of product.json may only cite what the page provides, so none can cite itself.
 */
export function checkMarkers(pt, en, mdFiles, source) {
  const errors = [];
  const scan = (where, value, ok) => {
    for (const [marker, name] of String(value).matchAll(MARKER)) {
      if (!ok(name)) errors.push(`${where} uses ${marker}, which product.json does not provide`);
    }
  };
  const inText = (name) => known(name, source);
  for (const [lang, table] of [['pt', pt], ['en', en]]) {
    for (const [key, value] of Object.entries(table)) scan(`key "${key}" in ${lang}.json`, value, inText);
    for (const [name, text] of Object.entries(mdFiles[lang])) scan(`block "${name}" in content/${lang}`, text, inText);
  }
  for (const group of ['cmd', 'file']) {
    for (const [item, value] of Object.entries(source[group])) {
      scan(`product.json ${group}.${item}`, value, (name) => PAGE_VARS.includes(name));
    }
  }
  return errors;
}

/** Runs `checkParity` on the files of the project and throws on the first build that differs. */
export function assertParity(root) {
  const blocks = (lang) => {
    const dir = new URL(`src/content/${lang}/`, root);
    return Object.fromEntries(
      readdirSync(dir)
        .filter((name) => name.endsWith('.md'))
        .map((name) => [name, readFileSync(new URL(name, dir), 'utf8')]),
    );
  };
  const md = { pt: blocks('pt'), en: blocks('en') };
  const errors = [...checkParity(pt, en, md), ...checkMarkers(pt, en, md, product)];
  if (errors.length) throw new Error(`The texts cannot be built:\n${errors.join('\n')}`);
}

/**
 * The text of `key` in `lang`. `{cmd.*}`, `{file.*}` and `{contact}` come from product.json,
 * any other placeholder from `vars`. A placeholder nobody provides is an error.
 */
export function t(lang, key, vars = {}) {
  const value = texts[lang]?.[key];
  if (value === undefined) throw new Error(`Unknown text "${key}" in "${lang}"`);
  return fill(value, vars);
}

/**
 * The text of `key` split for rendering: `[{ text, code }]`, where `code` marks a command or a
 * file of product.json.
 */
export function parts(lang, key, vars = {}) {
  const value = texts[lang]?.[key];
  if (value === undefined) throw new Error(`Unknown text "${key}" in "${lang}"`);
  return split(value, vars);
}

/** `parts` of a string that is not in the JSON files, such as a paragraph of the FAQ. */
export function split(value, vars = {}) {
  // With one capture group, `split` puts the placeholder names on the odd positions.
  return value
    .split(MARKER)
    .map((piece, i) =>
      i % 2
        ? { text: fill(`{${piece}}`, vars), code: /^(cmd|file)\./.test(piece) }
        : { text: piece, code: false },
    )
    .filter((part) => part.text);
}

function fill(value, vars) {
  return value.replace(MARKER, (marker, name) => {
    const [group, item] = name.split('.');
    if ((group === 'cmd' || group === 'file') && product[group][item]) {
      return fill(product[group][item], vars);
    }
    if (name === 'contact') return product.contact;
    if (name in vars) return String(vars[name]);
    throw new Error(`No value for ${marker}`);
  });
}
