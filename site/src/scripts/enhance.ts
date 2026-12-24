/** What JavaScript adds to the page. Everything works without it. */

export {};

const KEY = 'sentinel.lang';

// Copy: the button appears only now that it can work.
const announcer = document.getElementById('copied')!;
let announcing: number | undefined;
for (const button of document.querySelectorAll<HTMLButtonElement>('button.copy')) {
  const label = button.textContent;
  let restore: number | undefined;
  button.hidden = false;
  button.addEventListener('click', async () => {
    const code = button.parentElement!.querySelector('code')!;
    announcer.textContent = '';
    clearTimeout(announcing);
    try {
      await navigator.clipboard.writeText(code.textContent!);
    } catch {
      // Denied or absent: leave the command selected, do not claim it was copied, and say so to
      // who does not see the selection.
      getSelection()!.selectAllChildren(code);
      // Written later: emptied and refilled in one go, a screen reader sees no change and stays
      // silent on the second try.
      announcing = window.setTimeout(() => (announcer.textContent = button.dataset.failed!), 100);
      return;
    }
    announcer.textContent = button.textContent = button.dataset.done!;
    clearTimeout(restore);
    restore = window.setTimeout(() => (button.textContent = label), 2000);
  });
}

// The language links carry the current anchor to the other page.
const languageLinks = document.querySelectorAll<HTMLAnchorElement>('.languages a, .hint a');
function carryAnchor() {
  for (const link of languageLinks) {
    // Assigning an unchanged hash would still rewrite the address as an absolute one.
    if (link.hash !== location.hash) link.hash = location.hash;
  }
}
addEventListener('hashchange', carryAnchor);
carryAnchor();

// "View in English": only on a first visit by someone whose browser has no Portuguese.
// The storage can be blocked, and then there is no hint.
function remember(lang: string) {
  try {
    localStorage.setItem(KEY, lang);
  } catch {
    // Nothing to do: the choice is just not kept.
  }
}
for (const link of languageLinks) link.addEventListener('click', () => remember(link.lang));

try {
  if (localStorage.getItem(KEY) === null) {
    localStorage.setItem(KEY, document.documentElement.lang);
    const hint = document.querySelector<HTMLElement>('.hint');
    if (hint && !navigator.languages.some((l) => l.toLowerCase().startsWith('pt'))) hint.hidden = false;
  }
} catch {
  // Blocked storage: the page stays as it is.
}
