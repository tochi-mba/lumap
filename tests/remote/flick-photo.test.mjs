// Flick it at the wall: role gating, flick speed/lock, file bounds, and plain refusals.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fire, load, settle, showState, shown } from './harness.mjs';

const require = createRequire(import.meta.url);
const LumapCast = require('../../crates/lumap-control/assets/remote-cast.js');

const walls = [{ id: 'shelf', name: 'Shelf' }, { id: 'wall', name: 'Main wall' }];

test('flick rejects slow drags and locks target surface at touchstart', () => {
  let aimed = 'shelf';
  const sent = [];
  const tracker = LumapCast.createFlickTracker(() => aimed, ev => sent.push(ev));

  tracker.touchStart(100, 420, 0);
  aimed = 'wall';
  const slow = tracker.touchEnd(105, 360, 1200);
  assert.equal(slow.launched, false);
  assert.equal(sent.length, 0);

  aimed = 'shelf';
  tracker.touchStart(100, 420, 2000);
  aimed = 'wall';
  const fast = tracker.touchEnd(110, 220, 2120);
  assert.equal(fast.launched, true);
  assert.equal(fast.surface, 'shelf');
  assert.equal(sent.length, 1);
  assert.equal(sent[0].locked_surface, 'shelf');
});

test('flick photo rejects non-images and oversized files before upload', () => {
  assert.equal(
    LumapCast.validateUploadFile('image', { name: 'notes.txt', size: 128 }).ok,
    false,
  );
  assert.equal(
    LumapCast.validateUploadFile('image', { name: 'macro.exe', size: 128 }).ok,
    false,
  );
  const big = LumapCast.validateUploadFile('image', {
    name: 'huge.jpg',
    size: LumapCast.MAX_IMAGE_BYTES + 1,
  });
  assert.equal(big.ok, false);
  assert.match(big.error, /25 MB/);
  assert.equal(
    LumapCast.validateUploadFile('image', { name: 'pic.jpg', size: 4096 }).ok,
    true,
  );
});

test('photo sheet closes and sends nothing when link drops to guest role', async () => {
  const h = load({ panels: ['remote-cast.js'] });
  await h.push('state', showState({ role: 'room', room_surfaces: walls }));
  h.tap(h.tab('room'));
  h.$('photo-file').files = [{ name: 'shelf.jpg', type: 'image/jpeg', size: 2048 }];
  fire(h.$('photo-file'), 'change');
  await settle();
  assert.equal(shown(h.$('photo-sheet')), true);

  await h.push('state', showState({ role: 'guest', room_surfaces: walls }));
  await settle();
  assert.equal(shown(h.$('photo-sheet')), false);
  assert.equal(h.requests.filter(r => r.url === '/api/cast/upload').length, 0);
});
