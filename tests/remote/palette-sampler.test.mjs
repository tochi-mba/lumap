import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { load } from './harness.mjs';

const require = createRequire(import.meta.url);
const LumapPalette = require('../../crates/lumap-control/assets/remote-palette.js');

function findById(el, id) {
  if (el.id === id) return el;
  for (const c of el.children || []) {
    const f = findById(c, id);
    if (f) return f;
  }
  return null;
}

function makeGridRgba(w, h, fn) {
  const rgba = new Uint8ClampedArray(w * h * 4);
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const [r, g, b] = fn(x, y);
      const i = (y * w + x) * 4;
      rgba[i] = r;
      rgba[i + 1] = g;
      rgba[i + 2] = b;
      rgba[i + 3] = 255;
    }
  }
  return rgba;
}

function hexToRgb(hex) {
  return [
    parseInt(hex.slice(1, 3), 16),
    parseInt(hex.slice(3, 5), 16),
    parseInt(hex.slice(5, 7), 16),
  ];
}

test('extractPalette extracts vivid primary, contrasting accent, and deep shadow while ignoring clipped white/black', () => {
  const rgba = makeGridRgba(64, 64, (x, y) => {
    // Border regions clipped white / pure black that must not wash out subject colours.
    if (y < 8) return [254, 254, 254];
    if (y > 56) return [2, 2, 2];
    // Dominant warm orange sunset in center, teal accent right, deep navy left.
    if (x < 18) return [22, 34, 68];
    if (x > 46) return [30, 190, 200];
    return [240, 145, 35];
  });

  const pal = LumapPalette.extractPalette(rgba, 64, 64);
  assert.match(pal.primary, /^#[0-9a-f]{6}$/);
  assert.match(pal.accent, /^#[0-9a-f]{6}$/);
  assert.match(pal.shadow, /^#[0-9a-f]{6}$/);

  const [pr, pg, pb] = hexToRgb(pal.primary);
  assert.ok(pr > pg && pr > pb && pr > 180, `primary should be warm orange, got ${pal.primary}`);

  const [ar, ag, ab] = hexToRgb(pal.accent);
  assert.ok(ag > ar && ab > ar, `accent should be cool teal, got ${pal.accent}`);

  const [sr, sg, sb] = hexToRgb(pal.shadow);
  const shadowMax = Math.max(sr, sg, sb);
  assert.ok(shadowMax <= 90, `shadow should be deepened dark-room contrast, got ${pal.shadow}`);
});

test('extractPalette handles monochrome frames gracefully without crashing', () => {
  const rgba = makeGridRgba(64, 64, (_x, y) => {
    if (y < 20) return [250, 250, 250];
    if (y < 44) return [130, 130, 130];
    return [10, 10, 10];
  });
  const pal = LumapPalette.extractPalette(rgba, 64, 64);
  assert.match(pal.primary, /^#[0-9a-f]{6}$/);
  assert.match(pal.accent, /^#[0-9a-f]{6}$/);
  assert.match(pal.shadow, /^#[0-9a-f]{6}$/);
});

test('secure context opens rear camera with reticle and stops tracks cleanly on close and navigation away', async () => {
  const h = load();
  const doc = h.document;
  const host = doc.createElement('div');
  const stoppedTracks = [];
  const winListeners = new Map();
  let getUserMediaCalls = 0;

  const mockWin = {
    isSecureContext: true,
    navigator: {
      mediaDevices: {
        async getUserMedia(constraints) {
          getUserMediaCalls += 1;
          assert.deepEqual(constraints, { video: { facingMode: 'environment' } });
          return {
            getTracks() {
              return [
                {
                  stop() {
                    stoppedTracks.push('video-track');
                  },
                },
              ];
            },
          };
        },
      },
    },
    addEventListener(type, fn) {
      if (!winListeners.has(type)) winListeners.set(type, []);
      winListeners.get(type).push(fn);
    },
  };

  const toasts = [];
  const sampler = LumapPalette.mountPaletteSampler(host, {
    document: doc,
    window: mockWin,
    role: 'full',
    toast: (msg, kind) => toasts.push([msg, kind]),
  });

  const res = await sampler.openSampler();
  assert.equal(res.mode, 'camera');
  assert.equal(getUserMediaCalls, 1);

  const vf = findById(host, 'palette-viewfinder');
  const reticle = findById(host, 'palette-reticle');
  const sampleBtn = findById(host, 'palette-sample-btn');
  assert.equal(vf.hidden, false);
  assert.ok(reticle);
  assert.equal(sampleBtn.textContent, 'Take these colours');

  // Closing stops tracks.
  sampler.stopCamera();
  assert.equal(vf.hidden, true);
  assert.equal(stoppedTracks.length, 1);

  // Navigating away (pagehide) also stops tracks.
  await sampler.openSampler();
  (winListeners.get('pagehide') || []).forEach(fn => fn());
  assert.equal(stoppedTracks.length, 2);
  assert.equal(toasts.length, 0);
});

test('plain HTTP and denied camera render seamless file capture input with zero error banner', async () => {
  const h = load();
  const doc = h.document;
  const hostHttp = doc.createElement('div');
  const toasts = [];

  const httpSampler = LumapPalette.mountPaletteSampler(hostHttp, {
    document: doc,
    window: { isSecureContext: false },
    role: 'room',
    toast: (msg, kind) => toasts.push([msg, kind]),
  });

  const httpRes = await httpSampler.openSampler();
  assert.equal(httpRes.mode, 'fallback');
  const fileLabel = findById(hostHttp, 'palette-fallback-label');
  const fileInput = findById(hostHttp, 'palette-file-input');
  assert.equal(fileLabel.hidden, false);
  assert.match(fileLabel.textContent, /Take \/ pick photo to match/);
  assert.equal(fileInput.getAttribute('accept'), 'image/*');
  assert.equal(fileInput.getAttribute('capture'), 'environment');
  assert.equal(toasts.length, 0);

  // Denied getUserMedia also falls back silently with zero error banner.
  const hostDenied = doc.createElement('div');
  const deniedSampler = LumapPalette.mountPaletteSampler(hostDenied, {
    document: doc,
    window: {
      isSecureContext: true,
      navigator: {
        mediaDevices: {
          async getUserMedia() {
            throw new Error('Permission denied');
          },
        },
      },
    },
    role: 'full',
    toast: (msg, kind) => toasts.push([msg, kind]),
    decodeFileToRgba: async () => ({
      width: 64,
      height: 64,
      data: makeGridRgba(64, 64, (x) => (x < 32 ? [220, 180, 30] : [35, 130, 65])),
    }),
  });

  const deniedRes = await deniedSampler.openSampler();
  assert.equal(deniedRes.mode, 'fallback');
  assert.equal(findById(hostDenied, 'palette-fallback-label').hidden, false);
  assert.equal(toasts.length, 0);

  const pal = await deniedSampler.handleFallbackFile({ name: 'lemon.jpg' });
  assert.match(pal.primary, /^#[0-9a-f]{6}$/);
  assert.equal(findById(hostDenied, 'palette-swatches').hidden, false);
});

test('interactive >= 44px swatches support tap-to-swap target assignment, pure JSON POST, and role restriction', async () => {
  const h = load();
  const doc = h.document;
  const host = doc.createElement('div');
  const posts = [];

  const sampler = LumapPalette.mountPaletteSampler(host, {
    document: doc,
    window: { isSecureContext: true },
    role: 'room',
    fetch: async (url, init) => {
      posts.push([url, JSON.parse(init.body)]);
      return { ok: true, status: 200 };
    },
  });

  sampler.setPalette({ primary: '#e8a020', accent: '#22b8cf', shadow: '#1a2238' });

  const swatchP = findById(host, 'palette-swatch-primary');
  const swatchA = findById(host, 'palette-swatch-accent');
  const swatchS = findById(host, 'palette-swatch-shadow');

  for (const sw of [swatchP, swatchA, swatchS]) {
    assert.equal(sw.style.minWidth, '44px');
    assert.equal(sw.style.minHeight, '44px');
    assert.match(sw.textContent, /#[0-9a-f]{6}/);
  }
  assert.equal(swatchP.getAttribute('data-target'), 'lamp');
  assert.equal(swatchA.getAttribute('data-target'), 'edge');

  // Tap Primary then tap Accent to swap Lamp <-> Edge assignment.
  (swatchP.listeners.get('click') || []).forEach(fn => fn());
  (swatchA.listeners.get('click') || []).forEach(fn => fn());

  const swappedP = findById(host, 'palette-swatch-primary');
  const swappedA = findById(host, 'palette-swatch-accent');
  assert.equal(swappedP.getAttribute('data-target'), 'edge');
  assert.equal(swappedA.getAttribute('data-target'), 'lamp');

  // Toggle Ambient off, then Apply to room.
  const ambToggle = findById(host, 'palette-toggle-ambient');
  (ambToggle.listeners.get('click') || []).forEach(fn => fn());

  const res = await sampler.applyPalette();
  assert.equal(res.ok, true);
  assert.equal(posts.length, 1);
  assert.deepEqual(posts[0], [
    '/api/room/palette',
    {
      primary: '#22b8cf',
      accent: '#e8a020',
      shadow: '#1a2238',
      apply_lamp: true,
      apply_edge: true,
      apply_ambient: false,
    },
  ]);

  // Guest role hides card and refuses apply.
  sampler.setRole('guest');
  assert.equal(findById(host, 'palette-sampler-card').hidden, true);
  const denied = await sampler.applyPalette();
  assert.equal(denied.ok, false);
  assert.equal(posts.length, 1);
});
