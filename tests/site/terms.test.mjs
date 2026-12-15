// Tests for site/terms.js: the sentence behind a word, beside it or on a sheet.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  CLOSE_AFTER, GIVE_UP_AFTER, OPEN_AFTER, place, sentences, start,
} from '../../site/terms.js';
import { FakeDocument, FakeElement } from './fake-dom.mjs';

const LIST = { 'light-bridge': ['Light Bridge', 'The light over the box.'], cue: ['cue', 'A stored look.'] };
const VIEW = { width: 400, height: 800 };
const settle = () => new Promise(done => { setImmediate(done); });

/** A word with an explanation. Its second line is lower on the page. */
function word(id, { keyboard = true } = {}) {
  const term = new FakeElement({ class: 'term', dataset: { term: id } });
  term.href = `https://site/docs/${id}.html`;
  term.getClientRects = () => [
    { left: 300, top: 100, bottom: 120 },
    { left: 20, top: 130, bottom: 150 },
  ];
  const { matches } = term;
  term.matches = selector => (selector === ':focus-visible' ? keyboard : matches.call(term, selector));
  return term;
}

/** A page with words on it, and a window whose clock the test moves. */
function page({ answer = { ok: true, json: async () => LIST }, fetcher } = {}) {
  const doc = new FakeDocument();
  const terms = [word('light-bridge'), word('cue'), word('unknown'), word('cue', { keyboard: false })];
  doc.bySelector['.term'] = terms;
  doc.body = new FakeElement();
  doc.documentElement = { clientWidth: VIEW.width };
  doc.createElement = tagName => {
    const element = Object.assign(new FakeElement(), { tagName, style: {}, open: false });
    element.getBoundingClientRect = () => ({ width: 200, height: 90 });
    element.showModal = () => { element.open = true; };
    element.close = () => { element.open = false; element.fire('close'); };
    return element;
  };
  const win = {
    innerHeight: VIEW.height,
    scrollX: 0,
    scrollY: 1000,
    timers: new Map(),
    fetched: [],
    went: [],
    setTimeout(what, after) {
      this.timers.set(this.timers.size + 1, { what, after });
      return this.timers.size;
    },
    clearTimeout(id) { this.timers.delete(id); },
    fetch(url) {
      this.fetched.push(String(url));
      return fetcher ? fetcher() : Promise.resolve(answer);
    },
  };
  win.location = { assign: to => win.went.push(to) };
  /** Runs what waits for `after` milliseconds. */
  win.pass = async after => {
    for (const [id, timer] of [...win.timers]) {
      if (timer.after === after) {
        win.timers.delete(id);
        timer.what();
      }
    }
    await settle();
  };
  start(doc, win);
  const [box, sheet] = doc.body.children;
  const over = (target, more) => doc.fire('pointerover', { target, pointerType: 'mouse', clientY: 110, ...more });
  const tap = async (target, more) => {
    let kept = false;
    await doc.fire('pointerdown', { target, pointerType: 'touch' });
    const clicked = doc.fire('click', { target, detail: 1, preventDefault() { kept = true; }, ...more });
    await settle();
    return { kept, clicked };
  };
  return { doc, win, terms, box, sheet, over, tap, ground: new FakeElement() };
}

test('the box goes below the word, above when only there it fits, and stays in the window', () => {
  const box = { width: 200, height: 90 };
  assert.deepEqual(place({ left: 50, top: 100, bottom: 120 }, box, VIEW), { left: 50, top: 128 });
  assert.deepEqual(place({ left: 50, top: 760, bottom: 780 }, box, VIEW), { left: 50, top: 662 });
  assert.equal(place({ left: 390, top: 100, bottom: 120 }, box, VIEW).left, 192);
  assert.equal(place({ left: -5, top: 100, bottom: 120 }, box, VIEW).left, 8);
  // No room on either side: below, where scrolling reaches it.
  assert.equal(place({ left: 50, top: 60, bottom: 80 }, box, { width: 400, height: 120 }).top, 88);
});

test('the sentences are fetched once, and again after a failure', async () => {
  const answers = [Promise.reject(new Error('offline')), { ok: false }, { ok: true, json: async () => LIST }];
  let asked = 0;
  const load = sentences(async () => answers[asked++], 'terms.json');
  assert.equal(await load(), null);
  assert.equal(await load(), null);
  assert.equal(await load(), LIST);
  assert.equal(await load(), LIST);
  assert.equal(asked, 3);
});

test('a pointer that rests on a word shows its sentence beside it', async () => {
  const { win, terms: [bridge, cue], box, over, ground } = page();
  assert.equal(box.getAttribute('role'), 'tooltip');
  await over(bridge);
  assert.equal(box.hidden, true);
  assert.deepEqual(win.fetched, []);
  await win.pass(OPEN_AFTER);
  assert.equal(box.hidden, false);
  assert.equal(box.words, 'Light BridgeThe light over the box.Click to read more');
  assert.equal(bridge.getAttribute('aria-describedby'), box.id);
  assert.deepEqual([box.style.left, box.style.top], ['192px', '1128px']);

  // Over to the box and back: it stays. Away: it goes after a moment.
  await over(ground);
  await over(new FakeElement({ class: 'term-box' }));
  await win.pass(CLOSE_AFTER);
  assert.equal(box.hidden, false);
  await over(bridge);
  await over(ground);
  await win.pass(CLOSE_AFTER);
  assert.equal(box.hidden, true);
  assert.equal(bridge.getAttribute('aria-describedby'), null);

  // Another word, on its second line, without a second fetch.
  await over(cue, { clientY: 140 });
  await win.pass(OPEN_AFTER);
  assert.deepEqual([box.style.left, box.style.top], ['20px', '1158px']);
  assert.equal(win.fetched.length, 1);
  assert.match(win.fetched[0], /\/site\/terms\.json$/);
});

test('a pointer that only passes over a word shows nothing', async () => {
  const { win, terms: [bridge, , unknown], box, over, ground } = page();
  await over(ground);
  await over(bridge);
  await over(bridge);
  await over(ground);
  await win.pass(OPEN_AFTER);
  assert.equal(box.hidden, true);
  await over(bridge, { pointerType: 'touch' });
  await win.pass(OPEN_AFTER);
  assert.deepEqual(win.fetched, []);
  // Gone before the list came.
  await over(bridge);
  win.timers.forEach(({ what }) => what());
  await over(ground);
  await settle();
  assert.equal(box.hidden, true);
  await over(unknown);
  await win.pass(OPEN_AFTER);
  assert.equal(box.hidden, true);
});

test('the keyboard gets the box at once, and Escape closes it', async () => {
  const { doc, terms: [bridge, , , clicked], box, ground } = page();
  await doc.fire('focusin', { target: ground });
  await doc.fire('focusin', { target: clicked });
  await settle();
  assert.equal(box.hidden, true);
  await doc.fire('focusin', { target: bridge });
  await settle();
  assert.equal(box.words, 'Light BridgeThe light over the box.Press Enter to read more');
  await doc.fire('keydown', { key: 'a' });
  assert.equal(box.hidden, false);
  await doc.fire('keydown', { key: 'Escape' });
  assert.equal(box.hidden, true);
  await doc.fire('focusin', { target: bridge });
  await settle();
  await doc.fire('focusout', {});
  assert.equal(box.hidden, true);
});

test('a tap opens the sheet, and closing it goes back to the word', async () => {
  const { doc, win, terms: [bridge], box, sheet, tap } = page();
  const [name, says, buttons] = sheet.children;
  const [more, shut] = buttons.children;
  assert.equal((await tap(bridge)).kept, true);
  assert.equal(sheet.open, true);
  assert.deepEqual([name.words, says.words, more.words, shut.words], [
    'Light Bridge', 'The light over the box.', 'Read more', 'Close']);
  assert.equal(more.getAttribute('href'), bridge.href);
  // The focus that comes back must not open the keyboard's box.
  bridge.focus = () => { bridge.focused = true; doc.fire('focusin', { target: bridge }); };
  await shut.fire('click');
  await settle();
  assert.deepEqual([sheet.open, bridge.focused, box.hidden], [false, true, true]);
  assert.equal('quiet' in bridge.dataset, false);

  await tap(bridge);
  await sheet.fire('click', { target: name });
  assert.equal(sheet.open, true);
  await sheet.fire('click', { target: sheet });
  assert.equal(sheet.open, false);

  bridge.focused = false;
  await tap(bridge);
  await more.fire('click');
  assert.deepEqual([sheet.open, bridge.focused], [false, false]);
  assert.deepEqual(win.went, []);
  assert.equal(win.fetched.length, 1);
});

test('a click that is no tap on a word is left to the browser', async () => {
  const { doc, terms: [bridge], sheet, tap, ground } = page();
  for (const [target, more] of [
    [ground, {}], [bridge, { detail: 0 }], [bridge, { ctrlKey: true }], [bridge, { metaKey: true }],
    [bridge, { shiftKey: true }],
  ]) {
    assert.equal((await tap(target, more)).kept, false);
  }
  await doc.fire('pointerdown', { target: bridge, pointerType: 'mouse' });
  await doc.fire('click', { target: bridge, detail: 1, preventDefault: assert.fail });
  assert.equal(sheet.open, false);
});

test('a tap that can show nothing goes to the page', async () => {
  const gone = page({ answer: { ok: false } });
  await gone.tap(gone.terms[0]);
  assert.deepEqual(gone.win.went, [gone.terms[0].href]);

  const slow = page({ fetcher: () => new Promise(() => {}) });
  const { clicked } = await slow.tap(slow.terms[0]);
  assert.deepEqual(slow.win.went, []);
  await slow.win.pass(GIVE_UP_AFTER);
  await clicked;
  assert.deepEqual(slow.win.went, [slow.terms[0].href]);
  assert.equal(slow.sheet.open, false);
});

test('a page without such words is left alone', () => {
  const doc = new FakeDocument();
  start(doc, {});
  start();
  assert.deepEqual(doc.listeners, {});
});
