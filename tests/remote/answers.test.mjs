// The companion's question answered with one press, and the name lumap calls this phone.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { fire, load, settle, showState, shown } from './harness.mjs';

const require = createRequire(import.meta.url);
const LumapRoomWalk = require('../../crates/lumap-control/assets/remote-room-walk.js');
const RIGHTS = fs.readFileSync(new URL('../../crates/lumap-session/src/state/companion_rights.rs', import.meta.url), 'utf8');

const asks = (id = 4) => ({ id, speaker: 'companion', text: 'Shall I take the clock off the wall (the phone)? Say yes, or tap Yes in lumap.' });
const withTurns = (...turns) => ({ ...showState().companion, turns });
const answers = h => h.posts().filter(([url]) => url === '/api/companion/tell').map(([, body]) => body.text);

async function asked() {
  const h = load();
  await h.push('state', showState());
  h.tap(h.tab('companion'));
  await h.push('patch', { set: { companion: withTurns(asks()) } });
  return h;
}

test('lumap still ends its question with the words the page looks for', () => {
  assert.ok(RIGHTS.includes('Say yes, or tap Yes in lumap.'), 'remote-companion.js ASKS has to follow this sentence');
});

test('a question gets Yes and No, and one press answers it once', async () => {
  const h = await asked();
  assert.equal(shown(h.$('companion-question')), true);
  assert.equal(h.$('companion-question-text').textContent, 'Shall I take the clock off the wall (the phone)?');
  h.tap(h.$('companion-yes'));
  await settle();
  assert.deepEqual(answers(h), [], 'a thumb already on its way down answers nothing');

  await h.clock.advance(900);
  h.tap(h.$('companion-yes'));
  h.tap(h.$('companion-no'));
  await settle();
  assert.deepEqual(answers(h), ['yes']);
  await h.push('patch', { set: { companion: withTurns(asks(), { id: 5, speaker: 'companion', text: 'Done.' }) } });
  assert.equal(shown(h.$('companion-question')), false);
});

test('No says no, and a question lapses after the minute lumap gives it', async () => {
  const h = await asked();
  await h.clock.advance(900);
  h.tap(h.$('companion-no'));
  await settle();
  assert.deepEqual(answers(h), ['no']);

  const late = await asked();
  await late.clock.advance(60100);
  assert.equal(shown(late.$('companion-question')), false);
  assert.deepEqual(answers(late), []);
});

test('what the person typed is never taken for a question', async () => {
  const h = load();
  await h.push('state', showState());
  await h.push('patch', { set: { companion: withTurns({ ...asks(), speaker: 'you' }) } });
  assert.equal(h.$('companion-question').hidden, true);
});

const walk = el => [el, ...(el.children || []).flatMap(walk)];

function identity(phone, over = {}) {
  const h = load();
  const host = h.document.createElement('div');
  const store = { phone };
  const calls = [];
  const card = LumapRoomWalk.mountPhoneIdentity(host, {
    document: h.document,
    fetch: async (url, init = {}) => {
      calls.push([init.method || 'GET', url]);
      if (init.method === 'POST') store.phone = { ...store.phone, name: JSON.parse(init.body).name };
      return store.phone
        ? { ok: true, status: 200, json: async () => ({ ok: true, phone: store.phone }) }
        : { ok: false, status: 401, json: async () => ({}) };
    },
    ...over,
  });
  return { card, calls, store, get: id => walk(host).find(el => el.id === id) };
}

test('a phone lumap knows is shown its name and can change it', async () => {
  const { card, get } = identity({ id: 'phone-2', name: 'Phone 2', role: 'full' });
  assert.equal(card.known(), null, 'not said yet');
  await card.load();
  assert.equal(card.known(), true);
  assert.equal(get('phone-name-input').value, 'Phone 2');
  get('phone-name-input').value = 'Kitchen phone';
  fire(get('phone-name-save'), 'click');
  await settle();
  assert.match(get('phone-identity-status').textContent, /"Kitchen phone".*The computer shows this name/);
});

test('a phone let in by a link is given a name with the PIN from the computer', async () => {
  const typed = [];
  const page = identity(null, {
    pair: async pin => {
      typed.push(pin);
      page.store.phone = { id: 'phone-3', name: 'Phone 3', role: 'full' };
      return { error: '', known: true };
    },
  });
  await page.card.load();
  assert.equal(page.card.known(), false);
  assert.equal(page.get('phone-pin-box').hidden, false);
  assert.equal(page.get('phone-name-row').hidden, true);

  page.get('phone-pin-input').value = '12';
  fire(page.get('phone-pin-send'), 'click');
  await settle();
  assert.deepEqual(typed, [], 'half a PIN is not tried');

  page.get('phone-pin-input').value = '000000';
  fire(page.get('phone-pin-send'), 'click');
  await settle();
  await settle();
  assert.deepEqual(typed, ['000000']);
  assert.equal(page.card.known(), true);
  assert.equal(page.get('phone-name-row').hidden, false);
});
