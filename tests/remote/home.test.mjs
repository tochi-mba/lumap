// What the Room tab shows first, what waits under More, and how a guest is met.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { fire, load, settle, showState, shown } from './harness.mjs';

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

// ---- a guest asks the companion ---------------------------------------------------------

const TELL = '/api/companion/tell';

// A guest's page that has asked `text`, which lumap took and has not answered yet.
async function guestAsked(text) {
  const h = await guestPage({ guest_ask: true, party: 3, client: 's1' });
  h.net.replies.set(TELL, { status: 202, body: { id: 'x' } });
  h.$('guest-ask-text').value = text;
  h.tap(h.$('guest-ask-send'));
  await settle();
  h.answer = async done => {
    await h.push('done', { id: h.requests.findLast(r => r.url === TELL).action, ...done });
    await settle();
  };
  return h;
}

test('a guest may ask the companion where it is on, and nobody else gets that box', async () => {
  const h = await guestPage({ guest_ask: true });
  assert.equal(shown(h.$('guest-ask-card')), true);
  await h.push('patch', { set: { guest_ask: false } });
  assert.equal(shown(h.$('guest-ask-card')), false);
  const owner = load();
  await owner.push('state', showState());
  owner.tap(owner.tab('room'));
  assert.equal(shown(owner.$('guest-ask-card')), false);
});

test('what a guest asks goes out once, with its party, and what comes of it is on the wall', async () => {
  const h = await guestAsked('make it dimmer');
  assert.deepEqual(h.posts(), [[TELL, { text: 'make it dimmer', party: 3 }]]);
  assert.equal(h.requests.at(-1).headers['x-lumap-client'], 's1', 'the answer finds this phone alone');
  fire(h.$('guest-ask-text'), 'keydown', { key: 'Enter' });
  await settle();
  assert.equal(h.posts().length, 1, 'not twice while it is on its way');
  await h.answer({ ok: true });
  assert.equal(h.$('guest-ask-says').textContent, 'Sent. Look at the wall for the answer.');
  assert.equal(h.$('guest-ask-text').value, '');
  assert.equal(h.$('guest-ask-send').disabled, false);
});

test('a guest who asks again too soon reads why, and Send counts the seconds', async () => {
  const h = await guestAsked('make it brighter');
  await h.answer({ ok: false, error: 'Guests may ask for one change every 20 seconds (wait 15 s).' });
  assert.equal(h.$('guest-ask-says').textContent, 'Too soon. You can ask again when Send is back.');
  assert.equal(h.$('guest-ask-says').classList.contains('warn'), true);
  assert.equal(h.$('guest-ask-send').textContent, 'Wait 15 s');
  assert.equal(h.$('guest-ask-send').disabled, true);
  assert.equal(h.$('guest-ask-text').value, 'make it brighter', 'the words wait too');
  assert.deepEqual(h.toasts(), [], 'said once, under the box');
  await h.clock.advance(5000);
  assert.equal(h.$('guest-ask-send').textContent, 'Wait 10 s');
  await h.clock.advance(10000);
  assert.equal(h.$('guest-ask-send').textContent, 'Send');
  assert.equal(h.$('guest-ask-send').disabled, false);
  assert.equal(h.$('guest-ask-says').textContent, 'You can ask again now.');

  // The page reads the seconds out of lumap's sentence: both must keep the same words.
  const rights = fs.readFileSync(new URL('../../crates/lumap-session/src/state/companion_rights.rs', import.meta.url), 'utf8');
  assert.ok(rights.includes('seconds (wait {:.0} s).'));
  assert.ok(rights.includes('"Guests may only ask for everyday'));
});

test('a guest is told what is not for guests, by the link and by the companion alike', async () => {
  const h = await guestAsked('take that back');
  await h.answer({ ok: false, error: 'Guests may only ask for everyday room and companion changes, not to undo my last change.' });
  assert.equal(h.$('guest-ask-says').textContent, 'Guests cannot change that. Ask the host.');
  assert.equal(h.$('guest-ask-send').disabled, false, 'something else may be asked at once');

  h.net.replies.set(TELL, { status: 403, body: { error: 'this link is not allowed to do that' } });
  h.$('guest-ask-text').value = 'delete the scan';
  h.tap(h.$('guest-ask-send'));
  await settle();
  assert.equal(h.$('guest-ask-says').textContent, 'Guests cannot change that. Ask the host.');
});

// ---- what came back from last night -----------------------------------------------------

const NIGHT = 'Projector left is off. Live Show Mode stays off until you press Go live.';

test("last night's note is said in the app's words above every tab, and Noted sends it back", async () => {
  const h = load();
  await h.push('state', showState());
  assert.equal(shown(h.$('last-night')), false, 'nothing to say, nothing there');
  await h.push('patch', { set: { last_night: NIGHT } });
  assert.equal(shown(h.$('last-night')), true);
  assert.equal(h.$('last-night-line').textContent, NIGHT);
  h.tap(h.$('last-night-noted'));
  await settle();
  const [url, body] = h.posts().at(-1);
  assert.equal(url, '/api/param');
  assert.equal(body.address, '/show/last_night_noted');
  assert.equal(body.value, NIGHT, 'which words were read, so new ones are not taken away unread');
  await h.push('patch', { set: { last_night: '' } });
  assert.equal(shown(h.$('last-night')), false);
});

test("the room's link reads last night's note and has no Noted", async () => {
  const h = load();
  await h.push('state', showState({ role: 'room', last_night: NIGHT }));
  assert.equal(shown(h.$('last-night-line')), true);
  assert.equal(shown(h.$('last-night-noted')), false);
});
