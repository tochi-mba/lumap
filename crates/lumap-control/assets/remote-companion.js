// lumap phone remote: the Companion tab (its face, moods, words, cards, the wall pad and the
// live view, and the question it is waiting on). It loads after remote.js, whose state, sending and drawing helpers it uses, and
// before remote-ask.js, which starts the page.
'use strict';

let showCompanionView = false;
let viewTimer = null;
let viewAsking = false;
let viewUrl = '';
const BUSY_MS = 2000;
const DOMAIN_ID_PATHS = new Set([
  '/api/cue/go',
  '/api/cue/back',
  '/api/room/edge',
  '/remote/assistant/approve',
  '/api/pins/dismiss',
  '/api/ambient/atmospheres/recall',
  '/api/wall/item/action',
  '/api/pointer/phone',
]);
const pendingTaps = new Map();
let tapSeq = 0;

// ---- tap feedback ("sent" until lumap says how it went) ---------------------------------

function nextTapId() {
  tapSeq += 1;
  return `t-${tapSeq}-${Math.random().toString(36).slice(2, 8)}`;
}

function buttonLabelEl(btn) {
  // A button with a second line (the cue GO fades to) keeps it while the word says "sent".
  const word = btn.children && Array.from(btn.children).find(el => /\btap-word\b/.test(el.className));
  if (word) return word;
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
  const before = pendingTaps.get(target.dataset.tapId);
  if (before) {
    clearTimeout(before.timer);
    Object.assign(before, { late: true, quiet: true });
  }
  const name = target.tagName === 'BUTTON' ? target.dataset.prevText || nameOf(target).trim() : '';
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
  return { id, target, quiet, body: payload, headers, name };
}

function finishTap(tap) {
  clearTapVisual(tap.target, tap.id);
}

// lumap has the tap and will say how it went. When it takes long the page does not know, says
// so, and still listens: a tap that went through after all is confirmed.
function awaitTapDone(tap) {
  const entry = { target: tap.target, quiet: tap.quiet, name: tap.name, late: false };
  entry.timer = setTimeout(() => {
    entry.late = true;
    clearTapVisual(tap.target, tap.id);
    if (!tap.quiet) toast(NO_ANSWER, 'bad');
  }, BUSY_MS);
  pendingTaps.set(tap.id, entry);
}

function applyDone(payload) {
  if (!payload || typeof payload.id !== 'string') return;
  const entry = pendingTaps.get(payload.id);
  if (entry) {
    clearTimeout(entry.timer);
    pendingTaps.delete(payload.id);
    if (entry.settle) {
      entry.settle({ ok: payload.ok !== false, error: payload.error || '', said: true });
      return;
    }
    clearTapVisual(entry.target, payload.id);
    if (entry.quiet) return;
    if (payload.ok === false) toast(payload.error || 'Not done', 'bad');
    else if (entry.late) toast(entry.name ? `"${entry.name}" went through.` : 'It went through.');
  } else if (payload.ok === false && payload.error) {
    toast(payload.error, 'bad');
  }
}

function clearPendingTaps() {
  pendingTaps.forEach((entry, id) => {
    clearTimeout(entry.timer);
    clearTapVisual(entry.target, id);
    if (entry.settle) entry.settle({ ok: false, error: 'lumap was lost before it answered.' });
  });
  pendingTaps.clear();
}

// Asks lumap for something and gives back what came of it, `{ok, error, said}`, for a panel that
// draws its own answer. lumap takes a request first and says in a `done` event whether it did it,
// so the reply alone proves nothing. `said` is true when the answer is lumap's own, not this
// page's guess after no answer came. `onWait` is called when lumap takes long.
async function askLumap(url, body, onWait) {
  const id = nextTapId();
  const headers = { 'content-type': 'application/json', 'x-lumap-action-id': id };
  if (sync.clientId) headers['x-lumap-client'] = sync.clientId;
  // Listening starts before the asking: `done` can be here before the reply is.
  const outcome = new Promise(settle => {
    const entry = { target: null, quiet: true, name: '', late: false, settle };
    entry.timer = setTimeout(() => {
      entry.late = true;
      if (onWait) onWait();
    }, BUSY_MS);
    pendingTaps.set(id, entry);
  });
  const drop = () => {
    const entry = pendingTaps.get(id);
    if (entry) clearTimeout(entry.timer);
    pendingTaps.delete(id);
  };
  // Given up when the link drops or the page goes out of sight, so it never lands late.
  const flight = droppable(null);
  try {
    const res = await pageFetch(url, {
      method: 'POST', headers, body: JSON.stringify(body), ...(flight ? { signal: flight.signal } : {}),
    });
    // No stream to answer on, or a lumap that answers at once.
    if (res.status === 202) return await outcome;
    drop();
    if (res.ok) return { ok: true, error: '', said: true };
    const said = await res.json().catch(() => ({}));
    return { ok: false, error: (said && said.error) || `error ${res.status}`, said: res.status > 0 };
  } catch (e) {
    drop();
    return { ok: false, error: (flight && flight.why) || 'lumap cannot be reached.' };
  } finally {
    answered(flight);
  }
}

// ---- drawing --------------------------------------------------------------------------

function renderBoards() {
  const boards = Object.entries(state.params || {}).flatMap(([address, text]) => {
    const m = address.match(/^\/source\/(.+)\/text$/);
    return m && typeof text === 'string' ? [{ id: m[1], text }] : [];
  });
  const pick = $('board-pick'), ids = boards.map(b => b.id);
  [$('board-card').hidden, $('board-pick-row').hidden] = [!ids.length, ids.length < 2];
  showOptions(pick, ids.map(id => [id, id]));
  const board = boards.find(b => b.id === pick.value);
  if (board) showField($('board-text'), board.text, { key: board.id, what: 'This board' });
}

// The style packs lumap has, as it lists them (`style_packs`), after the default.
function renderPacks() {
  const packs = (Array.isArray(state.style_packs) ? state.style_packs : []).filter(p => p && p.name);
  showOptions($('ambient-style-pack'), [['none', 'Default'], ...packs.map(p => [p.name, p.label || p.name])]);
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
  $('ambient-friends').hidden = !a;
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
    syncList(atmoHost, list, item => item.id, now => {
      const btn = document.createElement('button');
      btn.className = 'chip';
      onTap(btn, () => post('/api/ambient/atmospheres/recall', { id: now().id }, false, btn));
      return btn;
    }, (btn, item) => setButtonText(btn, item.name || item.id || 'Atmosphere'));
  }
  const saveAtmoRow = $('ambient-save-atmo-row');
  if (saveAtmoRow) saveAtmoRow.hidden = !a;
  $('ambient-empty').hidden = !!a;
  $('scene-more-card').hidden = !a;
  $('ambient-presence-row').hidden = !(a && (a.presence_state || a.cannot_see));
  const presWord = a && a.cannot_see ? 'cannot see' : (a && a.presence_state) || '';
  const seeingSuffix = a && a.seeing_someone ? ' · I see someone' : '';
  $('ambient-presence').textContent = presWord ? `Presence: ${presWord}${seeingSuffix}` : '';
  $('ambient-override-row').hidden = !(a && a.override);
  $('ambient-override-line').textContent = a && a.override
    ? (a.override_line || 'You changed the scene by hand, so it does not change by itself.') : '';
  $('ambient-state').textContent = a ? (a.showing ? 'on the walls' : 'off') : '';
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
  showField($('ambient-style-pack'), a.style_pack || 'none');
  showRange('ambient-level', 'ambient-level-pct', '/ambient/level', a.level ?? 1);
  if (sound) {
    // One name, pressed while it is quiet: a name that changed too would say the opposite.
    setLit($('ambient-sound'), !a.sound);
    showRange('ambient-sound-level', 'ambient-sound-level-pct', '/ambient/sound_level', a.sound_level ?? 0.8);
  }
  setLit($('ambient-night'), !!a.night_active);
  // While a live show has the wall the wind-down waits for its end, and says so.
  const waits = String(a.night_phase || '').includes('waiting');
  setButtonText($('ambient-night'), a.night_active ? 'Good night: on' : 'Good night');
  const nightOn = waits ? 'Starts when the show ends' : 'Press again to end it';
  setText($('night-says'), a.night_active ? nightOn : 'Warm, dim walls');
  setLit($('ambient-friends'), !!a.friends);
  setButtonText($('ambient-friends'), a.friends ? 'Friends are here: on' : 'Friends are here');
  setText($('friends-says'), a.friends ? `Names only, ${a.friends}` : 'No messages on the wall, only names');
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

// How long a note has left, as its row says it.
function pinTimer(view) {
  if (view.due) return ' -- Due';
  if (typeof view.remaining_secs !== 'number' || !Number.isFinite(view.remaining_secs)) return '';
  const rem = Math.max(0, Math.ceil(view.remaining_secs));
  return rem >= 60 ? ` -- in ${Math.ceil(rem / 60)}m` : ` -- in ${rem}s`;
}

function makePin(now, view) {
  if (!view) {
    return Object.assign(document.createElement('div'), { className: 'empty', textContent: 'No notes pinned to any wall yet.' });
  }
  const row = Object.assign(document.createElement('div'), { className: 'row' });
  const dismiss = Object.assign(document.createElement('button'), { className: 'chip', textContent: 'Dismiss' });
  onTap(dismiss, () => post('/api/pins/dismiss', { id: now().pin.id }, false, dismiss));
  row.append(document.createElement('span'), dismiss);
  return row;
}

function renderPins() {
  const card = $('pins-card');
  const mp = state.memory_pins;
  const active = mp && Array.isArray(mp.pins) ? mp.pins.filter(view => view && view.pin && !view.pin.dismissed) : [];
  const surfaces = mp && Array.isArray(mp.surfaces) && mp.surfaces.length
    ? mp.surfaces
    : (Array.isArray(state.surface_names) ? state.surface_names : []);
  card.hidden = !mp || (!active.length && !surfaces.length);
  if (card.hidden) return;
  const wallNamed = id => ((state.room_surfaces || []).find(s => s.id === id) || {}).name || id;
  showOptions($('pin-surface'), (surfaces.length ? surfaces : ['']).map(s => [s, wallNamed(s) || 'First wall']));
  $('pins-count').textContent = active.length ? String(active.length) : '';
  const rows = active.length ? active : [null];
  syncList($('pins-list'), rows, view => (view ? `pin:${view.pin.id}` : 'none'), makePin, (row, view) => {
    if (!view) return;
    setText(row.children[0], `${view.pin.text} (${wallNamed(view.pin.surface_id)})${pinTimer(view)}`);
    row.children[1].setAttribute('aria-label', `Dismiss note ${view.pin.text}`);
  });
}

// The edges of the room the scans found, each a switch: pressed means lit. One lit by a surface
// somebody made themselves is shown and left alone.
function renderEdges() {
  const edges = Array.isArray(state.room_edges) ? state.room_edges : [];
  syncList($('edges'), edges, e => `${e.projector}:${e.id}`, now => {
    const b = document.createElement('button');
    b.classList.add('chip');
    onTap(b, () => {
      const e = now();
      post('/api/room/edge', { projector: e.projector, id: e.id, on: !e.on }, false, b);
    });
    return b;
  }, (b, e) => {
    b.disabled = !!e.yours;
    setButtonText(b, `${e.name}: ${e.on ? 'on' : 'off'}`);
    setLit(b, e.on);
  });
  const on = edges.filter(e => e.on).length;
  $('edges-state').textContent = on ? `${on} lit` : '';
  $('edges-card').hidden = !edges.length;
}

const MOMENT_WAITS = 'It is happening now. Press again when it is over.';

// The room effects on the wall that have a big moment: each a button with what will happen.
// While it happens the button says so, and a tap says why nothing more comes of it.
function renderMoments() {
  const moments = Array.isArray(state.moments) ? state.moments : [];
  const card = $('moments-card');
  // A show operator's link has no Room tab: the card stands on the Show tab for it.
  const [home, before] = state.role === 'show'
    ? [$('tab-show'), $('put-back-card')] : [$('edges-card').parentNode, $('edges-card')];
  if (card.parentNode !== home) home.insertBefore(card, before);
  syncList($('moments'), moments, m => m.id, (now, first) => {
    const row = document.createElement('div');
    row.className = 'row';
    const b = document.createElement('button');
    b.className = 'wide';
    const word = document.createElement('span');
    word.className = 'tap-word';
    const more = document.createElement('small');
    more.className = 'tap-more';
    b.append(word, more);
    onTap(b, () => setParam(`/source/${first.id}/moment`, true, b));
    row.append(b);
    return row;
  }, (row, m) => {
    const b = row.children[0];
    setButtonText(b, m.name);
    setText(b.children[1], m.busy ? 'Happening now' : m.says);
    b.setAttribute('aria-label', `Big moment of ${m.name}. ${m.says}`);
    setOff(b, m.busy ? MOMENT_WAITS : '');
  });
  $('moments-all').hidden = moments.length < 2;
  setOff($('moments-all'), moments.every(m => m.busy) ? MOMENT_WAITS : '');
  card.hidden = !moments.length;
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

// Every message says which question this page shows (0: none), so a "yes" typed or tapped here
// never answers one that came since.
function sendCompanionTellText(text, btn) {
  const open = openQuestion();
  return post('/api/companion/tell', { text, question: open ? open.id : 0 }, false, btn);
}

function renderCompanionTurns(c) {
  const host = $('companion-tell-turns');
  if (!host) return;
  const name = (c.name && String(c.name).trim()) || 'Companion';
  const title = $('companion-tell-title');
  if (title) title.textContent = `Talk to ${name}`;

  // In place, so a screen reader hears a new turn once and never the old ones again.
  const turns = Array.isArray(c.turns) ? c.turns.slice(-4) : [];
  syncList(host, turns, t => `${t.speaker}:${t.text}`, makeTurn, (item, t) => {
    const [who, body, undo, note] = item.children;
    setText(who, t.speaker === 'you' ? 'You: ' : `${name}: `);
    setText(body, t.text || '');
    undo.hidden = !t.can_undo || !!t.undone;
    undo.setAttribute('aria-label', `Undo ${t.undo_label || t.text || 'change'}`);
    note.hidden = !t.undone;
  });
}

// ---- the question it is waiting on ------------------------------------------------------

const ASK_LAPSES_MS = 60000; // lumap gives the question up after a minute
const ASK_SETTLE_MS = 800; // a thumb already on its way down does not answer a question that just came
const question = { key: null, at: 0, answered: false, timer: null };

// What lumap waits for an answer to, `{id, text}`, or null. lumap says so itself, so words that
// only look like a question never get a Yes.
function openQuestion() {
  const asked = state.companion && state.companion.question;
  return asked && asked.id ? asked : null;
}

const TOO_LATE = 'Too late: ask again.';

// What became of the question, once its card is gone. What was done is the companion's to say.
const sayAnswered = text => setText($('companion-question-after'), text);

function renderQuestion() {
  const box = $('companion-question');
  const asked = openQuestion();
  const key = asked ? `${asked.id}:${asked.text}` : null;
  if (key !== question.key) {
    if (question.timer !== null) clearTimeout(question.timer);
    // lumap may take a lapsed question away just before this page's own minute is over.
    if (key) sayAnswered('');
    else if (question.key && !question.answered && Date.now() - question.at > ASK_LAPSES_MS - 2000) sayAnswered(TOO_LATE);
    Object.assign(question, { key, at: Date.now(), answered: false, timer: null });
    if (key) question.timer = setTimeout(render, ASK_LAPSES_MS + 20);
  }
  const waits = !!asked && !question.answered && Date.now() - question.at < ASK_LAPSES_MS;
  box.hidden = !waits;
  $('companion-dot').hidden = !waits;
  if (!waits) {
    if (asked && !question.answered) sayAnswered(TOO_LATE);
    return;
  }
  // Only a phone lumap knows by name may say yes; lumap decides, this only spares a wasted tap.
  const known = typeof phoneIsKnown === 'function' ? phoneIsKnown() : null;
  setText($('companion-question-text'), String(asked.text));
  $('companion-question-buttons').hidden = known === false;
  $('companion-question-why').hidden = known !== false;
}

async function answerQuestion(yes) {
  const { key } = question;
  const asked = openQuestion();
  if (!key || !asked || question.answered || Date.now() - question.at < ASK_SETTLE_MS) return;
  if (Date.now() - question.at >= ASK_LAPSES_MS) {
    render();
    return;
  }
  question.answered = true;
  render();
  const went = await askLumap('/api/companion/tell', { text: yes ? 'yes' : 'no', question: asked.id });
  if (went.ok) {
    if (question.key === key || question.key === null) {
      sayAnswered(yes ? 'You said yes.' : 'You said no. Left as it was.');
    }
    return;
  }
  // lumap's own words when it took no answer: the question changed, lapsed or was answered.
  toast(went.said ? went.error : 'Your answer did not arrive. Look whether lumap still waits for one.', 'bad');
  if (question.key !== key) return;
  question.answered = false;
  render();
}

function makeTurn(_now, t) {
  const item = document.createElement('div');
  item.className = `ask-msg ${t.speaker === 'you' ? 'ask-you' : 'ask-ai'}`;
  const undo = Object.assign(document.createElement('button'), { className: 'chip', textContent: 'Undo' });
  onTap(undo, () => sendCompanionTellText('undo', undo));
  const note = Object.assign(document.createElement('span'), { className: 'muted', textContent: ' (undone)' });
  item.append(document.createElement('strong'), document.createElement('span'), undo, note);
  return item;
}

function renderCompanion() {
  ensureCompanionTellDom();
  const c = state.companion || {};
  const enable = $('companion-enable');
  setLit(enable, c.enabled);
  setButtonText(enable, c.enabled ? 'Companion: On' : 'Companion: Off');
  $('companion-placement').textContent = c.placement || '';
  renderCompanionTurns(c);
  renderQuestion();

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

// Asked for with a header of the page's own: lumap refuses it to a link or an <img>, which
// cannot send one. A refusal, or no answer, takes the last picture off the page.
async function refreshView() {
  if (viewAsking) return;
  viewAsking = true;
  let png = null;
  try {
    const res = await fetch('/api/companion/view.png', {
      cache: 'no-store', headers: { 'x-lumap-client': sync.clientId || 'page' },
    });
    if (res.ok) png = await res.blob();
  } catch (e) { /* the next one may come */ }
  viewAsking = false;
  showView(viewTimer === null ? null : png);
}

function showView(png) {
  const img = $('companion-view-img');
  if (viewUrl) URL.revokeObjectURL(viewUrl);
  viewUrl = png ? URL.createObjectURL(png) : '';
  if (viewUrl) img.src = viewUrl;
  else img.removeAttribute('src');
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
    viewTimer = setInterval(refreshView, 1000);
    refreshView();
  } else if (!on && viewTimer !== null) {
    clearInterval(viewTimer);
    viewTimer = null;
    showView(null);
  }
}

// ---- wiring ---------------------------------------------------------------------------

function bindCompanion() {
  ensureCompanionTellDom();
  onTap($('companion-yes'), () => answerQuestion(true));
  onTap($('companion-no'), () => answerQuestion(false));
  const tell = async () => {
    const input = $('companion-tell-text');
    const send = $('companion-tell-send');
    if (!input || !send) return;
    const text = input.value.trim();
    if (!text || send.disabled) return;
    send.disabled = true;
    try {
      const ok = await sendCompanionTellText(text, send);
      if (ok && input.value.trim() === text) input.value = ''; // `post` says why not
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

function bindRoom() {
  onTap($('moments-all'), () => setParam('/show/moment', true, $('moments-all')));
  const ambient = key => !!(state.ambient && state.ambient[key]);
  onTap($('ambient'), () => setParam('/ambient/on', !ambient('showing'), $('ambient')));
  onTap($('ambient-hold'), () => setParam('/ambient/hold', !ambient('held'), $('ambient-hold')));
  onTap($('ambient-enabled'), () => setParam('/ambient/enabled', !ambient('enabled'), $('ambient-enabled')));
  onTap($('ambient-sound'), () => setParam('/ambient/sound', !ambient('sound'), $('ambient-sound')));
  onTap($('ambient-resume'), () => setParam('/ambient/resume', true, $('ambient-resume')));
  onTap($('ambient-night'), () => setParam('/ambient/night', !ambient('night_active'), $('ambient-night')));
  onTap($('ambient-friends'), () => setParam('/ambient/friends', !ambient('friends'), $('ambient-friends')));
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
    post('/api/notify', { topic, title, body: $('notify-body').value.trim(), written: true }, false, $('notify-send'));
  });
  if (typeof bindPointer === 'function') bindPointer();
  if (typeof bindWallInventory === 'function') bindWallInventory();
  bindHome();
  bindPhoto();
}
