// The phone remote's page, driven without a browser: what the tests beside this file stand on.
//
// remote.html is parsed into a small fake DOM, then the scripts of PAGE_SCRIPTS (the page's own;
// the panels it mounts have tests of their own) run in it in the order the page loads them. A fake clock, a fake event stream and a fake fetch stand in
// for time and for lumap, so every test is exact and none waits.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const asset = name => fs.readFileSync(
  fileURLToPath(new URL(`../../crates/lumap-control/assets/${name}`, import.meta.url)),
  'utf8',
);
export const HTML = asset('remote.html');
export const CSS = asset('remote.css');
// `load({ panels: ['remote-pocket.js'] })` runs those panels too.
export const PAGE_SCRIPTS = [
  'remote.js', 'remote-live.js', 'remote-link.js', 'remote-invite.js', 'remote-show.js', 'remote-companion.js',
  'remote-play.js', 'remote-window.js', 'remote-photo.js', 'remote-home.js',
  'remote-ask.js',
];
export const JS = asset('remote.js');
export const COMPANION_JS = asset('remote-companion.js');
export const ASK_JS = asset('remote-ask.js');
export const TABS = ['show', 'room', 'companion', 'game', 'ask'];

// Every style pack lumap-core has, `{name, label}` in its order, read from the Rust source so
// a pack added there is one these tests expect on the page.
const PACK_SOURCE = fs.readFileSync(
  fileURLToPath(new URL('../../crates/lumap-core/src/style_pack.rs', import.meta.url)),
  'utf8',
);
const between = (from, to) => PACK_SOURCE.slice(PACK_SOURCE.indexOf(from), PACK_SOURCE.indexOf(to));
const arms = text => new Map([...text.matchAll(/Self::(\w+) => "([^"]+)"/g)].map(m => [m[1], m[2]]));
const PACK_NAMES = arms(between('pub const fn name(self)', 'pub const fn label(self)'));
const PACK_LABELS = arms(between('pub const fn label(self)', 'pub fn parse('));
export const STYLE_PACKS = [...between('pub const ALL', 'pub const fn name(self)').matchAll(/Self::(\w+),/g)]
  .map(([, variant]) => ({ name: PACK_NAMES.get(variant), label: PACK_LABELS.get(variant) }));

// ---- a DOM just big enough for the page ----------------------------------------------

const camel = name => name.replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());

class El {
  constructor(tag) {
    this.tagName = tag.toUpperCase();
    this.id = '';
    this.className = '';
    this.attrs = {};
    this.dataset = {};
    this.style = {};
    this.children = [];
    this.parentNode = null;
    this.listeners = new Map();
    this.text = '';
    this.value = '';
    this.hidden = false;
    this.disabled = false;
    this.src = '';
  }

  get isConnected() {
    if (this.tagName === 'BODY') return true;
    for (let node = this.parentNode; node; node = node.parentNode) {
      if (node.tagName === 'BODY') return true;
    }
    return false;
  }

  get classList() {
    const read = () => this.className.split(/\s+/).filter(Boolean);
    const write = names => { this.className = names.join(' '); };
    return {
      contains: name => read().includes(name),
      add: (...names) => write([...new Set([...read(), ...names])]),
      remove: (...names) => write(read().filter(name => !names.includes(name))),
      toggle: (name, force) => {
        const has = read().includes(name);
        const want = force === undefined ? !has : Boolean(force);
        if (want && !has) write([...read(), name]);
        if (!want && has) write(read().filter(other => other !== name));
        return want;
      },
    };
  }

  get textContent() {
    return this.text + this.children.map(child => child.textContent).join('');
  }

  set textContent(value) {
    this.replaceChildren();
    this.text = String(value ?? '');
  }

  appendChild(child) {
    return this.insertBefore(child, null);
  }

  append(...nodes) {
    nodes.forEach(node => this.appendChild(node));
  }

  insertBefore(child, before) {
    child.remove();
    child.parentNode = this;
    const at = before ? this.children.indexOf(before) : -1;
    if (at < 0) this.children.push(child);
    else this.children.splice(at, 0, child);
    return child;
  }

  remove() {
    if (!this.parentNode) return;
    const siblings = this.parentNode.children;
    siblings.splice(siblings.indexOf(this), 1);
    this.parentNode = null;
    El.dropFocus();
  }

  replaceChildren(...nodes) {
    this.children.forEach(child => { child.parentNode = null; });
    this.children = [];
    this.append(...nodes);
    El.dropFocus();
  }

  // An element taken off the page (or moved on it) loses the focus it had, as in a browser.
  static dropFocus() {
    const page = El.page;
    if (page && page.activeElement !== page.body && !page.activeElement.isConnected) page.activeElement = page.body;
  }

  setAttribute(name, value) {
    const text = String(value);
    this.attrs[name] = text;
    if (name === 'id') this.id = text;
    else if (name === 'class') this.className = text;
    else if (name === 'value') this.value = text;
    else if (name === 'hidden') this.hidden = true;
    else if (name === 'disabled') this.disabled = true;
    else if (name.startsWith('data-')) this.dataset[camel(name.slice(5))] = text;
  }

  getAttribute(name) {
    return Object.hasOwn(this.attrs, name) ? this.attrs[name] : null;
  }

  removeAttribute(name) {
    delete this.attrs[name];
    if (name === 'src') this.src = '';
  }

  contains(other) {
    for (let node = other; node; node = node.parentNode) if (node === this) return true;
    return false;
  }

  // As the browser does it: leaving one element, then arriving at the next.
  focus() {
    const page = El.page;
    if (!page || !this.isConnected || this.disabled || page.activeElement === this) return;
    page.activeElement.blur();
    page.activeElement = this;
    fire(this, 'focus');
  }

  blur() {
    if (!El.page || El.page.activeElement !== this || this.tagName === 'BODY') return;
    El.page.activeElement = El.page.body;
    fire(this, 'blur');
  }

  // `a, b`, each a tag, `[attribute]`, `.class` or `#id`.
  querySelectorAll(list) {
    const parts = list.split(',').map(part => matcher(part.trim()));
    return descendants(this).filter(el => parts.some(match => match(el)));
  }

  querySelector(list) {
    return this.querySelectorAll(list)[0] || null;
  }

  closest(list) {
    const parts = list.split(',').map(part => matcher(part.trim()));
    for (let node = this; node && node.tagName !== '#DOCUMENT'; node = node.parentNode) {
      if (parts.some(match => match(node))) return node;
    }
    return null;
  }

  addEventListener(type, listener) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    this.listeners.get(type).push(listener);
  }

  getBoundingClientRect() {
    return { left: 100, top: 200, width: 320, height: 180 };
  }
}

const VOID = new Set(['meta', 'link', 'input', 'img', 'br', 'hr']);

// Reads remote.html: tags, double-quoted or bare attributes, text. Anything else in the file
// stops the test here instead of giving a page with pieces missing.
export function parse(html) {
  const root = new El('#document');
  const open = [root];
  const token = /<!--[\s\S]*?-->|<!doctype[^>]*>|<\/([a-z0-9]+)\s*>|<([a-z0-9]+)((?:\s+[a-z-]+(?:="[^"]*")?)*)\s*\/?>|([^<]+)/gi;
  let at = 0;
  for (let found = token.exec(html); found !== null; found = token.exec(html)) {
    assert.equal(found.index, at, `remote.html: markup this test cannot read at offset ${at}`);
    at = token.lastIndex;
    const parent = open[open.length - 1];
    const [, closing, opening, attributes, text] = found;
    if (closing) {
      assert.equal(parent.tagName, closing.toUpperCase(), `remote.html: </${closing}> closes nothing`);
      open.pop();
    } else if (opening) {
      const el = new El(opening);
      for (const [, name, value] of attributes.matchAll(/([a-z-]+)(?:="([^"]*)")?/gi)) {
        el.setAttribute(name, value ?? '');
      }
      parent.appendChild(el);
      if (!VOID.has(opening.toLowerCase())) open.push(el);
    } else if (text && text.trim()) {
      parent.text += text.trim().replace(/\s+/g, ' ');
    }
  }
  assert.equal(at, html.length, 'remote.html: the markup ends early');
  assert.equal(open.length, 1, 'remote.html: a tag is left open');
  return root;
}

export function descendants(node, out = []) {
  node.children.forEach(child => {
    out.push(child);
    descendants(child, out);
  });
  return out;
}

function matcher(part) {
  if (part.startsWith('#')) return el => el.id === part.slice(1);
  if (part.startsWith('.')) return el => el.classList.contains(part.slice(1));
  const attribute = /^\[([a-z-]+)\]$/.exec(part);
  if (attribute && attribute[1] === 'hidden') return el => el.hidden; // as the page has it now
  if (attribute) return el => Object.hasOwn(el.attrs, attribute[1]);
  if (/^[a-z0-9]+$/.test(part)) return el => el.tagName === part.toUpperCase();
  throw new Error(`the fake DOM cannot match "${part}"`);
}

// `#id`, `.class`, `tag`, `[attribute]`, and those separated by spaces (descendants).
export function select(root, selector) {
  return selector.trim().split(/\s+/).reduce((scopes, part) => {
    const found = new Set();
    scopes.forEach(scope => descendants(scope).filter(matcher(part)).forEach(el => found.add(el)));
    return [...found];
  }, [root]);
}

export function fire(target, type, extra = {}) {
  const event = { type, target, key: '', repeat: false, preventDefault() {}, ...extra };
  (target.listeners.get(type) || []).slice().forEach(listener => listener(event));
}

// Whether a person could see and touch it: nothing from it up to the page is hidden.
export function shown(el) {
  for (let node = el; node; node = node.parentNode) {
    if (node.hidden || node.classList.contains('role-off')) return false;
  }
  return true;
}

// ---- time and lumap ------------------------------------------------------------------

// Lets every promise that is ready run to its end. Nothing in the page waits on real time.
export async function settle() {
  await new Promise(resolve => setImmediate(resolve));
  await new Promise(resolve => setImmediate(resolve));
}

function makeClock() {
  let now = 1_700_000_000_000;
  let nextId = 1;
  let set = 0;
  const timers = new Map();
  const add = (fn, ms, every) => {
    const id = nextId;
    nextId += 1;
    timers.set(id, { at: now + Math.max(0, Number(ms) || 0), fn, every });
    return id;
  };
  return {
    now: () => now,
    // What the phone's own clock says, which a network may put forward or back (`setClock`).
    date: () => now + set,
    setClock: ms => { set = ms; },
    pending: () => timers.size,
    setTimeout: (fn, ms) => add(fn, ms, 0),
    setInterval: (fn, ms) => add(fn, ms, Math.max(1, Number(ms) || 1)),
    clear: id => { timers.delete(id); },
    // Moves time on by `ms`, running what comes due in order, each at its own moment.
    async advance(ms) {
      const end = now + ms;
      for (;;) {
        let dueId = null;
        timers.forEach((timer, id) => {
          if (timer.at <= end && (dueId === null || timer.at < timers.get(dueId).at)) dueId = id;
        });
        if (dueId === null) break;
        const timer = timers.get(dueId);
        now = Math.max(now, timer.at);
        if (timer.every > 0) timer.at += timer.every;
        else timers.delete(dueId);
        timer.fn();
        await settle();
      }
      now = end;
      await settle();
    },
  };
}

export function assistant(over = {}) {
  return {
    enabled: true,
    allow_photos: false,
    can_undo: false,
    running: false,
    read_only: false,
    cost_usd: 0.25,
    max_budget_usd: 1,
    latest_seq: 0,
    pending_approval: null,
    last_summary: null,
    last_error: null,
    ...over,
  };
}

// What lumap sends the full remote: the slim state of `/api/state` and the stream.
export function showState(over = {}) {
  return {
    role: 'full',
    name: 'Studio',
    params: {
      '/show/master': 0.85,
      '/show/blackout': false,
      '/output/left/brightness': 0.9,
      '/output/left/enabled': true,
      '/surface/wall/opacity': 0.75,
      '/surface/wall/visible': true,
      '/lightbar/mode': 'manual',
      '/lightbar/effect': 'solid',
      '/lightbar/brightness': 0.6,
      '/lightbar/rgb': '#102030',
    },
    cues: [
      { id: 'c1', name: 'Opening', fade: 2 },
      { id: 'c2', name: 'Chorus', fade: 1.5 },
    ],
    current: 0,
    recording: false,
    ambient: {
      showing: false, held: false, enabled: true, level: 0.7, next_in: 12,
      has_sound: true, sound: true, sound_level: 0.5, style_pack: null,
    },
    companion: {
      enabled: true, mood: 'happy', placement: 'wall', position: [0.25, 0.75], target: null,
      dead_zones: [{ rect: [0.25, 0.5, 0.5, 0.25] }],
    },
    game: { active: true, builtin: true, score: 420, lives: 3, wave: 2, waiting_launch: false, game_over: false },
    assistant: assistant(),
    style_packs: STYLE_PACKS,
    ...over,
  };
}

// Loads the page. `options`: `search` (the link's query), `eventSource: false`, `vibrate`,
// `wakeLock` (true or 'refused'), `speech` (true, 'local' or 'local-throws'), `sensor`, `secure` (what `isSecureContext` says;
// left out, the page is not told), `hostname`, `storage` (what `localStorage` is), `version` (lumap's, for the word list), `replies` (`{url: {status, body}}`, there before the
// page asks anything), `down` (lumap cannot be reached from the start).
export function load(options = {}) {
  const clock = makeClock();
  const root = parse(HTML);
  const body = select(root, 'body')[0];
  const streams = [];
  const requests = [];
  const net = { down: !!options.down, state: showState(), replies: new Map(Object.entries(options.replies || {})) };
  const answers = { confirm: true };
  const seen = {
    vibrations: [], wake: [], sentinels: [], confirms: [], replaced: [], recognitions: [], sensors: [], videos: [],
    pictures: [], dropped: [],
  };
  const heard = { document: new Map(), window: new Map() };
  const listen = map => (type, listener) => {
    if (!map.has(type)) map.set(type, []);
    map.get(type).push(listener);
  };
  const unlisten = map => (type, listener) => {
    const arr = map.get(type);
    if (arr) map.set(type, arr.filter(fn => fn !== listener));
  };
  const emit = map => (type, extra = {}) => (map.get(type) || []).slice()
    .forEach(listener => listener({ type, preventDefault() {}, ...extra }));

  class FakeStream {
    constructor(url) {
      this.url = String(url);
      this.closed = false;
      this.handlers = new Map();
      this.onerror = null;
      streams.push(this);
    }

    addEventListener(name, handler) {
      if (!this.handlers.has(name)) this.handlers.set(name, []);
      this.handlers.get(name).push(handler);
    }

    close() {
      this.closed = true;
    }

    // An event from lumap. A closed stream delivers nothing, as in a browser.
    emit(name, payload) {
      if (this.closed) return;
      (this.handlers.get(name) || []).forEach(handler => handler({ data: JSON.stringify(payload) }));
    }

    fail() {
      if (!this.closed && this.onerror) this.onerror({});
    }
  }

  class FakeSensor extends El {
    constructor() {
      super('sensor');
      this.illuminance = 0;
      this.running = false;
      seen.sensors.push(this);
    }

    start() {
      this.running = true;
    }

    stop() {
      this.running = false;
    }
  }

  class FakeRecognition {
    constructor() {
      this.started = false;
      this.stopped = false;
      seen.recognitions.push(this);
    }

    start() {
      this.started = true;
    }

    stop() {
      this.stopped = true;
      if (this.onend) this.onend();
    }
  }

  // Everything is recorded as plain data made here, so it compares equal to plain data.
  const fetch = async (url, init = {}) => {
    requests.push({
      url: String(url),
      method: init.method || 'GET',
      body: typeof init.body === 'string' ? JSON.parse(init.body) : init.body || null, // a file goes as it is
      headers: init.headers || {},
      contentType: init.headers ? init.headers['content-type'] : undefined,
      action: init.headers ? init.headers['x-lumap-action-id'] : undefined, // what `done` names
      get dropped() { return !!(init.signal && init.signal.aborted); },
    });
    if (net.down) throw new TypeError('Failed to fetch');
    const reply = net.replies.get(url)
      || { status: 200, body: url === '/api/state' ? net.state : { ok: true } };
    // `hangs`: nothing answers, until the page gives it up.
    if (reply.hangs) {
      await new Promise((_, reject) => {
        if (init.signal) init.signal.addEventListener('abort', () => reject(new Error('AbortError')));
      });
    }
    return {
      ok: reply.status >= 200 && reply.status < 300,
      status: reply.status,
      json: async () => {
        if (reply.body === undefined) throw new SyntaxError('not JSON');
        return JSON.parse(JSON.stringify(reply.body));
      },
      blob: async () => ({ from: String(url) }),
    };
  };

  // A <video> plays when asked (a phone lets a muted clip play from a tap) and says so.
  class FakeVideo extends El {
    constructor() {
      super('video');
      this.paused = true;
      seen.videos.push(this);
    }

    play() {
      this.paused = false;
      return Promise.resolve();
    }

    pause() {
      this.paused = true;
    }
  }

  const document = {
    hidden: false,
    body,
    activeElement: body,
    getElementById: id => descendants(root).find(el => el.id === id) || null,
    querySelectorAll: selector => select(root, selector),
    createElement: tag => (tag === 'video' ? new FakeVideo() : new El(tag)),
    addEventListener: listen(heard.document),
  };
  El.page = document;
  const navigator = { language: 'en-GB' };
  if (options.vibrate) {
    navigator.vibrate = pattern => {
      seen.vibrations.push(JSON.parse(JSON.stringify(pattern)));
      return true;
    };
  }
  if (options.untouched) navigator.userActivation = { hasBeenActive: false };
  if (options.wakeLock) {
    navigator.wakeLock = {
      request: async kind => {
        seen.wake.push(String(kind));
        if (options.wakeLock === 'refused') throw new Error('NotAllowedError');
        const sentinel = new El('wake-lock');
        seen.sentinels.push(sentinel);
        return sentinel;
      },
    };
  }
  const windowObject = {
    addEventListener: listen(heard.window),
    removeEventListener: unlisten(heard.window),
  };
  if (options.speech) {
    windowObject.webkitSpeechRecognition = class extends FakeRecognition {};
    // `speech: 'local'` can keep the sound on the phone; 'local-throws' says so and then will not.
    let kept = false;
    if (options.speech === 'local' || options.speech === 'local-throws') {
      Object.defineProperty(windowObject.webkitSpeechRecognition.prototype, 'processLocally', {
        get: () => kept,
        set: value => {
          if (options.speech === 'local-throws') throw new Error('local blocked');
          kept = value;
        },
      });
    }
  }
  if (options.secure !== undefined) windowObject.isSecureContext = Boolean(options.secure);

  const sandbox = {
    document,
    navigator,
    window: windowObject,
    location: { search: options.search || '', hostname: options.hostname || '192.168.1.20' },
    history: { replaceState: (_state, _title, url) => { seen.replaced.push(String(url)); } },
    URLSearchParams,
    URL: {
      createObjectURL: blob => {
        const made = `blob:${blob.from}#${seen.pictures.length}`;
        seen.pictures.push(made);
        return made;
      },
      revokeObjectURL: url => { seen.dropped.push(String(url)); },
    },
    console,
    fetch,
    confirm: text => {
      seen.confirms.push(String(text));
      return answers.confirm;
    },
    setTimeout: clock.setTimeout,
    clearTimeout: clock.clear,
    setInterval: clock.setInterval,
    clearInterval: clock.clear,
    Date: { now: clock.date },
    performance: { now: clock.now },
    AbortController,
  };
  if (options.eventSource !== false) sandbox.EventSource = FakeStream;
  if (options.storage) sandbox.localStorage = options.storage;
  if (options.version) sandbox.LUMAP_VERSION = options.version; // what the served remote-terms.js opens with
  if (options.sensor) sandbox.AmbientLightSensor = FakeSensor;
  // The panels hang their names on `window`, which in a browser is the page itself.
  if (options.panels) {
    Object.assign(sandbox, windowObject);
    sandbox.window = sandbox;
  }
  const context = vm.createContext(sandbox);
  [...(options.panels || []), ...PAGE_SCRIPTS].forEach(name => vm.runInContext(asset(name), context, { filename: name }));

  const $ = id => {
    const el = document.getElementById(id);
    assert.ok(el, `the page has no #${id}`);
    return el;
  };
  return {
    clock,
    net,
    answers,
    seen,
    requests,
    streams,
    document,
    body,
    $,
    get stream() {
      return streams[streams.length - 1];
    },
    all: selector => select(root, selector),
    tab: name => select(root, '.tab').find(el => el.dataset.tab === name),
    // A tap, which a disabled control does not take.
    tap: el => {
      if (!el.disabled) fire(el, 'click');
    },
    // A value inside the page, for the few things with no face: `sync.askSince`.
    page: expression => vm.runInContext(expression, context),
    posts: () => requests.filter(r => r.method === 'POST').map(r => [r.url, r.body]),
    gets: () => requests.filter(r => r.method === 'GET').map(r => r.url),
    toasts: () => $('toasts').children.map(el => el.textContent),
    emitDocument: emit(heard.document),
    emitWindow: emit(heard.window),
    async push(name, payload) {
      streams[streams.length - 1].emit(name, payload);
      await settle();
    },
  };
}
