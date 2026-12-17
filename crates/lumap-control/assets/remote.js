// lumap phone remote: live sync, roles, tabs, the thumb bar and the Show and Room tabs.
// remote-companion.js (the Companion and Game tabs) loads after this file, then remote-ask.js,
// which adds the Ask tab and starts the page with boot().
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
  role: 'full', name: '', output_names: {}, surface_names: {}, has_lamp: undefined,
  params: {}, cues: [], current: null, recording: false,
  transport: null, ambient: null, companion: null, game: null, assistant: null, style_packs: null, room_edges: null,
  secure_port: null, wall: '',
};
const sync = {
  es: null, online: false, locked: false, retry: 0, retryTimer: null, watchdog: null,
  heardAt: 0, askSince: 0,
};
let activeTab = 'show';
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
  state.output_names = s.output_names || {};
  state.surface_names = s.surface_names || {};
  state.has_lamp = s.has_lamp;
  state.params = s.params || {};
  state.cues = s.cues || [];
  state.current = s.current ?? null;
  state.recording = !!s.recording;
  state.transport = s.transport || null;
  state.ambient = s.ambient || null;
  state.companion = s.companion || null;
  state.game = s.game || null;
  state.assistant = s.assistant || null;
  state.style_packs = s.style_packs || null;
  state.room_edges = s.room_edges || null;
  state.secure_port = s.secure_port || null;
  state.wall = s.wall || '';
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
  cancelAllHolds();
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
      const flip = () => setParam(toggleAddress, state.params[toggleAddress] === false);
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
    const visLabel = visBtn.querySelector?.('span') || visBtn;
    const isOn = visible !== false;
    visLabel.textContent = isOn ? 'On' : 'Off';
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
  rec.setAttribute('aria-pressed', String(!!state.recording));
  rec.textContent = state.recording ? 'REC - Stop' : 'Record';
  if (sync.online) setStatus(state.name || 'connected');
  $('wall-line').hidden = !state.wall;
  $('wall-line').textContent = state.wall;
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

// Seconds as the show clock reads them: 1:05, or 1:02:05 past an hour.
function formatClock(seconds) {
  const s = Math.max(0, Math.floor(Number.isFinite(seconds) ? seconds : 0));
  const two = n => String(n).padStart(2, '0');
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return h > 0 ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}

// A running show's place: Pause or Resume, and the bar to scrub it with.
function renderTransport() {
  const t = state.transport;
  $('thumb-pause').textContent = t?.paused ? 'Resume show' : 'Pause show';
  $('transport-card').hidden = !t;
  if (!t) return;
  const pause = $('transport-pause');
  pause.textContent = t.paused ? 'Resume show' : 'Pause show';
  setLit(pause, t.paused);
  const bar = $('transport-position');
  const length = Number.isFinite(t.length) && t.length > 0 ? t.length : null;
  bar.disabled = length === null;
  $('transport-length').textContent = length === null ? '' : formatClock(length);
  if (held('transport')) return;
  bar.max = String(length ?? 1);
  bar.value = String(Math.min(t.position || 0, length ?? 0));
  $('transport-time').textContent = formatClock(t.position);
}

const boardSeen = new Map(); // what each Message board widget said when last shown
function renderBoards() {
  const boards = Object.entries(state.params || {}).flatMap(([address, text]) => {
    const m = address.match(/^\/source\/(.+)\/text$/);
    return m && typeof text === 'string' ? [{ id: m[1], text }] : [];
  });
  const pick = $('board-pick'), box = $('board-text'), ids = boards.map(b => b.id);
  [$('board-card').hidden, $('board-pick-row').hidden] = [!ids.length, ids.length < 2];
  if ([...pick.children].map(o => o.value).join('\n') !== ids.join('\n')) {
    const keep = pick.value;
    pick.replaceChildren(...ids.map(id => Object.assign(document.createElement('option'), { value: id, textContent: id })));
    pick.value = ids.includes(keep) ? keep : (ids[0] || '');
  } else if (!ids.includes(pick.value) && ids.length) pick.value = ids[0];
  const board = boards.find(b => b.id === pick.value);
  if (board && document.activeElement !== box && boardSeen.get(board.id) !== board.text) {
    boardSeen.set(board.id, board.text); // what the wall says, unless someone is typing
    box.value = board.text;
  }
}
// The style packs lumap has, as it lists them (`style_packs`), after the default.
function renderPacks() {
  const pick = $('ambient-style-pack');
  const packs = (Array.isArray(state.style_packs) ? state.style_packs : []).filter(p => p && p.name);
  const want = [['none', 'Default'], ...packs.map(p => [p.name, p.label || p.name])];
  if ([...pick.children].map(o => `${o.value}=${o.textContent}`).join('\n') === want.map(w => w.join('=')).join('\n')) return;
  pick.replaceChildren(...want.map(([value, textContent]) => Object.assign(document.createElement('option'), { value, textContent })));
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
  $('ambient-presence-row').hidden = !(a && a.presence_state);
  $('ambient-presence').textContent = a && a.presence_state ? `Somebody in the room: ${a.presence_state}` : '';
  $('ambient-override-row').hidden = !(a && a.override);
  $('ambient-override-line').textContent = a && a.override
    ? (a.override_line || 'Manual override active -- automation paused.') : '';
  $('ambient-state').textContent = a ? (a.showing ? 'live' : 'idle') : '';
  if (!a) return;
  const ambient = $('ambient');
  setLit(ambient, a.showing);
  ambient.textContent = a.showing
    ? 'Turn the scene off'
    : a.next_in != null ? `Scene comes back in ${Math.ceil(a.next_in)} s: now` : 'Show ambient';
  // Held means held off the wall, so the words say what the next press does.
  setLit($('ambient-hold'), a.held);
  $('ambient-hold').textContent = a.held ? 'Let the scene come back' : 'Keep the scene off';
  setLit($('ambient-enabled'), a.enabled);
  renderPacks();
  $('ambient-style-pack').value = a.style_pack || 'none';
  showRange('ambient-level', 'ambient-level-pct', '/ambient/level', a.level ?? 1);
  if (sound) {
    setLit($('ambient-sound'), a.sound);
    $('ambient-sound').textContent = a.sound ? 'Ambient sound: On' : 'Ambient sound: Muted';
    showRange('ambient-sound-level', 'ambient-sound-level-pct', '/ambient/sound_level', a.sound_level ?? 0.8);
  }
}

// The edges of the room the scans found, each a switch: pressed means lit. One lit by a surface
// somebody made themselves is shown and left alone.
let edgesShown = '[]';
function renderEdges() {
  const edges = Array.isArray(state.room_edges) ? state.room_edges : [];
  if (JSON.stringify(edges) === edgesShown) return; // a button under a finger stays
  edgesShown = JSON.stringify(edges);
  $('edges').replaceChildren(...edges.map(e => {
    const b = Object.assign(document.createElement('button'), { textContent: `${e.name}: ${e.on ? 'on' : 'off'}`, disabled: !!e.yours });
    b.classList.add('chip');
    setLit(b, e.on);
    onTap(b, () => post('/api/room/edge', { projector: e.projector, id: e.id, on: !e.on }));
    return b;
  }));
  const on = edges.filter(e => e.on).length;
  $('edges-state').textContent = on ? `${on} lit` : '';
  $('edges-card').hidden = !edges.length;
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
  const hasLamp = state.has_lamp !== undefined
    ? !!state.has_lamp
    : (Object.keys(p).length === 0 || Object.keys(p).some(k => k.startsWith('/lightbar/')));
  $('lamp-card').hidden = !hasLamp;
  $('thumb-lamp').hidden = !hasLamp;
  const dark = !!p['/show/blackout'];
  $('lamp-blackout-note').hidden = !dark;
  $('lamp-controls').classList.toggle('dimmed', dark);
  $('lamp-state').textContent = dark ? 'blackout' : '';
  const mode = String(p['/lightbar/mode'] || '');
  let wire = '';
  document.querySelectorAll('#lamp-modes button').forEach(btn => {
    const match = btn.dataset.modeLabel === mode || btn.dataset.modeWire === mode;
    setLit(btn, match);
    if (match) wire = btn.dataset.modeWire;
  });
  if (wire && wire !== 'off') lastLampMode = wire;
  const thumb = $('thumb-lamp');
  thumb.textContent = wire === 'off' ? 'Lamp on' : 'Lamp off';
  thumb.dataset.next = wire === 'off' ? lastLampMode : 'off';
  const effect = String(p['/lightbar/effect'] || '');
  document.querySelectorAll('#lamp-effects button').forEach(btn => {
    setLit(btn, btn.dataset.effectLabel === effect || btn.dataset.effectWire === effect);
  });
  showRange('lamp-brightness', 'lamp-brightness-pct', '/lightbar/brightness', p['/lightbar/brightness'] ?? 1);
  if (!held('/lightbar/rgb')) {
    const hex = lampHex(p);
    $('lamp-color').value = hex;
    $('lamp-color-hex').textContent = hex;
  }
}

function render() {
  renderChrome();
  renderShow();
  renderTransport();
  renderBoards();
  renderAmbient();
  renderEdges();
  renderLamp();
  renderCompanion();
  renderGame();
  if (typeof renderAsk === 'function') renderAsk();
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

function bindHold(btn, action, question, hint, shouldHold = () => true) {
  let timer = null;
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
  if (document.hidden) return;
  if (navigator.wakeLock) lockScreen();
  else playClip(!!event);
}
async function lockScreen() {
  if (wakeLock) return;
  try {
    const lock = await navigator.wakeLock.request('screen');
    wakeLock = lock;
    lock.addEventListener('release', () => {
      if (wakeLock === lock) wakeLock = null;
      showAwake();
    });
  } catch (e) { /* battery saver, or not allowed */ }
  showAwake();
}
function playClip(tapped) {
  if (!awakeClip && tapped) {
    const clip = document.createElement('video');
    ['playsinline', 'webkit-playsinline', 'muted', 'loop', 'aria-hidden'].forEach(a => clip.setAttribute(a, ''));
    Object.assign(clip, { className: 'keep-awake', muted: true, loop: true, playsInline: true });
    AWAKE_CLIP.forEach(([type, src]) => clip.appendChild(Object.assign(document.createElement('source'), { type, src })));
    document.body.appendChild(clip);
    awakeClip = clip;
  }
  if (awakeClip && awakeClip.paused) Promise.resolve(awakeClip.play()).catch(() => {}).then(showAwake);
  else showAwake();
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
  cancelStopHold = bindHold($('stop-show'), () => post('/api/cue/stop', {}),
    () => 'Stop the show and music?', () => 'Keep holding to stop the show and music');
  onTap($('thumb-pause'), () => setParam(state.transport?.paused ? '/cue/resume' : '/cue/pause', true), 12);
  onTap($('record'), () => {
    if (!state.recording || confirm('Stop recording?')) setParam('/record/active', !state.recording);
  });
  bindRange($('master'), '/show/master', $('master-pct'));
  onTap($('transport-pause'), () => {
    const paused = !!(state.transport && state.transport.paused);
    setParam(paused ? '/cue/resume' : '/cue/pause', true);
  }, 12);
  // The bar shows the finger's place while it moves and seeks once, where it is let go.
  const bar = $('transport-position');
  bar.addEventListener('input', () => {
    hold('transport', DRAG_HOLD_MS);
    $('transport-time').textContent = formatClock(parseFloat(bar.value));
  });
  bar.addEventListener('change', () => {
    setParam('/cue/seek', parseFloat(bar.value));
    release('transport');
  });
  $('board-pick').addEventListener('change', () => { boardSeen.clear(); renderBoards(); });
  onTap($('board-send'), () => setParam(`/source/${$('board-pick').value}/text`, $('board-text').value));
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
  onTap($('ambient-resume'), () => setParam('/ambient/resume', true));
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

function bindPage() {
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      if (awakeClip) { awakeClip.pause(); showAwake(); }
      closeStream();
      stopSteer();
      cancelAllHolds();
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
  cancelBlackoutHold = bindHold($('blackout'),
    () => setParam('/show/blackout', !state.params['/show/blackout']),
    () => state.params['/show/blackout'] ? 'Release the blackout?' : 'Black out the show?',
    () => state.params['/show/blackout'] ? 'Keep holding to release the blackout' : 'Keep holding to black out');
  bindPage();
  applyRole(readLink());
  switchTab(activeTab);
  connect();
  keepAwake();
}
