// The "?" on the phone remote's cards: the same sentence as the docs, from the one list.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { fire, load, settle, shown, showState } from './harness.mjs';

const require = createRequire(import.meta.url);
const LumapTerms = require('../../crates/lumap-control/assets/remote-terms.js');
const TERMS = JSON.parse(fs.readFileSync(
  fileURLToPath(new URL('../../docs/terms.json', import.meta.url)),
  'utf8',
));
// What lumap serves at /remote-terms.json: the list itself, each with its page's address.
const SERVED = TERMS.map(t => ({ name: t.name, also: t.also || [], says: t.says, url: `https://docs.example/${t.goes_to}` }));
const term = name => TERMS.find(t => t.name === name);

function mountOn(page, reply = { ok: true, json: async () => SERVED }) {
  const asked = [];
  const fetch = async (url, init) => {
    asked.push([String(url), init && init.method]);
    if (reply instanceof Error) throw reply;
    return reply;
  };
  const mounted = LumapTerms.mount(page.document, { fetch });
  return { mounted, asked };
}

const markOf = (page, cardSelector) => page.all(`${cardSelector} .term-mark`);
const click = el => (el.listeners.get('click') || []).forEach(fn => fn({ type: 'click', target: el }));

test('every card that names things gets one "?" with a name, and nothing is fetched until a tap', () => {
  const page = load();
  const { mounted, asked } = mountOn(page);
  assert.ok(mounted.marks.length >= 8);
  mounted.marks.forEach(({ card, btn, panel }) => {
    assert.equal(card.children.filter(c => c.classList.contains('term-mark')).length, 1, 'one "?" to a card');
    assert.equal(btn.tagName, 'BUTTON');
    assert.equal(btn.getAttribute('type'), 'button');
    assert.match(btn.getAttribute('aria-label'), /^What is .+\?$/);
    assert.equal(btn.getAttribute('aria-expanded'), 'false');
    assert.equal(btn.getAttribute('aria-controls'), panel.id);
    assert.equal(panel.hidden, true);
  });
  assert.deepEqual(asked, []);
  // The "?" goes before the title and the text right after it, never between the controls.
  const lamp = page.$('lamp-card');
  assert.equal(lamp.children[0].className, 'term-mark');
  assert.equal(lamp.children[1].tagName, 'H2');
  assert.equal(lamp.children[2].className, 'term-panel');
});

test('a tap shows the docs sentence and the page for each name, and only reads', async () => {
  const page = load();
  const { asked } = mountOn(page);
  const [mark] = page.all('.term-mark').filter(b => /GO/.test(b.getAttribute('aria-label')));
  assert.ok(mark, 'the cues card explains GO');
  click(mark);
  await settle();
  assert.deepEqual(asked, [['/remote-terms.json', undefined]]);
  const panel = page.$(mark.getAttribute('aria-controls'));
  assert.equal(panel.hidden, false);
  assert.equal(mark.getAttribute('aria-expanded'), 'true');
  const text = panel.textContent;
  for (const name of ['cue', 'GO', 'GO guard']) assert.ok(text.includes(term(name).says), `${name} sentence`);
  const links = page.all(`#${panel.id} .term-link`);
  assert.equal(links[1].getAttribute('href'), `https://docs.example/${term('GO').goes_to}`);
  assert.equal(links[1].getAttribute('target'), '_blank');
  assert.equal(links[1].getAttribute('rel'), 'noopener noreferrer');
  assert.equal(links[1].getAttribute('aria-label'), 'Read more about GO in the lumap docs');
  // Nothing went to lumap but the one read: no parameter, no GO.
  assert.deepEqual(page.posts(), []);
  click(mark);
  assert.equal(panel.hidden, true);
  assert.equal(mark.getAttribute('aria-expanded'), 'false');
  // A second opening uses the list already read.
  click(mark);
  await settle();
  assert.equal(asked.length, 1);
});

test('the game pad also explains the game being played, by its title, and an older name finds it', async () => {
  const page = load();
  mountOn(page);
  page.$('game-title').textContent = 'Mote Fetch';
  const mark = markOf(page, '#tab-game')[0];
  click(mark);
  await settle();
  const panel = page.$(mark.getAttribute('aria-controls'));
  assert.ok(panel.textContent.includes(term('Mote Fetch').says));
  assert.ok(panel.textContent.includes(term('Game pad').says));
  assert.deepEqual(LumapTerms.resolve(SERVED, ['mote pet', 'Mote', 'nothing like it']).map(t => t.name), ['Mote']);
});

test('with lumap out of reach the "?" says so and every control still works', async () => {
  const page = load();
  const { mounted } = mountOn(page, new TypeError('Failed to fetch'));
  const { btn, panel } = mounted.marks[0];
  click(btn);
  await settle();
  assert.equal(panel.hidden, false);
  assert.equal(panel.textContent, "The word list could not be loaded. Try again when the wall's computer is back.");
  assert.equal(page.$('go').disabled, false);
});

test('a guest sees a "?" only on the cards a guest may use', async () => {
  const page = load({ search: '?role=guest' });
  await page.push('state', showState({ role: 'guest' }));
  mountOn(page);
  const visible = page.all('.term-mark').filter(shown).map(b => b.getAttribute('aria-label'));
  assert.ok(visible.some(label => label.includes('Room Lamp')));
  assert.ok(!visible.some(label => label.includes('GO')), 'a guest never sees the cues');
  assert.ok(!visible.some(label => label.includes('Phone Pocket')));
});

// ---- kept on the phone, and the thumb bar's words: the page as lumap serves it ---------------

function phoneStore() {
  const kept = new Map();
  return {
    getItem: key => (kept.has(key) ? kept.get(key) : null),
    setItem: (key, value) => { kept.set(key, String(value)); },
    removeItem: key => { kept.delete(key); },
    get size() { return kept.size; },
  };
}

// The whole page with its "?", opened by a phone that has `storage`.
const visit = (options = {}) => load({
  panels: ['remote-terms.js'],
  version: '1.0.0',
  replies: { '/remote-terms.json': { status: 200, body: SERVED } },
  ...options,
});
const listReads = h => h.gets().filter(url => url === '/remote-terms.json').length;
const goMark = h => h.all('.term-mark').find(b => /GO/.test(b.getAttribute('aria-label')));
const panelOf = (h, mark) => h.$(mark.getAttribute('aria-controls'));
const NOT_LOADED = "The word list could not be loaded. Try again when the wall's computer is back.";

async function askGo(h) {
  h.tap(goMark(h));
  await settle();
  return panelOf(h, goMark(h)).textContent;
}

test('the second visit opens a "?" with no fetch, and a new version of lumap fetches again', async () => {
  const storage = phoneStore();
  const first = visit({ storage });
  assert.ok((await askGo(first)).includes(term('GO').says));
  assert.equal(listReads(first), 1);

  const second = visit({ storage });
  assert.ok((await askGo(second)).includes(term('GO').says));
  assert.equal(listReads(second), 0);

  const told = SERVED.map(t => (t.name === 'GO' ? { ...t, says: 'The new sentence for it.' } : t));
  const updated = visit({ storage, version: '1.1.0', replies: { '/remote-terms.json': { status: 200, body: told } } });
  assert.ok((await askGo(updated)).includes('The new sentence for it.'));
  assert.equal(listReads(updated), 1);
  assert.equal(storage.size, 1, 'the old list is not left behind');
});

test('with the computer away a kept list still opens, and with none the "?" says when to try again', async () => {
  const storage = phoneStore();
  await askGo(visit({ storage }));
  assert.ok((await askGo(visit({ storage, down: true }))).includes(term('GO').says));

  // Another version's list is thrown away, not shown as if it were this one's.
  const old = visit({ storage, down: true, version: '1.1.0' });
  assert.equal(await askGo(old), NOT_LOADED);
  assert.equal(storage.size, 0);
  // It is asked for again on the next tap, once the computer is back.
  old.net.down = false;
  old.tap(goMark(old));
  assert.ok((await askGo(old)).includes(term('GO').says));

  // A phone that keeps nothing, or whose kept text is spoiled, is no worse off than before.
  const refuses = () => { throw new Error('not allowed'); };
  assert.ok((await askGo(visit({ storage: { getItem: refuses, setItem: refuses, removeItem: refuses } }))).includes(term('GO').says));
  storage.setItem('lumap.terms.v1', '{"version":"1.0.0","list":[{}]}');
  assert.ok((await askGo(visit({ storage }))).includes(term('GO').says));
});

test('a long press on the name of the link says what the thumb bar does, and presses nothing', async () => {
  const h = visit({ search: '?role=show' });
  await h.push('state', showState({ role: 'show' }));
  const tag = h.$('role-tag');
  const before = h.posts().length;
  assert.equal(tag.tagName, 'BUTTON', 'Enter and a switch press it');
  assert.equal(tag.getAttribute('aria-label'), 'Show operator: words on this page');

  // A brush, and a finger that slides away, open nothing.
  fire(tag, 'pointerdown', { clientX: 10, clientY: 10 });
  await h.clock.advance(400);
  fire(tag, 'pointerup');
  await h.clock.advance(400);
  fire(tag, 'pointerdown', { clientX: 10, clientY: 10 });
  fire(tag, 'pointermove', { clientX: 60, clientY: 10 });
  await h.clock.advance(700);
  assert.equal(shown(h.$('words-sheet')), false);

  fire(tag, 'pointerdown', { clientX: 10, clientY: 10 });
  await h.clock.advance(600);
  assert.equal(shown(h.$('words-sheet')), true);
  assert.equal(h.document.activeElement, h.$('words-title'));
  // The finger comes up where the shade is now: that is not a tap outside.
  fire(h.$('words-sheet-backdrop'), 'click');
  assert.equal(shown(h.$('words-sheet')), true);
  const says = h.$('words-list').textContent;
  for (const name of ['GO', 'Hold to Blackout']) assert.ok(says.includes(term(name).says), name);
  assert.ok(!says.includes(term('Launch').says), 'this link has no game');
  assert.equal(h.posts().length, before, 'nothing went to the wall');
  assert.equal(h.$('go').disabled, false);
});

test('the words close by Close, Esc and a tap outside, and focus goes back to what opened them', async () => {
  const h = visit({ search: '?role=guest' });
  await h.push('state', showState({ role: 'guest' }));
  const tag = h.$('role-tag');
  const closers = [
    () => h.tap(h.$('words-close')),
    () => h.emitDocument('keydown', { key: 'Escape' }),
    () => { fire(h.$('words-sheet-backdrop'), 'pointerdown'); h.tap(h.$('words-sheet-backdrop')); },
  ];
  for (const close of closers) {
    h.tap(tag); // what Enter on it does too
    await settle();
    assert.equal(shown(h.$('words-sheet')), true);
    assert.equal(h.$('words-list').textContent.includes(term('Launch').says), true);
    assert.equal(h.$('words-list').textContent.includes(term('GO').says), false, 'a guest has no GO');
    close();
    assert.equal(h.$('words-sheet').hidden, true);
    assert.equal(h.$('words-sheet-backdrop').hidden, true);
    assert.equal(h.document.activeElement, tag);
  }
});

test('the full link, which shows no name, gets the words from the "?" of the cues', async () => {
  const h = visit();
  await h.push('state', showState());
  assert.equal(shown(h.$('role-tag')), false);
  await askGo(h);
  const [open] = h.all(`#${panelOf(h, goMark(h)).id} .words-open`);
  assert.equal(open.textContent, 'Words on this page');
  h.tap(open);
  await settle();
  const says = h.$('words-list').textContent;
  for (const name of ['GO', 'Hold to Blackout', 'Launch']) assert.ok(says.includes(term(name).says), name);
  h.tap(h.$('words-close'));
  assert.equal(h.document.activeElement, open);
  assert.deepEqual(h.posts(), []);
});
