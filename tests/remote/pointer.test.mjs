// Phone Remote gyroscope air-mouse pointer, dark-room touchpad fallback, HTTPS / iOS
// permission gating, coalesced 30 Hz monotonic transport, auto-sleep settlement, and roles.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import { fire, load, settle, showState, shown } from './harness.mjs';

const asset = name => fs.readFileSync(
  fileURLToPath(new URL(`../../crates/lumap-control/assets/${name}`, import.meta.url)),
  'utf8',
);
const POINTER_JS = asset('remote-pointer.js');
const WALL_JS = asset('remote-wall.js');

function loadWithPointer(options = {}) {
  const h = load(options);
  h.page(`
    window.__motionListeners = {};
    const origAdd = window.addEventListener.bind(window);
    window.addEventListener = (type, fn) => {
      if (!window.__motionListeners[type]) window.__motionListeners[type] = [];
      window.__motionListeners[type].push(fn);
      origAdd(type, fn);
    };
    window.__fireMotion = (type, ev) => {
      (window.__motionListeners[type] || []).forEach(fn => fn({ type, ...ev }));
    };
  `);
  h.page(POINTER_JS);
  h.page(WALL_JS);
  h.page('bindPointer(); bindWallInventory(); render();');
  return h;
}

test('gyro math handles wrap-safe deltas, screen orientation remapping, curve, deadzone, and face-down', () => {
  const h = loadWithPointer();
  const math = h.page('window.lumapPointerMath');

  assert.equal(math.wrapDeltaDeg(1, 359), 2);
  assert.equal(math.wrapDeltaDeg(359, 1), -2);
  assert.equal(math.wrapDeltaDeg(10, 200), 170);
  assert.equal(Math.abs(math.wrapDeltaDeg(190, 10)), 180);

  const r0 = math.remapRotationRate({ alpha: 10, beta: 5, gamma: 20 }, 0);
  assert.equal(r0.yawRate, -20);
  assert.equal(r0.pitchRate, 10);
  const r90 = math.remapRotationRate({ alpha: 10, beta: 5, gamma: 20 }, 90);
  assert.equal(r90.yawRate, -20);
  assert.equal(r90.pitchRate, 5);
  const r180 = math.remapRotationRate({ alpha: 10, beta: 5, gamma: 20 }, 180);
  assert.equal(r180.yawRate, 20);
  assert.equal(r180.pitchRate, -10);
  const r270 = math.remapRotationRate({ alpha: 10, beta: 5, gamma: 20 }, 270);
  assert.equal(r270.yawRate, 20);
  assert.equal(r270.pitchRate, -5);

  const dead = math.applyCurveAndDeadzone(0.5, 0.5, { deadzoneDeg: 2, sensitivityDeg: 35, curve: 'balanced' });
  assert.equal(dead.dx, 0);
  assert.equal(dead.dy, 0);
  const steady = math.applyCurveAndDeadzone(10, 0, { deadzoneDeg: 0, sensitivityDeg: 35, curve: 'steady' });
  const snappy = math.applyCurveAndDeadzone(10, 0, { deadzoneDeg: 0, sensitivityDeg: 35, curve: 'snappy' });
  assert.ok(snappy.dx > steady.dx, 'snappy curve gives stronger response than steady');
  const inv = math.applyCurveAndDeadzone(0, 10, { deadzoneDeg: 0, sensitivityDeg: 35, invertY: true });
  assert.ok(inv.dy > 0, 'invertY flips pitch delta');

  assert.equal(math.isFaceDown({ z: -0.9 }, 0), true);
  assert.equal(math.isFaceDown({ z: 0.9 }, 170), true);
  assert.equal(math.isFaceDown({ z: 0.95 }, 25), false);
});

test('HTTPS secure link pill over plain HTTP and iOS requestPermission gating on click', async () => {
  const httpPage = loadWithPointer({ secure: false });
  await httpPage.push('state', showState({ secure_port: 8443 }));
  assert.equal(httpPage.$('pointer-secure-pill').hidden, false);
  assert.equal(httpPage.$('pointer-secure-link').attrs.href, 'https://192.168.1.20:8443/');
  httpPage.tap(httpPage.$('pointer-mode-gyro'));
  await settle();
  assert.match(httpPage.$('pointer-gyro-note').textContent, /aim with a finger/);
  assert.equal(httpPage.page('window.lumapPointerMath.getState().mode'), 'touchpad');

  // Over HTTPS with iOS requestPermission: never prompts on load, only on user tap.
  const ios = loadWithPointer({ secure: true });
  ios.page(`
    window.__permCalls = 0;
    window.__permReply = 'denied';
    window.DeviceMotionEvent = {
      requestPermission: async () => { window.__permCalls += 1; return window.__permReply; }
    };
  `);
  await ios.push('state', showState());
  assert.equal(ios.page('window.__permCalls'), 0, 'never prompt on load');

  ios.tap(ios.$('pointer-mode-gyro'));
  await settle();
  assert.equal(ios.page('window.__permCalls'), 1);
  assert.match(ios.$('pointer-gyro-note').textContent, /may not use the motion sensor/);
  assert.equal(ios.page('window.lumapPointerMath.getState().mode'), 'touchpad');

  ios.page(`window.__permReply = 'granted';`);
  ios.tap(ios.$('pointer-mode-gyro'));
  await settle();
  assert.equal(ios.page('window.__permCalls'), 2);
  assert.equal(ios.page('window.lumapPointerMath.getState().mode'), 'gyro');
  assert.equal(ios.$('pointer-mode-pill').textContent, 'Moving the phone');
});

test('touchpad drag coalesces at ~30 Hz with monotonic seq, flushes on release, and supports gestures', async () => {
  const h = loadWithPointer({ vibrate: true });
  await h.push('state', showState({
    room_surfaces: [
      { id: 'left', name: 'Left Wall', rect: [0, 0, 0.5, 1] },
      { id: 'right', name: 'Right Wall', rect: [0.5, 0, 0.5, 1] },
    ],
  }));

  const pad = h.$('pointer-pad');
  fire(pad, 'pointerdown', { pointerId: 1, clientX: 160, clientY: 100 });
  await settle();
  assert.equal(h.posts().length, 1);
  assert.equal(h.posts()[0][0], '/api/pointer/phone');
  assert.equal(h.posts()[0][1].seq, 1);
  assert.equal(h.posts()[0][1].active, true);

  // Rapid moves coalesce into one 33 ms packet
  fire(pad, 'pointermove', { pointerId: 1, clientX: 180, clientY: 105 });
  fire(pad, 'pointermove', { pointerId: 1, clientX: 200, clientY: 110 });
  assert.equal(h.posts().length, 1);
  await h.clock.advance(35);
  assert.equal(h.posts().length, 2);
  assert.equal(h.posts()[1][1].seq, 2);
  assert.ok(h.posts()[1][1].dx > 0);

  // Release parks beam and flushes immediately
  fire(pad, 'pointerup', { pointerId: 1, clientX: 200, clientY: 110 });
  await settle();
  assert.equal(h.posts().length, 3);
  assert.equal(h.posts()[2][1].active, false);

  // Recenter via R key snaps to (0.5, 0.5)
  fire(pad, 'keydown', { key: 'r' });
  await settle();
  const last = h.posts()[h.posts().length - 1][1];
  assert.equal(last.recenter, true);
  assert.equal(last.abs_x, 0.5);
  assert.equal(last.abs_y, 0.5);
});

test('auto-sleep on hidden, blur, face-down, or 10 s stillness parks beam and settles grab', async () => {
  const h = loadWithPointer({ secure: true });
  await h.push('state', showState());

  h.tap(h.$('pointer-lock-beam'));
  h.tap(h.$('pointer-grab'));
  await settle();
  assert.equal(h.page('window.lumapPointerMath.getState().lockedBeam'), true);
  assert.equal(h.page('window.lumapPointerMath.getState().grabbing'), true);

  // 10 s stillness parks and sends sleep: true, grab: false
  // while lumap keeps saying it is there, as it does every 3 s
  for (let waited = 0; waited < 10500; waited += 2100) {
    await h.clock.advance(2100);
    await h.push('ping', 1);
  }
  const sleepPost = h.posts()[h.posts().length - 1][1];
  assert.equal(sleepPost.sleep, true);
  assert.equal(sleepPost.active, false);
  assert.equal(sleepPost.grab, false);
  assert.equal(h.page('window.lumapPointerMath.getState().grabbing'), false);

  // Visibility hidden also triggers sleep
  h.tap(h.$('pointer-lock-beam'));
  await settle();
  h.document.hidden = true;
  h.emitDocument('visibilitychange');
  await settle();
  const hidePost = h.posts()[h.posts().length - 1][1];
  assert.equal(hidePost.sleep, true);
});

test('role enforcement hides wall/menu actions for Guest and gates card on active game', async () => {
  const h = loadWithPointer({ search: '?role=guest' });
  await h.push('state', showState({ role: 'guest', game: { active: false } }));
  assert.equal(h.$('pointer-card').hidden, true);

  await h.push('state', showState({ role: 'guest', game: { active: true } }));
  assert.equal(h.$('pointer-card').hidden, false);
  assert.equal(h.$('pointer-menu').hidden, true);
  assert.equal(h.$('pointer-grab').hidden, true);
  assert.equal(h.$('pointer-quick-pin').hidden, true);

  const full = loadWithPointer();
  await full.push('state', showState({
    room_surfaces: [{ id: 'left', name: 'Left Wall', rect: [0, 0, 1, 1] }],
    phone_pointers: [{
      slot: 0,
      client_id: full.page('window.lumapPointerMath.getState().clientId'),
      label: 'Phone 1',
      mode: 'touchpad',
      active: true,
      locked_beam: true,
      x: 0.5,
      y: 0.5,
      rgb: [215, 255, 63],
      aim_surface_id: 'left',
      aim_piece_id: 'clock',
      grabbing_id: null,
    }],
  }));
  full.tap(full.tab('room'));
  assert.equal(full.$('pointer-target-pill').textContent, 'clock - Left Wall');
  assert.equal(shown(full.$('pointer-menu')), true);
});
