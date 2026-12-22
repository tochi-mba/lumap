// Big moment now: the room effects on the wall that can be asked for theirs from the phone.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load, settle, showState, shown } from './harness.mjs';

const arcs = { id: 'arcs', name: 'Tesla arcs', says: 'One great bolt.', busy: false };
const flies = { id: 'flies', name: 'Fireflies', says: 'They all light at once.', busy: false };
const WAITS = 'It is happening now. Press again when it is over.';
const asked = h => h.posts().map(([url, body]) => [url, body.address, body.value]);

test('a room effect is asked for its big moment, and says while it happens', async () => {
  const h = load();
  await h.push('state', showState());
  h.tap(h.tab('room'));
  assert.equal(h.$('moments-card').hidden, true, 'nothing to ask, no card');
  await h.push('patch', { set: { moments: [arcs] } });
  assert.equal(shown(h.$('moments-card')), true);
  assert.equal(h.$('moments-all').hidden, true, 'one effect needs no button for all');
  const button = h.all('#moments button')[0];
  assert.equal(button.children[0].textContent, 'Tesla arcs');
  assert.equal(button.children[1].textContent, 'One great bolt.');
  h.tap(button);
  assert.equal(button.classList.contains('sent'), true, 'the button answers at once');
  await settle();
  assert.deepEqual(asked(h), [['/api/param', '/source/arcs/moment', true]]);

  await h.push('patch', { set: { moments: [{ ...arcs, busy: true }] } });
  assert.equal(h.all('#moments button')[0], button, 'the same button, under the finger');
  assert.equal(button.children[1].textContent, 'Happening now');
  h.tap(button);
  await settle();
  assert.equal(asked(h).length, 1, 'no second one on top of the first');
  assert.equal(h.toasts().at(-1), WAITS);

  await h.push('patch', { set: { moments: [arcs] } });
  assert.equal(button.getAttribute('aria-disabled'), null);
  h.tap(button);
  await settle();
  assert.equal(asked(h).length, 2);
});

test('several effects can be asked at once', async () => {
  const h = load();
  await h.push('state', showState({ moments: [arcs, flies] }));
  h.tap(h.tab('room'));
  assert.equal(h.all('#moments button').length, 2);
  h.tap(h.$('moments-all'));
  await settle();
  assert.deepEqual(asked(h), [['/api/param', '/show/moment', true]]);
});

test('a show operator has them on the Show tab, a guest nowhere', async () => {
  const operator = load();
  await operator.push('state', showState({ role: 'show', moments: [arcs] }));
  assert.equal(shown(operator.$('moments-card')), true);
  const guest = load();
  await guest.push('state', showState({ role: 'guest', moments: null }));
  assert.equal(shown(guest.$('moments-card')), false);
});
