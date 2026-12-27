import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { fire, load, settle } from './harness.mjs';

const require = createRequire(import.meta.url);
const dockSrc = fs.readFileSync(
  fileURLToPath(new URL('../../crates/lumap-control/assets/remote-dock.js', import.meta.url)),
  'utf8',
);
const LumapDock = require('../../crates/lumap-control/assets/remote-dock.js');

test('remote-dock.js uses pure #000000 OLED zero-blue palette and zero unsafe DOM HTML sinks', () => {
  assert.equal(LumapDock.OLED_BG, '#000000');
  assert.equal(LumapDock.GLYPH_AMBER, '#ff9040');
  assert.equal(/innerHTML|outerHTML|insertAdjacentHTML|document\.write/.test(dockSrc), false);
  assert.equal(/#d7ff3f|#ffffff|#60b2ff/i.test(dockSrc), false);
});

test('Nightstand Dock renders 4 giant thumb quadrants, clock, dimmer, Sunrise Wake, and haptics', async () => {
  const h = load({ vibrate: true });
  const host = h.document.createElement('div');
  const posts = [];

  const handle = LumapDock.renderNightstandDock(h.document, host, {
    navigator: {
      vibrate: pattern => {
        h.seen.vibrations.push(pattern);
        return true;
      },
    },
    now: () => h.clock.now(),
    setTimeout: h.clock.setTimeout,
    clearTimeout: h.clock.clear,
    post: async (url, body) => {
      posts.push([url, body]);
      return { ok: true, status: 200 };
    },
  });

  const byId = id => {
    const walk = node => {
      if (node.id === id) return node;
      for (const c of node.children || []) {
        const hit = walk(c);
        if (hit) return hit;
      }
      return null;
    };
    return walk(host);
  };

  const shell = byId('nightstand-dock');
  assert.equal(shell.style.backgroundColor, '#000000');
  assert.equal(shell.style.color, '#ff9040');
  assert.equal(byId('dock-clock').textContent.length, 5);
  assert.ok(byId('dock-clock').textContent.includes(':'));

  // 4 giant thumb quadrant buttons (>= 44x44 px, accessible labels)
  const quadIds = [
    ['dock-btn-wind-down', 'Good night'],
    ['dock-btn-mute-room', 'Mute the room'],
    ['dock-btn-path-light', 'Path Light'],
    ['dock-btn-blackout', 'Blackout'],
  ];
  for (const [id, label] of quadIds) {
    const btn = byId(id);
    assert.ok(btn, `missing ${id}`);
    assert.equal(btn.getAttribute('aria-label'), label);
    assert.ok(parseInt(btn.style.minWidth, 10) >= 44);
    assert.ok(parseInt(btn.style.minHeight, 10) >= 44);
    assert.equal(btn.style.backgroundColor, '#000000');
  }

  // Tap Good night, Mute the room, Path Light
  fire(byId('dock-btn-wind-down'), 'click');
  fire(byId('dock-btn-mute-room'), 'click');
  fire(byId('dock-btn-path-light'), 'click');

  // Adjust dimmer slider
  const dimmer = byId('dock-dimmer');
  dimmer.value = '0.20';
  fire(dimmer, 'input');
  assert.equal(shell.style.opacity, String(LumapDock.litness(0.2, false)));

  // Adjust Sunrise Wake slider wired to last_light
  const wakeSlider = byId('dock-wake-slider');
  wakeSlider.value = '405'; // 06:45
  fire(wakeSlider, 'input');
  assert.equal(byId('dock-wake-time').textContent, '06:45');

  await settle();
  assert.ok(h.seen.vibrations.length >= 3, 'quadrant taps vibrate');
  assert.deepEqual(posts, [
    ['/api/dock/wind_down', { enabled: true }],
    ['/api/dock/mute_room', { enabled: true }],
    ['/api/dock/path_light', { duration_secs: 60 }],
    ['/api/dock/dimmer', { oled_dimmer: 0.2 }],
    ['/api/dock/sunrise', { enabled: true, hour: 6, minute: 45 }],
  ]);

  handle.destroy();
});

test('Wind-Down and Path Light say what they do while a live show has the wall', () => {
  const h = load();
  const host = h.document.createElement('div');
  const posts = [];
  const handle = LumapDock.renderNightstandDock(h.document, host, {
    now: () => h.clock.now(),
    setTimeout: h.clock.setTimeout,
    clearTimeout: h.clock.clear,
    post: async url => { posts.push(url); },
    initialState: { wind_down: true, wind_down_waiting: true, live_show: true },
  });
  const texts = node => [node.textContent, ...(node.children || []).flatMap(texts)];
  const find = (node, id) => (node.id === id ? node
    : (node.children || []).map(c => find(c, id)).find(Boolean));
  assert.ok(texts(host).includes('On, waiting for the show to end'));
  assert.ok(texts(host).includes('Not during a show'));
  fire(find(host, 'dock-btn-path-light'), 'click');
  assert.deepEqual(posts, [], 'no Path Light is started under a show');
  handle.update({ wind_down: true, wind_down_waiting: false, live_show: false });
  assert.ok(texts(host).includes('A glow on the floor for 60 s'));
  assert.ok(texts(host).includes('On. Press again to end it'));
  assert.ok(!texts(host).includes('On, waiting for the show to end'));
  handle.destroy();
});

test('Blackout accidental-tap guard blocks single tap, fires on double-tap or hold, and toggles off', async () => {
  const h = load({ vibrate: true });
  const host = h.document.createElement('div');
  const posts = [];

  const handle = LumapDock.renderNightstandDock(h.document, host, {
    navigator: { vibrate: p => { h.seen.vibrations.push(p); return true; } },
    now: () => h.clock.now(),
    setTimeout: h.clock.setTimeout,
    clearTimeout: h.clock.clear,
    post: async (url, body) => { posts.push([url, body]); },
  });

  const byId = id => {
    const walk = node => {
      if (node.id === id) return node;
      for (const c of node.children || []) {
        const hit = walk(c);
        if (hit) return hit;
      }
      return null;
    };
    return walk(host);
  };

  const blackoutBtn = byId('dock-btn-blackout');
  const guardBtn = byId('dock-guard-toggle');

  // 1st quick tap only arms, does NOT black out.
  fire(blackoutBtn, 'click');
  assert.equal(posts.length, 0);
  assert.equal(handle.state().blackout, false);

  // 2nd quick tap within 1.8 s fires Blackout.
  await h.clock.advance(400);
  fire(blackoutBtn, 'click');
  assert.equal(posts.length, 1);
  assert.deepEqual(posts[0], ['/api/dock/blackout', { enabled: true }]);

  // Long-press hold >= 450 ms also fires Blackout.
  fire(blackoutBtn, 'pointerdown');
  await h.clock.advance(500);
  fire(blackoutBtn, 'pointerup');
  fire(blackoutBtn, 'click');
  assert.equal(posts.length, 2);
  assert.deepEqual(posts[1], ['/api/dock/blackout', { enabled: false }]);

  // Disabling guard allows instant 1-tap Blackout.
  fire(guardBtn, 'click');
  fire(blackoutBtn, 'click');
  assert.equal(posts.length, 4);
  assert.deepEqual(posts[2], ['/api/dock/tap_guard', { enabled: false }]);
  assert.deepEqual(posts[3], ['/api/dock/blackout', { enabled: true }]);

  handle.destroy();
});

test('Nightstand Dock normalizes fractional sunrise_wake_hour and ticks Path Light countdown', async () => {
  const h = load();
  const host = h.document.createElement('div');
  let intervalCb = null;
  const handle = LumapDock.renderNightstandDock(h.document, host, {
    now: () => h.clock.now(),
    setTimeout: h.clock.setTimeout,
    clearTimeout: h.clock.clear,
    setInterval: fn => { intervalCb = fn; return 1; },
    clearInterval: () => { intervalCb = null; },
    initialState: {
      sunrise_wake_enabled: true,
      sunrise_wake_hour: 6.75,
      path_light_active: true,
      path_light_remaining_secs: 60,
    },
    post: async () => ({ ok: true, status: 200 }),
  });

  const byId = id => {
    const walk = node => {
      if (node.id === id) return node;
      for (const c of node.children || []) {
        const hit = walk(c);
        if (hit) return hit;
      }
      return null;
    };
    return walk(host);
  };

  assert.equal(byId('dock-wake-time').textContent, '06:45');
  assert.equal(byId('dock-btn-path-light').children[1].textContent, '60 s left');
  assert.equal(typeof intervalCb, 'function');
  intervalCb();
  assert.equal(handle.state().path_light_remaining_secs, 59);
  assert.equal(byId('dock-btn-path-light').children[1].textContent, '59 s left');

  handle.destroy();
});

// How far a colour drawn at `opacity` on black stands out, as WCAG counts it.
function contrastOnBlack(hex, opacity) {
  const [r, g, b] = [1, 3, 5].map(at => {
    const c = (parseInt(hex.slice(at, at + 2), 16) / 255) * opacity;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return (0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05) / 0.05;
}

function mountDock(over = {}) {
  const h = load();
  const host = h.document.createElement('div');
  const posts = [];
  const handle = LumapDock.renderNightstandDock(h.document, host, {
    now: () => h.clock.now(),
    setTimeout: h.clock.setTimeout,
    clearTimeout: h.clock.clear,
    setInterval: () => 1,
    clearInterval: () => {},
    post: async (url, body) => {
      posts.push([url, body]);
      return over.reply;
    },
  });
  const find = (node, id) => (node.id === id ? node : (node.children || []).map(c => find(c, id)).find(Boolean));
  return { h, posts, handle, get: id => find(host, id) };
}

test('the bedside screen can be read at every setting of its slider, in use and at rest', () => {
  for (let dimmer = 0.1; dimmer <= 1; dimmer += 0.05) {
    assert.ok(contrastOnBlack(LumapDock.GLYPH_AMBER, LumapDock.litness(dimmer, false)) >= 4.5, `in use at ${dimmer}`);
    assert.ok(contrastOnBlack(LumapDock.GLYPH_AMBER, LumapDock.litness(dimmer, true)) >= 3, `at rest at ${dimmer}`);
    assert.ok(LumapDock.litness(dimmer, true) < LumapDock.litness(dimmer, false), 'rest is darker');
  }
});

test('it dims itself, the touch that wakes it presses nothing, and Blackout still counts at once', async () => {
  const { h, posts, handle, get } = mountDock();
  const shell = get('nightstand-dock');
  const mute = get('dock-btn-mute-room');
  const blackout = get('dock-btn-blackout');
  await h.clock.advance(LumapDock.REST_AFTER_MS + 1);
  assert.equal(handle.resting(), true);

  fire(shell, 'pointerdown');
  fire(mute, 'click');
  await settle();
  assert.equal(handle.resting(), false);
  assert.deepEqual(posts, [], 'a hand feeling for the phone changes nothing');
  fire(shell, 'pointerdown');
  fire(mute, 'click');
  await settle();
  assert.deepEqual(posts, [['/api/dock/mute_room', { enabled: true }]]);

  await h.clock.advance(LumapDock.REST_AFTER_MS + 1);
  assert.equal(handle.resting(), true);
  fire(blackout, 'pointerdown');
  fire(shell, 'pointerdown');
  await h.clock.advance(500);
  fire(blackout, 'pointerup');
  fire(blackout, 'click');
  assert.deepEqual(posts.at(-1), ['/api/dock/blackout', { enabled: true }]);
  handle.destroy();
});

test('it has a way back, and a press lumap did not take is taken back and said', async () => {
  const { posts, handle, get } = mountDock({ reply: { ok: false, status: 500 } });
  assert.equal(get('dock-back').getAttribute('href'), '/');
  assert.equal(get('dock-back').textContent, 'Back to the remote');
  fire(get('dock-btn-wind-down'), 'click');
  assert.equal(handle.state().wind_down, true, 'shown at once');
  await settle();
  assert.equal(posts.length, 1);
  assert.equal(handle.state().wind_down, false);
  assert.match(get('dock-status').textContent, /did not reach lumap/);
  handle.say('');
  assert.match(get('dock-status').textContent, /did not reach lumap/, 'long enough to be read');
  handle.destroy();
});

test('Sunrise Wake says when Last Light is missing and does not look set', () => {
  const h = load();
  const host = h.document.createElement('div');
  const handle = LumapDock.renderNightstandDock(h.document, host, {
    now: () => h.clock.now(),
    setTimeout: h.clock.setTimeout,
    clearTimeout: h.clock.clear,
    setInterval: () => 1,
    clearInterval: () => {},
    initialState: {
      sunrise_wake_enabled: true,
      sunrise_wake_available: false,
      sunrise_wake_hour: 6.75,
    },
    post: async () => ({ ok: true, status: 200 }),
  });
  const find = (node, id) => (node.id === id ? node : (node.children || []).map(c => find(c, id)).find(Boolean));
  const toggle = find(host, 'dock-wake-toggle');
  const note = find(host, 'dock-wake-note');
  assert.equal(toggle.textContent, 'Sunrise Wake: off');
  assert.equal(toggle.getAttribute('aria-pressed'), 'false');
  assert.equal(note.textContent, 'Needs the Last Light piece on a wall');
  assert.equal(toggle.getAttribute('aria-describedby'), 'dock-wake-note');

  handle.update({ sunrise_wake_available: true });
  assert.equal(toggle.textContent, 'Sunrise Wake: on');
  assert.equal(toggle.getAttribute('aria-pressed'), 'true');
  assert.equal(note.textContent, '');
  assert.equal(toggle.getAttribute('aria-describedby'), null);
  handle.destroy();
});
