// SPEC_DEVIATION: design.md names @astrojs/sitemap for this file.
// Reason: WEBNF-08 asks for `sitemap.xml`, and the integration writes sitemap-index.xml and
// sitemap-0.xml instead.
import type { APIRoute } from 'astro';
import { getAbsoluteLocaleUrl } from 'astro:i18n';

export const GET: APIRoute = () => {
  const pages = [
    ['pt-BR', getAbsoluteLocaleUrl('pt')],
    ['en', getAbsoluteLocaleUrl('en')],
  ];
  const alternates = pages
    .map(([lang, url]) => `    <xhtml:link rel="alternate" hreflang="${lang}" href="${url}"/>`)
    .join('\n');
  const urls = pages
    .map(([, url]) => `  <url>\n    <loc>${url}</loc>\n${alternates}\n  </url>`)
    .join('\n');
  return new Response(
    `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
${urls}
</urlset>
`,
    { headers: { 'Content-Type': 'application/xml' } },
  );
};
