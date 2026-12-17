// lumap phone remote: the Companion tab (its face, moods, words, cards, the wall pad and the
// live view) and the Game tab (the touch pad and Room Breaker's difficulty). It loads after remote.js, whose state, sending
// and drawing helpers it uses, and before remote-ask.js, which starts the page.
'use strict';

let showCompanionView = false;
let viewTimer = null;
let steerTimer = null;
let steerAxis = 'steer';

// ---- drawing --------------------------------------------------------------------------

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
  setLit(enable, c.enabled);
  enable.textContent = c.enabled ? 'Companion: On' : 'Companion: Off';
  $('companion-placement').textContent = c.placement || '';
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
  const say = async () => {
    const input = $('companion-say-text');
    const send = $('companion-say-send');
    const text = input.value.trim();
    if (!text || send.disabled) return;
    send.disabled = true;
    try {
      const ok = await post('/api/companion/say', { text, speak: true }, true);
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
  // The slider's right end is the top of the wall; lumap counts down from it.
  bindRange($('game-pad-y'), 'game-pad-y', null, y => post('/api/game/input', { pointer_y: 1 - y }, true));
  bindSteer('game-left', -1, 'steer');
  bindSteer('game-right', 1, 'steer');
  bindSteer('game-up', 1, 'steer_y');
  bindSteer('game-down', -1, 'steer_y');
  onTap($('game-launch'), () => post('/api/game/input', { launch: true }), 20);
  const needsHold = () => !!(state.game && state.game.active && state.game.score > 0);
  cancelRestartHold = bindHold(
    $('game-restart'),
    () => post('/api/game/input', { restart: true }),
    () => 'Clear the score and restart the game?',
    () => 'Keep holding to restart the game',
    needsHold,
  );
  onTap($('game-restart'), () => {
    if (!needsHold()) post('/api/game/input', { restart: true });
  });
  document.querySelectorAll('#game-difficulty button').forEach(btn => {
    onTap(btn, () => setParam('/game/difficulty', btn.dataset.difficulty));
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
