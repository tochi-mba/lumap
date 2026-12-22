// The Record button on a phone that holds a link and has not joined: lumap refuses it, and the
// page says what lumap answered, with what to do about it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load, settle, showState } from './harness.mjs';

const WHY = 'Only a person can start a recording, and this link may be a program. '
  + 'Start it on the computer, or on a phone lumap knows by name.';

test('a recording refused to a link says why on the phone that asked', async () => {
  const h = load();
  await h.push('state', showState());
  h.net.replies.set('/api/param', { status: 403, body: { error: WHY } });
  h.tap(h.$('record'));
  await settle();
  assert.deepEqual(h.toasts(), [WHY]);
});
