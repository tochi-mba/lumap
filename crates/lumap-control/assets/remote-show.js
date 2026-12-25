// lumap phone remote: the Show tab's cues and transport, and the bar under them. It loads after
// remote.js. lumap says which cue GO and Back fade to and whether anything runs (`state.go`):
// a list can loop, wait, or have hits that GO passes over, so the page never works that out.
'use strict';

const GO_REST_MS = 400; // two taps closer than this are one press
const OWN_SCROLL_MS = 700; // how long the list's own move to the current cue lasts
const LOOKING_MS = 6000; // a person who scrolled the list is left alone this long
const STOPPED_AT_PARAM = '/cue/stopped_at';
const TAKE_BACK_REMAINING_PARAM = '/cue/take_back_remaining';
const TAKE_BACK_PARAM = '/cue/take_back';

// ---- buttons that do nothing right now --------------------------------------------------

// Turns a button off with the reason, or on again (`reason` empty). It can still be pressed,
// and then says why nothing happens (`onTap`, `bindHold`): a dead button answers nobody.
function setOff(el, reason) {
  if ((el.dataset.off || '') === (reason || '')) return;
  if (reason) {
    el.dataset.off = reason;
    el.setAttribute('aria-disabled', 'true');
    el.setAttribute('aria-description', reason);
  } else {
    delete el.dataset.off;
    el.removeAttribute('aria-disabled');
    el.removeAttribute('aria-description');
  }
}

// ---- GO and Back ------------------------------------------------------------------------

let goTap = null; // the button of the last GO or Back, and when it was pressed
let goAt = -Infinity;

// One at a time: a second press while the first is on its way would run a cue nobody asked for.
// Blackout and its release never come through here.
function pressGo(button, send) {
  const waiting = goTap && goTap.dataset.tapId !== undefined;
  if (waiting || performance.now() - goAt < GO_REST_MS) {
    if (goTap !== button) toast('The last GO is still on its way.');
    return;
  }
  goTap = button;
  goAt = performance.now(); // the phone's clock may be set back in the middle of a show
  send();
}

// What the bar's GO and Back name now, and when that last changed. The name goes out with the
// press, and lumap runs nothing when it would run another cue by then.
const named = {
  next: { id: '', skips: false, changedAt: -Infinity },
  back: { id: '', skips: false, changedAt: -Infinity },
};

function nameCue(slot, index, skips) {
  const id = Number.isInteger(index) ? (state.cues || [])[index]?.id || '' : '';
  if (slot.id && (slot.id !== id || slot.skips !== skips)) slot.changedAt = performance.now();
  Object.assign(slot, { id, skips });
}

// A press meant for the name that was there a moment ago (another phone was faster) does nothing.
function pressNamed(button, slot, send) {
  if (slot.id && performance.now() - slot.changedAt < GO_REST_MS) {
    toast('This button has just changed. Read it, and press again if you want it.');
    return;
  }
  pressGo(button, send);
}

function pressBarGo() {
  const { id, skips } = named.next;
  pressNamed($('go'), named.next,
    () => post('/api/cue/go', id ? { expect: id, skips } : {}, false, $('go')));
}

function pressBack() {
  const { id } = named.back;
  const button = $('cue-back');
  pressNamed(button, named.back, () => (id
    ? post('/api/cue/back', { expect: id }, false, button)
    : setParam('/cue/back', true, button)));
}

const cueName = index => {
  const cue = Number.isInteger(index) ? (state.cues || [])[index] : null;
  return cue ? cue.name || cue.id : '';
};

// The bar's GO and Back, each with the cue it fades to under its word.
function renderGo() {
  const known = state.go || null;
  const cues = state.cues || [];
  const next = known ? cueName(known.next) : '';
  const back = known ? cueName(known.back) : '';
  const left = known && next ? known.countdown || 0 : 0;
  nameCue(named.next, known ? known.next : null, left > 0);
  nameCue(named.back, known ? known.back : null, false);
  // As on the desktop: while the countdown runs, GO does not wait for it.
  setButtonText($('go'), left ? 'GO NOW' : 'GO');
  setText($('go-next'), left ? `skips ${left} s: ${next}` : next);
  setText($('back-to'), back);
  // Without the seconds, or a screen reader would read the button again every second.
  $('go').setAttribute('aria-label', left ? `GO now: skip the countdown to ${next}` : next ? `GO ${next}` : 'GO');
  $('cue-back').setAttribute('aria-label', back ? `Back to ${back}` : 'Back');
  if (!known) {
    setOff($('go'), '');
    setOff($('cue-back'), '');
    return;
  }
  setOff($('go'), next ? '' : cues.length ? 'That was the last cue.' : 'No cues are stored in this show yet.');
  setOff($('cue-back'), back ? '' : 'There is no cue before this one.');
}

// ---- the cue list -----------------------------------------------------------------------

function makeCue(now) {
  const row = document.createElement('div');
  row.className = 'cue';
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
  onTap(goBtn, () => pressGo(goBtn, () => post('/api/cue/go', { id: now().cue.id }, false, goBtn)), 20);
  row.append(meta, goBtn);
  return row;
}

function syncCueList(container, cues, currentIndex) {
  const items = cues.map((cue, i) => ({ cue, i }));
  syncList(container, items, item => item.cue.id, makeCue, (row, { cue, i }) => {
    row.dataset.cueId = cue.id;
    const isCurrent = i === currentIndex;
    row.classList.toggle('current', isCurrent);
    if (isCurrent) row.setAttribute('aria-current', 'step');
    else row.removeAttribute('aria-current');
    setText(row.children[0].children[0], `${i + 1}. ${cue.name || cue.id}`);
    setText(row.children[0].children[1], `${cue.fade}s`);
    row.children[1].setAttribute('aria-label', `GO ${cue.name || cue.id}`);
  });
  followCue(container);
}

const follow = { at: null, ownUntil: 0, lookedAt: -Infinity, timer: null };

// Keeps the running cue in the middle of a list longer than its window. Only the list moves,
// never the page, and not while a person is looking through it.
function followCue(list) {
  const row = Array.from(list.children).find(el => el.classList.contains('current'));
  const on = row && activeTab === 'show' && list.clientHeight > 0 ? row : null;
  if (!on) {
    follow.at = null;
    return;
  }
  if (follow.at === on.dataset.cueId) return;
  const rest = follow.lookedAt + LOOKING_MS - Date.now();
  if (rest > 0) {
    if (follow.timer === null) {
      follow.timer = setTimeout(() => {
        follow.timer = null;
        followCue(list);
      }, rest);
    }
    return;
  }
  follow.at = on.dataset.cueId;
  follow.ownUntil = Date.now() + OWN_SCROLL_MS;
  list.scrollTop = Math.max(0, on.offsetTop - (list.clientHeight - on.offsetHeight) / 2);
}

function stopFollowing() {
  if (follow.timer !== null) clearTimeout(follow.timer);
  follow.timer = null;
}

// ---- where the show is --------------------------------------------------------------------

// Seconds as the show clock reads them: 1:05, or 1:02:05 past an hour.
function formatClock(seconds) {
  const s = Math.max(0, Math.floor(Number.isFinite(seconds) ? seconds : 0));
  const two = n => String(n).padStart(2, '0');
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return h > 0 ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}

function ensureTakeBackButton() {
  const existing = $('take-back');
  if (existing) return existing;
  const stopBtn = $('stop-show');
  const chips = stopBtn && stopBtn.parentNode;
  if (!chips) return null;
  const btn = document.createElement('button');
  btn.id = 'take-back';
  btn.className = 'chip primary';
  btn.hidden = true;
  btn.textContent = 'Take it back';
  btn.setAttribute('data-roles', 'full show');
  btn.setAttribute('aria-label', 'Take it back: resume the show from where it stopped');
  onTap(btn, () => setParam(TAKE_BACK_PARAM, true, btn), 12);
  chips.insertBefore(btn, stopBtn);
  return btn;
}

// A running show's place: Pause or Resume, Stop, Take it back, and the bar to scrub it with.
function renderTransport() {
  const t = state.transport;
  const known = state.go || null;
  const running = !!t || !!(known && known.running);
  const mayRunShow = state.role === 'full' || state.role === 'show';
  const params = state.params || {};
  const rawStoppedAt = params[STOPPED_AT_PARAM];
  const rawTakeBack = params[TAKE_BACK_REMAINING_PARAM];
  const stoppedAt = mayRunShow && !running && Number.isFinite(rawStoppedAt) && rawStoppedAt >= 0
    ? rawStoppedAt
    : null;
  const takeBackLeft = mayRunShow && !running && Number.isFinite(rawTakeBack) && rawTakeBack > 0
    ? Math.ceil(rawTakeBack)
    : 0;
  const stopped = stoppedAt !== null || takeBackLeft > 0;
  const takeBack = ensureTakeBackButton();
  if (takeBack) {
    takeBack.classList.toggle('role-off', !mayRunShow);
    takeBack.hidden = !(mayRunShow && takeBackLeft > 0);
    if (takeBackLeft > 0) {
      takeBack.setAttribute('title', `Resume the cues and song from where they stopped (${takeBackLeft} s left)`);
    } else {
      takeBack.removeAttribute('title');
    }
  }
  [$('thumb-pause'), $('transport-pause')].forEach(btn => {
    setButtonText(btn, t?.paused ? 'Resume show' : 'Pause show');
    setOff(btn, known && !t ? (running ? 'This cue has no clock to pause.' : 'Nothing is running to pause.') : '');
  });
  setOff($('stop-show'), known && !running ? 'Nothing is running to stop.' : '');
  $('transport-card').hidden = !t && !known && !stopped;
  $('transport-row').hidden = !t;
  const now = cueName(state.current);
  const left = known ? known.countdown : 0;
  const stoppedText = takeBackLeft > 0
    ? (stoppedAt !== null ? `Stopped at ${formatClock(stoppedAt)}. Take it back?` : 'Stopped. Take it back?')
    : (stoppedAt !== null ? `Stopped at ${formatClock(stoppedAt)}.` : 'Nothing is running.');
  setText($('transport-now'), left ? `Countdown: ${cueName(known.next)} in ${left} s.` : now ? `Now: ${state.current + 1}. ${now}` : running ? 'Starting.' : stoppedText);
  if (!t) {
    setText($('transport-time'), stoppedAt !== null ? formatClock(stoppedAt) : '');
    return;
  }
  setLit($('transport-pause'), t.paused);
  const bar = $('transport-position');
  const length = Number.isFinite(t.length) && t.length > 0 ? t.length : null;
  bar.disabled = length === null;
  $('transport-length').textContent = length === null ? '' : formatClock(length);
  if (held('transport')) return;
  bar.max = String(length ?? 1);
  bar.value = String(Math.min(t.position || 0, length ?? 0));
  $('transport-time').textContent = formatClock(t.position);
}

function togglePause(button) {
  setParam(state.transport?.paused ? '/cue/resume' : '/cue/pause', true, button);
}

function bindCues() {
  onTap($('go'), pressBarGo, 20);
  onTap($('cue-back'), pressBack, 12);
  onTap($('thumb-pause'), () => togglePause($('thumb-pause')), 12);
  onTap($('transport-pause'), () => togglePause($('transport-pause')), 12);
  cancelStopHold = bindHold($('stop-show'), () => post('/api/cue/stop', {}, false, $('stop-show')),
    () => 'Stop the show and music?', () => 'Keep holding to stop the show and music');
  // Require a deliberate drag (not a stray thumb tap) to seek; keyboard arrows still work.
  const bar = $('transport-position');
  let barStart = null;
  let barDragged = false;
  let barRestored = bar.value;
  let suppressNextChange = false;
  bar.addEventListener('pointerdown', ev => {
    barStart = typeof ev.clientX === 'number' ? ev.clientX : null;
    barDragged = false;
    suppressNextChange = false;
    barRestored = bar.value;
  });
  bar.addEventListener('pointermove', ev => {
    if (barStart !== null && typeof ev.clientX === 'number' && Math.abs(ev.clientX - barStart) >= 10) {
      barDragged = true;
    }
  });
  bar.addEventListener('pointerup', () => {
    if (barStart !== null && !barDragged) {
      bar.value = barRestored;
      suppressNextChange = true;
      $('transport-time').textContent = formatClock(parseFloat(barRestored));
      release('transport');
    }
    barStart = null;
  });
  bar.addEventListener('pointercancel', () => {
    barStart = null;
    barDragged = false;
    suppressNextChange = false;
  });
  bar.addEventListener('input', () => {
    if (barStart !== null && !barDragged) return;
    hold('transport', DRAG_HOLD_MS);
    $('transport-time').textContent = formatClock(parseFloat(bar.value));
  });
  bar.addEventListener('change', () => {
    if (suppressNextChange || (barStart !== null && !barDragged)) {
      suppressNextChange = false;
      bar.value = barRestored;
      return;
    }
    setParam('/cue/seek', parseFloat(bar.value));
    release('transport');
  });
  $('cues').addEventListener('scroll', () => {
    if (Date.now() > follow.ownUntil) follow.lookedAt = Date.now();
  });
  ['pointerdown', 'wheel', 'touchmove'].forEach(name => {
    $('cues').addEventListener(name, () => { follow.lookedAt = Date.now(); });
  });
}
