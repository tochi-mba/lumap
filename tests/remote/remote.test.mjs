import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';

const HTML_PATH = path.resolve(
  path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1')),
  '../../crates/lumap-control/assets/remote.html',
);

class FakeElement {
  constructor(tag) {
    this.tagName = tag.toUpperCase();
    this.id = '';
    this._className = '';
    this.dataset = {};
    this.style = {};
    this.attrs = {};
    this.children = [];
    this.parentNode = null;
    this.listeners = new Map();
    this._textContent = '';
    this.value = '';
    this.hidden = false;
    this.src = '';
    this.classList = {
      add: (...c) => this._classList().addAll(c),
      remove: (...c) => this._classList().removeAll(c),
      toggle: (c, force) => this._classList().toggle(c, force),
      contains: (c) => this._className.split(/\s+/).filter(Boolean).includes(c),
    };
  }

  _classList() {
    const tokens = new Set(this._className.split(/\s+/).filter(Boolean));
    return {
      addAll: (cs) => {
        cs.forEach((c) => tokens.add(c));
        this._className = Array.from(tokens).join(' ');
      },
      removeAll: (cs) => {
        cs.forEach((c) => tokens.delete(c));
        this._className = Array.from(tokens).join(' ');
      },
      toggle: (c, force) => {
        const next = force === undefined ? !tokens.has(c) : !!force;
        if (next) tokens.add(c);
        else tokens.delete(c);
        this._className = Array.from(tokens).join(' ');
        return next;
      },
    };
  }

  get className() {
    return this._className;
  }

  set className(val) {
    this._className = String(val || '');
  }

  get textContent() {
    if (this.children.length === 0) return this._textContent;
    return this._textContent + this.children.map((c) => c.textContent).join('');
  }

  set textContent(val) {
    this._textContent = String(val ?? '');
    this.children = [];
  }

  appendChild(child) {
    if (child.parentNode) child.remove();
    child.parentNode = this;
    this.children.push(child);
    return child;
  }

  append(...nodes) {
    for (const n of nodes) this.appendChild(n);
  }

  insertBefore(child, ref) {
    if (child.parentNode) child.remove();
    child.parentNode = this;
    const idx = ref ? this.children.indexOf(ref) : -1;
    if (idx === -1) this.children.push(child);
    else this.children.splice(idx, 0, child);
    return child;
  }

  remove() {
    if (!this.parentNode) return;
    const idx = this.parentNode.children.indexOf(this);
    if (idx >= 0) this.parentNode.children.splice(idx, 1);
    this.parentNode = null;
  }

  replaceChildren(...nodes) {
    this.children.forEach((c) => { c.parentNode = null; });
    this.children = [];
    this.append(...nodes);
  }

  setAttribute(name, val) {
    this.attrs[name] = String(val);
    if (name === 'id') this.id = String(val);
    if (name.startsWith('data-')) {
      const camel = name
        .slice(5)
        .replace(/-([a-z])/g, (_, ch) => ch.toUpperCase());
      this.dataset[camel] = String(val);
    }
  }

  removeAttribute(name) {
    delete this.attrs[name];
  }

  addEventListener(type, fn) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    this.listeners.get(type).push(fn);
  }

  dispatchEvent(type, extra = {}) {
    const event = {
      type,
      target: this,
      currentTarget: this,
      preventDefault() {},
      ...extra,
    };
    for (const fn of this.listeners.get(type) || []) {
      fn(event);
    }
  }

  click() {
    this.dispatchEvent('click');
  }

  getBoundingClientRect() {
    return { left: 100, top: 200, width: 320, height: 180 };
  }
}

function buildFakeDom(html) {
  const root = new FakeElement('body');
  const ids = new Map();
  const bySelector = (selector) => {
    const all = [];
    const walk = (node) => {
      all.push(node);
      for (const c of node.children) walk(c);
    };
    walk(root);
    if (selector.startsWith('#') && selector.endsWith(' button')) {
      const parent = ids.get(selector.slice(1, -7));
      return parent ? parent.children.filter((c) => c.tagName === 'BUTTON') : [];
    }
    if (selector === '.tab') return all.filter((n) => n.classList.contains('tab'));
    if (selector === '.tab-panel') return all.filter((n) => n.classList.contains('tab-panel'));
    return [];
  };

  const make = (tag, id, attrs = {}) => {
    const el = new FakeElement(tag);
    if (id) {
      el.id = id;
      ids.set(id, el);
    }
    for (const [k, v] of Object.entries(attrs)) {
      if (k === 'class') el.className = v;
      else if (k === 'hidden') el.hidden = !!v;
      else if (k === 'value') el.value = String(v);
      else el.setAttribute(k, v);
    }
    root.appendChild(el);
    return el;
  };

  make('small', 'status');
  make('button', 'record');
  const tabs = [
    ['show', 'true'],
    ['room', 'false'],
    ['companion', 'false'],
    ['game', 'false'],
  ];
  for (const [name, sel] of tabs) {
    make('button', null, { class: name === 'show' ? 'tab active' : 'tab', 'data-tab': name, 'aria-selected': sel });
  }
  make('span', 'game-dot', { hidden: true });
  make('section', 'tab-show', { class: 'tab-panel' });
  make('section', 'tab-room', { class: 'tab-panel', hidden: true });
  make('section', 'tab-companion', { class: 'tab-panel', hidden: true });
  make('section', 'tab-game', { class: 'tab-panel', hidden: true });
  make('input', 'master', { type: 'range', value: '1' });
  make('span', 'master-pct');
  make('span', 'cue-count');
  make('div', 'cues');
  make('div', 'cues-empty');
  make('div', 'outputs');
  make('div', 'outputs-empty');
  make('div', 'surfaces');
  make('div', 'surfaces-empty');
  make('button', 'ambient', { hidden: true });
  make('button', 'ambient-hold', { hidden: true });
  make('button', 'ambient-enabled', { hidden: true });
  make('span', 'ambient-state');
  make('div', 'ambient-level-row', { hidden: true });
  make('input', 'ambient-level', { type: 'range', value: '1' });
  make('span', 'ambient-level-pct');
  make('button', 'ambient-sound', { hidden: true });
  make('div', 'ambient-sound-level-row', { hidden: true });
  make('input', 'ambient-sound-level', { type: 'range', value: '0.8' });
  make('span', 'ambient-sound-level-pct');
  make('div', 'ambient-empty');
  const lampModes = make('div', 'lamp-modes');
  for (const [wire, lbl] of [
    ['follow_show', 'Follow show'],
    ['ambient', 'Ambient lamp'],
    ['manual', 'Manual lamp'],
    ['off', 'Lamp off'],
  ]) {
    const b = new FakeElement('button');
    b.setAttribute('data-mode-wire', wire);
    b.setAttribute('data-mode-label', lbl);
    lampModes.appendChild(b);
  }
  make('input', 'lamp-brightness', { type: 'range', value: '1' });
  make('span', 'lamp-brightness-pct');
  const lampSwatches = make('div', 'lamp-swatches');
  for (const rgb of ['255,188,110', '215,255,63', '205,232,255', '255,119,77', '96,178,255']) {
    const b = new FakeElement('button');
    b.setAttribute('data-rgb', rgb);
    lampSwatches.appendChild(b);
  }
  make('input', 'notify-topic', { value: 'alert' });
  make('input', 'notify-title', { value: '' });
  make('input', 'notify-body', { value: '' });
  make('button', 'notify-send');
  make('button', 'companion-enable');
  make('button', 'companion-view-toggle');
  make('span', 'companion-placement');
  const moods = make('div', 'companion-moods');
  for (const mood of ['neutral', 'happy', 'thinking', 'listening', 'speaking', 'alert', 'sleepy']) {
    const b = new FakeElement('button');
    b.setAttribute('data-mood', mood);
    moods.appendChild(b);
  }
  make('input', 'companion-say-text', { value: '' });
  make('button', 'companion-say-send');
  make('input', 'companion-card-title', { value: '' });
  make('input', 'companion-card-body', { value: '' });
  make('button', 'companion-card-send');
  make('button', 'companion-card-clear');
  make('div', 'companion-pad');
  make('div', 'companion-pad-zones');
  make('div', 'companion-target-dot', { hidden: true });
  make('div', 'companion-pos-dot', { hidden: true });
  make('img', 'companion-view-img', { hidden: true });
  make('div', 'game-hud');
  make('input', 'game-pad', { type: 'range', value: '0.5' });
  make('button', 'game-left');
  make('button', 'game-right');
  make('button', 'game-launch');
  make('button', 'game-restart');
  make('button', 'go');
  make('button', 'stop-fade');
  make('button', 'blackout');

  return {
    ids,
    document: {
      getElementById: (id) => ids.get(id) || null,
      querySelectorAll: (sel) => bySelector(sel),
      createElement: (tag) => new FakeElement(tag),
    },
  };
}

function loadRemote(initialState) {
  const html = fs.readFileSync(HTML_PATH, 'utf8');
  const scriptMatch = html.match(/<script>([\s\S]*)<\/script>/);
  assert.ok(scriptMatch, 'remote.html should contain an inline <script>');

  const dom = buildFakeDom(html);
  const requests = [];
  let serverState = structuredClone(initialState);
  let nextTimerId = 1;
  const intervals = new Map();
  const timeouts = [];

  const sandbox = {
    document: dom.document,
    fetch: async (url, init = {}) => {
      const method = init.method || 'GET';
      const body = init.body ? JSON.parse(init.body) : null;
      requests.push({ url, method, body });
      if (url === '/api/state') {
        return { json: async () => structuredClone(serverState) };
      }
      return { json: async () => ({ ok: true }) };
    },
    confirm: () => true,
    setTimeout: (fn) => {
      timeouts.push(fn);
      return timeouts.length;
    },
    setInterval: (fn, ms) => {
      const id = nextTimerId++;
      intervals.set(id, { fn, ms });
      return id;
    },
    clearInterval: (id) => {
      intervals.delete(id);
    },
    Date,
    Math,
    Number,
    Array,
    Set,
    Map,
    Object,
    String,
    JSON,
    parseFloat,
    parseInt,
  };

  vm.runInNewContext(scriptMatch[1], sandbox);
  return {
    html,
    dom,
    requests,
    intervals,
    timeouts,
    setState(next) {
      serverState = structuredClone(next);
    },
    async flushMicrotasks() {
      for (let i = 0; i < 6; i++) await Promise.resolve();
    },
    async flushPoll() {
      const pending = timeouts.splice(0, timeouts.length);
      for (const fn of pending) fn();
      for (let i = 0; i < 6; i++) await Promise.resolve();
    },
  };
}

test('remote.html uses REX dark tokens, keeps title, and contains zero innerHTML', () => {
  const html = fs.readFileSync(HTML_PATH, 'utf8');
  assert.ok(html.includes('<title>lumap remote</title>'));
  assert.ok(!html.includes('innerHTML'));
  for (const token of ['#080a09', '#111512', '#181e19', '#d7ff3f', '#ff774d']) {
    assert.ok(html.includes(token), `missing REX token ${token}`);
  }
});

test('cue rows reconcile in-place without dropping DOM identity across 500ms polls', async () => {
  const harness = loadRemote({
    name: 'Studio Show',
    params: {
      '/show/master': 0.85,
      '/show/blackout': false,
      '/output/left/brightness': 0.9,
      '/output/left/enabled': true,
      '/surface/wall/opacity': 0.75,
      '/surface/wall/visible': true,
    },
    cues: [
      { id: 'c1', name: 'Opening', fade: 2 },
      { id: 'c2', name: 'Chorus', fade: 1.5 },
    ],
    current: 0,
  });

  await harness.flushMicrotasks();
  const cuesEl = harness.dom.document.getElementById('cues');
  assert.equal(cuesEl.children.length, 2);
  const firstRowRef = cuesEl.children[0];
  const firstGoBtnRef = firstRowRef.children[1];
  assert.ok(firstRowRef.classList.contains('current'));

  harness.setState({
    name: 'Studio Show',
    params: {
      '/show/master': 0.85,
      '/show/blackout': false,
      '/surface/wall/opacity': 0.75,
      '/surface/wall/visible': true,
    },
    cues: [
      { id: 'c1', name: 'Opening Updated', fade: 2 },
      { id: 'c2', name: 'Chorus', fade: 1.5 },
    ],
    current: 1,
  });

  await harness.flushPoll();
  assert.equal(cuesEl.children[0], firstRowRef, 'cue row node should be preserved across poll');
  assert.equal(cuesEl.children[0].children[1], firstGoBtnRef, 'GO button identity preserved');
  assert.ok(!cuesEl.children[0].classList.contains('current'));
  assert.ok(cuesEl.children[1].classList.contains('current'));
  // Deleted output row should be pruned cleanly
  assert.equal(harness.dom.document.getElementById('outputs').children.length, 0);
  // Remaining surface toggle & opacity should work
  const surfaceRow = harness.dom.document.getElementById('surfaces').children[0];
  surfaceRow.children[0].click();
  const lastPost = harness.requests.at(-1);
  assert.equal(lastPost.url, '/api/param');
  assert.deepEqual(lastPost.body, { address: '/surface/wall/visible', value: false });
});

test('transport, room ambient/lamp/notify, companion, and continuous gamepad steer post expected payloads', async () => {
  const harness = loadRemote({
    name: 'Live Rig',
    params: {
      '/show/blackout': false,
      '/lightbar/mode': 'Follow show',
      '/lightbar/brightness': 0.6,
    },
    cues: [],
    current: null,
    ambient: {
      showing: false,
      held: false,
      enabled: true,
      level: 0.7,
      next_in: 12,
      has_sound: true,
      sound: true,
      sound_level: 0.5,
    },
    companion: {
      enabled: true,
      mood: 'happy',
      position: [0.2, 0.3],
      target: [0.5, 0.5],
      dead_zones: [{ id: 'dz1', label: 'Window', rect: [0.1, 0.1, 0.2, 0.2], reason: 'window' }],
    },
    game: {
      active: true,
      builtin: true,
      score: 420,
      lives: 3,
      wave: 2,
      waiting_launch: false,
      game_over: false,
    },
  });

  await harness.flushMicrotasks();
  harness.requests.length = 0;

  // Sticky Stop fade
  harness.dom.document.getElementById('stop-fade').click();
  assert.deepEqual(harness.requests.at(-1), { url: '/api/cue/stop', method: 'POST', body: {} });

  // Ambient Hold toggle + sound-level pct readout + Notify
  assert.equal(harness.dom.document.getElementById('ambient-sound-level-pct').textContent, '50%');
  const ambSndSlider = harness.dom.document.getElementById('ambient-sound-level');
  ambSndSlider.value = '0.25';
  ambSndSlider.dispatchEvent('input');
  assert.equal(harness.dom.document.getElementById('ambient-sound-level-pct').textContent, '25%');
  ambSndSlider.dispatchEvent('change');
  harness.dom.document.getElementById('ambient-hold').click();
  assert.deepEqual(harness.requests.at(-1).body, { address: '/ambient/hold', value: true });

  harness.dom.document.getElementById('notify-title').value = 'Doorbell';
  harness.dom.document.getElementById('notify-body').value = 'Delivery outside';
  harness.dom.document.getElementById('notify-send').click();
  assert.deepEqual(harness.requests.at(-1), {
    url: '/api/notify',
    method: 'POST',
    body: { topic: 'alert', title: 'Doorbell', body: 'Delivery outside' },
  });

  // Companion mood + wall tap-to-move (clientX=260 on [100, width=320] => x=0.5, clientY=290 on [200, h=180] => y=0.5)
  const moodBtn = harness.dom.document.querySelectorAll('#companion-moods button')[2];
  moodBtn.click();
  assert.deepEqual(harness.requests.at(-1), {
    url: '/api/companion/mood',
    method: 'POST',
    body: { mood: 'thinking' },
  });
  harness.dom.document
    .getElementById('companion-pad')
    .dispatchEvent('pointerdown', { clientX: 260, clientY: 290 });
  assert.deepEqual(harness.requests.at(-1), {
    url: '/api/companion/move',
    method: 'POST',
    body: { x: 0.5, y: 0.5 },
  });

  // Gamepad continuous steer on pointerdown + zero steer on pointerup
  const leftBtn = harness.dom.document.getElementById('game-left');
  leftBtn.dispatchEvent('pointerdown');
  assert.deepEqual(harness.requests.at(-1), {
    url: '/api/game/input',
    method: 'POST',
    body: { steer: -1 },
  });
  assert.equal(harness.intervals.size, 1);
  const [interval] = harness.intervals.values();
  interval.fn();
  assert.deepEqual(harness.requests.at(-1), {
    url: '/api/game/input',
    method: 'POST',
    body: { steer: -1 },
  });
  leftBtn.dispatchEvent('pointerup');
  assert.equal(harness.intervals.size, 0);
  assert.deepEqual(harness.requests.at(-1), {
    url: '/api/game/input',
    method: 'POST',
    body: { steer: 0 },
  });
});
