// What a word means, without leaving the page. `cargo xtask docs` gives a word that is explained
// somewhere a link of class "term"; pointing at it or moving to it with the keyboard shows its
// sentence in a small box, and on a touch screen the first tap opens a sheet with the same. The
// sentences are fetched once, when the first is wanted. Without this file, or without them, the
// word is an ordinary link to the page that explains it.

/** How long a pointer rests on a word before the box opens, and how long the box stays after. */
export const OPEN_AFTER = 300;
export const CLOSE_AFTER = 200;
/** A tap that has waited so long for the sentences goes to the page instead. */
export const GIVE_UP_AFTER = 1500;
const EDGE = 8;

/**
 * Where a box goes: below the word, or above when only there it fits, and never past the sides of
 * the window. `word` is the word's rectangle, `box` and `view` are `{ width, height }`.
 */
export function place(word, box, view) {
  const below = word.bottom + EDGE;
  const above = word.top - EDGE - box.height;
  const fits = below + box.height + EDGE <= view.height;
  return {
    left: Math.max(EDGE, Math.min(word.left, view.width - box.width - EDGE)),
    top: fits || above < EDGE ? below : above,
  };
}

/** Gives the sentences, fetched at the first call. A fetch that failed is tried again. */
export function sentences(fetcher, url) {
  let once = null;
  return () => {
    once ??= fetcher(url)
      .then(answer => (answer.ok ? answer.json() : null))
      .catch(() => null)
      .then(list => {
        if (!list) once = null;
        return list;
      });
    return once;
  };
}

/** An element with a class and its words. */
function make(doc, tag, name, text = '') {
  const element = doc.createElement(tag);
  element.setAttribute('class', name);
  element.textContent = text;
  return element;
}

/** The box beside a word, for a mouse and a keyboard. */
export function wireBox(doc, win, load) {
  const box = make(doc, 'div', 'term-box');
  const name = make(doc, 'strong', 'term-name');
  const says = make(doc, 'span', 'term-says');
  const more = make(doc, 'span', 'term-more');
  box.id = 'term-box';
  box.setAttribute('role', 'tooltip');
  box.hidden = true;
  box.append(name, says, more);
  doc.body.append(box);
  let word = null;
  let timer = 0;

  const close = () => {
    win.clearTimeout(timer);
    word?.removeAttribute('aria-describedby');
    word = null;
    box.hidden = true;
  };
  const later = (what, after) => {
    win.clearTimeout(timer);
    timer = win.setTimeout(what, after);
  };
  const open = async (term, line, hint) => {
    const list = await load();
    const found = list?.[term.dataset.term];
    // The pointer or the focus may have gone on while the list came.
    if (term !== word || !found) return;
    [name.textContent, says.textContent] = found;
    more.textContent = hint;
    box.hidden = false;
    term.setAttribute('aria-describedby', box.id);
    const lines = [...term.getClientRects()];
    const at = lines.find(rect => line >= rect.top && line <= rect.bottom) ?? lines[0];
    const view = { width: doc.documentElement.clientWidth, height: win.innerHeight };
    const { left, top } = place(at, box.getBoundingClientRect(), view);
    box.style.left = `${left + win.scrollX}px`;
    box.style.top = `${top + win.scrollY}px`;
  };

  doc.addEventListener('pointerover', event => {
    if (event.pointerType === 'touch') return;
    const term = event.target.closest('.term');
    if (term === word || event.target.closest('.term-box')) {
      // Still on it, or back on it before the box closed.
      if (word && !box.hidden) win.clearTimeout(timer);
      return;
    }
    if (!term) {
      if (box.hidden) close();
      else later(close, CLOSE_AFTER);
      return;
    }
    close();
    word = term;
    later(() => open(term, event.clientY, 'Click to read more'), OPEN_AFTER);
  });
  doc.addEventListener('focusin', event => {
    const term = event.target.closest('.term');
    if (!term?.matches(':focus-visible') || term.dataset.quiet) return;
    close();
    word = term;
    open(term, Number.NaN, 'Press Enter to read more');
  });
  doc.addEventListener('focusout', close);
  doc.addEventListener('keydown', event => {
    if (event.key === 'Escape') close();
  });
}

/** The sheet a tap opens, on a touch screen. `leave` is told of a word whose page opens next. */
export function wireSheet(doc, win, load, leave) {
  const sheet = make(doc, 'dialog', 'term-sheet');
  const name = make(doc, 'h2', 'term-name');
  const says = make(doc, 'p', 'term-says');
  const buttons = make(doc, 'div', 'term-buttons');
  const more = make(doc, 'a', 'button button-primary', 'Read more');
  const shut = make(doc, 'button', 'button button-secondary', 'Close');
  name.id = 'term-sheet-name';
  says.id = 'term-sheet-says';
  sheet.setAttribute('aria-labelledby', name.id);
  sheet.setAttribute('aria-describedby', says.id);
  shut.setAttribute('type', 'button');
  buttons.append(more, shut);
  sheet.append(name, says, buttons);
  doc.body.append(sheet);
  let word = null;
  let touch = false;

  doc.addEventListener('pointerdown', event => {
    touch = event.pointerType === 'touch';
    if (touch && event.target.closest('.term')) load();
  });
  doc.addEventListener('click', async event => {
    const term = event.target.closest('.term');
    // `detail` is 0 for a click made with Enter: that one goes to the page.
    if (!term || !touch || !event.detail || event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    const waited = new Promise(done => { win.setTimeout(done, GIVE_UP_AFTER); });
    const found = (await Promise.race([load(), waited]))?.[term.dataset.term];
    if (!found) {
      leave(term);
      win.location.assign(term.href);
      return;
    }
    word = term;
    [name.textContent, says.textContent] = found;
    more.setAttribute('href', term.href);
    sheet.showModal();
  });
  shut.addEventListener('click', () => sheet.close());
  // A link to a place on this same page leaves the sheet open otherwise.
  more.addEventListener('click', () => {
    leave(word);
    word = null;
    sheet.close();
  });
  // The dark around the sheet is the sheet itself to a click; its contents are not.
  sheet.addEventListener('click', event => {
    if (event.target === sheet) sheet.close();
  });
  sheet.addEventListener('close', () => {
    if (!word) return;
    focusOn(word);
  });
}

/** Puts the focus on a word without the keyboard's box over it. */
function focusOn(word) {
  word.dataset.quiet = 'yes';
  word.focus({ preventScroll: true });
  delete word.dataset.quiet;
}

/** A heading as it reads, without the # that links to it. */
const heading = element => element.textContent.replace(/\s*#\s*$/, '');

/** An address without its heading. */
const pageOf = address => address.split('#')[0];

/**
 * The way back. A click on a word is kept for the tab; the page it leads to shows "Back to" the
 * page and the heading it stood under, and that link returns to the word itself. Any other way
 * of arriving shows nothing. Gives the function that keeps a word.
 */
export function wireBack(doc, win) {
  const KEY = 'lumap-term';
  // A browser may refuse the store: then there is no way back and nothing else is missing.
  const store = what => {
    try {
      return what(win.sessionStorage);
    } catch {
      return null;
    }
  };
  const here = win.location.href;
  const kept = store(held => JSON.parse(held.getItem(KEY)));
  store(held => held.removeItem(KEY));
  const terms = [...doc.querySelectorAll('.term')];
  const title = doc.querySelector('.docs-page h1');
  if (kept?.to === here && title) {
    const line = make(doc, 'p', 'term-back');
    const link = make(doc, 'a', 'term-back-link', `Back to ${kept.from}`);
    link.setAttribute('href', pageOf(kept.page));
    link.addEventListener('click', () => store(held => held.setItem(KEY, JSON.stringify({ word: kept.word, page: kept.page }))));
    line.append(link);
    // Under the heading the reader lands on, where it is seen.
    (doc.getElementById(new URL(here).hash.slice(1)) ?? title).after(line);
  } else if (kept && !kept.to && kept.page === pageOf(here) && terms[kept.word]) {
    terms[kept.word].scrollIntoView({ block: 'center', behavior: 'instant' });
    focusOn(terms[kept.word]);
  }

  const leave = term => {
    const page = pageOf(here);
    if (pageOf(term.href) === page || !title) return;
    const above = [...doc.querySelectorAll('.docs-page h2, .docs-page h3')]
      .filter(h => h.getBoundingClientRect().top <= term.getBoundingClientRect().top)
      .at(-1);
    const from = [title, above].filter(Boolean).map(heading).join(', ');
    store(held => held.setItem(KEY, JSON.stringify({ to: term.href, page, from, word: terms.indexOf(term) })));
  };
  doc.addEventListener('click', event => {
    const term = event.target.closest('.term');
    const elsewhere = event.defaultPrevented || event.ctrlKey || event.metaKey || event.shiftKey;
    if (term && !elsewhere) leave(term);
  });
  return leave;
}

export function start(doc = globalThis.document, win = globalThis) {
  if (!doc?.body || !win.location) return;
  const load = sentences(url => win.fetch(url), new URL('terms.json', import.meta.url));
  // The sheet first: a tap it answers is no click that leaves the page.
  let leave;
  if (doc.querySelector('.term')) {
    wireBox(doc, win, load);
    wireSheet(doc, win, load, term => leave(term));
  }
  leave = wireBack(doc, win);
}

start();
