// lumap phone remote: live sync, roles, tabs, the thumb bar and every control but the Ask
// tab. remote-ask.js loads after this file, adds the Ask tab and starts the page with boot().
// No framework and no build step: lumap-control serves this file as it is.
'use strict';

const THROTTLE_MS = 60; // a dragged control sends at most this often, and always its last value
const HOLD_MS = 600; // how long Blackout must be held
const DRAG_HOLD_MS = 1500; // a control being dragged ignores the server this long after it last moved
const DRAG_GRACE_MS = 300; // and this long after it was let go
const STALE_MS = 8000; // lumap pings every 3 s; this long without a word is a dead link
const RETRY_MIN_MS = 500;
const RETRY_MAX_MS = 15000;
const POLL_MS = 1000; // only for a browser without EventSource
const TOAST_MS = 3500;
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

const state = {
  role: 'full', name: '', params: {}, cues: [], current: null, recording: false,
  ambient: null, companion: null, game: null, assistant: null,
};
const sync = {
  es: null, online: false, locked: false, retry: 0, retryTimer: null, watchdog: null,
  heardAt: 0, askSince: 0,
};
let activeTab = 'show';
let showCompanionView = false;
let viewTimer = null;
let steerTimer = null;
let lastLampMode = 'ambient';
let wakeLock = null;
let lightSensor = null;
let lastLux = null;

const $ = id => document.getElementById(id);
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

function toast(text, kind) {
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

// ---- sending --------------------------------------------------------------------------

// Sends one request and says so when it did not work. Resolves to whether it did.
async function post(url, body, quiet) {
  let res;
  try {
    res = await fetch(url, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(body ?? {}),
    });
  } catch (e) {
    if (!quiet) toast('Not sent: lumap cannot be reached', 'bad');
    return false;
  }
  if (res.ok) return true;
  if (res.status === 401) {
    lock();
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

function setParam(address, value) {
  return post('/api/param', { address, value });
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

function bindRange(input, address, pct, send) {
  input.addEventListener('input', () => {
    const v = parseFloat(input.value);
    if (pct) pct.textContent = formatPct(v);
    hold(address, DRAG_HOLD_MS);
    throttle(address, () => (send ? send(v) : setParam(address, v)));
  });
  RELEASES.forEach(name => {
    input.addEventListener(name, () => {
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
    act(event);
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
  sync.watchdog = null;
}

function online() {
  sync.online = true;
  sync.retry = 0;
  $('net-banner').hidden = true;
  $('pin-overlay').hidden = true;
}

function offline(text) {
  sync.online = false;
  const banner = $('net-banner');
  banner.textContent = text;
  banner.hidden = false;
  setStatus('offline');
}

// The link is not let in (any more): ask for the PIN and stop trying until it is given.
function lock() {
  closeStream();
  sync.locked = true;
  sync.online = false;
  $('net-banner').hidden = true;
  $('pin-overlay').hidden = false;
  setStatus('locked - enter PIN');
}

function lost(text) {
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
  on('ask', event => {
    if (typeof applyAsk === 'function') applyAsk(JSON.parse(event.data));
  });
  on('ping', () => {});
  on('bye', () => lost('lumap stopped the remote. Waiting for it...'));
  es.onerror = () => {
    if (sync.es === es) lost('Reconnecting...');
  };
  sync.watchdog = setInterval(() => {
    if (sync.es === es && Date.now() - sync.heardAt > STALE_MS) lost('Reconnecting...');
  }, 2000);
}

function applyState(s) {
  state.name = s.name || '';
  state.params = s.params || {};
  state.cues = s.cues || [];
  state.current = s.current ?? null;
  state.recording = !!s.recording;
  state.ambient = s.ambient || null;
  state.companion = s.companion || null;
  state.game = s.game || null;
  state.assistant = s.assistant || null;
  applyRole(s.role);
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
  // The thumb bar follows the tab: its own actions, and blackout wherever a show is run.
  document.querySelectorAll('.thumb-set').forEach(set => {
    set.hidden = set.dataset.for !== tab;
  });
  $('blackout').hidden = tab === 'game';
  stopSteer();
  cancelBlackoutHold(true);
  render();
}

// Reads the link this page was opened with. The token has become a cookie by now, so it is
// taken out of the address bar, the history and any screenshot of them.
function readLink() {
  const query = new URLSearchParams(location.search);
  const hint = query.get('role');
  const role = knownRole(hint) ? hint : 'full';
  if (query.has('token') && typeof history.replaceState === 'function') {
    history.replaceState(null, '', role === 'full' ? '/' : `/?role=${role}`);
  }
  return role;
}

// ---- drawing --------------------------------------------------------------------------

function syncControlsList(container, entries) {
  const wanted = new Set(entries.map(e => e.address));
  Array.from(container.children).forEach(child => {
    if (!wanted.has(child.dataset.address)) child.remove();
  });
  entries.forEach(({ address, label, value, toggleAddress, visible }) => {
    let row = Array.from(container.children).find(el => el.dataset.address === address);
    if (!row) {
      row = document.createElement('div');
      row.className = 'row';
      row.dataset.address = address;
      const visBtn = document.createElement('button');
      visBtn.className = 'vis';
      visBtn.setAttribute('aria-label', `${label} on or off`);
      onTap(visBtn, () => setParam(toggleAddress, state.params[toggleAddress] === false));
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
    visBtn.textContent = isOn ? 'On' : 'Off';
    visBtn.classList.toggle('off', !isOn);
    visBtn.classList.toggle('lit', isOn);
    if (!held(address)) {
      row.children[2].value = String(value);
      row.children[3].textContent = formatPct(value);
    }
  });
}

function syncCueList(container, cues, currentIndex) {
  const byId = new Map();
  Array.from(container.children).forEach(el => {
    if (el.dataset.cueId) byId.set(el.dataset.cueId, el);
  });
  const wanted = new Set(cues.map(c => c.id));
  byId.forEach((el, id) => {
    if (!wanted.has(id)) {
      el.remove();
      byId.delete(id);
    }
  });
  cues.forEach((c, i) => {
    let row = byId.get(c.id);
    if (!row) {
      row = document.createElement('div');
      row.className = 'cue';
      row.dataset.cueId = c.id;
      const meta = document.createElement('div');
      meta.className = 'cue-meta';
      const title = document.createElement('span');
      title.className = 'cue-title';
      const fade = document.createElement('small');
      fade.className = 'cue-fade';
      meta.append(title, fade);
      const goBtn = document.createElement('button');
      goBtn.textContent = 'GO';
      goBtn.className = 'chip';
      onTap(goBtn, () => post('/api/cue/go', { id: c.id }), 20);
      row.append(meta, goBtn);
      byId.set(c.id, row);
    }
    const isCurrent = i === currentIndex;
    row.classList.toggle('current', isCurrent);
    if (isCurrent) row.setAttribute('aria-current', 'step');
    else row.removeAttribute('aria-current');
    const titleEl = row.children[0].children[0];
    const fadeEl = row.children[0].children[1];
    const nextTitle = `${i + 1}. ${c.name || c.id}`;
    const nextFade = `${c.fade}s`;
    if (titleEl.textContent !== nextTitle) titleEl.textContent = nextTitle;
    if (fadeEl.textContent !== nextFade) fadeEl.textContent = nextFade;
    row.children[1].setAttribute('aria-label', `GO ${c.name || c.id}`);
    const expectedAt = container.children[i];
    if (expectedAt !== row) container.insertBefore(row, expectedAt || null);
  });
}

function renderChrome() {
  const dark = !!state.params['/show/blackout'];
  const bo = $('blackout');
  bo.classList.toggle('live', dark);
  bo.setAttribute('aria-pressed', dark ? 'true' : 'false');
  $('blackout-label').textContent = dark ? 'BLACKOUT ON - hold to release' : 'Hold to Blackout';
  const rec = $('record');
  rec.classList.toggle('live', state.recording);
  rec.textContent = state.recording ? 'REC - Stop' : 'Record';
  if (sync.online) setStatus(state.name || 'connected');
  $('room-dot').hidden = !(state.ambient && state.ambient.showing);
  $('game-dot').hidden = !(state.game && state.game.active);
}

function renderShow() {
  const p = state.params;
  showRange('master', 'master-pct', '/show/master', p['/show/master'] ?? 1);
  const outputs = [];
  const surfaces = [];
  Object.entries(p).forEach(([address, value]) => {
    const id = address.split('/')[2];
    if (address.startsWith('/output/') && address.endsWith('/brightness')) {
      const toggleAddress = `/output/${id}/enabled`;
      outputs.push({ address, label: id, value, toggleAddress, visible: p[toggleAddress] });
    } else if (address.startsWith('/surface/') && address.endsWith('/opacity')) {
      const toggleAddress = `/surface/${id}/visible`;
      surfaces.push({ address, label: id, value, toggleAddress, visible: p[toggleAddress] });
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

// ---- message boards: the show's Message board widgets, by their text parameter ----------

const BOARD_TEXT = /^\/source\/(.+)\/text$/;
const boardSeen = new Map();

function renderBoards() {
  const boards = Object.entries(state.params || {})
    .map(([address, value]) => [address.match(BOARD_TEXT), value])
    .filter(([m, value]) => m && typeof value === 'string')
    .map(([m, value]) => ({ id: m[1], text: value }));
  $('board-card').hidden = boards.length === 0;
  const pick = $('board-pick');
  $('board-pick-row').hidden = boards.length < 2;
  const ids = boards.map(b => b.id);
  if ([...pick.children].map(o => o.value).join('\n') !== ids.join('\n')) {
    const keep = pick.value;
    pick.replaceChildren(...ids.map(id => {
      const option = document.createElement('option');
      option.value = id;
      option.textContent = id;
      return option;
    }));
    pick.value = keep;
  }
  if (!ids.includes(pick.value) && ids.length) pick.value = ids[0];
  const board = boards.find(b => b.id === pick.value) || boards[0];
  const box = $('board-text');
  // What the wall says shows in the box, unless someone is typing in it.
  if (board && document.activeElement !== box && boardSeen.get(board.id) !== board.text) {
    boardSeen.set(board.id, board.text);
    box.value = board.text;
  }
}

function bindBoards() {
  $('board-pick').addEventListener('change', () => {
    boardSeen.clear();
    renderBoards();
  });
  onTap($('board-send'), () => {
    const id = $('board-pick').value;
    if (id) setParam(`/source/${id}/text`, $('board-text').value);
  });
}

function renderAmbient() {
  const a = state.ambient;
  const sound = !!(a && a.has_sound);
  $('ambient').hidden = !a;
  $('ambient-hold').hidden = !a;
  $('ambient-enabled').hidden = !a;
  $('ambient-level-row').hidden = !a;
  $('ambient-pack-row').hidden = !a;
  $('ambient-sound').hidden = !sound;
  $('ambient-sound-level-row').hidden = !sound;
  $('ambient-empty').hidden = !!a;
  $('ambient-state').textContent = a ? (a.showing ? 'live' : 'idle') : '';
  if (!a) return;
  const ambient = $('ambient');
  ambient.classList.toggle('lit', !!a.showing);
  ambient.textContent = a.showing
    ? 'Ambient on - dismiss'
    : a.next_in != null ? `Ambient back in ${Math.ceil(a.next_in)}s` : 'Show ambient';
  $('ambient-hold').classList.toggle('lit', !!a.held);
  $('ambient-enabled').classList.toggle('lit', !!a.enabled);
  $('ambient-style-pack').value = a.style_pack || 'none';
  showRange('ambient-level', 'ambient-level-pct', '/ambient/level', a.level ?? 1);
  if (sound) {
    $('ambient-sound').classList.toggle('lit', !!a.sound);
    $('ambient-sound').textContent = a.sound ? 'Ambient sound: On' : 'Ambient sound: Muted';
    showRange('ambient-sound-level', 'ambient-sound-level-pct', '/ambient/sound_level', a.sound_level ?? 0.8);
  }
}

// The lamp's colour as #rrggbb: the one value lumap publishes, or its three channels.
function lampHex(p) {
  const rgb = p['/lightbar/rgb'];
  if (typeof rgb === 'string' && /^#[0-9a-f]{6}$/i.test(rgb)) return rgb.toLowerCase();
  const byte = (v, fallback) => {
    const unit = typeof v === 'number' ? v : fallback;
    return Math.max(0, Math.min(255, Math.round(unit * 255))).toString(16).padStart(2, '0');
  };
  return `#${byte(p['/lightbar/r'], 232 / 255)}${byte(p['/lightbar/g'], 111 / 255)}${byte(p['/lightbar/b'], 44 / 255)}`;
}

function renderLamp() {
  const p = state.params;
  const dark = !!p['/show/blackout'];
  $('lamp-blackout-note').hidden = !dark;
  $('lamp-controls').classList.toggle('dimmed', dark);
  $('lamp-state').textContent = dark ? 'blackout' : '';
  const mode = String(p['/lightbar/mode'] || '');
  let wire = '';
  document.querySelectorAll('#lamp-modes button').forEach(btn => {
    const match = btn.dataset.modeLabel === mode || btn.dataset.modeWire === mode;
    btn.classList.toggle('lit', match);
    if (match) wire = btn.dataset.modeWire;
  });
  if (wire && wire !== 'off') lastLampMode = wire;
  const thumb = $('thumb-lamp');
  thumb.textContent = wire === 'off' ? 'Lamp on' : 'Lamp off';
  thumb.dataset.next = wire === 'off' ? lastLampMode : 'off';
  const effect = String(p['/lightbar/effect'] || '');
  document.querySelectorAll('#lamp-effects button').forEach(btn => {
    btn.classList.toggle('lit', btn.dataset.effectLabel === effect || btn.dataset.effectWire === effect);
  });
  showRange('lamp-brightness', 'lamp-brightness-pct', '/lightbar/brightness', p['/lightbar/brightness'] ?? 1);
  if (!held('/lightbar/rgb')) {
    const hex = lampHex(p);
    $('lamp-color').value = hex;
    $('lamp-color-hex').textContent = hex;
  }
}

function placeDot(dot, point) {
  dot.hidden = !Array.isArray(point);
  if (Array.isArray(point)) {
    dot.style.left = `${point[0] * 100}%`;
    dot.style.top = `${point[1] * 100}%`;
  }
}

function renderCompanion() {
  const c = state.companion || {};
  const enable = $('companion-enable');
  enable.classList.toggle('lit', !!c.enabled);
  enable.textContent = c.enabled ? 'Companion: On' : 'Companion: Off';
  $('companion-placement').textContent = c.placement || '';
  document.querySelectorAll('#companion-moods button').forEach(btn => {
    btn.classList.toggle('lit', btn.dataset.mood === c.mood);
  });
  const zones = $('companion-pad-zones');
  zones.replaceChildren();
  (c.dead_zones || []).forEach(zone => {
    if (!Array.isArray(zone.rect) || zone.rect.length < 4) return;
    const el = document.createElement('div');
    el.className = 'pad-zone';
    el.style.left = `${zone.rect[0] * 100}%`;
    el.style.top = `${zone.rect[1] * 100}%`;
    el.style.width = `${zone.rect[2] * 100}%`;
    el.style.height = `${zone.rect[3] * 100}%`;
    zones.appendChild(el);
  });
  placeDot($('companion-pos-dot'), c.position);
  placeDot($('companion-target-dot'), c.target);
  syncViewTimer();
}

function refreshView() {
  $('companion-view-img').src = `/api/companion/view.png?t=${Date.now()}`;
}

// The live view is a picture asked for once a second, and only while someone can see it.
function syncViewTimer() {
  const on = showCompanionView && activeTab === 'companion' && !document.hidden
    && !!(state.companion && state.companion.enabled);
  const toggle = $('companion-view-toggle');
  toggle.classList.toggle('lit', showCompanionView);
  toggle.textContent = showCompanionView ? 'Live view: On' : 'Live view: Off';
  $('companion-view-img').hidden = !on;
  if (on && viewTimer === null) {
    refreshView();
    viewTimer = setInterval(refreshView, 1000);
  } else if (!on && viewTimer !== null) {
    clearInterval(viewTimer);
    viewTimer = null;
  }
}

function renderGame() {
  const g = state.game;
  let hud = 'Start Game Mode in lumap to steer from your phone.';
  if (g && g.active) {
    const stage = g.game_over ? ' - Game over' : g.waiting_launch ? ' - Ready to launch' : '';
    hud = g.builtin
      ? `Score ${g.score} - Lives ${g.lives} - Wave ${g.wave}${stage}`
      : 'External game (OSC gamepad active)';
  }
  $('game-hud').textContent = hud;
}

function render() {
  renderChrome();
  renderShow();
  renderBoards();
  renderAmbient();
  renderLamp();
  renderCompanion();
  renderGame();
  if (typeof renderAsk === 'function') renderAsk();
}

// ---- blackout: held, never brushed ---------------------------------------------------

const blackoutHold = { timer: null, touchedAt: -Infinity };

function startBlackoutHold() {
  if (blackoutHold.timer !== null) return;
  buzz(10);
  $('blackout').classList.add('holding');
  blackoutHold.timer = setTimeout(() => {
    blackoutHold.timer = null;
    $('blackout').classList.remove('holding');
    buzz([30, 40, 30]);
    setParam('/show/blackout', !state.params['/show/blackout']);
  }, HOLD_MS);
}

function cancelBlackoutHold(silent) {
  if (blackoutHold.timer === null) return;
  clearTimeout(blackoutHold.timer);
  blackoutHold.timer = null;
  $('blackout').classList.remove('holding');
  if (!silent) {
    toast(state.params['/show/blackout'] ? 'Keep holding to release the blackout' : 'Keep holding to black out');
  }
}

function bindBlackout() {
  const btn = $('blackout');
  btn.addEventListener('pointerdown', event => {
    event.preventDefault();
    blackoutHold.touchedAt = Date.now();
    startBlackoutHold();
  });
  btn.addEventListener('pointerup', () => {
    blackoutHold.touchedAt = Date.now();
    cancelBlackoutHold(false);
  });
  ['pointerleave', 'pointercancel', 'blur'].forEach(name => {
    btn.addEventListener(name, () => cancelBlackoutHold(true));
  });
  btn.addEventListener('contextmenu', event => event.preventDefault());
  btn.addEventListener('keydown', event => {
    if (event.key !== ' ' && event.key !== 'Enter') return;
    event.preventDefault();
    blackoutHold.touchedAt = Date.now();
    if (!event.repeat) startBlackoutHold();
  });
  btn.addEventListener('keyup', event => {
    if (event.key !== ' ' && event.key !== 'Enter') return;
    event.preventDefault();
    blackoutHold.touchedAt = Date.now();
    cancelBlackoutHold(false);
  });
  btn.addEventListener('click', () => {
    // The click that ends a press is part of the hold and does nothing more.
    if (Date.now() - blackoutHold.touchedAt < 1000) return;
    // A click nothing pressed first comes from a switch or a script, which cannot hold:
    // ask instead.
    const dark = !!state.params['/show/blackout'];
    if (confirm(dark ? 'Release the blackout?' : 'Black out the show?')) setParam('/show/blackout', !dark);
  });
}

// ---- keeping the phone awake, and what it can sense ------------------------------------

// Browsers only offer the Wake Lock API on https and localhost. Over plain http on the
// Wi-Fi it is not there and the phone's own screen timeout applies.
async function keepAwake() {
  if (wakeLock || document.hidden || !navigator.wakeLock) return;
  try {
    const lock = await navigator.wakeLock.request('screen');
    wakeLock = lock;
    lock.addEventListener('release', () => {
      if (wakeLock === lock) wakeLock = null;
    });
  } catch (e) { /* battery saver, or not allowed */ }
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

// ---- the game pad -------------------------------------------------------------------

function stopSteer() {
  if (steerTimer === null) return;
  clearInterval(steerTimer);
  steerTimer = null;
  post('/api/game/input', { steer: 0 }, true);
}

function bindSteer(id, dir) {
  const el = $(id);
  el.addEventListener('pointerdown', event => {
    event.preventDefault();
    stopSteer();
    buzz(8);
    post('/api/game/input', { steer: dir });
    steerTimer = setInterval(() => post('/api/game/input', { steer: dir }, true), 70);
  });
  ['pointerup', 'pointercancel', 'pointerleave', 'blur'].forEach(name => {
    el.addEventListener(name, stopSteer);
  });
}

// ---- pairing --------------------------------------------------------------------------

async function submitPin() {
  const input = $('pin-input');
  const error = $('pin-error');
  error.textContent = '';
  let res;
  try {
    res = await fetch('/api/pair', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ pin: input.value.trim() }),
    });
  } catch (e) {
    error.textContent = 'lumap cannot be reached';
    return;
  }
  if (res.ok) {
    input.value = '';
    sync.locked = false;
    $('pin-overlay').hidden = true;
    connect();
    return;
  }
  let why = '';
  try { why = (await res.json()).error || ''; } catch (e) { /* not JSON */ }
  error.textContent = why || 'Incorrect PIN';
}

// ---- wiring ---------------------------------------------------------------------------

function bindShow() {
  document.querySelectorAll('.tab').forEach(btn => onTap(btn, () => switchTab(btn.dataset.tab)));
  onTap($('go'), () => post('/api/cue/go', {}), 20);
  onTap($('stop-fade'), () => post('/api/cue/stop', {}), 12);
  onTap($('record'), () => {
    if (!state.recording || confirm('Stop recording?')) setParam('/record/active', !state.recording);
  });
  bindRange($('master'), '/show/master', $('master-pct'));
  bindBoards();
  $('pin-submit').addEventListener('click', submitPin);
  $('pin-input').addEventListener('keydown', event => {
    if (event.key === 'Enter') submitPin();
  });
}

function bindRoom() {
  const ambient = key => !!(state.ambient && state.ambient[key]);
  onTap($('ambient'), () => setParam('/ambient/on', !ambient('showing')));
  onTap($('ambient-hold'), () => setParam('/ambient/hold', !ambient('held')));
  onTap($('ambient-enabled'), () => setParam('/ambient/enabled', !ambient('enabled')));
  onTap($('ambient-sound'), () => setParam('/ambient/sound', !ambient('sound')));
  bindRange($('ambient-level'), '/ambient/level', $('ambient-level-pct'));
  bindRange($('ambient-sound-level'), '/ambient/sound_level', $('ambient-sound-level-pct'));
  $('ambient-style-pack').addEventListener('change', () => {
    const pack = $('ambient-style-pack').value;
    post('/api/ambient/style_pack', { pack: pack === 'none' ? null : pack });
  });
  document.querySelectorAll('#lamp-modes button').forEach(btn => {
    onTap(btn, () => setParam('/lightbar/mode', btn.dataset.modeWire));
  });
  document.querySelectorAll('#lamp-effects button').forEach(btn => {
    onTap(btn, () => setParam('/lightbar/effect', btn.dataset.effectWire));
  });
  onTap($('thumb-lamp'), () => setParam('/lightbar/mode', $('thumb-lamp').dataset.next || 'off'));
  bindRange($('lamp-brightness'), '/lightbar/brightness', $('lamp-brightness-pct'));
  // The colour goes as one value, so the lamp never shows a mix of the old and the new.
  const color = $('lamp-color');
  color.addEventListener('input', () => {
    const hex = color.value;
    $('lamp-color-hex').textContent = hex;
    hold('/lightbar/rgb', DRAG_HOLD_MS);
    throttle('/lightbar/rgb', () => setParam('/lightbar/rgb', hex));
  });
  RELEASES.forEach(name => {
    color.addEventListener(name, () => {
      flushThrottle('/lightbar/rgb');
      release('/lightbar/rgb');
    });
  });
  document.querySelectorAll('#lamp-swatches button').forEach(btn => {
    btn.style.background = btn.dataset.hex;
    onTap(btn, () => setParam('/lightbar/rgb', btn.dataset.hex));
  });
  onTap($('notify-send'), () => {
    const topic = $('notify-topic').value.trim() || 'alert';
    const title = $('notify-title').value.trim() || topic;
    post('/api/notify', { topic, title, body: $('notify-body').value.trim() });
  });
}

function bindCompanion() {
  onTap($('companion-enable'), () => {
    setParam('/companion/enabled', !(state.companion && state.companion.enabled));
  });
  onTap($('companion-view-toggle'), () => {
    showCompanionView = !showCompanionView;
    syncViewTimer();
  });
  document.querySelectorAll('#companion-moods button').forEach(btn => {
    onTap(btn, () => post('/api/companion/mood', { mood: btn.dataset.mood }));
  });
  const say = () => {
    const input = $('companion-say-text');
    const text = input.value.trim();
    if (!text) return;
    post('/api/companion/say', { text, speak: true });
    input.value = '';
  };
  onTap($('companion-say-send'), say);
  $('companion-say-text').addEventListener('keydown', event => {
    if (event.key === 'Enter') say();
  });
  onTap($('companion-card-send'), () => {
    const title = $('companion-card-title').value.trim();
    const body = $('companion-card-body').value.trim();
    if (title || body) post('/api/companion/card', { title, body });
  });
  onTap($('companion-card-clear'), () => post('/api/companion/card', { clear: true }));
  $('companion-pad').addEventListener('pointerdown', event => {
    const rect = $('companion-pad').getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return;
    const x = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
    const y = Math.min(1, Math.max(0, (event.clientY - rect.top) / rect.height));
    buzz(8);
    post('/api/companion/move', { x: Number(x.toFixed(3)), y: Number(y.toFixed(3)) });
  });
}

function bindGame() {
  bindRange($('game-pad'), 'game-pad', null, x => post('/api/game/input', { pointer_x: x }, true));
  bindSteer('game-left', -1);
  bindSteer('game-right', 1);
  onTap($('game-launch'), () => post('/api/game/input', { launch: true }), 20);
  onTap($('game-restart'), () => post('/api/game/input', { restart: true }));
}

function bindPage() {
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      closeStream();
      stopSteer();
      cancelBlackoutHold(true);
    } else {
      sync.retry = 0;
      connect();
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
}

// Starts the page. remote-ask.js calls this once every script has loaded.
function boot() {
  bindShow();
  bindRoom();
  bindCompanion();
  bindGame();
  bindBlackout();
  bindPage();
  applyRole(readLink());
  switchTab(activeTab);
  connect();
  keepAwake();
}
