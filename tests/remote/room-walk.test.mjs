import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { fire, load, settle } from './harness.mjs';

const require = createRequire(import.meta.url);
const LumapRoomWalk = require('../../crates/lumap-control/assets/remote-room-walk.js');
const ASSET_SRC = fs.readFileSync(
  fileURLToPath(new URL('../../crates/lumap-control/assets/remote-room-walk.js', import.meta.url)),
  'utf8',
);

function findById(el, id) {
  if (!el) return null;
  if (el.id === id) return el;
  for (const c of el.children || []) {
    const f = findById(c, id);
    if (f) return f;
  }
  return null;
}

function walkTree(el, fn) {
  if (!el) return;
  fn(el);
  for (const c of el.children || []) walkTree(c, fn);
}

test('remote-room-walk.js obeys zero-inline-HTML/style/em-dash hygiene and >=44px targets', () => {
  assert.equal(/innerHTML|insertAdjacentHTML|outerHTML|<script|<style|style=/i.test(ASSET_SRC), false);
  assert.equal(/[\u2013\u2014]/.test(ASSET_SRC), false, 'ASCII -/-- only');

  const h = load({ secure: true });
  const host = h.document.createElement('div');
  LumapRoomWalk.mountRoomWalk(host, {
    document: h.document,
    window: { isSecureContext: true },
    surfaces: [{ id: 's1', name: 'Wall' }],
  });
  LumapRoomWalk.mountPhoneIdentity(host, {
    document: h.document,
    phone: { id: 'phone-1', name: 'Phone 1', role: 'room' },
  });

  const targets = [];
  walkTree(host, el => {
    if (el.tagName === 'BUTTON' || el.tagName === 'INPUT') {
      targets.push(el);
    }
  });
  assert.ok(targets.length >= 12);
  for (const t of targets) {
    assert.equal(t.style.minWidth, '44px', `target ${t.id || t.textContent} minWidth >= 44px`);
    assert.equal(t.style.minHeight, '44px', `target ${t.id || t.textContent} minHeight >= 44px`);
  }
});

test('Walk the Room hides for guest/show/game and runs all 3 steps for room/full', async () => {
  const h = load({ secure: true });
  const host = h.document.createElement('div');
  const calls = [];
  const toasts = [];
  const mockFetch = async (url, init = {}) => {
    const body = init.body ? JSON.parse(init.body) : {};
    calls.push([url, body]);
    if (url === '/api/room-walk/surface') {
      return { ok: true, status: 200, json: async () => ({ ok: true, ...body, surface_id: body.surface_id || 'surf-bed' }) };
    }
    if (url === '/api/room-walk/light') {
      const map = {
        pitch_dark: { preset: 'pitch_dark', label: 'Pitch Dark', lux: 1, safemap_min_light: 0.2, night_max_luminance: 0.25 },
        cozy_lamp: { preset: 'cozy_lamp', label: 'Cozy Lamp', lux: 60, safemap_min_light: 0.35, night_max_luminance: 0.5 },
        bright_daylight: { preset: 'bright_daylight', label: 'Bright Daylight', lux: 650, safemap_min_light: 0.55, night_max_luminance: 0.75 },
      };
      const out = body.preset ? map[body.preset] : { preset: 'cozy_lamp', label: 'Cozy Lamp', lux: body.lux, safemap_min_light: 0.42, night_max_luminance: 0.58 };
      return { ok: true, status: 200, json: async () => ({ ok: true, ...out }) };
    }
    if (url === '/api/room-walk/speaker/knock') {
      return { ok: true, status: 200, json: async () => ({ ok: true, ...body }) };
    }
    if (url === '/api/room-walk/speaker/aim') {
      return { ok: true, status: 200, json: async () => ({ ok: true, angle_deg: body.azimuth_deg, clock_place: 'Front right' }) };
    }
    return { ok: true, status: 200, json: async () => ({ ok: true }) };
  };

  class FakeLightSensor {
    constructor() {
      this.illuminance = 140;
      this.listeners = new Map();
    }
    addEventListener(type, fn) {
      if (!this.listeners.has(type)) this.listeners.set(type, []);
      this.listeners.get(type).push(fn);
    }
    start() {
      (this.listeners.get('reading') || []).forEach(fn => fn());
    }
    stop() {}
  }

  const oriListeners = [];
  const mockWin = {
    isSecureContext: true,
    AmbientLightSensor: FakeLightSensor,
    addEventListener(type, fn) {
      if (type === 'deviceorientation') oriListeners.push(fn);
    },
  };

  const wizard = LumapRoomWalk.mountRoomWalk(host, {
    document: h.document,
    window: mockWin,
    fetch: mockFetch,
    role: 'room',
    surfaces: [
      { id: 'surf-bed', name: 'Left wall' },
      { id: 'surf-desk', name: 'Desk wall' },
    ],
    toast: (msg, kind) => toasts.push([msg, kind]),
  });

  const card = findById(host, 'room-walk-card');
  assert.equal(card.hidden, false);

  // Scoped non-room roles hide Walk the Room completely.
  wizard.setRole('guest');
  assert.equal(card.hidden, true);
  wizard.setRole('show');
  assert.equal(card.hidden, true);
  wizard.setRole('room');
  assert.equal(card.hidden, false);

  // Step 1: tap surface tile, pick nickname + zone tag, save.
  fire(findById(host, 'walk-start-btn'), 'click');
  assert.equal(findById(host, 'walk-wizard-body').hidden, false);
  fire(findById(host, 'walk-surf-surf-bed'), 'click');
  findById(host, 'walk-nickname-input').value = 'bed wall';
  fire(findById(host, 'walk-zone-bed'), 'click');
  fire(findById(host, 'walk-surface-save'), 'click');
  await settle();
  assert.deepEqual(calls[0], [
    '/api/room-walk/surface',
    { surface_id: 'surf-bed', nickname: 'bed wall', zone_tag: 'bed' },
  ]);

  // Step 2: 3 presets and AmbientLightSensor lux.
  fire(findById(host, 'walk-next-2'), 'click');
  assert.equal(findById(host, 'walk-step-2').hidden, false);
  fire(findById(host, 'walk-preset-cozy_lamp'), 'click');
  await settle();
  assert.match(findById(host, 'walk-light-readout').textContent, /60 lux.*SafeMap min 35%.*Wind-down max 50%/);

  fire(findById(host, 'walk-light-sensor-btn'), 'click');
  await settle();
  assert.equal(calls[2][0], '/api/room-walk/light');
  assert.equal(calls[2][1].lux, 140);

  // Step 3: Knock next speaker, orient phone, set front, aim & apply.
  fire(findById(host, 'walk-next-3'), 'click');
  assert.equal(findById(host, 'walk-step-3').hidden, false);
  assert.equal(oriListeners.length, 1);

  oriListeners[0]({ alpha: 200 });
  fire(findById(host, 'walk-speaker-front'), 'click');
  oriListeners[0]({ alpha: 165 }); // turned 35 deg right -> +35 deg azimuth
  fire(findById(host, 'walk-speaker-knock'), 'click');
  await settle();
  assert.equal(calls[3][0], '/api/room-walk/speaker/knock');

  fire(findById(host, 'walk-speaker-aim'), 'click');
  await settle();
  assert.equal(calls[4][0], '/api/room-walk/speaker/aim');
  assert.equal(calls[4][1].azimuth_deg, 35);

  fire(findById(host, 'walk-speaker-apply'), 'click');
  await settle();
  assert.equal(calls[5][0], '/api/room-walk/speaker/apply');
  assert.equal(calls[5][1].bell_walk, true);
  assert.ok(toasts.some(([m]) => m === 'Saved speaker layout'));
});

test('Plain HTTP fallback offers Open HTTPS link and keeps clock-angle calibration working', async () => {
  const h = load({ secure: false });
  const host = h.document.createElement('div');
  const calls = [];
  const wizard = LumapRoomWalk.mountRoomWalk(host, {
    document: h.document,
    window: { isSecureContext: false, location: { hostname: '192.168.1.42' } },
    securePort: 8443,
    fetch: async (url, init = {}) => {
      const body = init.body ? JSON.parse(init.body) : {};
      calls.push([url, body]);
      return { ok: true, status: 200, json: async () => ({ ok: true, angle_deg: body.azimuth_deg }) };
    },
  });

  wizard.setStep(3);
  const secureBox = findById(host, 'walk-secure-box');
  assert.equal(secureBox.hidden, false);
  const link = secureBox.children[0].children.find(c => c.tagName === 'A');
  assert.equal(link.getAttribute('href'), 'https://192.168.1.42:8443/');
  assert.equal(findById(host, 'walk-light-sensor-btn').hidden, true);

  // Tap manual clock-face angle chip on plain HTTP.
  const leftChip = findById(host, 'walk-speaker-clock').children[0];
  assert.equal(leftChip.textContent, 'Left (-90)');
  fire(leftChip, 'click');
  await settle();
  assert.deepEqual(calls[0], [
    '/api/room-walk/speaker/aim',
    { speaker_id: 'FL', azimuth_deg: -90, omitted: false, heard: true },
  ]);
});

test('Phone identity UI renames remembered phone and completes 2-digit Allow polling', async () => {
  const h = load();
  const host = h.document.createElement('div');
  const calls = [];
  let pollStep = 0;
  let approvedPhone = null;
  const ident = LumapRoomWalk.mountPhoneIdentity(host, {
    document: h.document,
    pending: { pending_id: 'pend-1', code: '42', role: 'show', claim_secret: 'sec' },
    onApproved: phone => { approvedPhone = phone; },
    fetch: async (url, init = {}) => {
      const body = init.body ? JSON.parse(init.body) : {};
      calls.push([url, body]);
      if (url === '/api/phones/pending') {
        pollStep += 1;
        if (pollStep === 1) {
          return { ok: true, status: 200, json: async () => ({ ok: true, status: 'waiting', code: '42' }) };
        }
        return {
          ok: true,
          status: 200,
          json: async () => ({
            ok: true,
            status: 'approved',
            phone: { id: 'phone-2', name: 'Phone 2', role: 'show' },
          }),
        };
      }
      if (url === '/api/phones/me') {
        return {
          ok: true,
          status: 200,
          json: async () => ({
            ok: true,
            phone: { id: 'phone-2', name: body.name, role: 'show' },
          }),
        };
      }
      return { ok: false, status: 404, json: async () => ({}) };
    },
  });

  assert.equal(findById(host, 'phone-pending-box').hidden, false);
  assert.equal(findById(host, 'phone-pending-code').textContent, 'Confirmation code: 42');
  assert.equal(findById(host, 'phone-name-row').hidden, true);

  await ident.pollPendingOnce();
  assert.equal(approvedPhone, null);
  await ident.pollPendingOnce();
  assert.equal(approvedPhone.id, 'phone-2');
  assert.equal(findById(host, 'phone-pending-box').hidden, true);
  assert.equal(findById(host, 'phone-name-row').hidden, false);

  findById(host, 'phone-name-input').value = 'Booth tablet';
  fire(findById(host, 'phone-name-save'), 'click');
  await settle();
  assert.deepEqual(calls.at(-1), ['/api/phones/me', { name: 'Booth tablet' }]);
  assert.match(findById(host, 'phone-identity-status').textContent, /Remembered as Booth tablet/);
});
