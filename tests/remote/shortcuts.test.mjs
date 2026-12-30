import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import { load, settle } from './harness.mjs';

const require = createRequire(import.meta.url);
const LumapShortcuts = require('../../crates/lumap-control/assets/remote-shortcuts.js');
const WALL_JS = fs.readFileSync(
  fileURLToPath(new URL('../../crates/lumap-control/assets/remote-wall.js', import.meta.url)),
  'utf8',
);

function walk(el, pred, out = []) {
  if (pred(el)) out.push(el);
  (el.children || []).forEach(c => walk(c, pred, out));
  return out;
}

function clickEl(el) {
  (el.listeners.get('click') || []).forEach(fn => fn({ type: 'click', target: el, preventDefault() {} }));
}

test('URL builders and Web NFC detection distinguish HTTPS NDEFReader from HTTP fallback', async () => {
  assert.equal(
    LumapShortcuts.buildWebhookUrl('http://192.168.1.20:3000/', 'bedtime'),
    'http://192.168.1.20:3000/api/shortcut/bedtime',
  );
  assert.equal(
    LumapShortcuts.buildNfcUrl('https://192.168.1.20:3001', 'bedtime', 'sec 1'),
    'https://192.168.1.20:3001/go/bedtime?k=sec%201',
  );
  assert.equal(
    LumapShortcuts.buildPinUrl('https://192.168.1.20:3001', 'bedtime', 'sec1'),
    'https://192.168.1.20:3001/api/shortcut/bedtime/pin?k=sec1',
  );

  // HTTP is not secure -> NDEFReader disabled
  assert.equal(LumapShortcuts.supportsWebNfc({ isSecureContext: false, NDEFReader: function () {} }), false);

  // HTTPS with NDEFReader supported -> writes NDEF URL record
  const written = [];
  class FakeNDEFReader {
    async write(msg) { written.push(msg); }
  }
  assert.equal(LumapShortcuts.supportsWebNfc({ isSecureContext: true, NDEFReader: FakeNDEFReader }), true);
  const res = await LumapShortcuts.writeNfcTag('https://192.168.1.20:3001/go/bedtime?k=abc', {
    window: { isSecureContext: true, NDEFReader: FakeNDEFReader },
  });
  assert.equal(res.ok, true);
  assert.deepEqual(written[0], {
    records: [{ recordType: 'url', data: 'https://192.168.1.20:3001/go/bedtime?k=abc' }],
  });
});

test('mountShortcutsPanel creates shortcuts, auto-shows Write NFC Tag on HTTPS, copies URLs, and revokes/regenerates keys', async () => {
  const h = load();
  const doc = h.document;
  const host = doc.createElement('div');
  const calls = [];
  const copied = [];
  const written = [];

  class FakeNDEFReader {
    async write(msg) { written.push(msg); }
  }

  let shortcuts = [
    {
      id: 'welcome-home',
      label: 'Welcome Home',
      target_label: 'Toggle Focus mode',
      enabled: true,
      secret_token: 'tok-123',
      rate_limit_ms: 1500,
    },
  ];

  const panel = LumapShortcuts.mountShortcutsPanel(host, {
    doc,
    window: { isSecureContext: true, NDEFReader: FakeNDEFReader },
    getOrigin: () => 'https://192.168.1.20:3001',
    getState: () => ({ ambient: { custom_atmospheres: [['work-mode', 'Work mode']] }, cues: [] }),
    getShortcuts: () => shortcuts,
    onCopy: text => copied.push(text),
    fetchImpl: async (url, init) => {
      const method = init?.method || 'GET';
      const body = init?.body ? JSON.parse(init.body) : null;
      calls.push([method, url, body]);
      if (method === 'GET' && url === '/api/shortcuts') {
        return { ok: true, status: 200, async json() { return shortcuts; } };
      }
      if (url === '/api/shortcuts/revoke') {
        shortcuts = shortcuts.map(s => (s.id === body.id ? { ...s, enabled: false } : s));
      }
      if (url === '/api/shortcuts/regenerate') {
        shortcuts = shortcuts.map(s => (s.id === body.id ? { ...s, enabled: true, secret_token: 'tok-999' } : s));
      }
      return { ok: true, status: 200, async json() { return { ok: true }; } };
    },
  });

  assert.equal(panel.supportsWebNfc(), true);

  // Copy Webhook, Copy NFC, Write NFC Tag, Pin to Home Screen link all present
  const copyHook = walk(host, el => el.tagName === 'BUTTON' && el.textContent === 'Copy the link for an iPhone shortcut')[0];
  const copyNfc = walk(host, el => el.tagName === 'BUTTON' && el.textContent === 'Copy the link for a tag')[0];
  const writeNfc = walk(host, el => el.tagName === 'BUTTON' && el.textContent === 'Write it to a tag')[0];
  const pinLink = walk(host, el => el.tagName === 'A' && el.textContent === 'Put it on the home screen')[0];

  assert.ok(copyHook && copyNfc && writeNfc && pinLink);
  assert.equal(pinLink.attrs.href, 'https://192.168.1.20:3001/api/shortcut/welcome-home/pin?k=tok-123');

  clickEl(copyHook);
  clickEl(copyNfc);
  clickEl(writeNfc);
  await new Promise(r => setTimeout(r, 10));
  assert.equal(copied[0], 'https://192.168.1.20:3001/api/shortcut/welcome-home?k=tok-123');
  assert.equal(copied[1], 'https://192.168.1.20:3001/go/welcome-home?k=tok-123');
  assert.equal(written[0].records[0].data, 'https://192.168.1.20:3001/go/welcome-home?k=tok-123');

  // Revoke disables copy/write buttons on re-render
  const revokeBtn = walk(host, el => el.tagName === 'BUTTON' && el.textContent === 'End this link')[0];
  clickEl(revokeBtn);
  await new Promise(r => setTimeout(r, 15));
  const revokedCopy = walk(host, el => el.tagName === 'BUTTON' && el.textContent === 'Copy the link for a tag')[0];
  assert.equal(revokedCopy.disabled, true);

  // Regenerate re-enables and rotates token
  const regenBtn = walk(host, el => el.tagName === 'BUTTON' && el.textContent === 'Make a new link')[0];
  clickEl(regenBtn);
  await new Promise(r => setTimeout(r, 15));
  const freshPreview = walk(host, el => el.classList.contains('shortcut-url-preview'))[0];
  assert.match(freshPreview.textContent, /k=tok-999/);
});

test('a shortcut pressed through remote-wall.js is aborted when the page is hidden', async () => {
  const h = load({
    panels: ['remote-shortcuts.js'],
    replies: { '/api/shortcuts': { hangs: true } },
  });
  h.page(WALL_JS);
  h.page('bindWallInventory(); render();');
  await settle();

  const createBtn = h.$('shortcut-create-btn');
  h.tap(createBtn);
  await settle();

  const post = h.requests.find(r => r.method === 'POST' && r.url === '/api/shortcuts');
  assert.ok(post, 'shortcut POST was started');
  assert.equal(post.dropped, false);

  h.document.hidden = true;
  h.emitDocument('visibilitychange');
  await settle();

  assert.equal(post.dropped, true, 'request must be aborted when the page is hidden');
  // The page queues toasts while hidden and shows them when it comes back into sight.
  h.document.hidden = false;
  h.emitDocument('visibilitychange');
  await settle();
  assert.ok(
    h.toasts().some(t => t.includes('This page went out of sight before lumap answered. Look at the wall.')),
    `unexpected toasts: ${JSON.stringify(h.toasts())}`,
  );
});

test('a shortcut pressed through remote-wall.js is not sent while waiting for lumap', async () => {
  const h = load({ panels: ['remote-shortcuts.js'] });
  h.page(WALL_JS);
  h.page('bindWallInventory(); render();');
  await settle();

  h.page("offline('Reconnecting...')");
  const before = h.requests.length;
  h.tap(h.$('shortcut-create-btn'));
  await settle();

  assert.equal(h.requests.length, before, 'nothing should be sent while offline');
  assert.ok(
    h.toasts().some(t => t.includes('Not sent: waiting for lumap')),
    `unexpected toasts: ${JSON.stringify(h.toasts())}`,
  );
});
