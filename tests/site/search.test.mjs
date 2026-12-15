// Tests for site/search.js, and for the list `cargo xtask docs` makes for it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  LIMIT, SYNONYMS, entries, glossary, isTyping, marked, meaning, move, score, search, snippet, start, variants,
  wireSearch, words,
} from '../../site/search.js';
import { FakeDocument, FakeElement } from './fake-dom.mjs';

const INDEX = {
  pages: [
    {
      section: 'Rig',
      title: 'Projectors',
      url: 'rig/projectors.html',
      parts: [
        ['', '', 'Tell lumap which projector is on which display.'],
        ['Identify a projector', 'identify-a-projector', 'Press I and each wall shows its name.'],
      ],
    },
    {
      section: 'Design',
      title: 'Corner pin',
      url: 'design/corner-pin.html',
      parts: [['', '', 'Drag the corners until the picture from the projector fits.']],
    },
  ],
};
const TERMS = glossary({
  terms: [
    ['corner pin', ['corner-pin', 'four corners'], 'Four corners you drag.', 'design/corner-pin.html'],
    ['corner', [], 'Where two walls meet.', 'rig/projectors.html#identify-a-projector'],
    ['GO', [], 'The button that starts the next cue.', 'perform/cues.html'],
  ],
});
const ALL = entries(INDEX);
const urls = results => results.map(({ entry }) => entry.url);

const REAL = JSON.parse(readFileSync(new URL('../../site/docs/search.json', import.meta.url), 'utf8'));

test('the generated list answers what people ask first', () => {
  const real = entries(REAL);
  for (const [query, page, heading] of [
    ['midi learn', 'perform/control.html', 'MIDI learn'],
    ['phone remote', 'interactive/phone-remote.html', ''],
    ['ffmpeg', 'get-started/files.html', 'Where ffmpeg comes from'],
    ['scan the room', 'rig/scan.html', ''],
  ]) {
    const top = search(real, query).slice(0, 3).map(({ entry }) => `${entry.page} ${entry.heading}`);
    assert.ok(top.includes(`${page} ${heading}`), `${query}: ${top.join(', ')}`);
  }
});

test('any spelling of a word gives what it means first', () => {
  const pages = entries(REAL);
  const terms = glossary(REAL);
  for (const [typed, name] of [
    ['Light Bridge', 'Light Bridge'], ['keystone', 'keystone'], ['soft edge', 'edge blending'],
    ['Magic Wand', 'Pick Surface'], ['PS5', 'DualSense'], ['PS4 controller', 'DualSense'],
    ['beamer', 'projector'], ['webcam', 'camera'], ['seam', 'edge blending'], ['dark', 'blackout'],
    ['playlist', 'setlist'], ['text to speech', 'TTS'], ['remote', 'phone remote'], ['mapping', 'warp'],
    ['cues', 'cue'], ['blend gamma', 'blend gamma'],
  ]) {
    const [first, ...rest] = search(pages, typed, terms);
    assert.equal(first.term?.name, name, typed);
    assert.ok(rest.length > 0 && rest.every(({ term }) => !term), `${typed}: then the pages`);
  }
});

test('every other name leads to something in the generated list', () => {
  for (const [said] of SYNONYMS) assert.ok(search(entries(REAL), said).length > 0, said);
});

test('a term is known by any spelling, its plural, or the start of its name', () => {
  const name = query => meaning(TERMS, query)?.name;
  assert.equal(name('Corner-pin'), 'corner pin');
  assert.equal(name('four corners'), 'corner pin');
  assert.equal(name('corner pins'), 'corner pin');
  assert.equal(name('corn'), 'corner', 'the shortest');
  assert.equal(name('go'), 'GO');
  assert.equal(name('co'), undefined, 'too little to guess from');
  assert.equal(name('g'), undefined);
  assert.equal(name('banana'), undefined);
  assert.deepEqual(glossary({}), []);
});

test('the place that explains a term is not listed twice', () => {
  const results = search(ALL, 'four corners', TERMS);
  assert.equal(results[0].term.name, 'corner pin');
  assert.deepEqual(results.slice(1), []);
  const book = entries({ pages: [{ section: 'Reference', title: 'Glossary', url: 'g.html', parts: [['GO', 'go', 'Go.'], ['GO guard', 'go-guard', 'Go.']] }] });
  assert.deepEqual(search(book, 'go', TERMS).slice(1).map(({ entry }) => entry.heading), ['GO guard']);
});

test('words are small letters and numbers', () => {
  assert.deepEqual(words('Cut-out 2, Près!'), ['cut', 'out', '2', 'près']);
  assert.deepEqual(words('...'), []);
});

test('a query is also asked with the names the docs use', () => {
  assert.deepEqual(variants('Keystone fix'), [['keystone', 'fix'], ['corner', 'pin', 'fix']]);
  assert.deepEqual(variants('phone remote'), [['phone', 'remote']], 'it is the docs\' name already');
  assert.deepEqual(variants('how do I scan the room'), [['scan', 'room']], 'common words are not looked for');
  assert.deepEqual(variants('four corners', TERMS), [['four', 'corners'], ['corner', 'pin']]);
  assert.deepEqual(variants('the'), [['the']], 'unless they are all there is');
});

test('a title counts more than a heading, a heading more than text, and every word is needed', () => {
  const [intro, identify, pin] = ALL;
  assert.ok(score(['projector'], intro) > score(['projector'], identify));
  assert.ok(score(['projector'], identify) > score(['projector'], pin));
  assert.equal(score(['projector', 'banana'], intro), 0);
  assert.ok(score(['corner', 'pin'], pin) > score(['pin', 'corner'], pin), 'the very name wins');
  assert.ok(score(['each', 'wall'], identify) > score(['wall', 'each'], identify), 'words in a row win');
});

test('results come best first, and no page fills the list', () => {
  assert.deepEqual(urls(search(ALL, 'proj')), [
    'rig/projectors.html', 'rig/projectors.html#identify-a-projector', 'design/corner-pin.html',
  ]);
  assert.deepEqual(urls(search(ALL, 'keystone')), ['design/corner-pin.html']);
  assert.deepEqual(search(ALL, ' '), []);
  const page = (url, count) => ({
    section: 'S', title: 'T', url, parts: Array.from({ length: count }, (_, i) => [`Same ${i}`, `same-${i}`, '']),
  });
  assert.equal(search(entries({ pages: [page('a', 9)] }), 'same').length, 3);
  const many = entries({ pages: Array.from({ length: 9 }, (_, i) => page(`p${i}`, 3)) });
  assert.equal(search(many, 'same').length, LIMIT);
});

test('found words are marked from their start', () => {
  assert.deepEqual(marked('Scan the room', ['sc', 'room']), [['Sc', true], ['an the ', false], ['room', true]]);
  assert.deepEqual(marked('None', ['x']), [['None', false]]);
});

test('the line of text starts near the first word found', () => {
  const text = `${'before '.repeat(20)}the camera sees it ${'after '.repeat(30)}`;
  const line = snippet(text, ['camera']);
  assert.ok(line.startsWith('... ') && line.endsWith(' ...') && line.includes('camera'), line);
  assert.equal(snippet('Short text.', ['missing']), 'Short text.');
});

test('the arrows go round the list', () => {
  assert.equal(move('ArrowDown', -1, 3), 0);
  assert.equal(move('ArrowDown', 2, 3), 0);
  assert.equal(move('ArrowUp', 0, 3), 2);
  assert.equal(move('ArrowUp', 2, 3), 1);
  assert.equal(move('Home', 1, 3), 1);
  assert.equal(move('ArrowDown', -1, 0), -1);
});

test('a key pressed in a field is left to the field', () => {
  assert.ok(isTyping({ tagName: 'INPUT' }));
  assert.ok(isTyping({ tagName: 'DIV', isContentEditable: true }));
  assert.ok(!isTyping({ tagName: 'BODY' }));
  assert.ok(!isTyping(undefined));
});

/** A docs page with its search box, over `fetcher`. */
function page(fetcher, address = 'https://example.org/docs/rig/scan.html') {
  const doc = new FakeDocument();
  doc.byId['docs-search'] = new FakeElement({ dataset: { index: '../search.json' } });
  doc.byId['docs-results'] = new FakeElement({ hidden: true });
  doc.byId['docs-search-status'] = new FakeElement();
  doc.byId['docs-search-none'] = new FakeElement({ hidden: true });
  const opened = [];
  wireSearch(doc, { fetcher, go: to => opened.push(to), address });
  const input = doc.byId['docs-search'];
  return {
    doc, opened, input,
    list: doc.byId['docs-results'],
    status: doc.byId['docs-search-status'],
    none: doc.byId['docs-search-none'],
    type: async text => { input.value = text; await input.fire('input'); },
    press: async key => {
      const event = { key, stopped: false, preventDefault() { this.stopped = true; } };
      await input.fire('keydown', event);
      return event.stopped;
    },
  };
}

const served = async () => ({ ok: true, json: async () => INDEX });

test('typing lists results that open at their heading', async () => {
  const asked = [];
  const p = page(address => { asked.push(address); return served(); });
  await p.input.fire('focus');
  await p.type('identify');
  assert.deepEqual(asked, ['https://example.org/docs/search.json'], 'read once, from this site');
  assert.equal(p.list.hidden, false);
  assert.equal(p.input.getAttribute('aria-expanded'), 'true');
  assert.equal(p.status.textContent, '1 result');
  const [item] = p.list.children;
  assert.equal(item.getAttribute('role'), 'option');
  const [link] = item.children;
  assert.equal(link.getAttribute('href'), 'https://example.org/docs/rig/projectors.html#identify-a-projector');
  assert.equal(link.children[0].words, 'Rig > Projectors');
  assert.equal(link.children[1].words, 'Identify a projector');
  await p.type('projector');
  assert.equal(p.status.textContent, '3 results');
  assert.equal(p.list.children[0].children[0].children[0].words, 'Rig');
});

test('a word the docs explain comes first, with its sentence', async () => {
  const terms = [['Light Bridge', ['bridge'], 'Light that leaves the wall.', 'ambient/room-lamp.html#light-bridge']];
  const p = page(async () => ({ ok: true, json: async () => ({ ...INDEX, terms }) }));
  await p.type('light bri');
  assert.equal(p.status.textContent, '1 result');
  const [link] = p.list.children[0].children;
  assert.equal(link.getAttribute('href'), 'https://example.org/docs/ambient/room-lamp.html#light-bridge');
  assert.deepEqual(link.children.map(child => child.words), ['What it is', 'Light Bridge', 'Light that leaves the wall.']);
});

test('arrows mark a result, Enter opens it and Escape clears', async () => {
  const p = page(served);
  assert.equal(await p.press('Enter'), false, 'nothing to open');
  await p.type('projector');
  assert.equal(await p.press('ArrowDown'), true);
  assert.equal(await p.press('ArrowDown'), true);
  assert.equal(p.input.getAttribute('aria-activedescendant'), 'docs-result-1');
  assert.equal(p.list.children[1].getAttribute('aria-selected'), 'true');
  assert.equal(p.list.children[0].getAttribute('aria-selected'), 'false');
  assert.equal(p.list.children[1].scrolled, 1);
  assert.equal(await p.press('a'), false);
  await p.press('Enter');
  assert.deepEqual(p.opened, ['https://example.org/docs/rig/projectors.html#identify-a-projector']);
  assert.equal(p.list.hidden, true);
  assert.equal(p.input.value, '');
  await p.type('projector');
  await p.press('ArrowUp');
  assert.equal(p.input.getAttribute('aria-activedescendant'), 'docs-result-2');
  await p.press('Escape');
  assert.equal(p.input.getAttribute('aria-activedescendant'), null);
  assert.equal(p.status.textContent, '');
  await p.type('projector');
  await p.press('Enter');
  assert.equal(p.opened.at(-1), 'https://example.org/docs/rig/projectors.html', 'the first, when none is marked');
  await p.type('projector');
  await p.list.fire('click');
  assert.equal(p.list.hidden, true);
});

test('no answer says so and offers where else to look', async () => {
  const p = page(served);
  await p.type('banana ');
  assert.equal(p.none.hidden, false);
  assert.equal(p.status.textContent, 'Nothing found for "banana".');
  await p.type('projector');
  assert.equal(p.none.hidden, true);
});

test('a list that cannot be read says so and is asked for again', async () => {
  let answer = async () => ({ ok: false });
  const p = page(() => answer());
  await p.input.fire('focus');
  await p.type('projector');
  assert.match(p.status.textContent, /could not be read/);
  answer = served;
  await p.type('projector');
  assert.equal(p.status.textContent, '3 results');
});

test('an answer that comes after more was typed is dropped', async () => {
  let release;
  const p = page(() => new Promise(done => { release = () => done({ ok: true, json: async () => INDEX }); }));
  const first = p.type('projector');
  const second = p.type('identify');
  release();
  await Promise.all([first, second]);
  assert.equal(p.status.textContent, '1 result');
});

test('/ goes to the box, except while typing or with another key held', async () => {
  const p = page(served);
  const press = async event => {
    const e = { key: '/', preventDefault() { this.stopped = true; }, ...event };
    await p.doc.fire('keydown', e);
    return Boolean(e.stopped);
  };
  assert.equal(await press({ key: 'a' }), false);
  assert.equal(await press({ ctrlKey: true }), false);
  assert.equal(await press({ metaKey: true }), false);
  assert.equal(await press({ altKey: true }), false);
  assert.equal(await press({ target: { tagName: 'TEXTAREA' } }), false);
  assert.equal(p.input.focused, false);
  assert.equal(await press({}), true);
  assert.equal(p.input.focused, true);
});

test('?q= in the address is searched for', async () => {
  const p = page(served, 'https://example.org/docs/rig/scan.html?q=identify');
  assert.equal(p.input.value, 'identify');
  await new Promise(done => { setTimeout(done, 0); });
  assert.equal(p.status.textContent, '1 result');
});

test('start wires a page with a box and leaves every other page alone', async () => {
  assert.equal(start(undefined), undefined);
  const win = {
    location: { href: 'https://example.org/docs/rig/scan.html', assign(to) { this.went = to; } },
    fetch: served,
  };
  start(new FakeDocument(), win);
  for (const missing of ['docs-results', 'docs-search-status', 'docs-search-none']) {
    const { doc } = page(served);
    doc.byId['docs-search'] = new FakeElement({ dataset: { index: 'x' } });
    delete doc.byId[missing];
    start(doc, win);
    assert.equal(doc.byId['docs-search'].listeners.input, undefined, missing);
  }
  const { doc } = page(served);
  const input = new FakeElement({ dataset: { index: '../search.json' } });
  doc.byId['docs-search'] = input;
  start(doc, win);
  input.value = 'identify';
  await input.fire('input');
  await input.fire('keydown', { key: 'Enter', preventDefault() {} });
  assert.equal(win.location.went, 'https://example.org/docs/rig/projectors.html#identify-a-projector');
});
