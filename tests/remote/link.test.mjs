// Locked out, out of reach, or without an answer: the page says which, shows nothing it should
// not, and never sends an old tap late (remote-link.js).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { fire, load, settle, showState } from './harness.mjs';

const refused = h => h.net.replies.set('/api/state', { status: 401, body: { error: 'authentication required' } });
const ownerState = () => showState({
  wall: 'The show is on the wall.',
  companion: { ...showState().companion, turns: [{ speaker: 'you', text: 'remind me of the doctor' }] },
});

function onlyTheCard(h, title) {
  assert.equal(h.$('lock-title').textContent, title);
  assert.equal(h.$('pin-overlay').hidden, false);
  ['app', 'tabs', 'wall-line', 'go', 'blackout', 'item-sheet'].forEach(id => {
    assert.equal(h.document.getElementById(id), null, `#${id} is still on the page`);
  });
  assert.doesNotMatch(h.body.textContent, /Opening|Studio|doctor|on the wall/);
  assert.equal(h.page('state.cues.length'), 0, 'and not in what the page remembers');
}

test('a removed phone says so on one card, with nothing else left on the page', async () => {
  const h = load();
  await h.push('state', ownerState());
  refused(h);
  await h.push('bye', { reason: 'revoked' });
  onlyTheCard(h, 'This phone was removed');
  assert.equal(h.$('pin-row').hidden, true);
  assert.equal(h.$('lock-retry').hidden, false);
  assert.equal(h.document.activeElement, h.$('lock-title'));

  // What still runs on the page finds nothing to break and asks lumap nothing.
  h.emitDocument('pointerdown');
  h.emitWindow('blur');
  h.emitDocument('visibilitychange');
  assert.equal(await h.page("post('/api/cue/go', {})"), false);
  await h.clock.advance(60000);
  assert.deepEqual(h.requests, []);
  onlyTheCard(h, 'This phone was removed');

  // Let in again, the one button brings the whole page back.
  h.net.replies.delete('/api/state');
  h.tap(h.$('lock-retry'));
  await settle();
  await h.push('state', ownerState());
  assert.equal(h.$('pin-overlay').hidden, true);
  assert.equal(h.$('cues').children.length, 2);
  h.tap(h.$('go'));
  assert.equal(h.posts().at(-1)[0], '/api/cue/go');
});

test('an ended guest link never asks a guest for the PIN; the full link does', async () => {
  const guest = load({ search: '?role=guest' });
  refused(guest);
  guest.stream.fail();
  await settle();
  onlyTheCard(guest, 'This link has ended');
  assert.equal(guest.$('pin-row').hidden, true);
  guest.tap(guest.$('lock-retry'));
  await settle();
  assert.equal(guest.$('pin-error').textContent, 'Still not let in.');
  assert.equal(guest.$('lock-title').textContent, 'This link has ended');

  const owner = load();
  refused(owner);
  owner.stream.fail();
  await settle();
  assert.equal(owner.$('pin-row').hidden, false);
  assert.equal(owner.$('lock-retry').hidden, true);
  owner.net.replies.set('/api/pair', { status: 401, body: { error: 'invalid pin' } });
  owner.$('pin-input').value = '11111111';
  owner.tap(owner.$('pin-submit'));
  await settle();
  assert.match(owner.$('pin-error').textContent, /^That PIN is not right/);
});

test('the PIN is 8 digits, with or without its space, and a phone made to wait is told the other way in', async () => {
  const h = load();
  refused(h);
  h.stream.fail();
  await settle();
  const type = async pin => {
    h.$('pin-input').value = pin;
    h.tap(h.$('pin-submit'));
    await settle();
    return h.$('pin-error').textContent;
  };
  const room = Number(h.$('pin-input').getAttribute('maxlength'));
  assert.ok(room >= ' 1234 5678 '.length, 'a pasted PIN is not cut short');
  assert.match(h.$('lock-why').textContent, /8-digit PIN/);

  for (const wrong of ['', '123456', '123456789', '1234567a']) {
    assert.equal(await type(wrong), 'Type the 8 digits the computer shows.', wrong);
  }
  assert.deepEqual(h.posts(), [], 'none of them costs a try');

  const error = 'Too many wrong PINs. Try again in 30 seconds.';
  h.net.replies.set('/api/pair', { status: 429, body: { error, retry_after: 30 } });
  assert.equal(await type('1234 5678'), 
    `${error} Or choose Full remote in lumap and scan its code: that lets this phone in now, without a name.`);
  assert.deepEqual(h.posts(), [['/api/pair', { pin: '12345678' }]]);
});

test('while lumap is out of reach taps are refused, not kept, and Blackout is still tried', async () => {
  const h = load();
  await h.push('state', showState());
  h.net.down = true;
  h.stream.fail();
  await settle();
  assert.ok(h.body.classList.contains('waiting'), 'the controls look like they wait');
  await h.clock.advance(12000);
  assert.match(h.$('net-for').textContent, /^no word from lumap for \d+ s$/);
  const before = h.posts().length;
  h.tap(h.$('go'));
  await settle();
  assert.equal(h.posts().length, before, 'the tap is not sent');
  assert.ok(h.toasts().includes('Not sent: waiting for lumap'));
  const bo = h.$('blackout');
  fire(bo, 'pointerdown', { button: 0 });
  await h.clock.advance(700);
  assert.deepEqual([h.posts().at(-1)[0], h.posts().at(-1)[1].address], ['/api/param', '/show/blackout']);
  assert.ok(h.toasts().some(t => t.startsWith('Blackout not sent')));

  h.net.down = false;
  await h.clock.advance(20000);
  const sent = h.posts().length;
  await h.push('state', showState({ name: 'Back', current: 1 }));
  await h.clock.advance(5000);
  assert.equal(h.$('status').textContent, 'Back');
  assert.equal(h.body.classList.contains('waiting'), false);
  assert.equal(h.posts().length, sent, 'nothing old goes out when it is back');
});

test('a phone that wakes says it is waiting until lumap has spoken', async () => {
  const h = load();
  await h.push('state', showState());
  h.document.hidden = true;
  h.emitDocument('visibilitychange');
  h.document.hidden = false;
  h.emitDocument('visibilitychange');
  await h.clock.advance(1400);
  assert.equal(h.$('net-banner').hidden, true, 'a quick return says nothing');
  await h.clock.advance(200);
  assert.equal(h.$('net-banner').hidden, false);
  await h.push('state', showState());
  assert.equal(h.$('net-banner').hidden, true);
});

test('a tap whose answer the dropped link took with it is said to be unknown', async () => {
  const h = load();
  await h.push('state', showState({ client: 's1' }));
  h.net.replies.set('/api/cue/go', { status: 202, body: { id: 'x' } });
  h.tap(h.$('go'));
  await settle();
  h.stream.fail();
  await settle();
  assert.ok(h.toasts().includes('The link dropped before lumap answered. Look at the wall.'));
});

const hide = (h, hidden) => {
  h.document.hidden = hidden;
  h.emitDocument('visibilitychange');
};
const holdBlackout = async h => {
  fire(h.$('blackout'), 'pointerdown');
  await h.clock.advance(600);
};

test('hiding the page gives up a GO on its way, and says so when somebody looks again', async () => {
  const h = load();
  await h.push('state', showState());
  h.net.replies.set('/api/cue/go', { hangs: true });
  h.net.replies.set('/api/param', { hangs: true });
  h.tap(h.$('go'));
  await holdBlackout(h);
  const [go, blackout] = h.requests.filter(r => r.method === 'POST');
  hide(h, true);
  await settle();
  assert.equal(go.dropped, true);
  assert.equal(blackout.dropped, false, 'a blackout goes through');
  assert.deepEqual(h.toasts(), []);
  hide(h, false);
  assert.deepEqual(h.toasts(), ['This page went out of sight before lumap answered. Look at the wall.']);
});

test('a page that wakes sends nothing but Blackout until lumap has said how things stand', async () => {
  const h = load();
  await h.push('state', showState());
  hide(h, true);
  hide(h, false);
  h.tap(h.$('go'));
  await settle();
  assert.deepEqual(h.posts(), []);
  assert.deepEqual(h.toasts(), ['Not sent: waiting for lumap']);
  await holdBlackout(h);
  assert.deepEqual(h.posts().map(([, b]) => [b.address, b.value]), [['/show/blackout', true]]);
  await h.push('state', showState());
  h.tap(h.$('go'));
  await settle();
  assert.equal(h.posts().at(-1)[0], '/api/cue/go');
});

test('a blackout or its release that lumap does not answer is given up after 5 seconds', async () => {
  const h = load();
  await h.push('state', showState());
  h.net.replies.set('/api/param', { hangs: true });
  for (const [on, says] of [[false, 'Blackout not sent'], [true, 'Release not sent']]) {
    await h.push('patch', { params: { '/show/blackout': on } });
    await holdBlackout(h);
    const sent = h.requests.filter(r => r.method === 'POST').at(-1);
    assert.equal(sent.body.value, !on);
    await h.clock.advance(4900);
    assert.equal(sent.dropped, false);
    await h.clock.advance(200);
    assert.equal(sent.dropped, true, 'it must not land later');
    assert.ok(h.toasts().some(t => t.startsWith(says)), h.toasts().join());
  }
});

test('while lumap is out of reach a blackout is tried and its release is not', async () => {
  const h = load();
  await h.push('state', showState({ params: { ...showState().params, '/show/blackout': true } }));
  h.net.down = true;
  h.stream.fail();
  await settle();
  await holdBlackout(h);
  assert.deepEqual(h.posts(), [], 'light that comes late is as bad as a late cue');
  assert.ok(h.toasts().includes('Not sent: waiting for lumap'));
});

test('the page keeps every part of the state lumap sends it, and drops it when it is locked out', async () => {
  const wire = fs.readFileSync(new URL('../../crates/lumap-control/src/web/wire.rs', import.meta.url), 'utf8');
  const from = wire.indexOf('fn wire_state_inner');
  const sent = [...wire.slice(from, wire.indexOf('\n}', from)).matchAll(/^ {8}"([a-z_]+)":/gm)].map(m => m[1]);
  assert.ok(sent.length > 30, `found only ${sent.join(', ')}`);
  const h = load();
  // The dock is a page of its own (remote-dock.js).
  const kept = h.page('Object.keys(state).join()').split(',');
  assert.deepEqual(sent.filter(key => key !== 'dock' && !kept.includes(key)), []);

  const wall = { id: 'bed', name: 'Bed wall' };
  await h.push('state', showState({ room_surfaces: [wall] }));
  assert.equal(h.page('state.room_surfaces.length'), 1);
  await h.push('patch', { set: { room_surfaces: [wall, { id: 'door', name: 'Door' }] } });
  assert.equal(h.page('state.room_surfaces.length'), 2);
  h.page('forgetState()');
  assert.equal(h.page('state.room_surfaces.length'), 0);
});
