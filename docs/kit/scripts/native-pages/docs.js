import { prepareLexical, rankLexical } from './lexical.js';

const copy = document.querySelector('#copy-page');
const status = document.querySelector('#copy-status');
const markdown = document.querySelector('link[rel="alternate"][type="text/markdown"]').href;
copy.addEventListener('click', async () => {
  try {
    const result = await fetch(markdown);
    if (!result.ok) throw new Error('Markdown request failed');
    await navigator.clipboard.writeText(await result.text());
    status.textContent = 'Copied Markdown.';
  } catch {
    status.textContent = 'Use View Markdown to open the file.';
  }
});

let index;
const output = document.querySelector('#search-results');
const form = document.querySelector('form[role="search"]');
form.addEventListener('submit', async (event) => {
  event.preventDefault();
  output.hidden = false;
  output.textContent = 'Searching…';
  const tokens =
    form
      .querySelector('input')
      .value.toLowerCase()
      .match(/[a-z0-9]+/g) ?? [];
  try {
    if (!index) {
      const result = await fetch(new URL('./search.json', import.meta.url));
      if (!result.ok) throw new Error('Search index request failed');
      const entries = await result.json();
      index = { entries, prepared: prepareLexical(entries), candidates: entries.map((_, i) => i) };
    }
    const ranks = rankLexical(index.prepared, tokens, index.candidates, 20);
    if (!ranks.length) {
      output.textContent = 'No results.';
      return;
    }
    const list = document.createElement('ul');
    for (const { index: match } of ranks) {
      const entry = index.entries[match];
      const item = document.createElement('li');
      const link = document.createElement('a');
      link.href = entry.url;
      link.textContent = [entry.pageTitle, entry.sectionTitle]
        .filter((label, position, labels) => label && labels.indexOf(label) === position)
        .join(' › ');
      item.append(link);
      list.append(item);
    }
    output.replaceChildren(list);
  } catch {
    output.textContent = 'Search is unavailable. Browse the SDK guides below.';
  }
});
