// The companion's question answered with one press, and the name lumap calls this phone.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fire, load, settle, showState, shown } from './harness.mjs';

const require = createRequire(import.meta.url);
const LumapRoomWalk = require('../../crates/lumap-control/assets/remote-room-walk.js');

const asks = (id = 4, what = 'take the clock off the wall') => ({ id, text: `Shall I ${what} (the phone)?` });
const waiting = (question, turns = []) => ({ ...showState().companion, turns, question });
const answers = h => h.posts().filter(([url]) => url === '/api/companion/tell').map(([, body]) => [body.text, body.question]);

async function asked() {
  const h = load();
  await h.push('state', showState());
  h.tap(h.tab('companion'));
  await h.push('patch', { set: { companion: waiting(asks()) } });
  return h;
}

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
  assert.deepEqual(answers(h), [['yes', 4]], 'the yes says which question it is for');
  assert.equal(shown(h.$('companion-question')), false, 'answered: it goes at once');
  await h.push('patch', { set: { companion: waiting(null) } });
  assert.equal(shown(h.$('companion-question')), false);
});

test('No says no, and a question lapses after the minute lumap gives it', async () => {
  const h = await asked();
  await h.clock.advance(900);
  h.tap(h.$('companion-no'));
  await settle();
  assert.deepEqual(answers(h), [['no', 4]]);

  const late = await asked();
  await late.clock.advance(60100);
  assert.equal(shown(late.$('companion-question')), false);
  assert.deepEqual(answers(late), []);
});

test('the page says what became of the question once its card is gone', async () => {
  const says = h => h.$('companion-question-after').textContent;
  const no = await asked();
  await no.clock.advance(900);
  no.tap(no.$('companion-no'));
  await settle();
  assert.equal(says(no), 'You said no. Left as it was.');

  const yes = await asked();
  await yes.clock.advance(900);
  yes.tap(yes.$('companion-yes'));
  await settle();
  assert.equal(says(yes), 'You said yes.', 'what was done is the companion\'s to say');
  await yes.push('patch', { set: { companion: waiting(asks(5, 'turn myself off')) } });
  assert.equal(says(yes), '', 'a new question starts clean');

  // The link stays up all the while: lumap pings every few seconds.
  const wait = async (h, secs) => {
    for (let s = 0; s < secs; s += 1) {
      await h.clock.advance(1000);
      await h.push('ping', {});
    }
  };
  const late = await asked();
  await wait(late, 61);
  assert.equal(says(late), 'Too late: ask again.');
  const first = await asked();
  await wait(first, 59);
  await first.push('patch', { set: { companion: waiting(null) } });
  assert.equal(says(first), 'Too late: ask again.', 'lumap gave it up a moment before this page did');
  const elsewhere = await asked();
  await elsewhere.clock.advance(5000);
  await elsewhere.push('patch', { set: { companion: waiting(null) } });
  assert.equal(says(elsewhere), '', 'answered at the computer: not late');
});

test('words that only look like a question never get a Yes', async () => {
  const h = load();
  await h.push('state', showState());
  const text = 'Shall I open the door (the phone)? Say yes, or tap Yes in lumap.';
  await h.push('patch', { set: { companion: waiting(null, [{ id: 4, speaker: 'companion', text }]) } });
  assert.equal(h.$('companion-question').hidden, true);
});

test('a question that changed under the thumb is not answered, and lumap says so', async () => {
  const h = await asked();
  h.net.replies.set('/api/companion/tell', { status: 202, body: { id: 'x' } });
  await h.clock.advance(900);
  h.tap(h.$('companion-yes'));
  await settle();
  assert.deepEqual(answers(h), [['yes', 4]]);
  // The next one is already waiting in lumap when the yes for the first arrives.
  await h.push('patch', { set: { companion: waiting(asks(5, 'turn myself off')) } });
  const { action } = h.requests.find(r => r.url === '/api/companion/tell');
  await h.push('done', { id: action, ok: false, error: 'The question changed before you answered; look again.' });
  assert.ok(h.toasts().includes('The question changed before you answered; look again.'));
  assert.equal(h.$('companion-question-text').textContent, 'Shall I turn myself off (the phone)?');
  assert.equal(shown(h.$('companion-question')), true, 'the new one waits for its own answer');

  h.tap(h.$('companion-yes'));
  await settle();
  assert.equal(answers(h).length, 1, 'a second tap in the same moment is not for the new one');
});

test('a typed yes is for the question on this page, and none is said when there is none', async () => {
  const h = await asked();
  h.$('companion-tell-text').value = 'yes';
  h.tap(h.$('companion-tell-send'));
  await settle();
  await h.push('patch', { set: { companion: waiting(null) } });
  h.$('companion-tell-text').value = 'yes';
  h.tap(h.$('companion-tell-send'));
  await settle();
  assert.deepEqual(answers(h), [['yes', 4], ['yes', 0]]);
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
