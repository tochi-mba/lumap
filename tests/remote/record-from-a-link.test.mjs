// The Record button on a phone that holds a link and has not joined: lumap refuses it, and the
// page says what lumap answered, with what to do about it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load, settle, showState } from './harness.mjs';

const WHY = 'In whatever words lumap says it, and in whatever language.';

test('a recording refused to a link says why on the phone that asked', async () => {
  const h = load();
  await h.push('state', showState());
  h.net.replies.set('/api/param', { status: 403, body: { error: WHY, code: 'recording_needs_a_person' } });
  h.tap(h.$('record'));
  await settle();
  assert.deepEqual(h.toasts(), [WHY]);
});

test('any other refusal says only that the link may not', async () => {
  const h = load();
  await h.push('state', showState());
  h.net.replies.set('/api/param', { status: 403, body: { error: 'no recording for you' } });
  h.tap(h.$('record'));
  await settle();
  assert.deepEqual(h.toasts(), ['This link is not allowed to do that']);
});
