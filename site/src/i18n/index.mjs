/** The texts of the two languages, the parity check that stops a build and `t()`. */
import { readdirSync, readFileSync } from 'node:fs';
import product from '../data/product.json' with { type: 'json' };
import en from './en.json' with { type: 'json' };
import pt from './pt.json' with { type: 'json' };

const texts = { pt, en };
/** The language tag each locale publishes, in `lang` and `hreflang`. */
export const htmlLang = { pt: 'pt-BR', en: 'en' };
const MARKER = /\{([A-Za-z][\w.]*)\}/g;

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
    for (const lang of ['pt', 'en']) {
      if (!mdFiles[lang][name]?.trim()) errors.push(`block "${name}" is missing or empty in content/${lang}`);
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
  const errors = checkParity(pt, en, { pt: blocks('pt'), en: blocks('en') });
  if (errors.length) throw new Error(`Texts differ between languages:\n${errors.join('\n')}`);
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
