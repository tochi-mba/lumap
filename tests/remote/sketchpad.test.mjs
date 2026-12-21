import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fire, load } from './harness.mjs';

const require = createRequire(import.meta.url);
const LumapSketchpad = require('../../crates/lumap-control/assets/remote-sketchpad.js');

function findById(root, id) {
  if (!root) return null;
  if (root.id === id) return root;
  for (const child of root.children || []) {
    const found = findById(child, id);
    if (found) return found;
  }
  return null;
}

test('UV normalization clamps out-of-bounds pointers inside aspect-matched canvas', () => {
  const rect = { left: 100, top: 200, width: 320, height: 180 };
  assert.deepEqual(LumapSketchpad.normalizeCanvasPoint(100, 200, rect), { u: 0, v: 0 });
  assert.deepEqual(LumapSketchpad.normalizeCanvasPoint(260, 290, rect), { u: 0.5, v: 0.5 });
  assert.deepEqual(LumapSketchpad.normalizeCanvasPoint(420, 380, rect), { u: 1, v: 1 });
  // Out-of-bounds touches clamp strictly to [0, 1]^2.
  assert.deepEqual(LumapSketchpad.normalizeCanvasPoint(20, 40, rect), { u: 0, v: 0 });
  assert.deepEqual(LumapSketchpad.normalizeCanvasPoint(999, 999, rect), { u: 1, v: 1 });

  // Aspect-matched box respects portrait, square, and ultrawide walls.
  const wide = LumapSketchpad.computeAspectCanvasBox(320, 2.0, 420);
  assert.deepEqual(wide, { width: 320, height: 160, aspect: 2.0 });

  const portrait = LumapSketchpad.computeAspectCanvasBox(320, 0.5, 400);
  assert.deepEqual(portrait, { width: 200, height: 400, aspect: 0.5 });
});

test('pointer coalescing throttles rapid moves at ~30 Hz, caps vertices, and flushes on release', () => {
  const emitted = [];
  const coalescer = LumapSketchpad.createPointerCoalescer({
    throttleMs: 33,
    minStep: 0.004,
    maxPoints: 128,
    onEmit(pts, isEnd) {
      emitted.push({ len: pts.length, isEnd, last: pts[pts.length - 1] });
    },
  });

  coalescer.begin(0.1, 0.1, 1000);
  // Rapid moves inside 33 ms window do not emit intermediate packets.
  assert.equal(coalescer.move(0.2, 0.2, 1008), false);
  assert.equal(coalescer.move(0.3, 0.3, 1016), false);
  assert.equal(emitted.length, 0);

  // Move after 33 ms emits once.
  assert.equal(coalescer.move(0.4, 0.4, 1040), true);
  assert.equal(emitted.length, 1);
  assert.equal(emitted[0].isEnd, false);

  // Tiny jitter below minStep is skipped.
  assert.equal(coalescer.move(0.401, 0.401, 1080), false);

  // Rapid scribble beyond 128 points remains capped.
  for (let i = 0; i < 200; i += 1) {
    coalescer.move((i % 100) / 100, ((i * 7) % 100) / 100, 1120 + i * 40);
  }
  const finalPts = coalescer.end(0.95, 0.95, 10000);
  assert.ok(finalPts.length <= LumapSketchpad.MAX_POINTS_PER_STROKE);
  assert.equal(emitted[emitted.length - 1].isEnd, true);
  assert.deepEqual(finalPts[finalPts.length - 1], [0.95, 0.95]);
});

test('Laser Ink fades smoothly over 4 seconds and prunes expired preview strokes', async () => {
  assert.equal(LumapSketchpad.computeLaserOpacity(0), 1);
  assert.equal(LumapSketchpad.computeLaserOpacity(900), 1);
  const mid = LumapSketchpad.computeLaserOpacity(2500);
  assert.ok(mid > 0 && mid < 1, `expected mid fade between 0 and 1, got ${mid}`);
  assert.equal(LumapSketchpad.computeLaserOpacity(4000), 0);
  assert.equal(LumapSketchpad.computeLaserOpacity(4500), 0);

  const h = load();
  const host = h.document.createElement('div');
  let fakeNow = 10000;
  const posts = [];
  const panel = LumapSketchpad.mountSketchpadPanel(host, {
    document: h.document,
    now: () => fakeNow,
    fetch: async (url, init) => {
      posts.push([url, JSON.parse(init.body)]);
      return { ok: true, status: 200, async json() { return { ok: true }; } };
    },
    initialState: {
      role: 'full',
      sketch: {
        allow_guest_sketch: false,
        allowed_surfaces: [],
        surfaces: [{ id: 'wall-1', name: 'Kitchen Wall', aspect: 1.5, items: [] }],
        strokes: [],
        client_accent: [215, 255, 63],
      },
    },
  });

  const canvas = findById(host, 'sketch-canvas');
  assert.equal(canvas.style.touchAction, 'none');
  assert.equal(canvas.dataset.aspect, '1.500');

  fire(canvas, 'pointerdown', { clientX: 140, clientY: 230 });
  fakeNow = 10050;
  fire(canvas, 'pointermove', { clientX: 240, clientY: 290 });
  fakeNow = 10080;
  fire(canvas, 'pointerup', { clientX: 260, clientY: 300 });
  await Promise.resolve();

  assert.equal(panel.getSnapshot().activeLaserCount, 1);
  assert.equal(posts[0][0], '/api/sketch/stroke');
  assert.equal(posts[0][1].brush, 'laser_ink');

  // After 2.5 s, laser pill opacity decays; after 4.0 s, stroke is pruned.
  panel.tickLaserFade(12500);
  const layer = findById(host, 'sketch-strokes-layer');
  assert.equal(layer.children.length, 1);
  const midOp = Number(layer.children[0].style.opacity);
  assert.ok(midOp > 0 && midOp < 1, `expected decaying opacity, got ${midOp}`);

  panel.tickLaserFade(14100);
  assert.equal(layer.children.length, 0);
  assert.equal(panel.getSnapshot().activeLaserCount, 0);
});

test('Guest permission gating, >=44px touch targets, wall outlines, and Keep Sketch actions', async () => {
  assert.equal(LumapSketchpad.canGuestSketch({ role: 'full' }, 'wall-a').allowed, true);
  assert.equal(LumapSketchpad.canGuestSketch({ role: 'show' }, 'wall-a').allowed, false);
  assert.equal(
    LumapSketchpad.canGuestSketch({ role: 'guest', sketch: { allow_guest_sketch: false } }, 'wall-a').allowed,
    false,
  );
  assert.equal(
    LumapSketchpad.canGuestSketch(
      { role: 'guest', sketch: { allow_guest_sketch: true, allowed_surfaces: ['wall-a'] } },
      'wall-a',
    ).allowed,
    true,
  );
  assert.equal(
    LumapSketchpad.canGuestSketch(
      { role: 'guest', sketch: { allow_guest_sketch: true, allowed_surfaces: ['wall-a'] } },
      'wall-b',
    ).allowed,
    false,
  );

  const h = load();
  const host = h.document.createElement('div');
  const posts = [];
  const panel = LumapSketchpad.mountSketchpadPanel(host, {
    document: h.document,
    now: () => 5000,
    fetch: async (url, init) => {
      posts.push([url, JSON.parse(init.body)]);
      return { ok: true, status: 200, async json() { return { ok: true }; } };
    },
    initialState: {
      role: 'guest',
      sketch: {
        allow_guest_sketch: false,
        allowed_surfaces: ['wall-a'],
        surfaces: [
          {
            id: 'wall-a',
            name: 'Sofa Wall',
            aspect: 2.0,
            items: [{ id: 'clock-1', label: 'Wall Clock', kind: 'piece', zone: [0.1, 0.1, 0.3, 0.3] }],
          },
          { id: 'wall-b', name: 'Door Wall', aspect: 0.75, items: [] },
        ],
        strokes: [],
        client_accent: [56, 189, 248],
      },
    },
  });

  // Guest blocked initially: notice shown, Clear & host guest toggle hidden.
  assert.equal(findById(host, 'sketch-guest-note').hidden, false);
  assert.equal(findById(host, 'sketch-clear').hidden, true);
  assert.equal(findById(host, 'sketch-host-row').hidden, true);
  assert.equal(findById(host, 'sketch-wall-label').textContent, 'Sofa Wall');
  assert.equal(findById(host, 'sketch-item-outlines').children[0].textContent, 'Wall Clock');

  // All interactive pills meet >=44x44 touch target minimum.
  for (const id of [
    'sketch-mode-laser',
    'sketch-mode-keep',
    'sketch-size-fine',
    'sketch-size-medium',
    'sketch-size-marker',
    'sketch-eraser',
    'sketch-save',
    'sketch-undo',
    'sketch-clear',
  ]) {
    const btn = findById(host, id);
    assert.equal(btn.style.minWidth, '44px', `${id} minWidth`);
    assert.equal(btn.style.minHeight, '44px', `${id} minHeight`);
  }

  // Host enables guest sketching on wall-a; drawing works on wall-a and blocks on wall-b.
  panel.refresh({
    role: 'guest',
    sketch: {
      allow_guest_sketch: true,
      allowed_surfaces: ['wall-a'],
      surfaces: [
        { id: 'wall-a', name: 'Sofa Wall', aspect: 2.0, items: [] },
        { id: 'wall-b', name: 'Door Wall', aspect: 0.75, items: [] },
      ],
      strokes: [],
      client_accent: [56, 189, 248],
    },
  });
  assert.equal(findById(host, 'sketch-guest-note').hidden, true);
  panel.setSurface('wall-b');
  assert.equal(findById(host, 'sketch-guest-note').hidden, false);

  // Switch back to wall-a as Keep Sketch + Marker and test Undo.
  panel.setSurface('wall-a');
  fire(findById(host, 'sketch-mode-keep'), 'click');
  fire(findById(host, 'sketch-size-marker'), 'click');
  const canvas = findById(host, 'sketch-canvas');
  fire(canvas, 'pointerdown', { clientX: 120, clientY: 220 });
  fire(canvas, 'pointerup', { clientX: 280, clientY: 320 });
  await Promise.resolve();
  assert.equal(posts[0][0], '/api/sketch/stroke');
  assert.equal(posts[0][1].brush, 'keep_sketch');
  assert.equal(posts[0][1].thickness, 'marker');

  // Portrait surface applies proportional width/height box rather than stretching 100%.
  panel.setSurface('wall-b');
  assert.equal(canvas.style.width, '315px');
  assert.equal(canvas.style.height, '420px');
  assert.equal(canvas.dataset.aspect, '0.750');
  panel.setSurface('wall-a');

  fire(findById(host, 'sketch-undo'), 'click');
  await Promise.resolve();
  assert.deepEqual(posts[1], ['/api/sketch/undo', { surface: 'wall-a' }]);
});

test('a guest\'s strokes and undo carry the Party\'s over count the page was given', async () => {
  // lumap drops a stroke from a party that has ended, so one sent just before Party's over
  // draws nothing; a page given no count (the owner's) sends none.
  const h = load();
  const host = h.document.createElement('div');
  const posts = [];
  let party = 5;
  const panel = LumapSketchpad.mountSketchpadPanel(host, {
    document: h.document,
    now: () => 5000,
    party: () => party,
    fetch: async (url, init) => {
      posts.push([url, JSON.parse(init.body)]);
      return { ok: true, status: 200, async json() { return { ok: true }; } };
    },
    initialState: {
      role: 'guest',
      sketch: {
        allow_guest_sketch: true,
        allowed_surfaces: [],
        surfaces: [{ id: 'wall-a', name: 'Sofa Wall', aspect: 2.0, items: [] }],
        strokes: [],
        client_accent: [56, 189, 248],
      },
    },
  });
  panel.setSurface('wall-a');
  fire(findById(host, 'sketch-mode-keep'), 'click');
  const canvas = findById(host, 'sketch-canvas');
  fire(canvas, 'pointerdown', { clientX: 120, clientY: 220 });
  fire(canvas, 'pointerup', { clientX: 280, clientY: 320 });
  await Promise.resolve();
  fire(findById(host, 'sketch-undo'), 'click');
  await Promise.resolve();
  const strokes = posts.filter(([url]) => url === '/api/sketch/stroke');
  assert.ok(strokes.length >= 1, JSON.stringify(posts));
  assert.ok(strokes.every(([, body]) => body.party === 5), JSON.stringify(strokes));
  assert.deepEqual(posts.find(([url]) => url === '/api/sketch/undo'), [
    '/api/sketch/undo',
    { surface: 'wall-a', party: 5 },
  ]);

  party = null;
  fire(findById(host, 'sketch-undo'), 'click');
  await Promise.resolve();
  assert.deepEqual(posts[posts.length - 1], ['/api/sketch/undo', { surface: 'wall-a' }]);
});
