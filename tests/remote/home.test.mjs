// What the Room tab shows first, what waits under More, and how a guest is met.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load, showState, shown } from './harness.mjs';

const FIRST = ['ambient-card', 'ambient-level', 'ambient-sound', 'lamp-card', 'lamp-brightness', 'ambient-night', 'photo-start', 'room-dock-link'];
// Every part the Room tab had before More, and the group it is in now.
const MORE = {
  'more-wall': ['wall-inventory-card', 'moments-card', 'edges-card'],
  'more-send': ['cast-panel-slot', 'window-card', 'pins-card', 'notify-card'],
  'more-scene': ['ambient-hold', 'ambient-enabled', 'ambient-focus', 'ambient-save-atmo-name', 'ambient-style-pack'],
  'more-point': ['pointer-card', 'sketchpad-panel-slot'],
  'more-computer': ['trackpad-panel-slot'],
  'more-sounds': ['soundboard-panel-slot'],
  'more-kept': ['pocket-card', 'private-inbox-card'],
  'more-setup': ['room-walk-slot', 'palette-sampler-mount', 'shortcuts-panel-slot'],
  'more-phone': ['phone-identity-slot'],
};
const wall = { id: 'bed', name: 'Bed wall' };

async function guestPage(over) {
  const h = load({ search: '?role=guest' });
  await h.push('state', showState({ role: 'guest', ambient: null, companion: null, game: null, ...over }));
  return h;
}

test('the Room tab starts with the scene, the lamp, the sound, Good night and Send a photo', async () => {
  const h = load();
  await h.push('state', showState({ room_surfaces: [wall] }));
  h.tap(h.tab('room'));
  FIRST.forEach(id => {
    assert.equal(shown(h.$(id)), true, `#${id} is shown`);
    assert.equal(h.$(id).closest('.more-group'), null, `#${id} is not under More`);
  });
  assert.equal(shown(h.$('blackout')), true, 'Blackout stays one press away');
});

test('everything else is still on the page, in one group each, closed to begin with', () => {
  const h = load();
  Object.entries(MORE).forEach(([group, parts]) => {
    assert.equal(h.$(group).getAttribute('open'), null, `${group} starts closed`);
    parts.forEach(id => assert.equal(h.$(id).closest('.more-group'), h.$(group), `#${id} is in ${group}`));
  });
  assert.equal(h.all('.more-group').length, Object.keys(MORE).length);
});

test('a group with nothing in it for this link is not there', async () => {
  const h = await guestPage({});
  ['more-wall', 'more-send', 'more-scene', 'more-sounds', 'more-kept', 'more-setup'].forEach(id => {
    assert.equal(shown(h.$(id)), false, `a guest does not see ${id}`);
  });
  const owner = load();
  await owner.push('state', showState());
  owner.tap(owner.tab('room'));
  assert.equal(shown(owner.$('more-send')), true);
  assert.equal(shown(owner.$('more-kept')), true);
});

test('a guest is told only what works now, and it changes by itself', async () => {
  const h = await guestPage({ has_lamp: true });
  assert.equal(shown(h.$('guest-card')), true);
  assert.match(h.$('guest-says').textContent, /set the lamp/);
  assert.match(h.$('guest-says').textContent, /Keep this page open/);
  assert.equal(shown(h.$('guest-play')), false, 'no game, no button for one');
  assert.equal(shown(h.$('guest-draw')), false);

  await h.push('patch', {
    set: {
      game: { active: true, builtin: true, score: 0, lives: 3, wave: 1 },
      sketch: { allow_guest_sketch: true, surfaces: [wall] },
    },
  });
  assert.match(h.$('guest-says').textContent, /A game is on/);
  assert.match(h.$('guest-says').textContent, /draw on the wall/);
  assert.equal(shown(h.$('guest-draw')), true);
  h.tap(h.$('guest-play'));
  assert.equal(h.body.dataset.tab, 'game', 'one press leads to the game');
});

test('without a lamp a guest is not told of one, and gets no empty bar', async () => {
  const h = await guestPage({ has_lamp: false });
  assert.doesNotMatch(h.$('guest-says').textContent, /lamp/);
  assert.equal(shown(h.$('lamp-card')), false);
  assert.equal(shown(h.$('thumbbar')), false);
});

test('the owner is not welcomed as a guest', async () => {
  const h = load();
  await h.push('state', showState());
  h.tap(h.tab('room'));
  assert.equal(shown(h.$('guest-card')), false);
});
