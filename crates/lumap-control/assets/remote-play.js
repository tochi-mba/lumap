// lumap phone remote: the Game tab. A phone watches until its person presses Play; then it has a
// seat, says which player it is, and sends what the pad and the buttons do until they leave, the
// round ends or the page is out of sight. It loads after remote.js, whose state and helpers it
// uses; the pad itself is LumapPocket's (remote-pocket.js), the crowd's card LumapCrowdPad's.
'use strict';

const SEAT_ASK_MS = 350; // lumap seats a phone just after it answers: ask then which seat it is
const SEAT_ASKS = 4;
const LEFT_MS = 1500; // a state read this soon after leaving may still name the old seat
const PAD_AGAIN_MS = 100; // a finger held still keeps pushing (lumap lets go after 200 ms)

const play = {
  pad: null, // LumapPocket's player pad: joins, counts packets, sends the heartbeat
  crowd: null,
  seat: null, // the player this phone is, from 1
  inLine: false, // every seat was taken: the next free one is this phone's
  joining: false,
  sending: false, // the heartbeat runs
  leftAt: -Infinity,
  seats: '', // the seats at the last look, to ask again when they change
  askTimer: null,
  note: '',
};

const inGame = () => play.seat !== null || play.inLine;
const gameOn = () => !!(state.game && state.game.active);

function playPad() {
  const api = globalThis.LumapPocket;
  if (!play.pad && api && typeof api.createPlayerPad === 'function') {
    play.pad = api.createPlayerPad({
      fetch: pageFetch,
      navigator: globalThis.navigator,
      party: () => sync.party,
    });
  }
  return play.pad;
}

// ---- the seat ---------------------------------------------------------------------------

async function takeSeat() {
  const pad = playPad();
  if (!pad || play.joining || inGame()) return;
  play.joining = true;
  play.note = '';
  renderGame();
  let info = null;
  try { info = await pad.join(); } catch (e) { /* said below */ }
  play.joining = false;
  if (sync.locked) {
    pad.stopHeartbeat();
    return;
  }
  if (!info) {
    play.note = sync.online ? 'lumap did not give this phone a seat. Press Play to try again.' : NOT_ASKED;
  } else {
    play.inLine = !!info.overflowed_to_crowd;
    play.seat = play.inLine ? null : info.seat;
    play.sending = true;
    // Two phones that press Play together are both told the same seat: ask who got it.
    askSeat(SEAT_ASKS);
    if (play.crowd && play.crowd.getState().watching) play.crowd.setWatch(false);
  }
  if (document.hidden) restPlay();
  renderGame();
}

// Reads which seat lumap says this phone has. Its stream was opened before it had one.
function askSeat(tries) {
  if (play.askTimer !== null) clearTimeout(play.askTimer);
  play.askTimer = setTimeout(async () => {
    play.askTimer = null;
    let fresh = null;
    try {
      const res = await pageFetch('/api/state');
      if (res.ok) fresh = await res.json();
    } catch (e) { /* the stream says when lumap is back */ }
    if (!inGame() || sync.locked || !fresh) return;
    const seat = fresh.game ? fresh.game.self_seat : null;
    if (Number.isInteger(seat)) {
      play.seat = seat;
      play.inLine = false;
    } else if (!play.inLine && tries > 1) {
      askSeat(tries - 1);
    } else {
      play.seat = null;
      play.inLine = true;
    }
    renderGame();
  }, SEAT_ASK_MS);
}

// The whole state came (the page opened, or lumap is back): it names this phone's seat. A phone
// that kept its seat plays on, one that was away too long is told, and has to press Play again.
function playFromState(game) {
  const seat = game ? game.self_seat : null;
  if (!playPad() || Date.now() - play.leftAt < LEFT_MS) return;
  if (Number.isInteger(seat)) {
    play.seat = seat;
    play.inLine = false;
  } else if (inGame() && !play.sending && !(game && game.game_over)) {
    endPlay('This phone was away too long, so its place was given back. Press Play to join again.');
  }
}

// Out of sight: nothing is sent. lumap waits for the phone, then gives its seat to another.
function restPlay() {
  stopSteer();
  liftPad();
  if (play.pad) play.pad.stopHeartbeat();
  play.sending = false;
}

function endPlay(note) {
  restPlay();
  if (play.askTimer !== null) clearTimeout(play.askTimer);
  Object.assign(play, { askTimer: null, seat: null, inLine: false, seats: '', note: note || '' });
}

// Gives the seat back at once, for the next person. The phone then watches and may vote.
async function leaveSeat() {
  endPlay('You left the game. Press Play to join again.');
  play.leftAt = Date.now();
  renderGame();
  const done = play.crowd ? await play.crowd.setWatch(true, play.pad.nextSeq()) : null;
  if (done && !done.ok) {
    play.note = 'lumap did not hear that you left. It frees the seat by itself in 20 seconds.';
    renderGame();
  }
}

// ---- drawing ----------------------------------------------------------------------------

// A colour in a word, so nobody needs to tell colours apart to know whose paddle is theirs.
function colourName(hex) {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex || '');
  if (!m) return '';
  const [r, g, b] = m.slice(1).map(v => parseInt(v, 16));
  const top = Math.max(r, g, b);
  const span = top - Math.min(r, g, b);
  if (span < 24) return top > 128 ? 'white' : 'grey';
  const sixth = top === r ? ((g - b) / span + 6) % 6 : top === g ? (b - r) / span + 2 : (r - g) / span + 4;
  const hue = sixth * 60;
  return [[12, 'red'], [42, 'orange'], [70, 'yellow'], [165, 'green'], [190, 'turquoise'], [255, 'blue'],
    [285, 'purple'], [340, 'pink'], [361, 'red']].find(([end]) => hue < end)[1];
}

function renderSeat(g) {
  const seats = (g && g.seats) || [];
  const mine = seats.find(s => s.seat === play.seat);
  const band = $('game-band');
  band.hidden = !inGame();
  if (mine) {
    band.style.borderLeftColor = mine.hex_color;
    $('game-seat').style.color = mine.hex_color;
  } else {
    band.style.borderLeftColor = '';
    $('game-seat').style.color = '';
  }
  setText($('game-seat'), play.inLine ? 'You are in line' : `You are Player ${play.seat}`);
  const colour = mine ? colourName(mine.hex_color) : '';
  let tells = colour ? `Your colour is ${colour}.` : '';
  if (play.inLine) tells = 'Every seat is taken. You get the next free one.';
  else if (g && g.game_over) tells = 'The round is over. You keep your seat for the next one.';
  setText($('game-seat-more'), tells);
  setText($('game-leave'), play.inLine ? 'Leave the line' : 'Leave game');
}

function renderPlay(g) {
  const pad = playPad();
  // Without the pad's script (an old page kept by the browser) the plain buttons still steer.
  const seated = !pad || play.seat !== null;
  if (pad && inGame()) {
    if (!gameOn()) endPlay('');
    const over = !!(g && g.game_over);
    if (over && play.sending) restPlay();
    if (!over && !play.sending && inGame() && !document.hidden && sync.online) {
      pad.startHeartbeat();
      play.sending = true;
    }
    const seats = ((g && g.seats) || []).map(s => s.seat).join();
    if (inGame() && play.seats && seats !== play.seats) askSeat(SEAT_ASKS);
    play.seats = seats;
  }
  if (!gameOn()) play.note = '';
  renderSeat(g);
  const off = gameOn() ? '' : 'No game is on. Start one on the computer, in Interactive.';
  $('game-play').hidden = !pad || inGame();
  setOff($('game-play'), off || (play.joining ? 'lumap is finding you a seat.' : ''));
  ['game-left', 'game-launch', 'game-right'].forEach(id => {
    $(id).hidden = !(seated && (!pad || gameOn()));
    setOff($(id), off);
  });
  $('game-drag').hidden = !(pad && play.seat !== null && gameOn());
  $('game-across').hidden = !!pad;
  $('game-height').hidden = !(g && g.up_and_down && seated);
  $('game-up-row').hidden = !!pad;
  setText($('game-drag-says'), g && g.pad_kind === 'tap'
    ? 'Tap here to play' : g && g.up_and_down ? 'Drag here to move' : 'Drag here to steer');
  const invite = pad && gameOn() && !inGame() ? 'Press Play to take a seat, or Watch to vote and cheer.' : '';
  setText($('game-note'), play.joining ? 'Finding you a seat...' : play.note || invite);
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
  renderPlay(g);
  const paused = !!(g && g.paused);
  const pausedBy = (g && g.paused_by) || '';
  const blackedOut = !!(state.params && state.params['/show/blackout']);
  const pausedNote = $('game-paused-note');
  pausedNote.hidden = !(gameOn() && paused);
  pausedNote.textContent = blackedOut
    ? 'Paused by Blackout. End Blackout to resume.'
    : pausedBy ? `Paused by ${pausedBy}.` : 'Game paused.';
  const pauseBtn = $('game-pause');
  pauseBtn.textContent = paused ? 'Resume game' : 'Pause game';
  setLit(pauseBtn, paused);
  setOff(pauseBtn, !gameOn()
    ? 'No game is on.'
    : blackedOut ? 'The room is blacked out. End Blackout first.' : '');
  $('game-restart').classList.add('hold');
  setOff($('game-restart'), gameOn() ? '' : 'No game is on.');
  // The games' difficulty, the same on every phone; Chill unless the show chose.
  $('game-difficulty-row').hidden = !g;
  const level = (g && g.difficulty) || 'chill';
  document.querySelectorAll('#game-difficulty button').forEach(btn => setLit(btn, btn.dataset.difficulty === level));
  $('game-wifi-hint').textContent = (g && g.wifi_hint) || '';
  $('game-wifi-hint').hidden = !(g && g.wifi_hint);
  renderRound(g);
  renderCrowd(g);
}

// What only the host or the owner may do, and this player's own cards.
function renderRound(g) {
  const pocketApi = globalThis.LumapPocket;
  if (!pocketApi) return;
  const mine = ((g && g.seats) || []).find(s => s.seat === play.seat) || null;
  if (typeof pocketApi.applyGuestRoundControls === 'function') {
    pocketApi.applyGuestRoundControls(
      {
        pauseBtn: $('game-pause'),
        restartBtn: $('game-restart'),
        difficultyRow: $('game-difficulty-row'),
      },
      state.role,
      g,
      mine,
    );
  }
  if (typeof pocketApi.renderPlayerPrivateHand === 'function') {
    pocketApi.renderPlayerPrivateHand(
      $('game-private-hand'),
      state.player_hand || (g && g.private_hand) || null,
      play.seat || 0,
      state.role,
      {
        doc: document,
        onSelectCard: card => sendGame({ card_id: card.id || card.label, action: 'select_card' }, true),
      },
    );
  }
}

// The crowd's card, for a phone that does not play.
function renderCrowd(g) {
  const host = $('game-crowd-pad');
  const api = globalThis.LumapCrowdPad;
  if (!api || typeof api.createCrowdPad !== 'function') return;
  if (!play.crowd) {
    play.crowd = api.createCrowdPad({
      ask: askLumap,
      fetch: pageFetch,
      navigator: globalThis.navigator,
      party: () => sync.party,
    });
  }
  const show = gameOn() && play.seat === null && !!(g.crowd || (g.seats && g.seats.length > 0));
  host.hidden = !show;
  if (!show) return;
  play.crowd.render(host, {
    round_id: 0, prompt: '', choices: null, votes: [0, 0], share_first: 0.5, seconds_left: 0, cheers: 0,
    crowd_count: Number(g.crowd_count || 0),
    watching: false,
    ...(g.crowd || {}),
    overflowed_to_crowd: play.inLine,
  }, { doc: document });
}

// ---- sending ----------------------------------------------------------------------------

// A press in the game. Once the pad has numbered a packet lumap takes only numbered ones.
function sendGame(body, quiet, target) {
  const numbered = play.pad && play.seat !== null ? { ...body, seq: play.pad.nextSeq() } : body;
  return post('/api/game/input', numbered, quiet, target);
}

let steerTimer = null;
let steerAxis = 'steer';

function stopSteer() {
  if (steerTimer === null) return;
  clearInterval(steerTimer);
  steerTimer = null;
  sendGame({ [steerAxis]: 0 }, true);
}

// `axis` is what the button pushes: 'steer' across, 'steer_y' up and down.
function bindSteer(id, dir, axis) {
  const el = $(id);
  el.addEventListener('pointerdown', event => {
    event.preventDefault();
    if (el.dataset.off) {
      toast(el.dataset.off);
      return;
    }
    stopSteer();
    steerAxis = axis;
    buzz(8);
    sendGame({ [axis]: dir });
    steerTimer = setInterval(() => sendGame({ [axis]: dir }, true), 70);
  });
  ['pointerup', 'pointercancel', 'pointerleave', 'blur'].forEach(name => {
    el.addEventListener(name, stopSteer);
  });
}

// ---- the drag pad -----------------------------------------------------------------------

const drag = { id: null, timer: null };

function liftPad() {
  if (drag.id === null) return;
  drag.id = null;
  clearInterval(drag.timer);
  play.pad.pointerUp();
  $('game-drag').classList.remove('held');
}

function bindDragPad() {
  const el = $('game-drag');
  const at = { x: 0, y: 0 };
  const kind = () => (state.game && state.game.up_and_down ? 'stick' : 'paddle');
  const push = () => play.pad.pointerMove(at.x, at.y, el.getBoundingClientRect(), kind());
  el.addEventListener('pointerdown', event => {
    event.preventDefault();
    if (drag.id !== null || !play.pad || play.seat === null) return;
    if (state.game && state.game.pad_kind === 'tap') {
      play.pad.pressAction();
      return;
    }
    drag.id = event.pointerId ?? 0;
    // The finger may slide off the pad and keep steering.
    try { el.setPointerCapture(event.pointerId); } catch (e) { /* an old browser */ }
    Object.assign(at, { x: event.clientX, y: event.clientY });
    el.classList.add('held');
    play.pad.pointerDown(at.x, at.y, el.getBoundingClientRect());
    drag.timer = setInterval(push, PAD_AGAIN_MS);
  });
  el.addEventListener('pointermove', event => {
    if (drag.id === null || (event.pointerId ?? 0) !== drag.id) return;
    Object.assign(at, { x: event.clientX, y: event.clientY });
    push();
  });
  ['pointerup', 'pointercancel', 'lostpointercapture'].forEach(name => {
    el.addEventListener(name, event => {
      if ((event.pointerId ?? 0) === drag.id) liftPad();
    });
  });
}

function bindGame() {
  bindRange($('game-pad'), 'game-pad', null, x => sendGame({ pointer_x: x }, true));
  // The slider's right end is the top of the wall; lumap counts down from it.
  bindRange($('game-pad-y'), 'game-pad-y', null, y => sendGame({ pointer_y: 1 - y }, true));
  bindSteer('game-left', -1, 'steer');
  bindSteer('game-right', 1, 'steer');
  bindSteer('game-up', 1, 'steer_y');
  bindSteer('game-down', -1, 'steer_y');
  bindDragPad();
  onTap($('game-play'), takeSeat, 20);
  onTap($('game-leave'), leaveSeat, 12);
  onTap($('game-launch'), () => sendGame({ launch: true }, false, $('game-launch')), 20);
  onTap($('game-pause'), () => {
    const pausedNow = !!(state.game && state.game.paused);
    setParam(pausedNow ? '/game/resume' : '/game/pause', true, $('game-pause'));
  });
  const restart = () => sendGame({ restart: true }, false, $('game-restart'));
  cancelRestartHold = bindHold(
    $('game-restart'),
    restart,
    () => (state.game && state.game.score > 0
      ? 'Clear the score and restart the game?'
      : 'Restart the game?'),
    () => 'Keep holding to restart the game',
  );
  document.querySelectorAll('#game-difficulty button').forEach(btn => {
    onTap(btn, () => setParam('/game/difficulty', btn.dataset.difficulty, btn));
  });
}
