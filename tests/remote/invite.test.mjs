// A phone opened with an invitation from Known phones (remote-invite.js): let in once, with the
// role the invitation gives, and told in plain words when it is not.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load, settle, showState, shown } from './harness.mjs';

const CODE = 'c0de'.repeat(8);
const REDEEM = '/api/phones/invite/redeem';
const PENDING = '/api/phones/pending';
const ENDED = 'This invitation has ended: its time was up, or it was closed. Ask the owner for a new link.';
const asked = (h, url) => h.requests.filter(r => r.url === url).map(r => r.body);
const refused = { status: 401, body: { error: 'authentication required' } };

async function opened(replies, over = {}) {
  const h = load({ search: `?invite=${CODE}`, replies, ...over });
  await settle();
  return h;
}

// The code is nowhere a person or another page could find it again.
function codeIsGone(h) {
  assert.equal(h.seen.replaced[0], '/', 'the address bar first of all');
  h.seen.replaced.forEach(url => assert.doesNotMatch(url, /invite|c0de/));
  assert.doesNotMatch(h.body.textContent, /c0de/);
  assert.equal(h.page('invite.code'), '');
}

test('an invitation lets the phone in once, as what it says', async () => {
  const h = await opened({ [REDEEM]: { status: 200, body: { ok: true, status: 'granted', role: 'guest' } } });
  assert.deepEqual(asked(h, REDEEM), [{ invite: CODE }]);
  codeIsGone(h);
  assert.equal(h.seen.replaced.at(-1), '/?role=guest', 'opened again it is still the guest page');
  assert.equal(h.streams.length, 1, 'and it listens only once it is in');
  await h.push('state', showState({ role: 'guest' }));
  assert.equal(h.$('pin-overlay').hidden, true);
  assert.equal(h.page('state.role'), 'guest');
  assert.equal(shown(h.$('go')), false, 'a guest gets no GO');

  // A wake or a dropped link never hands the code in again.
  h.emitDocument('visibilitychange');
  await settle();
  assert.equal(asked(h, REDEEM).length, 1);
});

test('an ended invitation says so and what to do, and asks lumap nothing more', async () => {
  const h = await opened({ [REDEEM]: { status: 401, body: { error: ENDED } }, '/api/state': refused });
  codeIsGone(h);
  assert.equal(h.$('lock-title').textContent, 'This phone is not in');
  assert.equal(h.$('lock-why').textContent, ENDED);
  assert.equal(h.document.activeElement, h.$('lock-title'));
  assert.equal(h.document.getElementById('app'), null, 'nothing else is on the page');
  assert.equal(h.streams.length, 0);
  await h.clock.advance(60000);
  assert.equal(asked(h, REDEEM).length, 1);
});

test('an ended invitation never shuts out a phone that is already in', async () => {
  const h = await opened({
    [REDEEM]: { status: 401, body: { error: ENDED } },
    '/api/state': { status: 200, body: showState({ role: 'room' }) },
  });
  assert.equal(h.$('pin-overlay').hidden, true);
  assert.equal(h.page('state.role'), 'room');
  assert.ok(h.toasts().includes(`${ENDED} This phone was already let in.`));
});

test('a phone that is in as more keeps that, and is told', async () => {
  const h = await opened({ [REDEEM]: { status: 200, body: { ok: true, status: 'already', role: 'full' } } });
  assert.equal(h.page('state.role'), 'full');
  assert.equal(h.seen.replaced.at(-1), '/');
  assert.ok(h.toasts().includes('This phone was already in as Full, so the invitation was not used.'));
});

test('a Full invitation shows the two digits and waits for Allow', async () => {
  const waiting = { status: 202, body: { ok: true, status: 'pending_approval', role: 'full', pending_id: 'pend-3', code: '07', claim_secret: 's3' } };
  const h = await opened({ [REDEEM]: waiting, [PENDING]: { status: 200, body: { ok: true, status: 'waiting', code: '07' } } });
  codeIsGone(h);
  assert.equal(h.$('lock-title').textContent, 'Your code is 07');
  assert.match(h.$('lock-why').textContent, /press Allow there/);
  assert.equal(h.$('lock-retry').hidden, true, 'there is nothing to press here');
  assert.equal(h.streams.length, 0, 'not in before somebody says so');
  await h.clock.advance(2100);
  assert.deepEqual(asked(h, PENDING), [{ pending_id: 'pend-3', claim_secret: 's3' }]);

  h.net.down = true;
  await h.clock.advance(2100);
  assert.match(h.$('pin-error').textContent, /Still trying/);
  h.net.down = false;
  h.net.replies.set(PENDING, { status: 200, body: { ok: true, status: 'approved', role: 'full' } });
  await h.clock.advance(2100);
  await settle();
  assert.equal(h.$('pin-overlay').hidden, true);
  assert.equal(h.streams.length, 1);
  const polls = asked(h, PENDING).length;
  await h.clock.advance(10000);
  assert.equal(asked(h, PENDING).length, polls, 'it stops asking once it is in');
});

test('a Deny at the computer is said, with what to do', async () => {
  const h = await opened({
    [REDEEM]: { status: 202, body: { ok: true, status: 'pending_approval', role: 'show', pending_id: 'pend-4', code: '61', claim_secret: 's4' } },
    [PENDING]: { status: 403, body: { ok: false, status: 'denied' } },
  });
  await h.clock.advance(2100);
  await settle();
  assert.equal(h.$('lock-title').textContent, 'This phone is not in');
  assert.match(h.$('lock-why').textContent, /did not let this phone in.*Ask the owner for a new link\.$/);
  await h.clock.advance(10000);
  assert.equal(asked(h, PENDING).length, 1);
});

test('when lumap is out of reach the invitation is not lost, and Try again hands it in', async () => {
  const h = await opened({}, { down: true });
  assert.equal(h.seen.replaced[0], '/');
  assert.match(h.$('lock-why').textContent, /cannot be reached/);
  assert.equal(h.$('lock-retry').hidden, false);
  h.net.down = false;
  h.net.replies.set(REDEEM, { status: 200, body: { ok: true, status: 'granted', role: 'game' } });
  h.tap(h.$('lock-retry'));
  await settle();
  assert.equal(h.$('pin-overlay').hidden, true);
  assert.equal(h.page('state.role'), 'game');
  codeIsGone(h);
});

test('a page opened without an invitation asks for none', async () => {
  const h = load();
  await settle();
  assert.deepEqual(asked(h, REDEEM), []);
  assert.equal(h.streams.length, 1);
});
