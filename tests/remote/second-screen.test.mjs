import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const POCKET_JS = fs.readFileSync(
  fileURLToPath(new URL('../../crates/lumap-control/assets/remote-pocket.js', import.meta.url)),
  'utf8',
);

class FakeEl {
  constructor(tag) {
    this.tagName = tag.toUpperCase();
    this.className = '';
    this.dataset = {};
    this.attrs = {};
    this.children = [];
    this.listeners = new Map();
    this.hidden = false;
    this.text = '';
    this.href = '';
    this.target = '';
    this.rel = '';
  }

  get textContent() {
    return this.text + this.children.map(c => c.textContent).join('');
  }

  set textContent(v) {
    this.children = [];
    this.text = String(v ?? '');
  }

  setAttribute(k, v) {
    this.attrs[k] = String(v);
  }

  getAttribute(k) {
    return Object.hasOwn(this.attrs, k) ? this.attrs[k] : null;
  }

  addEventListener(type, fn) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    this.listeners.get(type).push(fn);
  }

  appendChild(child) {
    this.children.push(child);
    return child;
  }

  append(...nodes) {
    nodes.forEach(n => this.appendChild(n));
  }

  replaceChildren(...nodes) {
    this.children = [];
    this.text = '';
    this.append(...nodes);
  }
}

function makeStorage(initial = {}) {
  const map = new Map(Object.entries(initial));
  return {
    getItem: k => (map.has(k) ? map.get(k) : null),
    setItem: (k, v) => map.set(k, String(v)),
    removeItem: k => map.delete(k),
    dump: () => Object.fromEntries(map),
  };
}

function loadPocketRuntime(options = {}) {
  const storage = options.storage || makeStorage();
  const toasts = [];
  const copied = [];
  const shared = [];
  const opened = [];
  const document = {
    createElement: tag => new FakeEl(tag),
  };
  const navigator = {
    clipboard: {
      writeText: async text => { copied.push(text); },
    },
  };
  if (options.share !== false) {
    navigator.share = async payload => { shared.push(payload); };
  }
  const sandbox = {
    console,
    document,
    localStorage: storage,
    navigator,
    open: (url, target, rel) => { opened.push({ url, target, rel }); },
    toast: (text, kind) => { toasts.push({ text, kind }); },
    Date,
    setTimeout,
    clearTimeout,
    setInterval,
    clearInterval,
  };
  sandbox.window = sandbox;
  vm.createContext(sandbox);
  vm.runInContext(POCKET_JS, sandbox, { filename: 'remote-pocket.js' });
  return {
    LumapPocket: sandbox.LumapPocket,
    document,
    storage,
    toasts,
    copied,
    shared,
    opened,
  };
}

test('Phone Pocket pulls wall items, persists offline in localStorage, and supports Copy/Share/Archive/Clear', async () => {
  const storage = makeStorage();
  const rt1 = loadPocketRuntime({ storage });
  const requests = [];
  const container = new FakeEl('div');

  const fakeFetch = async (url, init) => {
    requests.push({ url, body: JSON.parse(init.body) });
    return {
      ok: true,
      status: 200,
      json: async () => ({
        ok: true,
        dismissed_pin: true,
        packet: {
          id: 'pin-42',
          title: 'Sourdough recipe',
          body: '500g flour, 375g water',
          url: 'https://bread.example.com/loaf',
          source_wall: 'Kitchen Wall',
          captured_at: 1700000100,
          kind: 'pin',
        },
      }),
    };
  };

  const pulled = await rt1.LumapPocket.pullItem(
    { kind: 'pin', id: 'pin-42', dismiss_pin_after_take: true },
    { fetch: fakeFetch, storage, container, doc: rt1.document },
  );
  assert.equal(pulled.ok, true);
  assert.equal(pulled.dismissed_pin, true);
  assert.deepEqual(requests, [{
    url: '/api/pocket/pull',
    body: { kind: 'pin', id: 'pin-42', dismiss_pin_after_take: true },
  }]);

  // Simulate walking out of home Wi-Fi: reload runtime against same localStorage while fetch fails.
  const rtOffline = loadPocketRuntime({ storage });
  const offlineContainer = new FakeEl('div');
  const loaded = rtOffline.LumapPocket.loadPocket(storage);
  assert.equal(loaded.length, 1);
  assert.equal(loaded[0].title, 'Sourdough recipe');

  const offlineFetch = async () => { throw new TypeError('Failed to fetch'); };
  const failedPull = await rtOffline.LumapPocket.pullItem(
    { kind: 'pin', id: 'pin-99' },
    { fetch: offlineFetch, storage },
  );
  assert.equal(failedPull.ok, false);
  assert.match(rtOffline.toasts[0].text, /Offline/);

  rtOffline.LumapPocket.renderPocket(offlineContainer, loaded, { doc: rtOffline.document, storage });
  assert.equal(offlineContainer.children.length, 2); // 1 card + footer Clear button

  // Copy & Share & Open link
  await rtOffline.LumapPocket.copyItem(loaded[0]);
  assert.equal(rtOffline.copied.length, 1);
  assert.match(rtOffline.copied[0], /500g flour/);

  await rtOffline.LumapPocket.shareItem(loaded[0]);
  assert.equal(rtOffline.shared.length, 1);
  assert.equal(rtOffline.shared[0].url, 'https://bread.example.com/loaf');

  assert.equal(rtOffline.LumapPocket.openItem(loaded[0]), true);
  assert.equal(rtOffline.opened[0].url, 'https://bread.example.com/loaf');

  // Archive & Clear
  const archived = rtOffline.LumapPocket.archiveItem('pin-42', storage);
  assert.equal(archived[0].archived, true);
  const cleared = rtOffline.LumapPocket.clearPocket(true, storage);
  assert.equal(cleared.length, 0);
});

test('URL sanitizer blocks javascript:/data: schemes and DOM rendering uses textContent safely', () => {
  const rt = loadPocketRuntime();
  assert.equal(rt.LumapPocket.sanitizeUrl('https://example.com/a?b=1'), 'https://example.com/a?b=1');
  assert.equal(rt.LumapPocket.sanitizeUrl('http://192.168.1.10:8080/wall'), 'http://192.168.1.10:8080/wall');
  for (const bad of [
    'javascript:alert(1)',
    '  JAVASCRIPT:alert(document.cookie)',
    'data:text/html,<script>alert(1)</script>',
    'vbscript:msgbox(1)',
    'file:///etc/passwd',
    'https://evil.com/\nbad',
  ]) {
    assert.equal(rt.LumapPocket.sanitizeUrl(bad), null, `must block ${bad}`);
  }

  const items = rt.LumapPocket.addPacket({
    id: 'xss-1',
    title: '<img src=x onerror=alert(1)>',
    body: '<script>steal()</script>',
    url: 'javascript:alert(1)',
    source_wall: 'Wall 1',
    kind: 'cast_link',
  });
  assert.equal(items[0].url, null);
  assert.equal(rt.LumapPocket.openItem(items[0]), false);
  assert.equal(rt.opened.length, 0);

  const container = new FakeEl('div');
  rt.LumapPocket.renderPocket(container, items, { doc: rt.document });
  const card = container.children[0];
  const links = card.children[2].children.filter(el => el.tagName === 'A');
  assert.equal(links.length, 0, 'blocked URL must never render an Open link anchor');
  assert.equal(card.children[0].children[0].text, '<img src=x onerror=alert(1)>');
});

test('Private Second Screen isolates owner inbox from guests and isolates secret hands by seat', () => {
  const rt = loadPocketRuntime();
  const inboxEl = new FakeEl('div');
  const inboxData = {
    keep_personal: true,
    notes: [{ id: 'n1', title: 'Doctor reminder', body: 'Call clinic at 4 PM' }],
  };

  // Full and Room roles see owner private inbox.
  rt.LumapPocket.renderPrivateInbox(inboxEl, inboxData, 'full', { doc: rt.document });
  assert.equal(inboxEl.hidden, false);
  assert.equal(inboxEl.children.length, 1);
  assert.match(inboxEl.textContent, /Call clinic/);

  rt.LumapPocket.renderPrivateInbox(inboxEl, inboxData, 'room', { doc: rt.document });
  assert.equal(inboxEl.hidden, false);
  assert.equal(inboxEl.children.length, 1);

  // Guest, Game, and Show NEVER see owner notifications.
  for (const blockedRole of ['guest', 'game', 'show']) {
    rt.LumapPocket.renderPrivateInbox(inboxEl, inboxData, blockedRole, { doc: rt.document });
    assert.equal(inboxEl.hidden, true, `${blockedRole} must hide owner inbox`);
    assert.equal(inboxEl.children.length, 0, `${blockedRole} must clear owner inbox DOM`);
  }

  // Player private hand renders ONLY for matching seat and playing role.
  const handEl = new FakeEl('div');
  const seat1Hand = {
    seat: 1,
    game: 'Spyfall',
    prompt: 'You are the Spy',
    hidden_role: 'Spy',
    cards: [{ id: 'c1', label: 'Bluff', selected: false }],
  };
  rt.LumapPocket.renderPlayerPrivateHand(handEl, seat1Hand, 1, 'game', { doc: rt.document });
  assert.equal(handEl.hidden, false);
  assert.match(handEl.textContent, /You are the Spy/);

  // Wrong-seat player (seat 2) NEVER renders seat 1's secret hand.
  rt.LumapPocket.renderPlayerPrivateHand(handEl, seat1Hand, 2, 'game', { doc: rt.document });
  assert.equal(handEl.hidden, true);
  assert.equal(handEl.children.length, 0);

  // Non-playing Room/Show role NEVER renders player secret hand.
  rt.LumapPocket.renderPlayerPrivateHand(handEl, seat1Hand, 1, 'room', { doc: rt.document });
  assert.equal(handEl.hidden, true);
  assert.equal(handEl.children.length, 0);
});
