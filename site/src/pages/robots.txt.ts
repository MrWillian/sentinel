import type { APIRoute } from 'astro';
import { getAbsoluteLocaleUrl } from 'astro:i18n';

export const GET: APIRoute = () => {
  const sitemap = new URL('sitemap.xml', getAbsoluteLocaleUrl('pt').replace(/\/?$/, '/'));
  return new Response(`User-agent: *\nAllow: /\nSitemap: ${sitemap}\n`);
};
