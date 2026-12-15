// Search in the docs. `cargo xtask docs` writes every heading of every page into
// docs/search.json; this reads that file once, when the box is first used, and looks in it. Nothing
// is sent anywhere. start() wires a document and does nothing without one.

/**
 * What people type, and the words the page that answers them uses. Another name for a thing
 * (`beamer` for a projector) is no line here: it stands with the thing in docs/terms.json.
 */
export const SYNONYMS = [
  ['black screen', 'nothing on the wall'],
  ['keystone', 'corner pin'],
  ['output', 'projector'],
  ['mask', 'cut-out'],
  ['lag', 'stutters'],
  ['lag', 'runs late'],
  ['hotkeys', 'keyboard shortcuts'],
];

/** The most results shown, and the most of them from one page. */
export const LIMIT = 10;
const PER_PAGE = 3;

/** The words of a text, in small letters: `Cut-out 2` is `cut`, `out` and `2`. */
export function words(text) {
  return String(text).toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];
}

/** Words too common to look for, unless they are all that was typed. */
const COMMON = new Set(['a', 'an', 'and', 'do', 'for', 'how', 'i', 'in', 'is', 'my', 'of', 'on', 'or', 'the', 'to', 'with']);

function worth(list) {
  const kept = list.filter(word => !COMMON.has(word));
  return kept.length ? kept : list;
}

/** The query, and the query again with the docs' own name for each thing in it. */
export function variants(query, terms = []) {
  const names = terms.flatMap(({ name, typed }) => typed.map(other => [other, name]));
  const typed = words(query);
  const line = ` ${typed.join(' ')} `;
  const out = [worth(typed)];
  for (const [said, called] of [...SYNONYMS, ...names]) {
    const other = ` ${words(called).join(' ')} `;
    if (line.includes(` ${said} `) && !line.includes(other)) out.push(worth(words(line.replace(` ${said} `, other))));
  }
  return out;
}

/**
 * How well a heading of a page answers `query` (its words). Every word has to start a word of the
 * title, the heading or the text. A title counts more than a heading, a heading more than text.
 * 0 is no answer.
 */
export function score(query, entry) {
  let total = 0;
  for (const word of query) {
    const starts = list => list.some(w => w.startsWith(word));
    let best = 0;
    if (starts(entry.titleWords)) best = entry.heading ? 12 : 60;
    if (starts(entry.headingWords)) best = Math.max(best, 40);
    if (!best && starts(entry.textWords)) best = 5;
    if (!best) return 0;
    total += best;
  }
  const phrase = query.join(' ');
  const name = entry.heading ? entry.headingWords : entry.titleWords;
  if (name.join(' ') === phrase) total += 100;
  else if (entry.textWords.join(' ').includes(phrase)) total += 8;
  return total / query.length;
}

/** The index as one entry for each heading, with its words ready. */
export function entries(index) {
  return index.pages.flatMap(page => page.parts.map(([heading, anchor, text]) => ({
    section: page.section,
    title: page.title,
    heading,
    text,
    url: anchor ? `${page.url}#${anchor}` : page.url,
    page: page.url,
    titleWords: words(page.title),
    headingWords: words(heading),
    textWords: words(text),
  })));
}

/** The terms of the index, each with its spellings in small letters. */
export function glossary(index) {
  return (index.terms ?? []).map(([name, typed, says, url]) => ({
    name, says, url, typed: typed.map(other => words(other).join(' ')),
  }));
}

/**
 * The term somebody asks for: the one with this very spelling, or its plural, or else the shortest
 * name that starts with what was typed so far.
 */
export function meaning(terms, query) {
  const asked = words(query).join(' ');
  if (asked.length < 2) return null;
  const spelled = term => [words(term.name).join(' '), ...term.typed];
  const same = text => text === asked || `${text}s` === asked;
  return terms.find(term => spelled(term).some(same))
    ?? terms
      .filter(term => asked.length > 2 && words(term.name).join(' ').startsWith(asked))
      .sort((a, b) => a.name.length - b.name.length)[0]
    ?? null;
}

/**
 * The best answers to what was typed, best first, each with the words that found it. A word the
 * docs explain comes before the pages, as `{ term }`.
 */
export function search(all, query, terms = []) {
  const best = new Map();
  const term = meaning(terms, query);
  const first = term ? [{ term, words: words(query) }] : [];
  variants(query, terms).forEach((typed, i) => {
    if (!typed.length) return;
    for (const entry of all) {
      const points = score(typed, entry) * (i ? 0.8 : 1);
      if (points > (best.get(entry)?.points ?? 0)) best.set(entry, { entry, points, words: typed });
    }
  });
  const shown = new Map();
  const pages = [...best.values()]
    .sort((a, b) => b.points - a.points)
    .filter(({ entry }) => {
      // The place that explains the term is there already, and its glossary entry says the same.
      if (term && (entry.url === term.url || (entry.title === 'Glossary' && entry.heading === term.name))) return false;
      const count = (shown.get(entry.page) ?? 0) + 1;
      shown.set(entry.page, count);
      return count <= PER_PAGE;
    });
  return [...first, ...pages].slice(0, LIMIT);
}

/** A text cut into `[piece, found]`, where a found piece starts a word of the query. */
export function marked(text, query) {
  const out = [];
  let plain = '';
  for (const piece of text.split(/([\p{L}\p{N}]+)/u)) {
    const hit = query.find(word => piece.toLowerCase().startsWith(word));
    if (hit) {
      if (plain) out.push([plain, false]);
      out.push([piece.slice(0, hit.length), true]);
      plain = piece.slice(hit.length);
    } else {
      plain += piece;
    }
  }
  if (plain) out.push([plain, false]);
  return out;
}

/** A line of the text round the first word found: about `length` letters. */
export function snippet(text, query, length = 110) {
  let at = 0;
  for (const match of text.matchAll(/[\p{L}\p{N}]+/gu)) {
    if (query.some(word => match[0].toLowerCase().startsWith(word))) {
      at = match.index;
      break;
    }
  }
  let from = Math.max(0, at - 30);
  if (from) from = text.indexOf(' ', from) + 1;
  const piece = text.slice(from, from + length);
  const cut = from + length < text.length;
  return (from ? '... ' : '') + (cut ? `${piece.slice(0, piece.lastIndexOf(' '))} ...` : piece);
}

/** Where the marked result goes when a key is pressed, of `count`; -1 is none marked. */
export function move(key, at, count) {
  if (!count) return -1;
  if (key === 'ArrowDown') return (at + 1) % count;
  if (key === 'ArrowUp') return at <= 0 ? count - 1 : at - 1;
  return at;
}

/** Whether a key press belongs to a field somebody types in. */
export function isTyping(target) {
  return Boolean(target?.isContentEditable) || /^(input|textarea|select)$/i.test(target?.tagName ?? '');
}

/** The box, its list and its keys. `go` opens an address, `fetcher` reads the index. */
export function wireSearch(doc, { fetcher, go, address }) {
  const input = doc.getElementById('docs-search');
  const list = doc.getElementById('docs-results');
  const status = doc.getElementById('docs-search-status');
  const none = doc.getElementById('docs-search-none');
  if (!input || !list || !status || !none) return;
  const base = new URL(input.dataset.index, address);
  let index = null;
  let options = [];
  let at = -1;

  const load = () => {
    index ??= fetcher(base.href)
      .then(response => (response.ok ? response.json() : Promise.reject(new Error('no index'))))
      .then(list => ({ pages: entries(list), terms: glossary(list) }));
    return index;
  };
  const mark = to => {
    at = to;
    options.forEach(({ item }, i) => item.setAttribute('aria-selected', String(i === at)));
    if (at < 0) {
      input.removeAttribute('aria-activedescendant');
    } else {
      input.setAttribute('aria-activedescendant', options[at].item.id);
      options[at].item.scrollIntoView({ block: 'nearest' });
    }
  };
  const write = (parent, text, query) => {
    for (const [piece, found] of marked(text, query)) {
      const part = doc.createElement(found ? 'mark' : 'span');
      part.textContent = piece;
      parent.append(part);
    }
  };
  const show = results => {
    options = results.map(({ entry, term, words: query }, i) => {
      const item = doc.createElement('li');
      item.id = `docs-result-${i}`;
      item.setAttribute('role', 'option');
      const link = doc.createElement('a');
      const href = new URL((term ?? entry).url, base).href;
      link.setAttribute('href', href);
      link.setAttribute('tabindex', '-1');
      const place = doc.createElement('small');
      const name = doc.createElement('strong');
      const line = doc.createElement('p');
      if (term) {
        place.textContent = 'What it is';
        write(name, term.name, query);
        line.textContent = term.says;
      } else {
        place.textContent = entry.heading ? `${entry.section} > ${entry.title}` : entry.section;
        write(name, entry.heading || entry.title, query);
        write(line, snippet(entry.text, query), query);
      }
      link.append(place, name, line);
      item.append(link);
      return { item, href };
    });
    list.replaceChildren(...options.map(({ item }) => item));
    list.hidden = !options.length;
    input.setAttribute('aria-expanded', String(options.length > 0));
    mark(-1);
  };
  const run = async () => {
    const query = input.value;
    if (!words(query).length) {
      show([]);
      none.hidden = true;
      status.textContent = '';
      return;
    }
    let results;
    try {
      const { pages, terms } = await load();
      results = search(pages, query, terms);
    } catch {
      index = null;
      status.textContent = 'The search list could not be read. Try again, or use the topics below.';
      return;
    }
    if (query !== input.value) return; // Typed on while the list was read.
    show(results);
    none.hidden = results.length > 0;
    const count = results.length === 1 ? '1 result' : `${results.length} results`;
    status.textContent = results.length ? count : `Nothing found for "${query.trim()}".`;
  };
  const clear = () => {
    input.value = '';
    return run();
  };

  input.addEventListener('focus', () => load().catch(() => { index = null; }));
  input.addEventListener('input', run);
  input.addEventListener('keydown', event => {
    if (event.key === 'Escape') return clear();
    if (event.key === 'Enter' && options.length) {
      event.preventDefault();
      go(options[Math.max(at, 0)].href);
      return clear();
    }
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      mark(move(event.key, at, options.length));
    }
    return undefined;
  });
  list.addEventListener('click', clear);
  doc.addEventListener('keydown', event => {
    if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey || isTyping(event.target)) return;
    event.preventDefault();
    input.focus();
  });

  const asked = new URL(address).searchParams.get('q');
  if (asked) {
    input.value = asked;
    run();
  }
}

export function start(doc = globalThis.document, win = globalThis) {
  if (!doc) return;
  wireSearch(doc, {
    fetcher: address => win.fetch(address),
    go: address => win.location.assign(address),
    address: win.location.href,
  });
}

start();
