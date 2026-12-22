// Room Mode switches (Evening wind-down, Pin screens here, Grab & snap) and Wall notes (/api/pins)
// on the phone remote's Room tab.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fire, load, settle, showState } from './harness.mjs';

const tapless = posts => posts.map(([url, body]) => {
  const copy = { ...body };
  if (
    url === '/api/cue/go' ||
    url === '/api/room/edge' ||
    url === '/api/pins/dismiss' ||
    url === '/api/ambient/atmospheres/recall'
  ) {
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
  assert.equal(night.children[0].textContent, 'Good night');
  assert.equal(h.$('night-says').textContent, 'Warm, dim walls');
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
  assert.equal(night.children[0].textContent, 'Good night: on');
  assert.equal(h.$('night-says').textContent, 'Press again to end it');
  assert.equal(night.getAttribute('aria-pressed'), 'true');
  assert.equal(pin.textContent, 'Screens pinned');
  assert.equal(pin.getAttribute('aria-pressed'), 'true');
  assert.equal(grab.hidden, true);

  // A live show has the wall: the wind-down is on and says what it waits for.
  await h.push('patch', {
    set: {
      ambient: {
        ...showState().ambient,
        night_active: true,
        night_phase: 'Wind-down: On, waiting for the show to end',
      },
    },
  });
  assert.equal(night.children[0].textContent, 'Good night: on');
  assert.equal(h.$('night-says').textContent, 'Starts when the show ends');
  assert.equal(night.getAttribute('aria-pressed'), 'true');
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

test('Focus mode toggle and saved custom atmospheres recall from Room tab', async () => {
  const h = load();
  await h.push('state', showState({
    ambient: {
      ...showState().ambient,
      focus_active: false,
      custom_atmospheres: [
        ['atmo-work', 'Work mode'],
        { id: 'atmo-movie', name: 'Movie night' },
      ],
    },
  }));

  const focus = h.$('ambient-focus');
  assert.equal(focus.hidden, false);
  assert.equal(focus.textContent, 'Focus mode');
  const atmoHost = h.$('ambient-custom-atmospheres');
  assert.equal(atmoHost.hidden, false);
  assert.deepEqual([...atmoHost.children].map(b => b.textContent), ['Work mode', 'Movie night']);

  h.tap(focus);
  h.tap(atmoHost.children[1]);
  await settle();
  assert.deepEqual(tapless(h.posts()), [
    ['/api/param', { address: '/ambient/focus', value: true }],
    ['/api/ambient/atmospheres/recall', { id: 'atmo-movie' }],
  ]);

  await h.push('patch', {
    set: {
      ambient: {
        ...showState().ambient,
        focus_active: true,
        custom_atmospheres: [],
      },
    },
  });
  assert.equal(focus.textContent, 'Focus: On');
  assert.equal(focus.getAttribute('aria-pressed'), 'true');
  assert.equal(atmoHost.hidden, true);
});

test('Friends are here is one press on the Room tab, says until when, and one press off', async () => {
  const h = load();
  await h.push('state', showState());
  const friends = h.$('ambient-friends');
  assert.equal(friends.hidden, false);
  assert.equal(friends.closest('.more-group'), null, 'it is not under More');
  assert.match(friends.textContent, /^Friends are here/);
  assert.equal(friends.getAttribute('aria-pressed'), 'false');
  h.tap(friends);
  await settle();

  await h.push('patch', { set: { ambient: { ...showState().ambient, friends: 'until 6:00' } } });
  assert.equal(friends.getAttribute('aria-pressed'), 'true');
  assert.equal(h.$('friends-says').textContent, 'Names only, until 6:00');
  h.tap(friends);
  await settle();
  assert.deepEqual(tapless(h.posts()), [
    ['/api/param', { address: '/ambient/friends', value: true }],
    ['/api/param', { address: '/ambient/friends', value: false }],
  ]);
  await h.push('patch', { set: { ambient: null } });
  assert.equal(friends.hidden, true, 'no ambient scene, no switch');
});

test('a phone lumap does not know is told why it cannot end Friends are here', async () => {
  const h = load();
  await h.push('state', showState({ ambient: { ...showState().ambient, friends: 'until 6:00' } }));
  const error = 'Only a person can end Friends are here, and this link may be a program.';
  h.net.replies.set('/api/param', { status: 403, body: { error } });
  h.tap(h.$('ambient-friends'));
  await settle();
  assert.deepEqual(h.toasts(), [error]);
  assert.equal(h.$('ambient-friends').getAttribute('aria-pressed'), 'true', 'it is still on');
});

test('Companion One-Box sends /api/companion/tell, renders turns, and fires quick chips', async () => {
  const h = load();
  await h.push('state', showState({
    companion: {
      ...showState().companion,
      name: 'Milo',
      quiet: false,
      ambient_showing: true,
      active_undo_count: 2,
      turns: [
        { speaker: 'you', text: 'put a clock on the wall' },
        { speaker: 'assistant', text: 'Put the clock on the wall.' },
      ],
    },
  }));

  assert.equal(h.$('companion-tell-title').textContent, 'Talk to Milo');
  assert.equal(h.$('companion-tell-turns').children.length, 2);
  assert.equal(h.$('companion-quick-undo-all').hidden, false);

  h.$('companion-tell-text').value = 'dim the wall';
  h.tap(h.$('companion-tell-send'));
  h.tap(h.$('companion-quick-quiet'));
  h.tap(h.$('companion-quick-hide'));
  h.tap(h.$('companion-quick-undo-all'));
  await settle();

  assert.deepEqual(tapless(h.posts()), [
    ['/api/companion/tell', { text: 'dim the wall', question: 0 }],
    ['/api/companion/tell', { text: 'quiet for an hour', question: 0 }],
    ['/api/companion/tell', { text: 'hide', question: 0 }],
    ['/api/companion/tell', { text: 'undo all that', question: 0 }],
  ]);
});

test('Wall notes show countdown badges and Enter on #pin-text submits', async () => {
  const h = load();
  await h.push('state', showState({
    memory_pins: {
      surfaces: ['door'],
      pins: [
        { pin: { id: 'p1', surface_id: 'door', text: 'Tea timer', dismissed: false }, remaining_secs: 90, due: false },
        { pin: { id: 'p2', surface_id: 'door', text: 'Take keys', dismissed: false }, remaining_secs: 0, due: true },
      ],
    },
  }));

  const labels = [...h.$('pins-list').children].map(row => row.children[0].textContent);
  assert.deepEqual(labels, [
    'Tea timer (door) -- in 2m',
    'Take keys (door) -- Due',
  ]);

  h.$('pin-text').value = 'Feed cat';
  fire(h.$('pin-text'), 'keydown', { key: 'Enter' });
  await settle();
  assert.deepEqual(tapless(h.posts()), [
    ['/api/pins', { surface: 'door', text: 'Feed cat' }],
  ]);
});
