// Room Mode switches (Evening wind-down, Pin screens here, Grab & snap) and Wall notes (/api/pins)
// on the phone remote's Room tab.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load, settle, showState } from './harness.mjs';

const tapless = posts => posts.map(([url, body]) => {
  const copy = { ...body };
  if (url === '/api/cue/go' || url === '/api/room/edge' || url === '/api/pins/dismiss') {
    assert.equal(typeof copy.action_id, 'string');
    assert.ok(copy.action_id.length > 0);
    delete copy.action_id;
  } else {
    assert.equal(typeof copy.id, 'string');
    assert.ok(copy.id.length > 0);
    delete copy.id;
  }
  return [url, copy];
});

test('Room Mode toggles (wind-down, follower pins, grab) sync state and send param commands', async () => {
  const h = load();
  await h.push('state', showState({
    ambient: {
      ...showState().ambient,
      night_active: false,
      night_phase: 'Off',
      has_followers: true,
      followers_pinned: false,
      grab_enabled: true,
      grab_status: 'Grab: Idle',
    },
  }));

  const night = h.$('ambient-night');
  const pin = h.$('ambient-follower-pin');
  const grab = h.$('ambient-grab');
  assert.equal(night.hidden, false);
  assert.equal(pin.hidden, false);
  assert.equal(grab.hidden, false);
  assert.equal(night.textContent, 'Evening wind-down');
  assert.equal(pin.textContent, 'Pin screens here');
  assert.equal(grab.textContent, 'Grab: Idle');

  h.tap(night);
  h.tap(pin);
  h.tap(grab);
  await settle();
  assert.deepEqual(tapless(h.posts()), [
    ['/api/param', { address: '/ambient/night', value: true }],
    ['/api/param', { address: '/ambient/follower/pin', value: true }],
    ['/api/param', { address: '/ambient/grab', value: false }],
  ]);

  await h.push('patch', {
    set: {
      ambient: {
        ...showState().ambient,
        night_active: true,
        has_followers: true,
        followers_pinned: true,
        grab_enabled: false,
      },
    },
  });
  assert.equal(night.textContent, 'Wind-down: On');
  assert.equal(night.getAttribute('aria-pressed'), 'true');
  assert.equal(pin.textContent, 'Screens pinned');
  assert.equal(pin.getAttribute('aria-pressed'), 'true');
  assert.equal(grab.hidden, true);
});

test('Wall notes card renders pins, adds a pin, and dismisses one', async () => {
  const h = load();
  await h.push('state', showState({
    memory_pins: {
      surfaces: ['door', 'desk'],
      pins: [
        { pin: { id: 'p1', surface_id: 'door', text: 'Grab keys', dismissed: false }, remaining_secs: null, due: false },
        { pin: { id: 'p2', surface_id: 'desk', text: 'Old note', dismissed: true }, remaining_secs: null, due: false },
      ],
    },
  }));

  assert.equal(h.$('pins-card').hidden, false);
  assert.equal(h.$('pins-count').textContent, '1');
  assert.equal(h.$('pins-list').children.length, 1);
  assert.deepEqual([...h.$('pin-surface').children].map(o => o.value), ['door', 'desk']);

  h.$('pin-surface').value = 'desk';
  h.$('pin-text').value = 'Water plants';
  h.tap(h.$('pin-add'));
  await settle();
  assert.equal(h.$('pin-text').value, '');

  const dismissBtn = h.$('pins-list').children[0].children[1];
  h.tap(dismissBtn);
  await settle();

  assert.deepEqual(tapless(h.posts()), [
    ['/api/pins', { surface: 'desk', text: 'Water plants' }],
    ['/api/pins/dismiss', { id: 'p1' }],
  ]);
});
