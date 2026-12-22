// lumap phone remote: the Companion tab (its face, moods, words, cards, the wall pad and the
// live view) and the Game tab (the touch pad and Room Breaker's difficulty). It loads after remote.js, whose state, sending
// and drawing helpers it uses, and before remote-ask.js, which starts the page.
'use strict';

let showCompanionView = false;
let viewTimer = null;
let steerTimer = null;
let steerAxis = 'steer';
const BUSY_MS = 2000;
const DOMAIN_ID_PATHS = new Set([
  '/api/cue/go',
  '/api/room/edge',
  '/remote/assistant/approve',
  '/api/pins/dismiss',
  '/api/ambient/atmospheres/recall',
  '/api/wall/item/action',
  '/api/pointer/phone',
]);
const pendingTaps = new Map();
let tapSeq = 0;

// ---- tap feedback ("sent" until SSE done, or "lumap is busy" after 2 s) -----------------

function nextTapId() {
  tapSeq += 1;
  return `t-${tapSeq}-${Math.random().toString(36).slice(2, 8)}`;
}

function buttonLabelEl(btn) {
  const first = btn.children && btn.children.length === 1 && btn.children[0].tagName === 'SPAN'
    ? btn.children[0] : null;
  return first || btn;
}

function setButtonText(btn, text) {
  if (btn.dataset && btn.dataset.prevText !== undefined) {
    btn.dataset.prevText = text;
  } else {
    buttonLabelEl(btn).textContent = text;
  }
}

function clearTapVisual(target, expectedId) {
  if (!target || (expectedId && target.dataset.tapId !== expectedId)) return;
  delete target.dataset.tapId;
  target.classList.remove('sent');
  if (target.dataset.prevText !== undefined) {
    buttonLabelEl(target).textContent = target.dataset.prevText;
    delete target.dataset.prevText;
  }
  render();
}

function beginTap(url, body, target, quiet) {
  const id = nextTapId();
  const prevId = target.dataset.tapId;
  if (prevId && pendingTaps.has(prevId)) {
    clearTimeout(pendingTaps.get(prevId).timer);
    pendingTaps.delete(prevId);
  }
  target.dataset.tapId = id;
  if (target.tagName === 'BUTTON') {
    const labelEl = buttonLabelEl(target);
    if (target.dataset.prevText === undefined && labelEl.textContent.trim() !== '') {
      target.dataset.prevText = labelEl.textContent;
      labelEl.textContent = 'sent';
    }
    target.classList.add('sent');
  }
  const payload = { ...(body || {}) };
  if (DOMAIN_ID_PATHS.has(url)) payload.action_id = id;
  else payload.id = id;
  const headers = { 'x-lumap-action-id': id };
  if (sync.clientId) headers['x-lumap-client'] = sync.clientId;
  return { id, target, quiet, body: payload, headers };
}

function finishTap(tap) {
  clearTapVisual(tap.target, tap.id);
}

function awaitTapDone(tap) {
  const timer = setTimeout(() => {
    pendingTaps.delete(tap.id);
    clearTapVisual(tap.target, tap.id);
    if (!tap.quiet) toast('lumap is busy', 'bad');
  }, BUSY_MS);
  pendingTaps.set(tap.id, { target: tap.target, quiet: tap.quiet, timer });
}

function applyDone(payload) {
  if (!payload || typeof payload.id !== 'string') return;
  const entry = pendingTaps.get(payload.id);
  if (entry) {
    clearTimeout(entry.timer);
    pendingTaps.delete(payload.id);
    clearTapVisual(entry.target, payload.id);
    if (payload.ok === false && !entry.quiet) toast(payload.error || 'Not done', 'bad');
  } else if (payload.ok === false && payload.error) {
    toast(payload.error, 'bad');
  }
}

function clearPendingTaps() {
  pendingTaps.forEach((entry, id) => {
    clearTimeout(entry.timer);
    clearTapVisual(entry.target, id);
  });
  pendingTaps.clear();
}

// ---- drawing --------------------------------------------------------------------------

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
  $('ambient-night').hidden = !a;
  $('ambient-follower-pin').hidden = !(a && a.has_followers);
  $('ambient-grab').hidden = !(a && a.grab_enabled);
  const focusBtn = $('ambient-focus');
  if (focusBtn) {
    focusBtn.hidden = !a;
    if (a) {
      setLit(focusBtn, !!a.focus_active);
      setButtonText(focusBtn, a.focus_active ? 'Focus: On' : 'Focus mode');
    }
  }
  const atmoHost = $('ambient-custom-atmospheres');
  if (atmoHost) {
    const raw = a && Array.isArray(a.custom_atmospheres) ? a.custom_atmospheres : [];
    const list = raw.map(item => Array.isArray(item)
      ? { id: item[0], name: item[1] }
      : (item || {}));
    atmoHost.hidden = !a || !list.length;
    const want = list.map(item => `${item.id || ''}:${item.name || ''}`).join('\n');
    if (atmoHost.dataset.rendered !== want) {
      atmoHost.dataset.rendered = want;
      atmoHost.replaceChildren(...list.map(item => {
        const btn = document.createElement('button');
        btn.className = 'chip';
        btn.textContent = item.name || item.id || 'Atmosphere';
        onTap(btn, () => post('/api/ambient/atmospheres/recall', { id: item.id }, false, btn));
        return btn;
      }));
    }
  }
  const saveAtmoRow = $('ambient-save-atmo-row');
  if (saveAtmoRow) saveAtmoRow.hidden = !a;
  $('ambient-empty').hidden = !!a;
  $('ambient-presence-row').hidden = !(a && (a.presence_state || a.cannot_see));
  const presWord = a && a.cannot_see ? 'cannot see' : (a && a.presence_state) || '';
  const seeingSuffix = a && a.seeing_someone ? ' · I see someone' : '';
  $('ambient-presence').textContent = presWord ? `Presence: ${presWord}${seeingSuffix}` : '';
  $('ambient-override-row').hidden = !(a && a.override);
  $('ambient-override-line').textContent = a && a.override
    ? (a.override_line || 'Manual override active -- automation paused.') : '';
  $('ambient-state').textContent = a ? (a.showing ? 'live' : 'idle') : '';
  if (typeof renderPointer === 'function') renderPointer();
  if (typeof renderWallInventory === 'function') renderWallInventory();
  if (!a) return;
  const ambient = $('ambient');
  setLit(ambient, a.showing);
  setButtonText(ambient, a.showing
    ? 'Turn the scene off'
    : a.next_in != null ? `Scene comes back in ${Math.ceil(a.next_in)} s: now` : 'Show ambient');
  // Held means held off the wall, so the words say what the next press does.
  setLit($('ambient-hold'), a.held);
  setButtonText($('ambient-hold'), a.held ? 'Let the scene come back' : 'Keep the scene off');
  setLit($('ambient-enabled'), a.enabled);
  renderPacks();
  $('ambient-style-pack').value = a.style_pack || 'none';
  showRange('ambient-level', 'ambient-level-pct', '/ambient/level', a.level ?? 1);
  if (sound) {
    setLit($('ambient-sound'), a.sound);
    setButtonText($('ambient-sound'), a.sound ? 'Ambient sound: On' : 'Ambient sound: Muted');
    showRange('ambient-sound-level', 'ambient-sound-level-pct', '/ambient/sound_level', a.sound_level ?? 0.8);
  }
  setLit($('ambient-night'), !!a.night_active);
  // While a live show has the wall the wind-down waits for its end, and says so.
  const waits = String(a.night_phase || '').includes('waiting');
  const nightOn = waits ? a.night_phase : 'Wind-down: On';
  setButtonText($('ambient-night'), a.night_active ? nightOn : 'Evening wind-down');
  if (a.has_followers) {
    setLit($('ambient-follower-pin'), !!a.followers_pinned);
    setButtonText($('ambient-follower-pin'), a.followers_pinned ? 'Screens pinned' : 'Pin screens here');
  }
  if (a.grab_enabled) {
    setLit($('ambient-grab'), true);
    setButtonText($('ambient-grab'), a.grab_status || 'Grab: On');
  }
  if (typeof renderCompanion === 'function') renderCompanion();
}

let pinsRendered = '';
function renderPins() {
  const card = $('pins-card');
  const mp = state.memory_pins;
  const active = mp && Array.isArray(mp.pins) ? mp.pins.filter(view => view && view.pin && !view.pin.dismissed) : [];
  const surfaces = mp && Array.isArray(mp.surfaces) && mp.surfaces.length
    ? mp.surfaces
    : (Array.isArray(state.surface_names) ? state.surface_names : []);
  card.hidden = !mp || (!active.length && !surfaces.length);
  if (card.hidden) return;
  const select = $('pin-surface');
  const wantOpts = surfaces.length ? surfaces : [''];
  if ([...select.children].map(o => o.value).join('\n') !== wantOpts.join('\n')) {
    const keep = select.value;
    select.replaceChildren(...wantOpts.map(s => Object.assign(document.createElement('option'), { value: s, textContent: s || 'First wall' })));
    select.value = wantOpts.includes(keep) ? keep : wantOpts[0];
  }
  $('pins-count').textContent = active.length ? String(active.length) : '';
  const sig = JSON.stringify(active.map(v => [v.pin.id, v.pin.text, v.pin.surface_id, v.remaining_secs, v.due]));
  if (sig === pinsRendered) return;
  pinsRendered = sig;
  const list = $('pins-list');
  if (!active.length) {
    const empty = Object.assign(document.createElement('div'), { className: 'empty', textContent: 'No notes pinned to any wall yet.' });
    list.replaceChildren(empty);
    return;
  }
  list.replaceChildren(...active.map(view => {
    const p = view.pin;
    const row = Object.assign(document.createElement('div'), { className: 'row' });
    let timerSuffix = '';
    if (view.due) {
      timerSuffix = ' -- Due';
    } else if (typeof view.remaining_secs === 'number' && Number.isFinite(view.remaining_secs)) {
      const rem = Math.max(0, Math.ceil(view.remaining_secs));
      timerSuffix = rem >= 60 ? ` -- in ${Math.ceil(rem / 60)}m` : ` -- in ${rem}s`;
    }
    const label = Object.assign(document.createElement('span'), {
      textContent: `${p.text} (${p.surface_id})${timerSuffix}`,
    });
    const dismiss = Object.assign(document.createElement('button'), {
      className: 'chip',
      textContent: 'Dismiss',
    });
    dismiss.setAttribute('aria-label', `Dismiss note ${p.text}`);
    onTap(dismiss, () => post('/api/pins/dismiss', { id: p.id }, false, dismiss));
    row.append(label, dismiss);
    return row;
  }));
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
    onTap(b, () => post('/api/room/edge', { projector: e.projector, id: e.id, on: !e.on }, false, b));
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
  setButtonText(thumb, wire === 'off' ? 'Lamp on' : 'Lamp off');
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

function placeDot(dot, point) {
  dot.hidden = !Array.isArray(point);
  if (Array.isArray(point)) {
    dot.style.left = `${point[0] * 100}%`;
    dot.style.top = `${point[1] * 100}%`;
  }
}

function ensureCompanionTellDom() {
  // Static One-Box markup lives in remote.html (#companion-tell-section & #companion-more).
}

function sendCompanionTellText(text, btn) {
  return post('/api/companion/tell', { text }, true, btn);
}

function renderCompanionTurns(c) {
  const host = $('companion-tell-turns');
  if (!host) return;
  const name = (c.name && String(c.name).trim()) || 'Companion';
  const title = $('companion-tell-title');
  if (title) title.textContent = `Talk to ${name}`;

  const turns = Array.isArray(c.turns) ? c.turns.slice(-4) : [];
  host.replaceChildren();
  turns.forEach(t => {
    const item = document.createElement('div');
    item.className = `ask-msg ${t.speaker === 'you' ? 'ask-you' : 'ask-ai'}`;
    const who = document.createElement('strong');
    who.textContent = t.speaker === 'you' ? 'You: ' : `${name}: `;
    item.appendChild(who);
    const body = document.createElement('span');
    body.textContent = t.text || '';
    item.appendChild(body);
    if (t.can_undo && !t.undone) {
      const btn = document.createElement('button');
      btn.className = 'chip';
      btn.textContent = 'Undo';
      btn.setAttribute('aria-label', `Undo ${t.undo_label || t.text || 'change'}`);
      onTap(btn, () => sendCompanionTellText('undo', btn));
      item.appendChild(document.createTextNode(' '));
      item.appendChild(btn);
    } else if (t.undone) {
      const note = document.createElement('span');
      note.className = 'muted';
      note.textContent = ' (undone)';
      item.appendChild(note);
    }
    host.appendChild(item);
  });
}

function renderCompanion() {
  ensureCompanionTellDom();
  const c = state.companion || {};
  const enable = $('companion-enable');
  setLit(enable, c.enabled);
  setButtonText(enable, c.enabled ? 'Companion: On' : 'Companion: Off');
  $('companion-placement').textContent = c.placement || '';
  renderCompanionTurns(c);

  const line = $('companion-listener-line');
  if (line) {
    line.textContent = c.listener_line || 'Answers on this computer. Nothing is sent.';
  }
  const quiet = $('companion-quick-quiet');
  if (quiet) {
    setLit(quiet, !!c.quiet);
    setButtonText(quiet, c.quiet ? 'Wake up' : 'Quiet for an hour');
  }
  const hide = $('companion-quick-hide');
  if (hide) {
    const showing = c.ambient_showing !== false;
    setLit(hide, !showing);
    setButtonText(hide, showing ? 'Hide' : 'Show room');
  }
  const undoAll = $('companion-quick-undo-all');
  if (undoAll) {
    const n = Number(c.active_undo_count || 0);
    undoAll.hidden = n <= 0;
    if (n > 0) setButtonText(undoAll, `Undo what it did tonight (${n})`);
  }

  document.querySelectorAll('#companion-moods button').forEach(btn => {
    setLit(btn, btn.dataset.mood === c.mood);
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
  setLit(toggle, showCompanionView);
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
  let hud = 'No game is on. Start one on the computer, in Interactive.';
  if (g && g.active) {
    const stage = g.game_over ? ' - Game over' : g.waiting_launch ? ' - Ready to launch' : '';
    // lumap says each game's own score in a line; the numbers are for an older lumap.
    hud = g.builtin
      ? g.line || `Score ${g.score} - Lives ${g.lives} - Wave ${g.wave}${stage}`
      : 'External game (OSC gamepad active)';
  }
  $('game-hud').textContent = hud;
  $('game-title').textContent = (g && g.title) || 'Game pad';
  $('game-height').hidden = !(g && g.up_and_down);
  $('game-restart').classList.toggle('hold', !!(g && g.active && g.score > 0));
  // The games' difficulty, the same on every phone; Chill unless the show chose.
  $('game-difficulty-row').hidden = !g;
  const level = (g && g.difficulty) || 'chill';
  document.querySelectorAll('#game-difficulty button').forEach(btn => {
    const on = btn.dataset.difficulty === level;
    setLit(btn, on);
  });
  const hint = $('game-wifi-hint');
  if (hint) {
    hint.textContent = (g && g.wifi_hint) || '';
    hint.hidden = !(g && g.wifi_hint);
  }
  const pocketApi = globalThis.LumapPocket;
  if (pocketApi) {
    if (!state._gamePad && typeof pocketApi.createPlayerPad === 'function') {
      state._gamePad = pocketApi.createPlayerPad({
        fetch: globalThis.fetch ? globalThis.fetch.bind(globalThis) : undefined,
        navigator: globalThis.navigator,
        party: () => sync.party,
        onPacket: () => {},
      });
    }
    if (g && g.active && !g.self_seat && !state._gameJoinPending && state._gamePad && !state._gamePad.getSeat()) {
      state._gameJoinPending = true;
      state._gamePad.join().then(info => {
        state._gameJoinPending = false;
        if (info && typeof info.seat === 'number') state.self_seat = info.seat;
        if (info && typeof info.overflowed_to_crowd === 'boolean') state.overflowed_to_crowd = info.overflowed_to_crowd;
      }).catch(() => { state._gameJoinPending = false; });
    }
    const selfSeatNum = (g && typeof g.self_seat === 'number')
      ? g.self_seat
      : (typeof state.self_seat === 'number' ? state.self_seat : null);
    if (g && Array.isArray(g.seats) && g.seats.length > 0 && typeof pocketApi.applyGuestRoundControls === 'function') {
      const mySeat = selfSeatNum !== null
        ? (g.seats.find(s => s.seat === selfSeatNum) || null)
        : (state.role === 'full' ? g.seats[0] : null);
      pocketApi.applyGuestRoundControls({
        restartBtn: $('game-restart'),
        difficultyRow: $('game-difficulty-row'),
      }, state.role, g, mySeat);
    }
    if ($('game-private-hand') && typeof pocketApi.renderPlayerPrivateHand === 'function') {
      pocketApi.renderPlayerPrivateHand(
        $('game-private-hand'),
        state.player_hand || (g && g.private_hand) || null,
        selfSeatNum || 0,
        state.role,
        {
          doc: document,
          onSelectCard: card => post('/api/game/input', { card_id: card.id || card.label, action: 'select_card' }, true),
        },
      );
    }
  }
  const crowdHost = $('game-crowd-pad');
  const crowdApi = globalThis.LumapCrowdPad;
  if (crowdHost && crowdApi && typeof crowdApi.createCrowdPad === 'function') {
    if (!state._crowdPad) {
      state._crowdPad = crowdApi.createCrowdPad({
        fetch: globalThis.fetch ? globalThis.fetch.bind(globalThis) : undefined,
        navigator: globalThis.navigator,
        party: () => sync.party,
      });
    }
    const showCrowd = Boolean(g && g.active && (g.crowd || (Array.isArray(g.seats) && g.seats.length > 0)));
    crowdHost.hidden = !showCrowd;
    if (showCrowd) {
      const crowdState = Object.assign({
        round_id: 0,
        prompt: '',
        choices: null,
        votes: [0, 0],
        share_first: 0.5,
        seconds_left: 0,
        cheers: 0,
        crowd_count: Number(g.crowd_count || 0),
        overflowed_to_crowd: Boolean(state.overflowed_to_crowd),
        watching: false,
      }, g.crowd || {});
      state._crowdPad.render(crowdHost, crowdState, { doc: document });
    }
  }
}

// ---- the game pad -------------------------------------------------------------------

function stopSteer() {
  if (steerTimer === null) return;
  clearInterval(steerTimer);
  steerTimer = null;
  post('/api/game/input', { [steerAxis]: 0 }, true);
}

// `axis` is what the button pushes: 'steer' across, 'steer_y' up and down.
function bindSteer(id, dir, axis) {
  const el = $(id);
  el.addEventListener('pointerdown', event => {
    event.preventDefault();
    stopSteer();
    steerAxis = axis;
    buzz(8);
    post('/api/game/input', { [axis]: dir });
    steerTimer = setInterval(() => post('/api/game/input', { [axis]: dir }, true), 70);
  });
  ['pointerup', 'pointercancel', 'pointerleave', 'blur'].forEach(name => {
    el.addEventListener(name, stopSteer);
  });
}

// ---- wiring ---------------------------------------------------------------------------

function bindCompanion() {
  ensureCompanionTellDom();
  const tell = async () => {
    const input = $('companion-tell-text');
    const send = $('companion-tell-send');
    if (!input || !send) return;
    const text = input.value.trim();
    if (!text || send.disabled) return;
    send.disabled = true;
    try {
      const ok = await sendCompanionTellText(text, send);
      if (ok) {
        if (input.value.trim() === text) input.value = '';
      } else {
        toast('Not sent, try again', 'bad');
      }
    } finally {
      send.disabled = false;
    }
  };
  if ($('companion-tell-send')) onTap($('companion-tell-send'), tell);
  if ($('companion-tell-text')) {
    $('companion-tell-text').addEventListener('keydown', event => {
      if (event.key === 'Enter') tell();
    });
  }
  if ($('companion-quick-quiet')) {
    onTap($('companion-quick-quiet'), () => {
      const quiet = !!(state.companion && state.companion.quiet);
      sendCompanionTellText(quiet ? 'wake up' : 'quiet for an hour', $('companion-quick-quiet'));
    });
  }
  if ($('companion-quick-hide')) {
    onTap($('companion-quick-hide'), () => {
      const showing = !state.companion || state.companion.ambient_showing !== false;
      sendCompanionTellText(showing ? 'hide' : 'show the room', $('companion-quick-hide'));
    });
  }
  if ($('companion-quick-undo-all')) {
    onTap($('companion-quick-undo-all'), () => {
      sendCompanionTellText('undo all that', $('companion-quick-undo-all'));
    });
  }

  onTap($('companion-enable'), () => {
    setParam('/companion/enabled', !(state.companion && state.companion.enabled), $('companion-enable'));
  });
  onTap($('companion-view-toggle'), () => {
    showCompanionView = !showCompanionView;
    syncViewTimer();
  });
  document.querySelectorAll('#companion-moods button').forEach(btn => {
    onTap(btn, () => post('/api/companion/mood', { mood: btn.dataset.mood }, false, btn));
  });
  const say = async () => {
    const input = $('companion-say-text');
    const send = $('companion-say-send');
    const text = input.value.trim();
    if (!text || send.disabled) return;
    send.disabled = true;
    try {
      const ok = await post('/api/companion/say', { text, speak: true }, true, send);
      if (ok) {
        if (input.value.trim() === text) input.value = '';
      } else {
        toast('Not sent, try again', 'bad');
      }
    } finally {
      send.disabled = false;
    }
  };
  onTap($('companion-say-send'), say);
  $('companion-say-text').addEventListener('keydown', event => {
    if (event.key === 'Enter') say();
  });
  onTap($('companion-card-send'), () => {
    const title = $('companion-card-title').value.trim();
    const body = $('companion-card-body').value.trim();
    if (title || body) post('/api/companion/card', { title, body }, false, $('companion-card-send'));
  });
  onTap($('companion-card-clear'), () => post('/api/companion/card', { clear: true }, false, $('companion-card-clear')));
  $('companion-pad').addEventListener('pointerdown', event => {
    const rect = $('companion-pad').getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return;
    const x = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
    const y = Math.min(1, Math.max(0, (event.clientY - rect.top) / rect.height));
    buzz(8);
    post('/api/companion/move', { x: Number(x.toFixed(3)), y: Number(y.toFixed(3)) }, false, $('companion-pad'));
  });
}

function bindGame() {
  bindRange($('game-pad'), 'game-pad', null, x => post('/api/game/input', { pointer_x: x }, true));
  // The slider's right end is the top of the wall; lumap counts down from it.
  bindRange($('game-pad-y'), 'game-pad-y', null, y => post('/api/game/input', { pointer_y: 1 - y }, true));
  bindSteer('game-left', -1, 'steer');
  bindSteer('game-right', 1, 'steer');
  bindSteer('game-up', 1, 'steer_y');
  bindSteer('game-down', -1, 'steer_y');
  onTap($('game-launch'), () => post('/api/game/input', { launch: true }, false, $('game-launch')), 20);
  const needsHold = () => !!(state.game && state.game.active && state.game.score > 0);
  cancelRestartHold = bindHold(
    $('game-restart'),
    () => post('/api/game/input', { restart: true }, false, $('game-restart')),
    () => 'Clear the score and restart the game?',
    () => 'Keep holding to restart the game',
    needsHold,
  );
  onTap($('game-restart'), () => {
    if (!needsHold()) post('/api/game/input', { restart: true }, false, $('game-restart'));
  });
  document.querySelectorAll('#game-difficulty button').forEach(btn => {
    onTap(btn, () => setParam('/game/difficulty', btn.dataset.difficulty, btn));
  });
}

function bindRoom() {
  const ambient = key => !!(state.ambient && state.ambient[key]);
  onTap($('ambient'), () => setParam('/ambient/on', !ambient('showing'), $('ambient')));
  onTap($('ambient-hold'), () => setParam('/ambient/hold', !ambient('held'), $('ambient-hold')));
  onTap($('ambient-enabled'), () => setParam('/ambient/enabled', !ambient('enabled'), $('ambient-enabled')));
  onTap($('ambient-sound'), () => setParam('/ambient/sound', !ambient('sound'), $('ambient-sound')));
  onTap($('ambient-resume'), () => setParam('/ambient/resume', true, $('ambient-resume')));
  onTap($('ambient-night'), () => setParam('/ambient/night', !ambient('night_active'), $('ambient-night')));
  onTap($('ambient-follower-pin'), () => setParam('/ambient/follower/pin', !ambient('followers_pinned'), $('ambient-follower-pin')));
  onTap($('ambient-grab'), () => setParam('/ambient/grab', !ambient('grab_enabled'), $('ambient-grab')));
  if ($('ambient-focus')) {
    onTap($('ambient-focus'), () => setParam('/ambient/focus', !ambient('focus_active'), $('ambient-focus')));
  }
  const submitPin = () => {
    const text = $('pin-text').value.trim();
    if (!text) return;
    const surface = $('pin-surface').value || '';
    const ok = post('/api/pins', { surface, text }, false, $('pin-add'));
    if (ok && typeof ok.then === 'function') {
      ok.then(sent => { if (sent) $('pin-text').value = ''; });
    }
  };
  onTap($('pin-add'), submitPin);
  if ($('pin-text')) {
    $('pin-text').addEventListener('keydown', event => {
      if (event.key === 'Enter') submitPin();
    });
  }
  bindRange($('ambient-level'), '/ambient/level', $('ambient-level-pct'));
  bindRange($('ambient-sound-level'), '/ambient/sound_level', $('ambient-sound-level-pct'));
  $('ambient-style-pack').addEventListener('change', () => {
    const pack = $('ambient-style-pack').value;
    post('/api/ambient/style_pack', { pack: pack === 'none' ? null : pack }, false, $('ambient-style-pack'));
  });
  document.querySelectorAll('#lamp-modes button').forEach(btn => {
    onTap(btn, () => setParam('/lightbar/mode', btn.dataset.modeWire, btn));
  });
  document.querySelectorAll('#lamp-effects button').forEach(btn => {
    onTap(btn, () => setParam('/lightbar/effect', btn.dataset.effectWire, btn));
  });
  onTap($('thumb-lamp'), () => setParam('/lightbar/mode', $('thumb-lamp').dataset.next || 'off', $('thumb-lamp')));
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
    onTap(btn, () => setParam('/lightbar/rgb', btn.dataset.hex, btn));
  });
  onTap($('notify-send'), () => {
    const topic = $('notify-topic').value.trim() || 'alert';
    const title = $('notify-title').value.trim() || topic;
    post('/api/notify', { topic, title, body: $('notify-body').value.trim() }, false, $('notify-send'));
  });
  if (typeof bindPointer === 'function') bindPointer();
  if (typeof bindWallInventory === 'function') bindWallInventory();
}
