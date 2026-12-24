import { defineConfig } from 'astro/config';
import { assertParity } from './src/i18n/index.mjs';

// A missing or extra text stops the build before anything is written.
assertParity(new URL('./', import.meta.url));

export default defineConfig({
  site: process.env.SITE_URL || 'https://mrwillian.github.io',
  base: process.env.SITE_BASE || '/sentinel',
  i18n: {
    locales: ['pt', 'en'],
    defaultLocale: 'pt',
    routing: { prefixDefaultLocale: false },
  },
});
