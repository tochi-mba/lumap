// Phone remote tests verifying structured refusals show error and because, never the code.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load, settle, showState } from './harness.mjs';

test('phone remote shows error and because as a sentence without exposing code', async () => {
  const h = load();
  h.net.replies.set('/api/last-night/noted', {
    status: 409,
    body: {
      error: "Projector left's window is not open.",
      code: 'window_not_open',
      because: 'A projector frame can only be captured while its output window is open.',
      fix: { do: 'open_window', projector: 'left' },
    },
  });
  await h.push('state', { ...showState(), last_night: 'Waiting for projector left.' });
  h.tap(h.$('last-night-noted'));
  await settle();
  const msg = h.toasts().join(' ');
  assert.match(msg, /Projector left's window is not open\./);
  assert.match(msg, /A projector frame can only be captured/);
  assert.doesNotMatch(msg, /window_not_open/);
});

test('phone remote still displays legacy error-only replies cleanly', async () => {
  const h = load();
  h.net.replies.set('/api/last-night/noted', {
    status: 409,
    body: { error: 'Nothing is running.' },
  });
  await h.push('state', { ...showState(), last_night: 'Waiting for projector left.' });
  h.tap(h.$('last-night-noted'));
  await settle();
  assert.deepEqual(h.toasts(), ['Not done: Nothing is running.']);
});
