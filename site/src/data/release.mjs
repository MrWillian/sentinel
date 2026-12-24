/** The release the page shows, read at build time. There is no fallback value: any doubt fails. */
import { readFile } from 'node:fs/promises';
import product from './product.json' with { type: 'json' };

const TIMEOUT_MS = 10_000;

const fail = (cause) => new Error(`release: ${cause}`);

/** `{ tag, date, tarballUrl }` from the body of `releases/latest`. */
export function parseRelease(json) {
  const tag = json?.tag_name;
  if (typeof tag !== 'string' || !/^v\d+\.\d+\.\d+$/.test(tag)) {
    throw fail(`tag ${JSON.stringify(tag)} is not vX.Y.Z`);
  }
  const date = json.published_at;
  if (typeof date !== 'string' || Number.isNaN(Date.parse(date))) {
    throw fail(`${tag} has no publication date`);
  }
  const url = (name) => {
    const asset = Array.isArray(json.assets) ? json.assets.find((a) => a?.name === name) : undefined;
    if (!asset?.browser_download_url?.startsWith('https://')) throw fail(`${tag} has no ${name}`);
    return asset.browser_download_url;
  };
  url('SHA256SUMS');
  return { tag, date, tarballUrl: url(`sentinel-${tag}-x86_64-linux.tar.gz`) };
}

/**
 * Reads the latest release from GitHub. `SITE_RELEASE_FIXTURE` names a file that stands in for
 * the answer in tests, and a deploy build (`SITE_DEPLOY=1`) refuses it.
 */
export async function loadRelease(env, fetch) {
  if (env.SITE_RELEASE_FIXTURE) {
    if (env.SITE_DEPLOY === '1') throw fail('SITE_RELEASE_FIXTURE is refused on a deploy build');
    return parseRelease(parseJson(await readFile(env.SITE_RELEASE_FIXTURE, 'utf8')));
  }

  const headers = { Accept: 'application/vnd.github+json' };
  if (env.GITHUB_TOKEN) headers.Authorization = `Bearer ${env.GITHUB_TOKEN}`;
  // The limit covers the body too: aborting the signal also cuts a response that stalls.
  const abort = new AbortController();
  const timer = setTimeout(() => abort.abort(), TIMEOUT_MS);
  let body;
  try {
    const response = await fetch(product.releaseApi, { headers, signal: abort.signal });
    if (!response.ok) throw fail(`GitHub answered HTTP ${response.status}`);
    body = await response.text();
  } catch (error) {
    if (abort.signal.aborted) throw fail(`no answer in ${TIMEOUT_MS / 1000} s`);
    if (error.message.startsWith('release: ')) throw error;
    throw fail(`request failed: ${error.cause?.message ?? error.message}`);
  } finally {
    clearTimeout(timer);
  }
  return parseRelease(parseJson(body));
}

function parseJson(text) {
  try {
    return JSON.parse(text);
  } catch {
    throw fail('the answer is not valid JSON');
  }
}

let current;

/** One read per build, so both languages show the same release. */
export const currentRelease = () => (current ??= loadRelease(process.env, fetch));
