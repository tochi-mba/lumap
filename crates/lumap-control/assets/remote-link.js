// lumap phone remote: what the page says and does when it is not in step with lumap: locked out
// (removed, the link ended, a PIN is needed), out of reach, or without an answer. It loads after
// remote.js, which finds out how things stand, and decides nothing about who may do what: lumap
// checks every request, and this only keeps the page honest about it.
'use strict';

const LONG_LOST_S = 5; // a drop shorter than this is not counted out loud
const WAKE_MS = 1500; // a page that woke says it is waiting when lumap has not answered by then
const NOT_ASKED = 'Not sent: waiting for lumap';
const NO_ANSWER = 'No answer yet. Look at the wall before you press it again.';

const LINK_DROPPED = 'The link dropped before lumap answered. Look at the wall.';
const OUT_OF_SIGHT = 'This page went out of sight before lumap answered. Look at the wall.';
const BLACKOUT_LIMIT_MS = 5000; // a blackout, or its release, that is not there by then is given up

// Blackout itself is always tried. Its release is not: light that comes late, on a wall somebody
// has blacked out again, is as bad as a late cue.
const setsBlackout = body => !!body && body.address === '/show/blackout';
const isBlackout = body => setsBlackout(body) && body.value !== false;
const waitingForLumap = () => sync.lostAt !== null;

// ---- out of reach ---------------------------------------------------------------------

const inFlight = new Set(); // requests that a dropped link must not deliver later

// Whether a request may go out at all. A locked page asks nothing. One that lost lumap sends no
// tap a person made while nothing answered, so none lands late, and one that just woke sends
// none before it knows how things stand; Blackout is always tried.
function mayAsk(body) {
  if (sync.locked) return false;
  if (isBlackout(body) || !(waitingForLumap() || sync.waking)) return true;
  sync.refused = true;
  return false;
}

// What gives a request up: the link going or the page being hidden, for all but Blackout, and
// the time limit of a blackout and its release. `why` is what the page then says.
function droppable(body) {
  if (typeof AbortController !== 'function') return null;
  const controller = new AbortController();
  const drop = { signal: controller.signal, why: '', timer: null };
  drop.end = why => {
    drop.why = why;
    controller.abort();
  };
  if (!isBlackout(body)) inFlight.add(drop);
  if (setsBlackout(body)) drop.timer = setTimeout(() => drop.end(tooLate(body)), BLACKOUT_LIMIT_MS);
  return drop;
}

function answered(drop) {
  if (!drop) return;
  inFlight.delete(drop);
  if (drop.timer !== null) clearTimeout(drop.timer);
}

const tooLate = body => isBlackout(body)
  ? 'Blackout not sent: lumap did not answer in 5 seconds. Look at the wall, and use the computer.'
  : 'Release not sent: lumap did not answer in 5 seconds. The wall may still be black.';

function notReached(body) {
  if (isBlackout(body)) return 'Blackout not sent: lumap cannot be reached. Use the computer.';
  if (setsBlackout(body)) return 'Release not sent: lumap cannot be reached. The wall may still be black.';
  return 'Not sent: lumap cannot be reached';
}

// What the panels of the page ask through, so they keep the same rule as `post`.
async function pageFetch(url, init = {}) {
  const asks = String(init.method || 'GET').toUpperCase() !== 'GET';
  if (asks && !mayAsk(null)) {
    return { ok: false, status: 0, json: async () => ({ error: NOT_ASKED }) };
  }
  if (!asks) return fetch(url, init);
  const drop = droppable(null);
  if (!drop) return fetch(url, init);
  if (init.signal) init.signal.addEventListener('abort', () => drop.end(''));
  try {
    return await fetch(url, { ...init, signal: drop.signal });
  } finally {
    answered(drop);
  }
}

function online() {
  const refused = sync.refused && waitingForLumap();
  sync.online = true;
  sync.waking = false;
  sync.retry = 0;
  sync.lostAt = null;
  sync.refused = false;
  stopWaiting();
  if (sync.wakeTimer !== null) clearTimeout(sync.wakeTimer);
  sync.wakeTimer = null;
  sync.full = false;
  $('net-retry').hidden = true;
  $('net-banner').hidden = true;
  document.body.classList.remove('waiting');
  if (sync.locked || !lockCard().hidden) unlock();
  if (refused) toast('Connected again. What you pressed while it was away was not sent.');
}

function offline(text) {
  sync.online = false;
  if (sync.lostAt === null) sync.lostAt = Date.now();
  document.body.classList.add('waiting');
  // A full room is not a lost link: lumap answered, so it offers a retry and counts no silence.
  sync.full = text === ROOM_FULL;
  setText($('net-text'), text);
  $('net-retry').hidden = !sync.full;
  $('net-banner').hidden = false;
  setStatus('offline');
  sayHowLong();
  if (sync.lostTimer === null) sync.lostTimer = setInterval(sayHowLong, 1000);
}

// Counts up beside the banner's words; a screen reader is told once, not every second.
function sayHowLong() {
  const s = sync.lostAt === null ? 0 : Math.floor((Date.now() - sync.lostAt) / 1000);
  const long = s < 60 ? `${s} s` : `${Math.floor(s / 60)} min`;
  setText($('net-for'), s >= LONG_LOST_S && !sync.full ? `no word from lumap for ${long}` : '');
}

function stopWaiting() {
  if (sync.lostTimer !== null) clearInterval(sync.lostTimer);
  sync.lostTimer = null;
}

// The link went, or the page did. What was on its way is dropped, and said to be unknown.
function dropInFlight(why = LINK_DROPPED) {
  const asked = [...pendingTaps.values()].some(tap => !tap.late && !tap.quiet);
  inFlight.forEach(drop => drop.end(why));
  inFlight.clear();
  if (asked) toast(why, 'bad');
}

// ---- locked out -----------------------------------------------------------------------

// What the one card says. `pin` shows the PIN box; the others have one button, which asks again,
// but for those that wait (`waits`). remote-invite.js adds its own.
const LOCKS = {
  pin: {
    title: 'Enter the pairing PIN',
    why: 'Type the 8-digit PIN shown under Phone remote in lumap, or scan its code again.',
  },
  removed: {
    title: 'This phone was removed',
    why: 'Somebody removed it in lumap, or ended the party. To come back, ask for a new code and scan it.',
  },
  ended: {
    title: 'This link has ended',
    why: 'lumap does not know it any more. Ask the host for a new code and scan it.',
  },
};

const lockCard = () => $('pin-overlay');

// Shows the lock card and takes everything else off the page: not hidden, gone, so no name,
// note or control is left in it. `parked` (remote.js) keeps the pieces for when it opens again.
function lock(reason) {
  const why = LOCKS[reason] ? reason : state.role === 'full' ? 'pin' : 'ended';
  sync.locked = true;
  sync.online = false;
  sync.lostAt = null;
  sync.waking = false;
  sync.refused = false;
  unsaid.clear();
  closeStream();
  stopWaiting();
  endPlay('');
  cancelAllHolds();
  globalThis.lumapWallMenu?.close();
  forgetWindows();
  closePhoto();
  showCompanionView = false;
  syncViewTimer();
  letSleep();
  forgetState();
  document.body.classList.remove('waiting');
  document.body.classList.add('locked');
  $('net-banner').hidden = true;
  $('toasts').replaceChildren();
  if (!parked) {
    parked = $('app');
    parked.remove();
  }
  const card = lockCard();
  card.dataset.why = why;
  setText($('lock-title'), LOCKS[why].title);
  setText($('lock-why'), LOCKS[why].why);
  $('pin-row').hidden = why !== 'pin';
  $('lock-retry').hidden = why === 'pin' || !!LOCKS[why].waits;
  setText($('pin-error'), '');
  setStatus(why === 'pin' ? 'locked - enter PIN' : 'locked');
  if (!card.hidden) return;
  card.hidden = false;
  $('lock-title').setAttribute('tabindex', '-1');
  focusOn($('lock-title'));
}

function unlock() {
  sync.locked = false;
  lockCard().hidden = true;
  document.body.classList.remove('locked');
  if (!parked) return;
  const app = parked;
  parked = null;
  document.body.insertBefore(app, lockCard());
}

// Forgets what lumap told this page. The link's role stays: it decides what the card says.
function forgetState() {
  const { role } = state;
  Object.keys(state).filter(key => !key.startsWith('_')).forEach(key => { delete state[key]; });
  Object.assign(state, blankState(), { role });
}

// Asks lumap whether this phone is let in now.
async function retryLink() {
  if (invite.code) { // an invitation lumap has not answered yet
    joinByInvite();
    return;
  }
  const button = $('lock-retry');
  const says = $('pin-error');
  button.disabled = true;
  setText(says, 'Asking lumap...');
  let res = null;
  try { res = await fetch('/api/state', { cache: 'no-store' }); } catch (e) { /* gone */ }
  button.disabled = false;
  if (res && res.ok) {
    letIn();
  } else if (res && res.status === 401 && state.role === 'full') {
    lock('pin');
  } else {
    setText(says, res ? 'Still not let in.' : 'lumap cannot be reached. Is this phone on the same Wi-Fi?');
  }
}

function letIn() {
  $('pin-input').value = '';
  setText($('pin-error'), '');
  unlock();
  connect();
  keepAwake();
}

// Hands lumap a PIN. `error` is empty when it was taken; `role` is what the phone may do now, and
// `known` whether lumap remembers this phone (a PIN made for one phone), not only lets it in.
// `wait` is true when too many wrong PINs make this phone wait. The space lumap shows is let go.
async function pairWith(typed) {
  const pin = typed.replace(/\s/g, '');
  if (!/^\d{8}$/.test(pin)) return { error: 'Type the 8 digits the computer shows.' };
  let res;
  try {
    res = await fetch('/api/pair', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ pin }),
    });
  } catch (e) {
    return { error: 'lumap cannot be reached. Is this phone on the same Wi-Fi?' };
  }
  let said = null;
  try { said = await res.json(); } catch (e) { /* not JSON */ }
  if (res.ok) return { error: '', role: said && said.role, known: !!(said && said.phone) };
  const why = (said && said.error) || '';
  return {
    error: !why || why === 'invalid pin'
      ? 'That PIN is not right. Check it in lumap and type it again.'
      : why,
    wait: res.status === 429,
  };
}

// Said after the wait. The code in lumap is a guest's until Full remote is chosen, and no code gives
// a name.
const OR_SCAN = 'Or choose Full remote in lumap and scan its code: that lets this phone in now, without a name.';

async function submitPin() {
  setText($('pin-error'), '');
  const { error, wait } = await pairWith($('pin-input').value);
  if (error) setText($('pin-error'), wait ? `${error} ${OR_SCAN}` : error);
  else letIn();
}

function bindLink() {
  $('pin-submit').addEventListener('click', submitPin);
  $('pin-input').addEventListener('keydown', event => {
    if (event.key === 'Enter') submitPin();
  });
  $('lock-retry').addEventListener('click', retryLink);
  // "Try again" in a full room: ask now instead of sitting out the wait.
  $('net-retry').addEventListener('click', () => {
    if (sync.locked || document.hidden) return;
    sync.retry = 0;
    connect();
  });
}
