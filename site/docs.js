// What only the docs pages do: the tree and "On this page" fold on a narrow screen, and the
// heading you are reading is marked. start() wires a document and does nothing without one, so
// importing this file in Node is harmless.

/** A button that folds a list open and closed. A link in it closes it; so does Escape. */
export function wireFold(doc, buttonSelector, listId) {
  const button = doc.querySelector(buttonSelector);
  const list = doc.getElementById(listId);
  if (!button || !list) return;
  const isOpen = () => button.getAttribute('aria-expanded') === 'true';
  const setOpen = open => {
    list.classList.toggle('open', open);
    button.setAttribute('aria-expanded', String(open));
  };
  button.addEventListener('click', () => setOpen(!isOpen()));
  list.querySelectorAll('a').forEach(link => link.addEventListener('click', () => setOpen(false)));
  doc.addEventListener('keydown', event => {
    if (event.key !== 'Escape' || !isOpen()) return;
    setOpen(false);
    button.focus();
  });
}

/**
 * The heading being read: the last one whose top has passed `line` (pixels from the top of the
 * window), or the first one above any. `tops` are `[id, top]` in page order.
 */
export function currentHeading(tops, line) {
  const passed = tops.filter(([, top]) => top <= line);
  const found = passed.at(-1) ?? tops[0];
  return found ? found[0] : null;
}

/** Marks the link of the heading being read, as headings come and go under the site's bar. */
export function wireContents(doc, Observer) {
  const links = [...doc.querySelectorAll('.page-toc a')];
  const headings = links.map(link => doc.getElementById(link.getAttribute('href').slice(1))).filter(Boolean);
  if (!headings.length || !Observer) return;
  const mark = () => {
    const id = currentHeading(headings.map(h => [h.id, h.getBoundingClientRect().top]), 140);
    links.forEach(link => {
      if (link.getAttribute('href') === `#${id}`) link.setAttribute('aria-current', 'location');
      else link.removeAttribute('aria-current');
    });
  };
  // The band is the window under the site's bar, down to a third: a heading that enters or leaves
  // it is the only moment the answer can change.
  const observer = new Observer(mark, { rootMargin: '-88px 0px -66% 0px' });
  headings.forEach(heading => observer.observe(heading));
  mark();
}

export function start(doc = globalThis.document, win = globalThis) {
  if (!doc) return;
  wireFold(doc, '.docs-toc-toggle', 'docs-toc');
  wireFold(doc, '.page-toc-toggle', 'page-toc');
  wireContents(doc, win.IntersectionObserver);
}

start();
