// Phone Trackpad (60 Hz coalesced pointer, tap/scroll/drag/Bring-to-wall),
// Screen Cover/Uncover role gating, Collapsible Couch Keyboard + OS Dictation + >=44px key pills,
// and explicit 1-Tap Clipboard Drop with LAN HTTP fallback & "Cast this URL to a wall instead?" pill.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { fire, load, settle } from './harness.mjs';

const require = createRequire(import.meta.url);
const TRACKPAD_PATH = fileURLToPath(
  new URL('../../crates/lumap-control/assets/remote-trackpad.js', import.meta.url),
);
const TRACKPAD_SRC = fs.readFileSync(TRACKPAD_PATH, 'utf8');
const LumapTrackpad = require(TRACKPAD_PATH);

function findById(root, id) {
  if (!root) return null;
  if (root.id === id) return root;
  for (const child of root.children || []) {
    const found = findById(child, id);
    if (found) return found;
  }
  return null;
}

function mountPanel(opts = {}) {
  const h = load();
  h.page(TRACKPAD_SRC);
  const doc = h.document;
  const host = doc.createElement('div');
  const posts = [];
  const nextReply = opts.reply || (async () => ({ ok: true, status: 200, json: async () => ({ ok: true }) }));
  const fakeFetch = async (url, init) => {
    const body = JSON.parse(init.body);
    posts.push([url, body]);
    return nextReply(url, body);
  };
  const clipboard = opts.clipboard || {
    calls: 0,
    text: '',
    fail: false,
    async readText() {
      this.calls += 1;
      if (this.fail) throw new Error('NotAllowedError');
      return this.text;
    },
  };
  const nav = opts.noClipboard ? {} : { clipboard };
  const panel = h.page('window.LumapTrackpad').mountTrackpadPanel(host, {
    document: doc,
    fetch: fakeFetch,
    navigator: nav,
    window: { addEventListener() {} },
    clientId: 'phone-1',
    initialState: opts.initialState || {
      role: 'full',
      allow_phone_pointer: true,
      allow_remote_keyboard: true,
      screens: [{ id: 'film', name: 'Film', covered: false }],
    },
  });
  return { h, doc, host, posts, clipboard, panel };
}

test('remote-trackpad.js contains zero unsafe DOM sinks, inline handlers, inline CSS, or non-ASCII dashes', () => {
  assert.equal(/\b(innerHTML|outerHTML|insertAdjacentHTML|document\.write)\b/.test(TRACKPAD_SRC), false);
  assert.equal(/\bon(click|input|change|pointerdown|keydown)\s*=/.test(TRACKPAD_SRC), false);
  assert.equal(/\bstyle\s*=/.test(TRACKPAD_SRC), false);
  assert.equal(/[\u2013\u2014\u2018\u2019\u201c\u201d]/.test(TRACKPAD_SRC), false);
});

test('trackpad coalesces at <=60 Hz, supports tap click, two-finger scroll, hold drag, Bring to wall, and admin block error', async () => {
  const { h, host, posts } = mountPanel({
    reply: async (url, body) => {
      if (url === '/api/trackpad' && body.dx === 999) {
        return {
          ok: false,
          status: 403,
          json: async () => ({ error: 'Windows does not allow it here' }),
        };
      }
      return { ok: true, status: 200, json: async () => ({ ok: true }) };
    },
  });

  const pad = findById(host, 'trackpad-surface');
  // Rapid slide coalesces into 16 ms (~60 Hz) packet with monotonic seq.
  fire(pad, 'pointerdown', { pointerId: 1, clientX: 100, clientY: 100 });
  fire(pad, 'pointermove', { pointerId: 1, clientX: 112, clientY: 104 });
  fire(pad, 'pointermove', { pointerId: 1, clientX: 120, clientY: 108 });
  assert.equal(posts.length, 0);
  await h.clock.advance(18);
  assert.equal(posts.length, 1);
  assert.equal(posts[0][0], '/api/trackpad');
  assert.equal(posts[0][1].seq, 1);
  assert.equal(posts[0][1].dx, 20);
  assert.equal(posts[0][1].dy, 8);
  fire(pad, 'pointerup', { pointerId: 1, clientX: 120, clientY: 108 });
  await settle();

  // Short tap triggers tap_click.
  posts.length = 0;
  fire(pad, 'pointerdown', { pointerId: 2, clientX: 50, clientY: 50 });
  await h.clock.advance(40);
  fire(pad, 'pointerup', { pointerId: 2, clientX: 52, clientY: 51 });
  await settle();
  assert.equal(posts.some(([, b]) => b.tap_click === true), true);

  // Two-finger move emits scroll_dx / scroll_dy.
  posts.length = 0;
  fire(pad, 'pointerdown', { pointerId: 3, clientX: 100, clientY: 100 });
  fire(pad, 'pointerdown', { pointerId: 4, clientX: 140, clientY: 100 });
  fire(pad, 'pointermove', { pointerId: 3, clientX: 100, clientY: 76 });
  await h.clock.advance(20);
  assert.equal(posts.some(([, b]) => b.scroll_dy > 0), true);
  fire(pad, 'pointerup', { pointerId: 3, clientX: 100, clientY: 76 });
  fire(pad, 'pointerup', { pointerId: 4, clientX: 140, clientY: 100 });
  await settle();

  // Hold >= 320 ms starts drag and pointerup releases it.
  posts.length = 0;
  fire(pad, 'pointerdown', { pointerId: 5, clientX: 80, clientY: 80 });
  await h.clock.advance(330);
  assert.equal(posts.some(([, b]) => b.drag === true), true);
  fire(pad, 'pointerup', { pointerId: 5, clientX: 80, clientY: 80 });
  await settle();
  assert.equal(posts.some(([, b]) => b.drag === false), true);

  // Bring it to the wall button.
  posts.length = 0;
  h.tap(findById(host, 'trackpad-bring-to-wall'));
  await settle();
  assert.equal(posts[0][1].bring_to_wall, true);

  // Windows admin-window block message surfaces in status pill.
  fire(pad, 'pointerdown', { pointerId: 6, clientX: 0, clientY: 0 });
  fire(pad, 'pointermove', { pointerId: 6, clientX: 999, clientY: 0 });
  await h.clock.advance(20);
  assert.equal(findById(host, 'trackpad-status').textContent, 'Windows does not allow it here');
});

test('collapsible keyboard drawer batches dictation/UTF-8 typing, renders >=44px pills, and updates target banner', async () => {
  const { h, host, posts } = mountPanel({
    initialState: { role: 'room', allow_phone_pointer: false, allow_remote_keyboard: true },
  });

  const toggle = findById(host, 'keyboard-drawer-toggle');
  const drawer = findById(host, 'keyboard-drawer');
  assert.equal(drawer.hidden, true);
  assert.equal(toggle.getAttribute('aria-expanded'), 'false');

  h.tap(toggle);
  assert.equal(drawer.hidden, false);
  assert.equal(toggle.getAttribute('aria-expanded'), 'true');

  // Target banner defaults to Active window and updates cleanly.
  const targetSel = findById(host, 'keyboard-target-select');
  const banner = findById(host, 'keyboard-target-banner');
  assert.equal(banner.textContent, 'Typing into: Active window');
  targetSel.value = 'message_board';
  fire(targetSel, 'change');
  assert.equal(banner.textContent, 'Typing into: Message Board');

  // Rapid typing / OS dictation batches calmly and chunks oversized UTF-8.
  const input = findById(host, 'keyboard-dictation-input');
  input.value = 'Hello ';
  fire(input, 'input');
  input.value = 'Hello world';
  fire(input, 'input');
  assert.equal(posts.length, 0);
  await h.clock.advance(80);
  assert.equal(posts.length, 1);
  assert.equal(posts[0][0], '/api/keyboard');
  assert.equal(posts[0][1].text, 'Hello world');
  assert.equal(posts[0][1].target_kind, 'message_board');

  // All 9 ergonomic special key pills exist with >= 44px marker and accessible aria-label.
  for (const k of LumapTrackpad.SPECIAL_KEYS) {
    const pill = findById(host, 'key-pill-' + k.slug);
    assert.ok(pill, 'missing key pill ' + k.slug);
    assert.equal(pill.getAttribute('data-min-px'), '44');
    assert.ok(pill.getAttribute('aria-label').length > 0);
  }
  posts.length = 0;
  h.tap(findById(host, 'key-pill-enter'));
  await settle();
  assert.equal(posts[0][1].special_key, 'enter');

  // UTF-8 byte chunking respects MAX_KEY_BATCH_BYTES.
  const chunks = LumapTrackpad.chunkUtf8('a'.repeat(1200), LumapTrackpad.MAX_KEY_BATCH_BYTES);
  assert.equal(chunks.length, 3);
});

test('explicit Paste & Send Clipboard never polls on load, detects URL cast pill, and handles LAN HTTP fallback', async () => {
  const { h, host, posts, clipboard } = mountPanel({
    reply: async (url, body) => {
      if (url === '/api/clipboard') {
        return {
          ok: true,
          status: 200,
          json: async () => ({
            ok: true,
            banner: 'Typing into: Active window',
            detected_url: LumapTrackpad.extractFirstSafeUrl(body.text),
          }),
        };
      }
      return { ok: true, status: 200, json: async () => ({ ok: true }) };
    },
  });

  // Never polled on mount!
  assert.equal(clipboard.calls, 0);
  h.tap(findById(host, 'keyboard-drawer-toggle'));
  assert.equal(clipboard.calls, 0);

  // Tap Paste & Send Clipboard with a YouTube link.
  clipboard.text = 'Watch https://youtube.com/watch?v=abc123 now';
  h.tap(findById(host, 'clipboard-paste-send'));
  await settle();
  assert.equal(clipboard.calls, 1);
  assert.equal(posts[0][0], '/api/clipboard');
  const castPill = findById(host, 'clipboard-cast-url-pill');
  assert.equal(castPill.hidden, false);
  assert.equal(castPill.textContent, 'Cast this URL to a wall instead?');

  // Tapping the inline pill casts the sanitized URL directly.
  h.tap(castPill);
  await settle();
  assert.equal(posts[1][0], '/api/cast');
  assert.equal(posts[1][1].kind, 'web');
  assert.equal(posts[1][1].payload, 'https://youtube.com/watch?v=abc123');
  assert.ok(posts[1][1].surface);

  // LAN HTTP fallback: when readText() rejects, fallback box appears and sends pasted text on tap.
  clipboard.fail = true;
  h.tap(findById(host, 'clipboard-paste-send'));
  await settle();
  const fallbackBox = findById(host, 'clipboard-fallback-box');
  assert.equal(fallbackBox.hidden, false);
  findById(host, 'clipboard-fallback-input').value = 'Manual pasted text';
  posts.length = 0;
  h.tap(findById(host, 'clipboard-fallback-send'));
  await settle();
  assert.equal(posts[0][0], '/api/clipboard');
  assert.equal(posts[0][1].text, 'Manual pasted text');

  // Unsafe URL schemes never surface the cast pill.
  assert.equal(LumapTrackpad.extractFirstSafeUrl('javascript:alert(1)'), null);
});

test('Guest role can Cover all screens but cannot Uncover or open OS Trackpad/Keyboard', async () => {
  const { h, host, posts } = mountPanel({
    initialState: {
      role: 'guest',
      allow_phone_pointer: true,
      allow_remote_keyboard: true,
      screens: [{ id: 'film', name: 'Film', covered: true }],
    },
  });

  assert.equal(findById(host, 'screens-cover-all').hidden, false);
  assert.equal(findById(host, 'screens-uncover-all').hidden, true);
  assert.equal(findById(host, 'trackpad-pointer-section').hidden, true);
  assert.equal(findById(host, 'keyboard-drawer-toggle').hidden, true);

  h.tap(findById(host, 'screens-cover-all'));
  await settle();
  assert.equal(posts[0][0], '/api/screens/cover');
  assert.equal(posts[0][1].cover, true);
});
