// Send a photo: chosen, seen, and sent to a wall the button names. Nothing goes before that.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fire, load, settle, showState, shown } from './harness.mjs';

const walls = [{ id: 'bed', name: 'Bed wall' }, { id: 'door', name: 'Door' }];
const hills = { name: 'hills.jpg', type: 'image/jpeg', size: 2048 };

async function roomPage(over = {}) {
  const h = load({ panels: ['remote-cast.js'] });
  await h.push('state', showState({ room_surfaces: walls, ...over }));
  h.tap(h.tab('room'));
  return h;
}

function choose(h, file) {
  h.$('photo-file').files = [file];
  fire(h.$('photo-file'), 'change');
}

// What lumap answers an upload with: the photo's own id.
const sentAs = (h, id) => h.net.replies.set('/api/cast/upload', { status: 200, body: { ok: true, cast_id: id } });
const uploads = h => h.requests.filter(r => r.url === '/api/cast/upload');

test('a chosen photo is shown first and goes only when the named wall is pressed', async () => {
  const h = await roomPage();
  choose(h, hills);
  await settle();
  assert.equal(shown(h.$('photo-sheet')), true);
  assert.match(h.$('photo-view').textContent, /hills\.jpg/);
  assert.equal(uploads(h).length, 0, 'choosing sends nothing');
  assert.equal(h.$('photo-send').textContent, 'Send to Bed wall');

  h.tap(h.all('#photo-walls button')[1]);
  assert.equal(h.$('photo-send').textContent, 'Send to Door');
  h.tap(h.$('photo-send'));
  h.tap(h.$('photo-send'));
  await settle();
  assert.equal(uploads(h).length, 1, 'two quick presses send it once');
  assert.equal(uploads(h)[0].headers['x-lumap-cast-surface'], 'door');
  assert.equal(uploads(h)[0].headers['x-lumap-cast-kind'], 'image');
  assert.match(h.$('photo-says').textContent, /Sent to Door/);
});

test('it can be taken off again for five seconds, and not after', async () => {
  const h = await roomPage();
  sentAs(h, 'cast-7');
  choose(h, hills);
  h.tap(h.$('photo-send'));
  await settle();
  assert.equal(shown(h.$('photo-undo')), true);
  h.tap(h.$('photo-undo'));
  await settle();
  assert.deepEqual(h.posts().at(-1), ['/api/cast/undo', { cast_id: 'cast-7' }]);
  assert.match(h.$('photo-says').textContent, /Taken off Bed wall/);

  h.tap(h.$('photo-close'));
  choose(h, hills);
  h.tap(h.$('photo-send'));
  await settle();
  await h.clock.advance(5001);
  assert.equal(shown(h.$('photo-undo')), false);
});

test('a wall changed since is said, and lumap is not doubted when it answered', async () => {
  const h = await roomPage();
  sentAs(h, 'cast-8');
  h.net.replies.set('/api/cast/undo', { status: 202, body: { id: 'x' } });
  choose(h, hills);
  h.tap(h.$('photo-send'));
  await settle();
  h.tap(h.$('photo-undo'));
  await settle();
  const { action } = h.requests.find(r => r.url === '/api/cast/undo');
  await h.push('done', { id: action, ok: false, error: 'That wall was changed after this was sent, so nothing was taken off.' });
  assert.equal(h.$('photo-says').textContent, 'That wall was changed after this was sent, so nothing was taken off.');
  assert.equal(h.$('photo-says').classList.contains('bad'), true);
});

test('without the id of what was sent there is nothing to take back', async () => {
  const h = await roomPage();
  choose(h, hills);
  h.tap(h.$('photo-send'));
  await settle();
  assert.match(h.$('photo-says').textContent, /Sent to Bed wall/);
  assert.equal(shown(h.$('photo-undo')), false, 'an undo that names nothing could undo anything');
});

test('a photo on its way is given up when the sheet is closed', async () => {
  const h = await roomPage();
  h.net.replies.set('/api/cast/upload', { hangs: true });
  choose(h, hills);
  h.tap(h.$('photo-send'));
  await settle();
  assert.equal(uploads(h)[0].dropped, false);
  h.tap(h.$('photo-close'));
  await settle();
  assert.equal(uploads(h)[0].dropped, true, 'it cannot land on the wall later');
  assert.equal(shown(h.$('photo-sheet')), false);
});

test('a refusal and a file no wall can show are said in the sheet', async () => {
  const h = await roomPage();
  h.net.replies.set('/api/cast/upload', { status: 409, body: { error: 'A show is running.' } });
  choose(h, hills);
  h.tap(h.$('photo-send'));
  await settle();
  assert.match(h.$('photo-says').textContent, /It was not sent\. A show is running\./);
  assert.equal(shown(h.$('photo-send')), true, 'it can be tried again');

  choose(h, { name: 'notes.txt', type: 'text/plain', size: 10 });
  assert.match(h.$('photo-says').textContent, /cannot go to a wall/);
  assert.equal(shown(h.$('photo-send')), false);
});

test('with no wall there is nothing to press', async () => {
  const h = await roomPage({ room_surfaces: [] });
  choose(h, hills);
  assert.equal(h.$('photo-send').disabled, true);
  assert.match(h.$('photo-send').textContent, /no wall/);
});

test('the sheet closes when the link stops being one that may send', async () => {
  const h = await roomPage();
  choose(h, hills);
  assert.equal(shown(h.$('photo-sheet')), true);
  await h.push('state', showState({ role: 'guest', ambient: null }));
  assert.equal(shown(h.$('photo-sheet')), false);
  assert.equal(shown(h.$('photo-start')), false);
});
