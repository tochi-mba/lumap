// Tests for site/shelf.js against a minimal stand-in document. Run with: node --test tests/site/
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { countWords, fits, inOrder, nothingWords, start } from '../../site/shelf.js';
import { FakeDocument, FakeElement } from './fake-dom.mjs';

const press = element => element.fire('click');
const pressed = chip => chip.getAttribute('aria-pressed');
const mouse = { pointerType: 'mouse' };

/** A page with three things: two need something, one flashes and is picked. */
function shelf({ lessMotion = false, playable = true } = {}) {
  const doc = new FakeDocument();
  doc.videos = [];
  doc.createElement = () => {
    const video = new FakeElement();
    video.play = async () => { if (!playable) throw new Error('no such film'); };
    video.remove = () => { video.gone = true; };
    doc.videos.push(video);
    return video;
  };
  const card = (name, dataset) => {
    const button = new FakeElement({
      hidden: true, text: 'Play', 'aria-label': `Play the film of ${name}`, dataset: { clip: `${name}/clip.mp4` },
    });
    button.before = video => { video.on = button; };
    const element = new FakeElement({ dataset });
    element.querySelector = () => button;
    return Object.assign(element, { name, button });
  };
  const cards = [
    card('Lanterns', { kind: 'room-effect', needs: 'lamps camera', words: 'lanterns room effect drift up the wall lamps camera' }),
    card('Party', { kind: 'show', needs: '', words: 'party show a whole evening disco', picked: 'yes', flashes: 'yes' }),
    card('Quiz', { kind: 'game', needs: 'music', words: 'quiz game name the song music' }),
  ];
  doc.bySelector['.shelf-card'] = cards;
  const chip = (dataset, on) => new FakeElement({ dataset, 'aria-pressed': String(on) });
  const kinds = [chip({ kind: '' }, true), chip({ kind: 'room-effect' }, false), chip({ kind: 'game' }, false)];
  const withouts = [chip({ without: 'camera' }, false), chip({ without: 'music' }, false)];
  doc.bySelector['[data-kind].shelf-chip'] = kinds;
  doc.bySelector['[data-without].shelf-chip'] = withouts;
  for (const id of ['tools', 'search', 'sort', 'things', 'status', 'none', 'none-words', 'clear']) {
    doc.byId[`shelf-${id}`] = new FakeElement({ hidden: true });
  }
  const at = id => doc.byId[`shelf-${id}`];
  at('things').append = (...sorted) => { at('things').children = sorted; };
  at('sort').value = 'new';
  return {
    doc, cards, kinds, withouts, at,
    win: { matchMedia: () => ({ matches: lessMotion }) },
    shown: () => cards.filter(c => !c.hidden).map(c => c.name),
    playing: () => doc.videos.filter(v => !v.gone).map(v => v.src),
  };
}

test('a page with nothing on it, or no page at all, is left alone', () => {
  start(undefined);
  start(new FakeDocument());
});

test('chips, search and both together say what is left', async () => {
  const page = shelf();
  start(page.doc, page.win);
  assert.equal(page.at('tools').hidden, false);
  assert.equal(page.at('status').textContent, '3 things');
  assert.equal(page.at('none').hidden, true);

  await press(page.kinds[1]);
  assert.deepEqual(page.shown(), ['Lanterns']);
  assert.deepEqual(page.kinds.map(pressed), ['false', 'true', 'false']);
  assert.equal(page.at('status').textContent, '1 of 3 things');
  await press(page.withouts[0]);
  assert.deepEqual(page.shown(), []);
  assert.equal(page.at('none').hidden, false);
  assert.match(page.at('none-words').textContent, /Turn one of the buttons off/);
  await press(page.kinds[0]);
  assert.deepEqual(page.shown(), ['Party', 'Quiz']);
  await press(page.withouts[0]);
  assert.equal(page.shown().length, 3);

  page.at('search').value = '  EVENING disco ';
  await page.at('search').fire('input');
  assert.deepEqual(page.shown(), ['Party']);
  page.at('search').value = 'whales';
  await page.at('search').fire('input');
  assert.match(page.at('none-words').textContent, /Nothing here called "whales"\. Try/);
});

test('"Show everything" undoes all of it and gives the focus to the search', async () => {
  const page = shelf();
  start(page.doc, page.win);
  page.at('search').value = 'whales';
  await press(page.kinds[2]);
  await press(page.withouts[1]);
  await press(page.at('clear'));
  assert.equal(page.shown().length, 3);
  assert.equal(page.at('search').value, '');
  assert.deepEqual([...page.kinds, ...page.withouts].map(pressed), ['true', 'false', 'false', 'false', 'false']);
  assert.equal(page.at('search').focused, true);
});

test('the picked go first when asked, and what the browser kept is used at once', async () => {
  const page = shelf();
  page.at('search').value = 'song';
  start(page.doc, page.win);
  assert.deepEqual(page.shown(), ['Quiz']);
  const names = () => page.at('things').children.map(c => c.name);
  assert.deepEqual(names(), ['Lanterns', 'Party', 'Quiz']);
  page.at('sort').value = 'picked';
  await page.at('sort').fire('change');
  assert.deepEqual(names(), ['Party', 'Lanterns', 'Quiz']);
});

test('the button plays one silent film at a time and stops it', async () => {
  const page = shelf();
  start(page.doc, page.win);
  const [lanterns, , quiz] = page.cards.map(c => c.button);
  assert.equal(lanterns.hidden, false);
  await press(lanterns);
  assert.deepEqual(page.playing(), ['Lanterns/clip.mp4']);
  const [video] = page.doc.videos;
  assert.ok(video.muted && video.loop && video.playsInline);
  assert.equal(video.on, lanterns);
  assert.equal(video.getAttribute('aria-hidden'), 'true');
  assert.equal(lanterns.textContent, 'Stop');
  assert.equal(lanterns.getAttribute('aria-label'), 'Stop the film of Lanterns');
  await press(quiz);
  assert.deepEqual(page.playing(), ['Quiz/clip.mp4']);
  assert.equal(lanterns.getAttribute('aria-label'), 'Play the film of Lanterns');
  await press(quiz);
  assert.deepEqual(page.playing(), []);
  await press(quiz);
  await press(page.kinds[1]); // A film on a card that is hidden now does not play on.
  assert.deepEqual(page.playing(), []);
});

test('a mouse over a card plays its film; a finger does not', async () => {
  const page = shelf();
  start(page.doc, page.win);
  const [card] = page.cards;
  await card.fire('pointerenter', { pointerType: 'touch' });
  assert.deepEqual(page.playing(), []);
  await card.fire('pointerenter', mouse);
  await card.fire('pointerenter', mouse);
  assert.equal(page.doc.videos.length, 1);
  await card.fire('pointerleave', { pointerType: 'touch' });
  assert.deepEqual(page.playing(), ['Lanterns/clip.mp4']);
  await card.fire('pointerleave', mouse);
  await card.fire('pointerleave', mouse);
  assert.deepEqual(page.playing(), []);
});

test('with less motion, and for a thing that flashes, only the button plays', async () => {
  const calm = shelf({ lessMotion: true });
  start(calm.doc, calm.win);
  await calm.cards[0].fire('pointerenter', mouse);
  assert.deepEqual(calm.playing(), []);
  await press(calm.cards[0].button);
  await calm.cards[0].fire('pointerleave', mouse); // Asked for, so it stays until it is stopped.
  assert.deepEqual(calm.playing(), ['Lanterns/clip.mp4']);

  const flashing = shelf();
  start(flashing.doc, {}); // A browser that cannot say what motion is wanted.
  await flashing.cards[1].fire('pointerenter', mouse);
  assert.deepEqual(flashing.playing(), []);
  await press(flashing.cards[1].button);
  assert.deepEqual(flashing.playing(), ['Party/clip.mp4']);
  await flashing.cards[0].fire('pointerenter', mouse);
  assert.deepEqual(flashing.playing(), ['Lanterns/clip.mp4']);
});

test('a card with no film is left as it is, and the others still play', async () => {
  const page = shelf();
  page.cards[0].querySelector = () => null;
  start(page.doc, page.win);
  await page.cards[0].fire('pointerenter', mouse);
  assert.deepEqual(page.playing(), []);
  await press(page.cards[2].button);
  assert.deepEqual(page.playing(), ['Quiz/clip.mp4']);
});

test('the page of a thing leaves its film to the browser: a press starts it, and nothing else', () => {
  const made = readFileSync(new URL('../../xtask/src/shelf/thing_page.rs', import.meta.url), 'utf8');
  const [film] = made.match(/<video [^>]*>/);
  for (const word of ['controls', 'muted', 'loop', 'playsinline', 'preload="none"', 'poster=', 'aria-label="Film']) {
    assert.ok(film.includes(word), word);
  }
  assert.doesNotMatch(made, /autoplay|<script/);
  assert.ok(made.indexOf('thing-flash') < made.indexOf('<video '));
  assert.match(made, />Download the file, \{\}<\/a>/);
});

test('a film that cannot be played leaves the still picture', async () => {
  const page = shelf({ playable: false });
  start(page.doc, page.win);
  const { button } = page.cards[0];
  await press(button);
  assert.deepEqual(page.playing(), []);
  assert.equal(button.textContent, 'Play');
  // One that fails late does not stop the film that took its place.
  let fail;
  page.doc.createElement = () => {
    const video = new FakeElement();
    video.play = () => (fail ? Promise.resolve() : new Promise((_, reject) => { fail = reject; }));
    video.remove = () => {};
    return video;
  };
  const first = press(button);
  const second = page.cards[2].button;
  await press(second);
  fail(new Error('late'));
  await first;
  assert.equal(second.textContent, 'Stop');
});

test('the words and the facts on their own', () => {
  assert.equal(countWords(1, 1), '1 thing');
  assert.equal(countWords(0, 12), '0 of 12 things');
  assert.match(nothingWords('  '), /fits all of that/);
  assert.ok(fits({ kind: 'game', needs: [], words: '' }, { query: '', kind: '', without: new Set() }));
  const bare = [new FakeElement(), new FakeElement({ dataset: { picked: 'yes' } })];
  assert.deepEqual(inOrder(bare, 'picked'), [bare[1], bare[0]]);
});

test('what needs the script is hidden without it, and the script finds what the page has', () => {
  const made = readFileSync(new URL('../../xtask/src/shelf/page.rs', import.meta.url), 'utf8').replaceAll('\\"', '"');
  for (const hidden of [/id="shelf-tools"[^>]* hidden>/, /id="shelf-none"[^>]* hidden>/, /class="shelf-play"[^>]* hidden>/]) {
    assert.match(made, hidden);
  }
  assert.match(made, /<h2><a href="\{\}\/">/); // The way to the thing's page needs no script.
  const script = readFileSync(new URL('../../site/shelf.js', import.meta.url), 'utf8');
  for (const [, id] of script.matchAll(/'(shelf-[a-z-]+)'/g)) assert.ok(made.includes(`id="${id}"`), id);
});
