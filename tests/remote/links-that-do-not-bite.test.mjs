// Links that do not bite: a lesser link never demotes the phone, a one-tap link acts on a tap
// and not on a load, a full room says so, and Master and the show's place move on a drag.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';
import { fire, load, settle, showState } from './harness.mjs';

const ROOM_FULL = 'The room is full - try again in a moment';

// ---- a lesser link ---------------------------------------------------------------------

test('a phone that kept its own role is told so, quietly, and the note leaves the address', () => {
  const owner = load({ search: '?already=1' });
  assert.deepEqual(owner.toasts(), ['You are already connected as the owner.']);
  assert.deepEqual(owner.seen.replaced, ['/']);
  assert.equal(owner.page('state.role'), 'full');

  const room = load({ search: '?role=room&already=1' });
  assert.deepEqual(room.toasts(), ['You are already connected with the Room link.']);
  assert.deepEqual(room.seen.replaced, ['/?role=room']);

  assert.deepEqual(load({ search: '?role=guest' }).toasts(), [], 'an ordinary link says nothing');
});

// ---- a full room -----------------------------------------------------------------------

test('a full room says so, offers Try again, and gets in when a place is free', async () => {
  const h = load({ search: '?role=guest' });
  const first = h.stream;
  await h.push('full', {});
  assert.equal(first.closed, true, 'the refused stream is let go');
  assert.equal(h.$('net-banner').hidden, false);
  assert.equal(h.$('net-text').textContent, ROOM_FULL);
  assert.equal(h.$('net-retry').hidden, false);
  assert.equal(h.$('net-retry').textContent, 'Try again');
  await settle();

  // However long it lasts it never turns into "Reconnecting...", and counts no silence: the
  // page asks again by itself, a little later each time, and is told the same.
  for (let round = 0; round < 6; round += 1) {
    const refused = h.stream;
    for (let waited = 0; h.stream === refused && waited < 20000; waited += 250) {
      await h.clock.advance(250);
      await settle();
      assert.equal(h.$('net-text').textContent, ROOM_FULL);
      assert.equal(h.$('net-for').textContent, '');
    }
    assert.notEqual(h.stream, refused, 'it asked again by itself');
    await h.push('full', {});
    await settle();
    assert.equal(h.$('net-text').textContent, ROOM_FULL);
    assert.equal(h.$('net-retry').hidden, false);
  }

  // The button asks now instead of sitting out the wait.
  const before = h.streams.length;
  h.tap(h.$('net-retry'));
  assert.equal(h.streams.length, before + 1, 'Try again opens a stream at once');
  await h.push('state', showState({ role: 'guest' }));
  assert.equal(h.$('net-banner').hidden, true);
  assert.equal(h.$('net-retry').hidden, true);

  // A link that drops later is a dropped link again, with no button.
  h.stream.fail();
  assert.equal(h.$('net-text').textContent, 'Reconnecting...');
  assert.equal(h.$('net-retry').hidden, true);
});

// ---- sliders that need a drag ----------------------------------------------------------

const at = (x, y = 0) => ({ clientX: x, clientY: y });

test('a tap on the Master track changes nothing; a drag and the keyboard do', async () => {
  const h = load();
  await h.push('state', showState());
  const master = h.$('master');
  const sent = () => h.posts().filter(([, body]) => body.address === '/show/master').map(([, body]) => body.value);
  assert.equal(master.value, '0.85');

  // A thumb lands on the track: the browser moves the slider and says so, twice.
  fire(master, 'pointerdown', at(40));
  master.value = '0.2';
  fire(master, 'input');
  assert.equal(master.value, '0.85', 'the slider is put back');
  assert.equal(h.$('master-pct').textContent, '85%');
  fire(master, 'pointermove', at(42, 1));
  fire(master, 'pointerup', at(42, 1));
  master.value = '0.2';
  fire(master, 'change');
  assert.equal(master.value, '0.85');
  await h.clock.advance(1000);
  assert.deepEqual(sent(), [], 'and lumap is asked nothing');
  assert.deepEqual(h.toasts(), ['Drag the slider to change it']);

  // A thumb that lands on it to scroll the page moves down, not along: nothing either.
  fire(master, 'pointerdown', at(40));
  fire(master, 'pointermove', at(42, 80));
  master.value = '0.2';
  fire(master, 'input');
  fire(master, 'pointercancel', at(42, 80));
  assert.equal(master.value, '0.85');
  await h.clock.advance(1000);
  assert.deepEqual(sent(), []);

  const hints = h.toasts().filter(t => t.startsWith('Drag')).length;
  // A drag: the same landing, then the finger moves.
  fire(master, 'pointerdown', at(40));
  master.value = '0.2';
  fire(master, 'input');
  assert.deepEqual(sent(), [], 'still nothing while it has not moved');
  assert.equal(h.toasts().filter(t => t.startsWith('Drag')).length, hints, 'and a drag is not told to drag');
  fire(master, 'pointermove', at(60));
  master.value = '0.3';
  fire(master, 'input');
  assert.deepEqual(sent(), [0.3]);
  assert.equal(h.$('master-pct').textContent, '30%');
  fire(master, 'pointerup', at(60));
  fire(master, 'change');
  assert.equal(master.value, '0.3');

  // The keyboard cannot slip: an arrow key moves it at once, even just after a tap.
  await h.clock.advance(1000);
  fire(master, 'pointerdown', at(10));
  fire(master, 'pointerup', at(10));
  fire(master, 'keydown', { key: 'ArrowRight' });
  master.value = '0.31';
  fire(master, 'input');
  assert.equal(sent().at(-1), 0.31);
});

test('a tap on the show-position track does not move the show; a drag seeks once', async () => {
  const h = load();
  await h.push('state', showState());
  await h.push('patch', { set: { transport: { paused: false, position: 65, length: 3725 } } });
  const bar = h.$('transport-position');
  const seeks = () => h.posts().filter(([, body]) => body.address === '/cue/seek').map(([, body]) => body.value);

  fire(bar, 'pointerdown', at(200));
  bar.value = '2000';
  fire(bar, 'input');
  assert.equal(bar.value, '65');
  assert.equal(h.$('transport-time').textContent, '1:05', 'the clock does not jump either');
  fire(bar, 'pointerup', at(201));
  bar.value = '2000';
  fire(bar, 'change');
  await settle();
  assert.deepEqual(seeks(), [], 'no seek, not even to where it already is');
  assert.equal(bar.value, '65');
  // The bar is not left held: lumap's next word moves it.
  await h.push('patch', { set: { transport: { paused: false, position: 70, length: 3725 } } });
  assert.equal(bar.value, '70');

  await h.clock.advance(1000);
  fire(bar, 'pointerdown', at(200));
  fire(bar, 'pointermove', at(230));
  bar.value = '120';
  fire(bar, 'input');
  assert.equal(h.$('transport-time').textContent, '2:00');
  fire(bar, 'pointerup', at(230));
  fire(bar, 'change');
  await settle();
  assert.deepEqual(seeks(), [120]);
});

// ---- the one-tap page ------------------------------------------------------------------

const GO_JS = fs.readFileSync(
  fileURLToPath(new URL('../../crates/lumap-control/assets/remote-go.js', import.meta.url)), 'utf8',
);

// The page as lumap serves it: the button and the line under it, and a fetch that answers
// what `reply` says (or fails when it is null).
function goPage(reply) {
  const listeners = [];
  const button = {
    dataset: { post: '/api/shortcut/bedtime', key: 'nfc-secret', label: 'Bedtime' },
    textContent: 'Bedtime',
    disabled: false,
    addEventListener: (name, fn) => { if (name === 'click') listeners.push(fn); },
  };
  const said = { textContent: 'Nothing has happened yet. Tap the button to do it.', className: 'empty' };
  const asked = [];
  let release = null;
  const context = {
    document: { getElementById: id => ({ 'go-do': button, 'go-said': said })[id] || null },
    fetch: (url, init) => {
      asked.push([url, init]);
      return new Promise((resolve, reject) => {
        release = () => {
          const r = reply.next();
          if (r === null) reject(new Error('offline'));
          else resolve({ ok: r.status === 200, status: r.status, json: async () => r.body });
        };
      });
    },
  };
  vm.runInNewContext(GO_JS, context);
  return { button, said, asked, tap: () => listeners.forEach(fn => fn({})), answer: async () => { release(); await settle(); } };
}

const replies = (...list) => ({ next: () => list.shift() });

test('opening a one-tap page asks nothing; the button POSTs and says done only once answered', async () => {
  const page = goPage(replies({ status: 200, body: { ok: true, label: 'Bedtime' } }));
  assert.deepEqual(page.asked, [], 'loading the page (or reloading it) asks lumap nothing');

  page.tap();
  page.tap();
  assert.equal(page.asked.length, 1, 'a double tap is one ask');
  const [url, init] = page.asked[0];
  assert.equal(url, '/api/shortcut/bedtime');
  assert.equal(init.method, 'POST');
  assert.equal(init.headers['Content-Type'], 'application/json');
  assert.deepEqual(JSON.parse(init.body), { k: 'nfc-secret' });
  assert.equal(page.said.textContent, 'Asking lumap...', 'not done before lumap answers');
  assert.equal(page.button.disabled, true);

  await page.answer();
  assert.equal(page.said.textContent, 'Done: lumap got "Bedtime". Tap again to do it once more.');
  assert.equal(page.button.disabled, false);
});

test('a one-tap page says what went wrong and never says done for it', async () => {
  const page = goPage(replies(
    { status: 403, body: { error: 'invalid or revoked shortcut key' } },
    null,
    { status: 500, body: { error: 'lumap is closing' } },
    { status: 200, body: { hello: 'not lumap' } },
  ));
  const outcomes = [];
  for (let i = 0; i < 4; i += 1) {
    page.tap();
    await page.answer();
    outcomes.push(page.said.textContent);
    assert.equal(page.said.className, 'empty go-bad');
    assert.equal(page.button.disabled, false, 'it can be tried again');
  }
  assert.deepEqual(outcomes, [
    'That did not work: this shortcut was turned off, or its code was made new. Try again.',
    'That did not work: lumap cannot be reached. Try again.',
    'That did not work: lumap is closing. Try again.',
    'That did not work: the answer was not lumap\'s. Try again.',
  ]);
});
