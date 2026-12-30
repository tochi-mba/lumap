// Phone remote tests for the last-night resume note banner and Noted button.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load, settle, showState, shown } from './harness.mjs';

const tapless = posts => posts.map(([url, body]) => {
  const copy = { ...body };
  delete copy.id;
  return [url, copy];
});

test('full and show phones display the last-night note and send Noted', async () => {
  const line = 'Waiting for projector left. Plug it in.';
  for (const role of ['full', 'show']) {
    const h = load({ search: role === 'full' ? '' : `?role=${role}` });
    await h.push('state', { ...showState({ role }), last_night: line });
    const banner = h.$('last-night-banner');
    assert.equal(banner.getAttribute('role'), 'status');
    assert.equal(shown(banner), true, `${role} sees banner`);
    assert.equal(h.$('last-night-text').textContent, line);
    h.tap(h.$('last-night-noted'));
    await settle();
    assert.deepEqual(tapless(h.posts()), [['/api/last-night/noted', {}]]);
    await h.push('patch', { set: { last_night: '' } });
    assert.equal(shown(banner), false, `${role} hides banner after Noted`);
  }
});

test('room, guest, and game phones never show the last-night note', async () => {
  const line = 'Waiting for projector left. Plug it in.';
  for (const role of ['room', 'guest', 'game']) {
    const h = load({ search: `?role=${role}` });
    await h.push('state', { ...showState({ role }), last_night: line });
    assert.equal(shown(h.$('last-night-banner')), false, `${role} must not see banner`);
  }
});
