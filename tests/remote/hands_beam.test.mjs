// Phone remote tests for the camera Hands switch and host-only beam dimming status line.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load, settle, showState, shown } from './harness.mjs';

const tapless = posts => posts.map(([url, body]) => {
  const copy = { ...body };
  delete copy.id;
  return [url, copy];
});

test('the hands switch shows for full and room phones, follows lumap, and is hidden from guests', async () => {
  const full = load();
  await full.push('state', showState({
    params: { ...showState().params, '/camera/hands': true },
  }));
  full.tap(full.tab('room'));
  assert.equal(shown(full.$('hands-card')), true);
  assert.equal(full.$('hands-toggle').textContent, 'Hands on');
  assert.equal(full.$('hands-toggle').getAttribute('aria-pressed'), 'true');
  full.tap(full.$('hands-toggle'));
  await settle();
  assert.deepEqual(tapless(full.posts()), [['/api/param', { address: '/camera/hands', value: false }]]);
  await full.push('patch', { params: { '/camera/hands': false } });
  assert.equal(full.$('hands-toggle').textContent, 'Hands off');
  assert.equal(full.$('hands-toggle').getAttribute('aria-pressed'), 'false');

  const room = load({ search: '?role=room' });
  await room.push('state', showState({
    role: 'room',
    params: { ...showState().params, '/camera/hands': false },
  }));
  assert.equal(shown(room.$('hands-card')), true);
  assert.equal(room.$('hands-toggle').textContent, 'Hands off');
  room.tap(room.$('hands-toggle'));
  await settle();
  assert.deepEqual(tapless(room.posts()), [['/api/param', { address: '/camera/hands', value: true }]]);

  const guest = load({ search: '?role=guest' });
  await guest.push('state', showState({
    role: 'guest',
    params: { ...showState().params, '/camera/hands': true },
  }));
  assert.equal(shown(guest.$('hands-card')), false);
});

test('beam dimming status line shows on the host phone only with no control', async () => {
  const host = load();
  await host.push('state', { ...showState(), beam_dimming: 'Dimming on people: on' });
  assert.equal(shown(host.$('beam-line')), true);
  assert.equal(host.$('beam-line').textContent, 'Dimming on people: on');
  assert.equal(host.$('beam-line').children.length, 0, 'read-only status line');

  await host.push('patch', { set: { beam_dimming: 'Dimming on people: camera lost' } });
  assert.equal(shown(host.$('beam-line')), true);
  assert.equal(host.$('beam-line').textContent, 'Dimming on people: camera lost');

  await host.push('patch', { set: { beam_dimming: null } });
  assert.equal(shown(host.$('beam-line')), false);

  for (const role of ['show', 'room', 'guest', 'game']) {
    const other = load({ search: `?role=${role}` });
    await other.push('state', { ...showState({ role }), beam_dimming: 'Dimming on people: on' });
    assert.equal(shown(other.$('beam-line')), false, `${role} must not see beam dimming line`);
  }
});
