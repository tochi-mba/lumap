// lumap phone remote: live sync, roles, tabs, the thumb bar and the Show and Room tabs.
// remote-live.js (how an update meets a person's hands), remote-link.js and remote-invite.js (how a
// phone is let in, or not), remote-companion.js (the Companion and Game tabs), remote-window.js (web
// pages and shared windows), remote-photo.js (a photo for a wall) and remote-home.js (what the Room
// tab shows first) load after this file, then
// remote-ask.js, which adds the Ask tab and starts the page with boot().
// No framework and no build step: lumap-control serves this file as it is.
'use strict';

const THROTTLE_MS = 60; // a dragged control sends at most this often, and always its last value
const HOLD_MS = 600; // how long Blackout must be held
const HOLD_SLIP_PX = 10; // a finger on a hold that moves further than this is scrolling
const BLACKOUT_SLIP_PX = 40; // Blackout is in the fixed bar, where nothing scrolls: a shaky thumb is fine
const DRAG_HOLD_MS = 1500; // a control being dragged ignores the server this long after it last moved
const DRAG_GRACE_MS = 300; // and this long after it was let go
const STALE_MS = 8000; // lumap pings every 3 s; this long without a word is a dead link
const RETRY_MIN_MS = 500;
const RETRY_MAX_MS = 15000;
const POLL_MS = 1000; // only for a browser without EventSource
const TOAST_MS = 3500;
const DRAG_PX = 6; // a finger that moved less than this on a guarded slider only tapped it
const TAP_MS = 400; // how long after such a tap its late events are still the tap's
const ROOM_FULL = 'The room is full - try again in a moment';
const RELEASES = ['change', 'pointerup', 'pointercancel', 'touchend', 'touchcancel', 'blur'];
const ROLE_TABS = {
  full: ['show', 'room', 'companion', 'game', 'ask'],
  show: ['show'],
  room: ['room', 'companion'],
  guest: ['room', 'game'],
  game: ['game'],
};
const ROLE_NAMES = { show: 'Show operator', room: 'Room', guest: 'Guest', game: 'Game pad' };
const STREAMS = typeof EventSource === 'function';

// What the page knows before lumap has said anything, and after it was locked out.
const blankState = () => ({
  role: 'full', name: '', output_names: {}, surface_names: {}, has_lamp: undefined,
  params: {}, cues: [], current: null, go: undefined, recording: false,
  transport: null, ambient: null, companion: null, game: null, assistant: null, style_packs: null, room_edges: null,
  moments: null,
  memory_pins: null, window: null,
  secure_port: null, wall: '',
  room_surfaces: [], wall_items: [], phone_pointers: [],
  sketch: null, soundboard: null, shortcuts: null, private_inbox: null, screens: [],
  allow_phone_pointer: false, allow_remote_keyboard: false, auto_locked: false, beam_dimming: null,
  aim: null,
  last_night: '',
});
const state = blankState();
const sync = {
  es: null, online: false, locked: false, retry: 0, retryTimer: null, watchdog: null,
  heardAt: 0, askSince: 0, clientId: null, party: null,
  lostAt: null, lostTimer: null, wakeTimer: null, waking: false, refused: false, full: false,
};
let activeTab = 'show';
let lastLampMode = 'ambient';
let wakeLock = null;
let wakeLockPending = false;
let lightSensor = null;
let lastLux = null;

let parked = null; // the page itself while it is locked (remote-link.js): off the document, not forgotten
const $ = id => document.getElementById(id) || (parked && parked.querySelector(`#${id}`));
const knownRole = role => Object.prototype.hasOwnProperty.call(ROLE_TABS, role);

function formatPct(value) {
  const n = Number.isFinite(value) ? value : 1;
  return `${Math.round(n * 100)}%`;
}

function setStatus(text) {
  $('status').textContent = text;
}

// A short buzz under the thumb, where the phone can (Android; iOS has no vibrate), and
// not before the first tap: browsers refuse that and say so in the console.
function buzz(pattern) {
  if (typeof navigator.vibrate !== 'function') return;
  if (navigator.userActivation && !navigator.userActivation.hasBeenActive) return;
  try { navigator.vibrate(pattern); } catch (e) { /* not before the first tap */ }
}

// ---- toasts --------------------------------------------------------------------------

const recentToasts = new Map();

const unsaid = new Map(); // what came up while nobody could see the page

function toast(text, kind) {
  if (document.hidden) {
    unsaid.set(text, kind);
    return;
  }
  const now = Date.now();
  const last = recentToasts.get(text);
  // A dragged slider that cannot send says so once, not sixteen times a second.
  if (last !== undefined && now - last < TOAST_MS) return;
  recentToasts.set(text, now);
  const box = $('toasts');
  while (box.children.length >= 3) box.children[0].remove();
  const el = document.createElement('div');
  el.className = kind === 'bad' ? 'toast bad' : 'toast';
  el.textContent = text;
  box.appendChild(el);
  if (kind === 'bad') buzz([40, 60, 40]);
  setTimeout(() => el.remove(), TOAST_MS);
}

function sayUnsaid() {
  const waiting = [...unsaid];
  unsaid.clear();
  if (!sync.locked) waiting.forEach(([text, kind]) => toast(text, kind));
}

// ---- sending --------------------------------------------------------------------------

// Everything a guest's or player's page asks says which party it belongs to: the count the
// event stream gave this page (only a party's stream gives one). lumap drops a request from
// before the last Party's over, so a tap queued just before it does nothing for a guest sent
// home. The sketchpad, the crowd pad and the player pad send it the same way.
function withParty(body) {
  if (sync.party === null || !body || typeof body !== 'object' || Array.isArray(body)) return body;
  return { ...body, party: sync.party };
}

// Sends one request and says so when it did not work. Resolves to whether it did.
async function post(url, body, quiet, target) {
  if (!mayAsk(body)) {
    if (!quiet && !sync.locked) toast(NOT_ASKED, 'bad');
    return false;
  }
  const tap = target ? beginTap(url, body, target, quiet) : null;
  const headers = { 'content-type': 'application/json', ...(tap ? tap.headers : {}) };
  const drop = droppable(body);
  let res;
  try {
    res = await fetch(url, {
      method: 'POST',
      headers,
      body: JSON.stringify(withParty((tap ? tap.body : body) ?? {})),
      ...(drop ? { signal: drop.signal } : {}),
    });
  } catch (e) {
    if (tap) finishTap(tap);
    if (quiet || sync.locked) return false;
    toast((drop && drop.why) || notReached(body), 'bad');
    return false;
  } finally {
    answered(drop);
  }
  if (tap) {
    if (res.status === 202) {
      awaitTapDone(tap);
      return true;
    }
    finishTap(tap);
  }
  if (res.ok) return true;
  if (res.status === 401) {
    if (!sync.locked) lock();
    return false;
  }
  if (quiet) return false;
  if (res.status === 403) {
    toast('This link is not allowed to do that', 'bad');
    return false;
  }
  let why = '';
  try { why = (await res.json()).error || ''; } catch (e) { /* not JSON */ }
  toast(`Not done: ${why || `error ${res.status}`}`, 'bad');
  return false;
}

function setParam(address, value, target) {
  return post('/api/param', { address, value }, false, target);
}

const throttles = new Map();

// Runs `send` now, or after what is left of THROTTLE_MS; a newer `send` for the same key
// replaces a waiting one, so the last value always goes out.
function throttle(key, send) {
  let t = throttles.get(key);
  if (!t) {
    t = { last: -Infinity, timer: null, pending: null };
    throttles.set(key, t);
  }
  const wait = THROTTLE_MS - (Date.now() - t.last);
  if (wait <= 0 && t.timer === null) {
    t.last = Date.now();
    send();
    return;
  }
  t.pending = send;
  if (t.timer === null) {
    t.timer = setTimeout(() => {
      t.timer = null;
      t.last = Date.now();
      const pending = t.pending;
      t.pending = null;
      if (pending) pending();
    }, Math.max(0, wait));
  }
}

// Sends what is waiting for `key` now (the control was let go).
function flushThrottle(key) {
  const t = throttles.get(key);
  if (!t || t.timer === null) return;
  clearTimeout(t.timer);
  t.timer = null;
  const pending = t.pending;
  t.pending = null;
  if (pending) {
    t.last = Date.now();
    pending();
  }
}

// ---- controls being dragged ----------------------------------------------------------

// While a control is held it shows the finger's value, not the server's. Every hold ends by
// itself, so a touch the browser cancelled without telling the page cannot freeze a control.
const holds = new Map();
let holdTimer = null;

function hold(address, ms) {
  holds.set(address, Date.now() + ms);
  let latest = 0;
  holds.forEach(until => { latest = Math.max(latest, until); });
  if (holdTimer !== null) clearTimeout(holdTimer);
  holdTimer = setTimeout(() => {
    holdTimer = null;
    render();
  }, Math.max(0, latest - Date.now()) + 20);
}

function release(address) {
  if (holds.has(address)) hold(address, DRAG_GRACE_MS);
}

function held(address) {
  const until = holds.get(address);
  if (until === undefined) return false;
  if (until > Date.now()) return true;
  holds.delete(address);
  return false;
}

// Makes a slider answer a drag and never a tap: a thumb that lands on the track of Master or
// of the show's position must not jump the show, as Stop must be held. Returns what the
// slider's own listeners ask first: true when what just happened was a tap, with the value
// put back where it was. The keyboard, which cannot slip, moves it as before.
function dragOnly(input) {
  const g = { down: false, moved: false, tapped: false, slipped: false, x: 0, before: '', timer: null };
  // Puts the slider back. The hint waits until the finger is up: a drag starts as a tap does.
  const undo = () => {
    if (input.value !== g.before) g.slipped = true;
    input.value = g.before;
    if (!g.slipped || g.down) return;
    g.slipped = false;
    toast('Drag the slider to change it');
  };
  const forget = () => {
    g.tapped = false;
    if (g.timer !== null) clearTimeout(g.timer);
    g.timer = null;
  };
  input.addEventListener('pointerdown', event => {
    forget();
    g.down = true;
    g.moved = false;
    g.slipped = false;
    g.x = event.clientX || 0;
    g.before = input.value;
  });
  input.addEventListener('pointermove', event => {
    if (!g.down || g.moved) return;
    // Along the slider only: a thumb that lands on it to scroll the page is no drag either.
    g.moved = Math.abs((event.clientX || 0) - g.x) > DRAG_PX;
  });
  ['pointerup', 'pointercancel'].forEach(name => input.addEventListener(name, () => {
    const tap = g.down && !g.moved;
    g.down = false;
    if (tap) {
      // The browser may still report the tap (a late `input` or `change`): those are its too.
      g.tapped = true;
      g.timer = setTimeout(forget, TAP_MS);
      if (name === 'pointercancel') g.slipped = false; // it went on to scroll the page
      undo();
    }
  }));
  input.addEventListener('keydown', () => {
    g.down = false; // a pointer let go outside the slider never says so
    forget();
  });
  return () => {
    if (!(g.down && !g.moved) && !g.tapped) return false;
    undo();
    return true;
  };
}

function bindRange(input, address, pct, send, onlyDrag) {
  const tapped = onlyDrag ? dragOnly(input) : () => false;
  input.addEventListener('input', () => {
    if (tapped()) return;
    const v = parseFloat(input.value);
    if (pct) pct.textContent = formatPct(v);
    hold(address, DRAG_HOLD_MS);
    throttle(address, () => (send ? send(v) : setParam(address, v)));
  });
  RELEASES.forEach(name => {
    input.addEventListener(name, () => {
      if (name === 'change') tapped(); // a tap's late change leaves the slider where it was
      flushThrottle(address);
      release(address);
    });
  });
}

function showRange(id, pctId, address, value) {
  if (held(address)) return;
  $(id).value = String(value);
  if (pctId) $(pctId).textContent = formatPct(value);
}

function onTap(el, act, strength) {
  el.addEventListener('click', event => {
    buzz(strength || 8);
    if (el.dataset.off) toast(el.dataset.off);
    else act(event);
  });
}

// ---- staying in step with lumap ------------------------------------------------------

function closeStream() {
  if (sync.es) {
    sync.es.close();
    sync.es = null;
  }
  if (sync.retryTimer !== null) clearTimeout(sync.retryTimer);
  if (sync.watchdog !== null) clearInterval(sync.watchdog);
  sync.retryTimer = null;
  if (sync.wakeTimer !== null) clearTimeout(sync.wakeTimer);
  sync.wakeTimer = null;
  sync.watchdog = null;
  sync.clientId = null;
  if (typeof clearPendingTaps === 'function') clearPendingTaps();
}

function lost(text) {
  dropInFlight();
  closeStream();
  offline(text);
  probe();
}

function scheduleRetry() {
  if (sync.retryTimer !== null) clearTimeout(sync.retryTimer);
  const wait = STREAMS ? Math.min(RETRY_MAX_MS, RETRY_MIN_MS * 2 ** sync.retry) : POLL_MS;
  sync.retry += 1;
  sync.retryTimer = setTimeout(() => {
    sync.retryTimer = null;
    connect();
  }, wait);
}

// Asks once how things stand: locked out, reachable, or gone. Then tries the stream again,
// waiting twice as long after every failure.
async function probe() {
  let res = null;
  try { res = await fetch('/api/state', { cache: 'no-store' }); } catch (e) { /* gone */ }
  if (document.hidden || sync.es || sync.locked) return;
  if (res && res.status === 401) {
    lock();
    return;
  }
  if (res && res.status === 503) {
    offline(ROOM_FULL);
    scheduleRetry();
    return;
  }
  let fresh = null;
  if (res && res.ok) {
    try { fresh = await res.json(); } catch (e) { /* not lumap */ }
  }
  if (!STREAMS) {
    if (fresh) online();
    else offline('Reconnecting...');
  }
  if (fresh) applyState(fresh);
  scheduleRetry();
}

// Opens the one event stream everything arrives on. Nothing is open while the page is
// hidden: a phone in a pocket holds no connection and wakes no radio.
function connect() {
  closeStream();
  if (document.hidden || sync.locked) return;
  if (!STREAMS) {
    probe();
    return;
  }
  const es = new EventSource(`/api/v1/events?ask_since=${sync.askSince}`);
  sync.es = es;
  sync.heardAt = Date.now();
  const on = (name, handle) => es.addEventListener(name, event => {
    if (sync.es !== es) return;
    sync.heardAt = Date.now();
    handle(event);
  });
  on('state', event => {
    online();
    applyState(JSON.parse(event.data));
  });
  on('patch', event => applyPatch(JSON.parse(event.data)));
  on('player_private', event => {
    state.player_hand = JSON.parse(event.data);
    render();
  });
  on('private_inbox', event => {
    state.private_inbox = JSON.parse(event.data);
    render();
  });
  on('ask', event => {
    if (typeof applyAsk === 'function') applyAsk(JSON.parse(event.data));
  });
  on('done', event => {
    if (typeof applyDone === 'function') applyDone(JSON.parse(event.data));
  });
  on('ping', () => {});
  on('full', () => lost(ROOM_FULL));
  on('bye', event => {
    let reason = '';
    try { reason = JSON.parse((event && event.data) || '{}').reason || ''; } catch (_e) {}
    if (reason === 'revoked') lock('removed');
    else lost('lumap stopped the remote. Waiting for it...');
  });
  es.onerror = () => {
    if (sync.es === es) lost('Reconnecting...');
  };
  sync.watchdog = setInterval(() => {
    if (sync.es === es && Date.now() - sync.heardAt > STALE_MS) lost('Reconnecting...');
  }, 2000);
}

function applyState(s) {
  if (sync.locked) return;
  sync.clientId = s.client || null;
  // Only the event stream's first state says it (a plain /api/state read does not).
  if (typeof s.party === 'number') sync.party = s.party;
  state.name = s.name || '';
  state.output_names = s.output_names || {};
  state.surface_names = s.surface_names || {};
  state.has_lamp = s.has_lamp;
  state.params = s.params || {};
  state.cues = s.cues || [];
  state.current = s.current ?? null;
  state.go = s.go;
  state.recording = !!s.recording;
  state.transport = s.transport || null;
  state.ambient = s.ambient || null;
  state.companion = s.companion || null;
  state.game = s.game || null;
  state.assistant = s.assistant || null;
  state.style_packs = s.style_packs || null;
  state.room_edges = s.room_edges || null;
  state.moments = s.moments || null;
  state.memory_pins = s.memory_pins || null;
  state.window = s.window || null;
  state.secure_port = s.secure_port || null;
  state.wall = s.wall || '';
  state.room_surfaces = s.room_surfaces || [];
  state.wall_items = s.wall_items || [];
  state.phone_pointers = s.phone_pointers || [];
  state.sketch = s.sketch || null;
  state.soundboard = s.soundboard || null;
  state.shortcuts = s.shortcuts || null;
  state.private_inbox = s.private_inbox || null;
  state.screens = s.screens || [];
  state.allow_phone_pointer = !!s.allow_phone_pointer;
  state.allow_remote_keyboard = !!s.allow_remote_keyboard;
  state.auto_locked = !!s.auto_locked;
  state.beam_dimming = s.beam_dimming || null;
  state.last_night = s.last_night || '';
  applyRole(s.role);
  playFromState(state.game);
  watchRoomLight();
  render();
}

function applyPatch(patch) {
  Object.entries(patch.set || {}).forEach(([key, value]) => {
    if (key === 'role') applyRole(value);
    else if (key !== 'params' && Object.prototype.hasOwnProperty.call(state, key)) state[key] = value;
  });
  Object.entries(patch.params || {}).forEach(([address, value]) => {
    state.params[address] = value;
  });
  (patch.gone || []).forEach(address => {
    delete state.params[address];
  });
  render();
}

// ---- roles and tabs ------------------------------------------------------------------

// Hides what this link's role cannot use. The server refuses it too; this only keeps
// buttons that would be refused off the screen.
function applyRole(role) {
  state.role = knownRole(role) ? role : 'full';
  const tabs = ROLE_TABS[state.role];
  document.querySelectorAll('[data-roles]').forEach(el => {
    el.classList.toggle('role-off', !el.dataset.roles.split(' ').includes(state.role));
  });
  document.querySelectorAll('.tab').forEach(btn => {
    btn.classList.toggle('role-off', !tabs.includes(btn.dataset.tab));
  });
  $('tabs').hidden = tabs.length < 2;
  const tag = $('role-tag');
  tag.hidden = state.role === 'full';
  tag.textContent = ROLE_NAMES[state.role] || '';
  if (!tabs.includes(activeTab)) switchTab(tabs[0]);
}

function switchTab(tab) {
  activeTab = tab;
  document.body.dataset.tab = tab;
  document.querySelectorAll('.tab').forEach(btn => {
    const on = btn.dataset.tab === tab;
    btn.classList.toggle('active', on);
    btn.setAttribute('aria-selected', on ? 'true' : 'false');
  });
  document.querySelectorAll('.tab-panel').forEach(panel => {
    panel.hidden = panel.id !== `tab-${tab}`;
  });
  // The thumb bar follows the tab: its own actions, and blackout (renderChrome).
  document.querySelectorAll('.thumb-set').forEach(set => {
    set.hidden = set.dataset.for !== tab;
  });
  stopSteer();
  cancelAllHolds();
  render();
}

// Reads the link this page was opened with. The token has become a cookie by now, so it is
// taken out of the address bar, the history and any screenshot of them.
function readLink() {
  const query = new URLSearchParams(location.search);
  const hint = query.get('role');
  const role = knownRole(hint) ? hint : 'full';
  // lumap sent the phone here instead of making it a guest: it opened a link for less than
  // it already has (the wall's guest code, scanned by the owner's phone), and kept its own.
  const already = query.has('already');
  if ((already || query.has('token')) && typeof history.replaceState === 'function') {
    history.replaceState(null, '', role === 'full' ? '/' : `/?role=${role}`);
  }
  if (already) {
    toast(role === 'full' ? 'You are already connected as the owner.'
      : `You are already connected with the ${ROLE_NAMES[role]} link.`);
  }
  return role;
}

// ---- drawing --------------------------------------------------------------------------

function setLit(el, on) {
  el.classList.toggle('lit', !!on);
  el.setAttribute('aria-pressed', String(!!on));
}

function syncControlsList(container, entries) {
  const wanted = new Set(entries.map(e => e.address));
  Array.from(container.children).forEach(child => {
    if (!wanted.has(child.dataset.address)) {
      child.cancelHold?.(true);
      child.remove();
    }
  });
  const isOutputs = container === $('outputs');
  entries.forEach(({ address, label, value, toggleAddress, visible }) => {
    let row = Array.from(container.children).find(el => el.dataset.address === address);
    if (!row) {
      row = document.createElement('div');
      row.className = 'row';
      row.dataset.address = address;
      const visBtn = document.createElement('button');
      visBtn.className = isOutputs ? 'vis hold' : 'vis';
      visBtn.setAttribute('aria-label', `${label} on or off`);
      const flip = () => setParam(toggleAddress, state.params[toggleAddress] === false, visBtn);
      if (isOutputs) {
        const span = document.createElement('span');
        visBtn.appendChild(span);
        row.cancelHold = bindHold(
          visBtn,
          flip,
          () => `Switch projector ${row.children[1].textContent}?`,
          () => 'Hold to switch this projector',
        );
      } else {
        onTap(visBtn, flip);
      }
      const name = document.createElement('span');
      name.className = 'row-name';
      name.textContent = label;
      const input = document.createElement('input');
      input.type = 'range';
      input.min = '0';
      input.max = '1';
      input.step = '0.01';
      input.setAttribute('aria-label', label);
      const pct = document.createElement('span');
      pct.className = 'pct';
      bindRange(input, address, pct);
      row.append(visBtn, name, input, pct);
      container.appendChild(row);
    }
    const visBtn = row.children[0];
    const isOn = visible !== false;
    setButtonText(visBtn, isOn ? 'On' : 'Off');
    visBtn.classList.toggle('off', !isOn);
    setLit(visBtn, isOn);
    visBtn.setAttribute('aria-label', `${label} on or off`);
    row.children[1].textContent = label;
    row.children[2].setAttribute('aria-label', label);
    if (!held(address)) {
      row.children[2].value = String(value);
      row.children[3].textContent = formatPct(value);
    }
  });
}

function renderChrome() {
  const dark = !!state.params['/show/blackout'];
  const bo = $('blackout');
  bo.classList.toggle('live', dark);
  bo.setAttribute('aria-pressed', dark ? 'true' : 'false');
  // A game is played with both thumbs, so Blackout is not under them there, but whoever finds
  // the wall black can always end it.
  bo.hidden = activeTab === 'game' && !dark;
  setButtonText(bo, dark ? 'BLACKOUT ON - hold to release' : 'Hold to Blackout');
  const rec = $('record');
  rec.classList.toggle('live', state.recording);
  rec.setAttribute('aria-pressed', String(!!state.recording));
  setButtonText(rec, state.recording ? 'REC - Stop' : 'Record');
  if (sync.online) setStatus(state.name || 'connected');
  $('wall-line').hidden = !state.wall;
  $('wall-line').textContent = state.wall;
  const beam = $('beam-line');
  const beamText = state.role === 'full' && state.beam_dimming ? String(state.beam_dimming) : '';
  beam.hidden = !beamText;
  beam.textContent = beamText;
  $('room-dot').hidden = !(state.ambient && state.ambient.showing);
  $('game-dot').hidden = !(state.game && state.game.active);
}

function renderShow() {
  const p = state.params;
  showRange('master', 'master-pct', '/show/master', p['/show/master'] ?? 1);
  const outputs = [];
  const surfaces = [];
  const outNames = state.output_names || {};
  const surfNames = state.surface_names || {};
  Object.entries(p).forEach(([address, value]) => {
    const id = address.split('/')[2];
    if (address.startsWith('/output/') && address.endsWith('/brightness')) {
      const toggleAddress = `/output/${id}/enabled`;
      outputs.push({ address, label: outNames[id] || id, value, toggleAddress, visible: p[toggleAddress] });
    } else if (address.startsWith('/surface/') && address.endsWith('/opacity')) {
      const toggleAddress = `/surface/${id}/visible`;
      surfaces.push({ address, label: surfNames[id] || id, value, toggleAddress, visible: p[toggleAddress] });
    }
  });
  syncControlsList($('outputs'), outputs);
  $('outputs-empty').hidden = outputs.length > 0;
  syncControlsList($('surfaces'), surfaces);
  $('surfaces-empty').hidden = surfaces.length > 0;
  const cues = state.cues || [];
  $('cue-count').textContent = cues.length ? String(cues.length) : '';
  $('cues-empty').hidden = cues.length > 0;
  syncCueList($('cues'), cues, state.current);
}

// Room, board, ambient, edge and lamp renderers live in remote-companion.js alongside
// tap tracking and bindRoom().

function renderHands() {
  const card = $('hands-card');
  const btn = $('hands-toggle');
  const hasHands = typeof state.params['/camera/hands'] === 'boolean';
  card.hidden = !hasHands || (state.role !== 'full' && state.role !== 'room');
  if (card.hidden) return;
  const on = state.params['/camera/hands'] !== false;
  setButtonText(btn, on ? 'Hands on' : 'Hands off');
  setLit(btn, on);
  $('hands-state').textContent = on ? 'on' : 'off';
}

function render() {
  if (sync.locked) return;
  settlePress();
  renderChrome();
  renderShow();
  renderGo();
  renderTransport();
  renderBoards();
  renderAmbient();
  renderHands();
  if (typeof renderPins === 'function') renderPins();
  renderEdges();
  renderMoments();
  renderLamp();
  renderCompanion();
  renderGame();
  renderWindow();
  if (typeof renderAsk === 'function') renderAsk();
  renderPhoto();
  renderHome(); // last: it goes by what the others left to see
}

// ---- blackout: held, never brushed ---------------------------------------------------

let cancelBlackoutHold = () => {};
let cancelStopHold = () => {};
let cancelRestartHold = () => {};

function cancelAllHolds() {
  cancelBlackoutHold(true);
  cancelStopHold(true);
  cancelRestartHold(true);
  Array.from($('outputs').children).forEach(row => row.cancelHold?.(true));
}

// A finger that moves further than `slip` pixels is scrolling, or has slid off: the hold ends and
// nothing happens. Only the fixed bar's Blackout says so, since nothing scrolls there.
function bindHold(btn, action, question, hint, shouldHold = () => true, slip = HOLD_SLIP_PX) {
  let timer = null;
  let from = null;
  let touchedAt = -Infinity;
  function cancel(silent) {
    if (timer === null) return;
    clearTimeout(timer);
    timer = null;
    btn.classList.remove('holding');
    if (!silent) toast(hint());
  }
  function press(event) {
    if (!shouldHold()) return;
    if (event.button > 0 || event.isPrimary === false || event.repeat || timer !== null) return;
    event.preventDefault();
    touchedAt = Date.now();
    buzz(10);
    if (btn.dataset.off) {
      toast(btn.dataset.off);
      return;
    }
    from = { x: event.clientX, y: event.clientY, id: event.pointerId };
    btn.classList.add('holding');
    timer = setTimeout(() => {
      cancel(true);
      buzz([30, 40, 30]);
      action();
    }, HOLD_MS);
  }
  function release() {
    if (!shouldHold() && timer === null) return;
    touchedAt = Date.now();
    cancel(false);
  }
  btn.addEventListener('pointerdown', press);
  btn.addEventListener('pointermove', event => {
    if (timer === null || event.pointerId !== from.id) return;
    if (Math.hypot(event.clientX - from.x, event.clientY - from.y) > slip) cancel(slip === HOLD_SLIP_PX);
  });
  btn.addEventListener('pointerup', release);
  for (const name of ['pointerleave', 'pointercancel', 'blur']) {
    btn.addEventListener(name, () => cancel(true));
  }
  function onWindowBlur() { cancel(true); }
  window.addEventListener('blur', onWindowBlur);
  btn.addEventListener('contextmenu', event => event.preventDefault());
  btn.addEventListener('keydown', event => {
    if (shouldHold() && (event.key === ' ' || event.key === 'Enter')) press(event);
  });
  btn.addEventListener('keyup', event => {
    if (!shouldHold() || (event.key !== ' ' && event.key !== 'Enter')) return;
    event.preventDefault();
    release();
  });
  btn.addEventListener('click', event => {
    if (btn.dataset.off) return;
    if (shouldHold() && !event.detail && Date.now() - touchedAt >= 1000 && confirm(question())) action();
  });
  return (remove) => {
    cancel(true);
    if (remove && !btn.isConnected && typeof window.removeEventListener === 'function') {
      window.removeEventListener('blur', onWindowBlur);
    }
  };
}

// ---- keeping the phone awake, and what it can sense ------------------------------------

// Where the browser has the Wake Lock API (https, localhost) the page holds a lock. Over plain
// http on the Wi-Fi it has not, so a one-second silent black clip loops instead, which a phone
// keeps its screen on for as for any film: started by the first tap (nothing plays before
// one) and paused while the page is hidden. Made for lumap: 16 x 16, H.264 and VP8.
const AWAKE_CLIP = [
  ['video/mp4', 'data:video/mp4;base64,AAAAIGZ0eXBpc29tAAACAGlzb21pc28yYXZjMW1wNDEAAAUqbW9vdgAAAGxtdmhkAAAAAAAAAAAAAAAAAAAfQAAAH0AAAQAAAQAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAwAAAjh0cmFrAAAAXHRraGQAAAADAAAAAAAAAAAAAAABAAAAAAAAH0AAAAAAAAAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAABAAAAAQAAAAAAAkZWR0cwAAABxlbHN0AAAAAAAAAAEAAB9AAAAAAAABAAAAAAGwbWRpYQAAACBtZGhkAAAAAAAAAAAAAAAAAABAAAAAQABVxAAAAAAALWhkbHIAAAAAAAAAAHZpZGUAAAAAAAAAAAAAAABWaWRlb0hhbmRsZXIAAAABW21pbmYAAAAUdm1oZAAAAAEAAAAAAAAAAAAAACRkaW5mAAAAHGRyZWYAAAAAAAAAAQAAAAx1cmwgAAAAAQAAARtzdGJsAAAAt3N0c2QAAAAAAAAAAQAAAKdhdmMxAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAAAABAAEABIAAAASAAAAAAAAAABDExhdmMgbGlieDI2NAAAAAAAAAAAAAAAAAAAAAAAAAAAGP//AAAALWF2Y0MBQsAK/+EAFWdCwArd7ARAAAADAEAAAAMAg8SJ4AEABWjODyyAAAAAEHBhc3AAAAABAAAAAQAAABRidHJ0AAAAAAAAAHgAAAAAAAAAGHN0dHMAAAAAAAAAAQAAAAEAAEAAAAAAHHN0c2MAAAAAAAAAAQAAAAEAAAABAAAAAQAAABRzdHN6AAAAAAAAAA8AAAABAAAAFHN0Y28AAAAAAAAAAQAABV4AAAJBdHJhawAAAFx0a2hkAAAAAwAAAAAAAAAAAAAAAgAAAAAAAB9AAAAAAAAAAAAAAAABAQAAAAABAAAAAAAAAAAAAAAAAAAAAQAAAAAAAAAAAAAAAAAAQAAAAAAAAAAAAAAAAAAAJGVkdHMAAAAcZWxzdAAAAAAAAAABAAAfQAAABAAAAQAAAAABuW1kaWEAAAAgbWRoZAAAAAAAAAAAAAAAAAAAH0AAACQAVcQAAAAAAC1oZGxyAAAAAAAAAABzb3VuAAAAAAAAAAAAAAAAU291bmRIYW5kbGVyAAAAAWRtaW5mAAAAEHNtaGQAAAAAAAAAAAAAACRkaW5mAAAAHGRyZWYAAAAAAAAAAQAAAAx1cmwgAAAAAQAAAShzdGJsAAAAfnN0c2QAAAAAAAAAAQAAAG5tcDRhAAAAAAAAAAEAAAAAAAAAAAABABAAAAAAH0AAAAAAADZlc2RzAAAAAAOAgIAlAAIABICAgBdAFQAAAAAAH0AAAAD6BYCAgAUViFblAAaAgIABAgAAABRidHJ0AAAAAAAAH0AAAAD6AAAAGHN0dHMAAAAAAAAAAQAAAAkAAAQAAAAAKHN0c2MAAAAAAAAAAgAAAAEAAAABAAAAAQAAAAIAAAAIAAAAAQAAABRzdHN6AAAAAAAAAAQAAAAJAAAAGHN0Y28AAAAAAAAAAgAABVoAAAVtAAAAGnNncGQBAAAAcm9sbAAAAAIAAAAB//8AAAAcc2JncAAAAAByb2xsAAAAAQAAAAkAAAABAAAAPXVkdGEAAAA1bWV0YQAAAAAAAAAhaGRscgAAAAAAAAAAbWRpcmFwcGwAAAAAAAAAAAAAAAAIaWxzdAAAAAhmcmVlAAAAO21kYXQAACAHAAAAC2WIhAS8mKAAOKOAAAAgBwAAIAcAACAHAAAgBwAAIAcAACAHAAAgBwAAIAc='],
  ['video/webm', 'data:video/webm;base64,GkXfo59ChoEBQveBAULygQRC84EIQoKEd2VibUKHgQRChYECGFOAZwEAAAAAAATwEU2bdLpNu4tTq4QVSalmU6yBoU27i1OrhBZUrmtTrIHGTbuMU6uEElTDZ1OsggGUTbuMU6uEHFO7a1OsggTa7AEAAAAAAABZAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAVSalmoCrXsYMPQkBNgIRMYXZmV0GETGF2ZkSJiECPgAAAAAAAFlSua0DIrgEAAAAAAABO14EBc8WIAAAAAAAAAAGcgQAitZyDdW5kiIEAhoVWX1ZQOIOBASPjg4Q7msoA4JCwgRC6gRCagQJVsIRVuYEBVe6BAOwBAAAAAAAAAgAArgEAAAAAAABo14ECc8WIAAAAAAAAAAKcgQAitZyDdW5kiIEAhoZBX09QVVNWqoNjLqBWu4QExLQAg4ECI+ODhAExLQDhkZ+BAbWIQOdwAAAAAABiZIEQVe6BAGOik09wdXNIZWFkAQE4AYC7AAAAAAASVMNnQKFzc81jwItjxYgAAAAAAAAAAWfImEWjh0VOQ09ERVJEh4tMYXZjIGxpYnZweGfIoUWjiERVUkFUSU9ORIeTMDA6MDA6MDEuMDAwMDAwMDAwAHNzzmPAi2PFiAAAAAAAAAACZ8iZRaOHRU5DT0RFUkSHjExhdmMgbGlib3B1c2fIoUWjiERVUkFUSU9ORIeTMDA6MDA6MDEuMDA4MDAwMDAwAB9DtnVCmeeBAKOLggAAgAgL5jsjq2Cjo4EAAIAQAgCdASoQABAAAEcIhYWImYSIAgIADA1gAP7/q1CAo4qCABWACAissw7Go4qCACmACAissw7Go4qCAD2ACAissw7Go4qCAFGACAissw7Go4qCAGWACAissw7Go4qCAHmACAissw7Go4qCAI2ACAissw7Go4qCAKGACAissw7Go4qCALWACAissw7Go4qCAMmACAissw7Go4qCAN2ACAissw7Go4qCAPGACAissw7Go4qCAQWACAissw7Go4qCARmACAissw7Go4qCAS2ACAissw7Go4qCAUGACAissw7Go4qCAVWACAissw7Go4qCAWmACAissw7Go4qCAX2ACAissw7Go4qCAZGACAissw7Go4qCAaWACAissw7Go4qCAbmACAissw7Go4qCAc2ACAissw7Go4qCAeGACAissw7Go4qCAfWACAissw7Go4qCAgmACAissw7Go4qCAh2ACAissw7Go4qCAjGACAissw7Go4qCAkWACAissw7Go4qCAlmACAissw7Go4qCAm2ACAissw7Go4qCAoGACAissw7Go4qCApWACAissw7Go4qCAqmACAissw7Go4qCAr2ACAissw7Go4qCAtGACAissw7Go4qCAuWACAissw7Go4qCAvmACAissw7Go4qCAw2ACAissw7Go4qCAyGACAissw7Go4qCAzWACAissw7Go4qCA0mACAissw7Go4qCA12ACAissw7Go4qCA3GACAissw7Go4qCA4WACAissw7Go4qCA5mACAissw7Go4qCA62ACAissw7Go4qCA8GACAissw7Go4qCA9WACAissw7GoJahioID6QAICKyzDsabgQd1ooQAzf5gHFO7a5G7j7OBALeK94EB8YICO/CBEA=='],
];
let awakeClip = null;
function keepAwake(event) {
  if (document.hidden || sync.locked) return;
  if (navigator.wakeLock) lockScreen(!!event);
  else playClip(!!event);
}
async function lockScreen(tapped) {
  if (wakeLock || wakeLockPending) return;
  wakeLockPending = true;
  let gotLock = false;
  try {
    const lock = await navigator.wakeLock.request('screen');
    if (document.hidden) {
      if (typeof lock.release === 'function') Promise.resolve(lock.release()).catch(() => {});
      return;
    }
    wakeLock = lock;
    gotLock = true;
    if (awakeClip && !awakeClip.paused) awakeClip.pause();
    lock.addEventListener('release', () => {
      if (wakeLock === lock) wakeLock = null;
      showAwake();
    });
  } catch (e) { /* battery saver, certificate warning, or not allowed */ }
  finally {
    wakeLockPending = false;
  }
  if (gotLock) showAwake();
  else if (!document.hidden) playClip(tapped);
}
function playClip(tapped) {
  if (!awakeClip && tapped) {
    const clip = document.createElement('video');
    ['playsinline', 'webkit-playsinline', 'muted', 'loop'].forEach(a => clip.setAttribute(a, ''));
    clip.setAttribute('aria-hidden', 'true');
    Object.assign(clip, { className: 'keep-awake', defaultMuted: true, muted: true, loop: true, playsInline: true });
    if (typeof clip.addEventListener === 'function') {
      clip.addEventListener('play', showAwake);
      clip.addEventListener('pause', showAwake);
    }
    AWAKE_CLIP.forEach(([type, src]) => clip.appendChild(Object.assign(document.createElement('source'), { type, src })));
    document.body.appendChild(clip);
    awakeClip = clip;
  }
  if (awakeClip && awakeClip.paused) Promise.resolve(awakeClip.play()).catch(() => {}).then(showAwake);
  else showAwake();
}
// Lets the screen go dark: the page is hidden, or locked and has nothing to show.
function letSleep() {
  if (awakeClip) awakeClip.pause();
  const active = wakeLock;
  wakeLock = null;
  if (active && typeof active.release === 'function') Promise.resolve(active.release()).catch(() => {});
  showAwake();
}
function showAwake() {
  const on = !!wakeLock || !!(awakeClip && !awakeClip.paused);
  $('awake').textContent = on ? 'Screen stays on' : 'Tap once to keep the screen on';
}

// Tells lumap how bright the room is, where the browser has a light sensor (few do).
function watchRoomLight() {
  if (lightSensor || typeof AmbientLightSensor !== 'function') return;
  if (state.role !== 'full' && state.role !== 'room') return;
  try {
    const sensor = new AmbientLightSensor({ frequency: 0.5 });
    sensor.addEventListener('reading', () => {
      const lux = sensor.illuminance;
      if (!Number.isFinite(lux) || lux < 0) return;
      if (lastLux !== null && Math.abs(lux - lastLux) <= Math.max(5, lastLux * 0.15)) return;
      lastLux = lux;
      post('/api/light', { lux }, true);
    });
    sensor.addEventListener('error', () => sensor.stop());
    sensor.start();
    lightSensor = sensor;
  } catch (e) { /* no permission */ }
}

// ---- wiring ---------------------------------------------------------------------------

function bindShow() {
  document.querySelectorAll('.tab').forEach(btn => onTap(btn, () => switchTab(btn.dataset.tab)));
  bindCues();
  onTap($('put-back'), () => post('/api/put-back', {}, false, $('put-back')));
  onTap($('hands-toggle'), () => {
    setParam('/camera/hands', state.params['/camera/hands'] === false, $('hands-toggle'));
  });
  onTap($('record'), () => {
    if (!state.recording || confirm('Stop recording?')) setParam('/record/active', !state.recording, $('record'));
  });
  bindRange($('master'), '/show/master', $('master-pct'), null, true);
  $('board-pick').addEventListener('change', renderBoards);
  onTap($('board-send'), () => {
    sentField($('board-text'));
    setParam(`/source/${$('board-pick').value}/text`, $('board-text').value, $('board-send'));
  });
}

function bindPage() {
  bindLive();
  bindLink();
  document.addEventListener('keydown', sheetKeys);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      letSleep();
      dropInFlight(OUT_OF_SIGHT); // it would land when nobody looks
      closeStream();
      stopWaiting();
      stopFollowing();
      restPlay();
      cancelAllHolds();
    } else {
      sayUnsaid();
      sync.retry = 0;
      sync.waking = !sync.locked; // until the first state is here
      connect();
      // What the page shows is from before it slept: say so if lumap does not answer soon.
      sync.wakeTimer = setTimeout(() => {
        sync.wakeTimer = null;
        if (!sync.locked) offline('Reconnecting...');
      }, WAKE_MS);
      keepAwake();
    }
    syncViewTimer();
  });
  // The Wi-Fi came back: do not sit out the rest of a long wait.
  window.addEventListener('online', () => {
    if (sync.online || document.hidden) return;
    sync.retry = 0;
    connect();
  });
  document.addEventListener('pointerdown', keepAwake);
  document.addEventListener('click', keepAwake);
}

// ---- camera aiming marks overlay ------------------------------------------------------

const AIM_ARROWS = { left: '←', right: '→', up: '↑', down: '↓', back: '↔', none: '' };
let lastAimAnnouncement = '';

function aimShortWords(raw) {
  return String(raw || '').trim().split(/\s+/).filter(Boolean).slice(0, 4).join(' ');
}

// Renders steady seen dots, empty out-of-view rings, camera-perspective arrow, and <= 4 words
// onto `host` without HTML sinks. Reuses existing status node so screen readers hear changes once.
function renderAimOverlay(host, guide) {
  if (!host) return false;
  if (!guide || typeof guide !== 'object') {
    host.hidden = true;
    host.replaceChildren();
    lastAimAnnouncement = '';
    return false;
  }
  let box = host.querySelector('.aim-overlay');
  let grid;
  let arrow;
  let words;
  if (!box) {
    box = document.createElement('div');
    box.className = 'aim-overlay';
    box.setAttribute('role', 'region');
    box.setAttribute('aria-label', 'Camera aiming');
    grid = document.createElement('div');
    grid.className = 'aim-grid';
    arrow = document.createElement('div');
    arrow.className = 'aim-arrow';
    arrow.setAttribute('aria-hidden', 'true');
    words = document.createElement('div');
    words.className = 'aim-words';
    words.setAttribute('role', 'status');
    words.setAttribute('aria-live', 'polite');
    box.append(grid, arrow, words);
    host.replaceChildren(box);
  } else {
    grid = box.querySelector('.aim-grid');
    arrow = box.querySelector('.aim-arrow');
    words = box.querySelector('.aim-words');
  }
  box.className = guide.border_signal ? 'aim-overlay aim-got-it' : 'aim-overlay';
  const squares = Array.isArray(guide.squares) ? guide.squares : [];
  const marks = squares.map(sq => {
    const el = document.createElement('span');
    const seen = sq === 'seen' || sq === true;
    el.className = seen ? 'aim-dot seen' : 'aim-ring';
    el.setAttribute('aria-label', seen ? 'Square seen' : 'Square not seen');
    return el;
  });
  grid.replaceChildren(...marks);
  arrow.textContent = AIM_ARROWS[guide.arrow] || '';
  const nextWords = aimShortWords(guide.words);
  if (nextWords !== lastAimAnnouncement) {
    lastAimAnnouncement = nextWords;
    words.textContent = nextWords;
  }
  host.hidden = false;
  return true;
}

// Starts the page. remote-ask.js calls this once every script has loaded.
function boot() {
  bindShow();
  bindRoom();
  bindCompanion();
  bindGame();
  bindWindow();
  cancelBlackoutHold = bindHold($('blackout'),
    () => setParam('/show/blackout', !state.params['/show/blackout'], $('blackout')),
    () => state.params['/show/blackout'] ? 'Release the blackout?' : 'Black out the show?',
    () => state.params['/show/blackout'] ? 'Keep holding to release the blackout' : 'Keep holding to black out',
    undefined, BLACKOUT_SLIP_PX);
  bindPage();
  const invited = takeInvite();
  applyRole(readLink());
  switchTab(activeTab);
  if (invited) joinByInvite();
  else connect();
  keepAwake();
}
