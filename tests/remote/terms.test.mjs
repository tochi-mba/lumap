// The "?" on the phone remote's cards: the same sentence as the docs, from the one list.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { load, settle, shown, showState } from './harness.mjs';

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
  assert.match(panel.textContent, /Cannot reach lumap/);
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
