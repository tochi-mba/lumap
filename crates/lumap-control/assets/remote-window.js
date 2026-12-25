// lumap phone remote: a web page on a surface, and a shared window worked from the phone. It
// loads after remote.js, remote-live.js, remote-link.js and remote-companion.js, whose sending
// and drawing it uses. What lumap answers is described at the top of web/window_remote.rs: the
// stream says which windows are on the wall, and `/api/window` what this one phone may do.
// lumap decides everything: who may, and whether a tap landed. The page only asks and tells.
'use strict';

const PICTURE_MS = 500; // from one picture to asking for the next
const PICTURE_GIVE_UP_MS = 8000;
const PICTURE_LATE_MS = 4000; // the same picture for this long is said to be old
const TAP_SLIP_PX = 10; // a finger that moves further than this scrolls
const NOTCH_SHARE = 0.09; // one notch of the wheel moves a page by about this much of its height
const NOTCH_MIN_PX = 12;
const MOST_NOTCHES = 20; // as many as lumap takes at once
const SCROLL_STUCK_MS = 3000;
const PAGE_STEP = 5; // notches of Scroll up and Scroll down
const MARK_MS = 900; // a tap's mark stays this long after its answer
const MARK_MOST_MS = 5000;
const MOST_TYPED = 512; // bytes lumap takes in one go
const SAID_NO = 'Somebody at the computer said no.'; // ERR_SAID_NO of the computer's side
const QUIET_MS = 30000; // and how long it takes no new question from this phone then
const READ_AGAIN_MS = 2000;

const WINDOW_BUTTONS = {
  play: 'Play or pause',
  back: 'Back 10 s',
  forward: 'Forward 10 s',
  next: 'Next',
  full: 'Full screen',
  quieter: 'Quieter',
  louder: 'Louder',
  mute: 'Sound on or off',
};
const PRESS_HINTS = {
  left: 'Tap to press, drag to scroll.',
  double: 'Tap to press twice, drag to scroll.',
  right: 'Tap to press the right button, drag to scroll.',
};

const shared = {
  me: null, // what lumap said this phone may do
  readFor: null, // the state it was read for
  turn: 0,
  again: null,
  saidN: null, // the last outcome this page knows of
  heard: '', // a refusal already shown, which lumap also tells as an outcome
  page: null, // the page this phone asked for and has no outcome of yet
  tried: null,
  failed: '',
  good: '',
  quietUntil: 0,
  quietTimer: null,
  open: null, // the screen whose controls are open
  name: '',
  leaving: null, // the screen this phone is taking off itself
  press: 'left',
  masked: false,
  finger: null,
  scroll: { x: 0, y: 0, at: null, since: null },
  line: Promise.resolve(), // what is typed goes out in order
};
const look = { timer: null, asking: null, n: null, at: 0, hidden: '' };

const sharedScreens = () => (state.window && Array.isArray(state.window.screens) ? state.window.screens : []);
const sharedScreen = id => sharedScreens().find(s => s.id === id) || null;
const mayUseWindows = () => state.role === 'full' && !!state.window;
const askedMe = () => !!shared.me && shared.me.asking === 'you';
const quiet = () => Date.now() < shared.quietUntil;

function mayWork(id) {
  const mine = shared.me && Array.isArray(shared.me.screens) ? shared.me.screens : [];
  return mine.some(s => s.id === id && s.may_work === true);
}

function pageSurfaces() {
  if (Array.isArray(state.room_surfaces) && state.room_surfaces.length) {
    return state.room_surfaces.map(s => [s.id, s.name || s.id]);
  }
  return Object.entries(state.surface_names || {}).map(([id, name]) => [id, name || id]);
}

function surfaceNames(ids) {
  const names = new Map(pageSurfaces());
  return (ids || []).map(id => names.get(id) || id).join(', ');
}

// ---- links ----------------------------------------------------------------------------

// The web link in what somebody pasted: the share button of an app puts words round it. An
// address without https:// counts when it is all there is.
function linkIn(text) {
  const words = String(text || '').trim();
  const found = /https?:\/\/[^\s<>"`，。、！？）】」]+/i.exec(words);
  let link = found ? found[0] : '';
  if (!link && /^([a-z0-9-]+\.)+[a-z]{2,}(:\d+)?([/?#]\S*)?$/i.test(words)) link = `https://${words}`;
  // A full stop or a bracket at its end belongs to the sentence, unless the link opened it.
  while (/[.,;:!?'*…]$/.test(link)
    || (link.endsWith(')') && !link.includes('('))
    || (link.endsWith(']') && !link.includes('['))) link = link.slice(0, -1);
  return /^https?:\/\/./i.test(link) ? link : '';
}

const siteOf = link => link.replace(/^https?:\/\//i, '').split(/[/?#]/)[0].split('@').pop().replace(/^www\./i, '');

// ---- what lumap says to this phone ------------------------------------------------------

// The stream is one text for every phone; this one's own part is read when the stream's changes,
// and only while somebody looks at windows or waits for a page.
function readWhenNew() {
  if (!sync.online || document.hidden || !(activeTab === 'room' || shared.open || shared.page)) return;
  const now = JSON.stringify([sync.clientId, state.window]);
  if (shared.readFor === now) return;
  shared.readFor = now;
  readMine();
}

async function readMine() {
  shared.turn += 1;
  const { turn } = shared;
  const stream = sync.es;
  let me = null;
  try {
    const res = await fetch('/api/window', { cache: 'no-store' });
    if (res.ok) me = await res.json();
  } catch (e) { /* gone, or not lumap */ }
  if (turn !== shared.turn || sync.locked || !mayUseWindows()) return;
  if (me) {
    shared.me = me;
    hearSaid(me.said);
    // lumap was started again, or never got it: nothing is coming.
    if (shared.page && shared.page.stream !== stream && !askedMe() && !me.opening) {
      pageFailed('lumap knows nothing of that page any more. Put it on again.');
    }
  } else {
    shared.readFor = null;
    clearTimeout(shared.again);
    shared.again = setTimeout(renderWindow, READ_AGAIN_MS);
  }
  renderWindow();
}

// The last outcome lumap has for this phone, told once and where the person is looking.
function hearSaid(said) {
  const n = said ? said.n : 0;
  const fresh = shared.saidN !== null && n !== shared.saidN && !!said;
  shared.saidN = n;
  if (!fresh) return;
  const text = String(said.text || '');
  if (said.ok === false && text === shared.heard) {
    shared.heard = '';
    return;
  }
  if (shared.page) {
    if (said.ok === false) pageFailed(refusal(text));
    else if (!askedMe() && !shared.me.opening) pageDone(text);
  } else if (askedMe() && said.ok !== false) {
    // "Say yes on the computer": the page says that itself while it waits.
  } else if (shared.open) {
    windowSays(refusal(text), said.ok !== false);
  } else {
    toast(refusal(text), said.ok === false ? 'bad' : undefined);
  }
}

// After a no lumap answers every new question with the same no for half a minute. Said again it
// would look as if somebody had pressed No again, so the page waits that out and says so.
function refusal(text) {
  if (text !== SAID_NO) return text;
  shared.quietUntil = Date.now() + QUIET_MS;
  clearTimeout(shared.quietTimer);
  shared.quietTimer = setTimeout(renderWindow, QUIET_MS + 50);
  return `${text} You can ask again in half a minute.`;
}

const QUIET_WHY = 'The computer said no a moment ago. Wait half a minute, then ask again.';

// ---- putting a page on the wall -----------------------------------------------------------

function pageFailed(why) {
  shared.page = null;
  shared.good = '';
  shared.failed = why;
}

function pageDone(text) {
  const field = $('page-link');
  if (shared.page && linkIn(field.value) === shared.page.url) field.value = '';
  shared.page = null;
  shared.failed = '';
  shared.good = text;
}

async function openPage() {
  const url = linkIn($('page-link').value);
  const surface = $('page-surface').value;
  if (!url || !surface || !mayAsk(null)) {
    if (!url) pageFailed('Paste a web link first. In YouTube, press Share and copy the link.');
    else pageFailed(surface ? NOT_ASKED : 'This show has no surface yet. Make one on the computer first.');
    shared.tried = null;
    renderWindow();
    return;
  }
  const page = { url, surface, stream: sync.es };
  Object.assign(shared, { page, tried: { url, surface }, failed: '', good: '' });
  renderWindow();
  const went = await askLumap('/api/page/open', { url, surface });
  if (shared.page !== page) return;
  // Out of touch, nobody knows whether lumap has it: what it says next decides.
  if (!went.ok && sync.online && !document.hidden) {
    shared.heard = went.error;
    pageFailed(refusal(went.error));
  }
  renderWindow();
}

// For a page that will not open: its address as a code, which somebody's phone can scan.
async function linkAsCode() {
  const what = shared.tried || { url: linkIn($('page-link').value), surface: $('page-surface').value };
  if (!what.url || !what.surface) return;
  const button = $('page-code');
  button.disabled = true;
  const went = await askLumap('/api/cast', { kind: 'url', surface: what.surface, payload: what.url });
  button.disabled = false;
  if (went.ok) {
    shared.tried = null;
    $('page-link').value = '';
    pageDone('The link is on the wall as a QR code. Scan it with a phone to open the page there.');
  } else {
    pageFailed(went.error);
  }
  renderWindow();
}

async function pasteLink() {
  let text = '';
  try { text = await navigator.clipboard.readText(); } catch (e) { /* not allowed */ }
  if (!text) {
    toast('Nothing came from the clipboard. Hold a finger on the box and choose Paste.', 'bad');
    return;
  }
  $('page-link').value = text;
  pageTyped();
}

function pageTyped() {
  shared.failed = '';
  shared.good = '';
  shared.tried = null;
  renderWindow();
}

// Opens the way in with what somebody already has: a surface, a link, or both.
function startPage({ link = '', surface = '' } = {}) {
  if (!mayUseWindows()) return;
  if (activeTab !== 'room') switchTab('room');
  if (link) $('page-link').value = link;
  if (link) pageTyped();
  else renderWindow();
  if (surface) {
    $('page-surface').value = surface;
    renderWindow();
  }
  const card = $('window-card');
  if (typeof card.scrollIntoView === 'function') card.scrollIntoView({ block: 'start' });
  focusOn($(link ? 'page-open' : 'page-link'));
}

function renderPageCard(w) {
  const waiting = askedMe();
  const busy = waiting || !!shared.page;
  const surfaces = pageSurfaces();
  showOptions($('page-surface'), surfaces);
  $('page-surface-row').hidden = surfaces.length < 2;
  const link = linkIn($('page-link').value);
  const typed = $('page-link').value.trim() !== '';
  setText($('page-found'), link ? `Opens ${siteOf(link)}.` : typed ? 'There is no web link in that text yet.' : '');

  const cannot = !w.can_open && !w.opening;
  $('page-why').hidden = !cannot;
  setText($('page-why'), cannot ? w.why_not || 'No page can be opened now.' : '');
  const on = surfaces.find(([id]) => id === $('page-surface').value);
  setText($('page-open'), on ? `Put it on ${on[1]}` : 'Put it on the wall');
  let off = '';
  if (busy) off = 'This phone has already asked for a page. Wait for the computer first.';
  else if (!w.can_open) off = w.why_not || 'No page can be opened now.';
  else if (quiet()) off = QUIET_WHY;
  setOff($('page-open'), off);

  let doing = '';
  if (waiting) doing = 'The computer is asking whether this phone may. Somebody has to say yes there within a minute.';
  else if (w.opening) doing = `Opening ${w.opening}. This can take half a minute.`;
  else if (shared.page) doing = 'Asking the computer...';
  $('page-busy').hidden = !doing;
  setText($('page-busy-text'), doing);

  const says = shared.failed || shared.good;
  setClass($('page-says'), shared.failed ? 'notice bad' : 'notice');
  setText($('page-says'), says);
  $('page-says').hidden = !says;
  // The code is offered when the page itself is not to be had.
  $('page-code').hidden = busy || !((shared.failed && shared.tried) || (cannot && link));

  syncList($('window-list'), sharedScreens(), s => s.id, makeWindowRow, drawWindowRow);
}

// One shared window or display, here and under its surface in "On the wall" (remote-wall.js).
function makeWindowRow(now) {
  const row = document.createElement('button');
  row.className = 'wall-row';
  const main = document.createElement('div');
  main.className = 'wall-row-main';
  const badge = document.createElement('span');
  badge.className = 'wall-badge screen';
  const label = document.createElement('span');
  label.className = 'wall-row-label';
  main.append(badge, label);
  const pill = document.createElement('span');
  pill.className = 'wall-pill';
  row.append(main, pill);
  onTap(row, () => openWindow(now().id));
  return row;
}

function drawWindowRow(row, s) {
  const display = !(s.buttons && s.buttons.length);
  setText(row.children[0].children[1], s.name || s.id);
  setText(row.children[1], display ? 'Display' : s.trouble ? 'Not now' : 'Use it');
  const where = surfaceNames(s.surfaces);
  row.setAttribute('aria-label', `${display ? 'Look at' : 'Use'} ${s.name || s.id}${where ? ` on ${where}` : ''}`);
}

// ---- the window's own sheet ---------------------------------------------------------------

function openWindow(id) {
  const s = sharedScreen(id);
  if (!s || !mayUseWindows()) return;
  if (shared.open) closeWindow();
  shared.open = id;
  shared.name = s.name || id;
  shared.leaving = null;
  windowSays('');
  choosePress('left');
  $('window-more').open = false;
  $('window-sheet-backdrop').hidden = false;
  openSheet($('window-sheet'), $('window-title'));
  renderWindow();
}

function closeWindow() {
  if (!shared.open) return;
  stopLooking();
  Object.assign(shared, { open: null, finger: null, scroll: { x: 0, y: 0, at: null, since: null } });
  forgetPicture();
  $('window-marks').replaceChildren();
  $('window-pin').value = '';
  setText($('window-pin-says'), '');
  $('window-text').value = '';
  setMask(false);
  windowSays('');
  $('window-sheet').classList.remove('typing');
  $('window-sheet-backdrop').hidden = true;
  closeSheet($('window-sheet'), $('page-link'));
}

// The page is locked: nothing of a window, a link or a yes stays behind.
function forgetWindows() {
  closeWindow();
  clearTimeout(shared.again);
  clearTimeout(shared.quietTimer);
  shared.turn += 1;
  Object.assign(shared, {
    me: null, readFor: null, saidN: null, heard: '', page: null, tried: null, failed: '', good: '',
    quietUntil: 0, name: '', leaving: null,
  });
  $('page-link').value = '';
  $('window-list').replaceChildren();
  ['page-says', 'page-found', 'page-busy-text', 'window-title', 'window-where', 'window-note'].forEach(id => {
    setText($(id), '');
  });
  $('window-picture').setAttribute('alt', '');
}

// The one line that says how the last thing went. Its room is always there, so the picture and
// the buttons never move under a finger.
function windowSays(text, ok = true) {
  const el = $('window-says');
  setClass(el, ok ? 'notice' : 'notice bad');
  setText(el, text);
  el.hidden = !text;
}

function renderSheet() {
  const s = sharedScreen(shared.open);
  if (!s) {
    const mine = shared.leaving === shared.open;
    const { name } = shared;
    closeWindow();
    if (!mine) toast(`${name} is not on the wall any more`);
    return;
  }
  shared.name = s.name || s.id;
  const where = surfaceNames(s.surfaces);
  setText($('window-title'), shared.name);
  setText($('window-where'), where ? `On ${where}` : '');
  $('window-picture').setAttribute('alt', `Picture of ${shared.name}`);

  const { me } = shared;
  const display = !(s.buttons && s.buttons.length);
  const pair = !display && !!(me && me.pair_first);
  const use = !display && !pair && mayWork(s.id);
  const ask = !display && !!me && !pair && !use;
  $('window-pair').hidden = !pair;
  setText($('window-pair-why'), pair ? me.pair_first : '');
  $('window-ask').hidden = !ask || askedMe();
  setOff($('window-ask-go'), quiet() ? QUIET_WHY : '');
  let doing = '';
  if (!display && !me) doing = 'Asking lumap what this phone may do...';
  else if (ask && askedMe()) {
    doing = 'The computer is asking whether this phone may. Somebody has to say yes there within a minute.';
  }
  $('window-busy').hidden = !doing;
  setText($('window-busy-text'), doing);
  setText($('window-trouble'), s.trouble || '');
  $('window-trouble').hidden = !s.trouble;
  setText($('window-note'), s.note || '');
  $('window-note').hidden = !s.note;
  $('window-off').hidden = !s.page;

  $('window-use').hidden = !use;
  $('window-work').hidden = !use;
  if (!use) {
    stopLooking();
    forgetPicture();
    return;
  }
  const names = s.buttons.filter(name => Object.hasOwn(WINDOW_BUTTONS, name));
  syncList($('window-buttons'), names, name => name, now => {
    const btn = document.createElement('button');
    onTap(btn, () => pressButton(now(), btn));
    return btn;
  }, (btn, name) => {
    setText(btn, WINDOW_BUTTONS[name]);
    btn.dataset.button = name;
  });
  drawView();
  startLooking();
}

function renderWindow() {
  if (sync.locked) return;
  const may = mayUseWindows();
  $('window-card').hidden = !may;
  if (!may) {
    closeWindow();
    return;
  }
  readWhenNew();
  renderPageCard(state.window);
  if (shared.open) renderSheet();
}

async function askForWindow() {
  const screen = shared.open;
  windowSays('');
  const went = await askLumap('/api/window/ask', { screen });
  if (!went.ok) shared.heard = went.error;
  if (shared.open === screen) windowSays(went.ok ? '' : refusal(went.error), went.ok);
  renderWindow();
}

async function pairHere() {
  const pin = $('window-pin').value.trim();
  const says = $('window-pin-says');
  if (!pin) {
    setText(says, 'Type the 6 digits the computer shows.');
    return;
  }
  setText(says, 'Asking lumap...');
  const got = await pairWith(pin);
  if (got.error) {
    setText(says, got.error);
    return;
  }
  $('window-pin').value = '';
  setText(says, '');
  if (got.role && got.role !== 'full') {
    toast('That PIN was made for another kind of link, so this phone may do less now. Ask for a Full remote PIN.', 'bad');
  } else if (!got.known) {
    setText(says, 'That PIN lets this phone in but does not pair it. Use the one from Make 10-minute PIN.');
  }
  // The phone has a new name with lumap: the stream has to be opened again under it.
  shared.readFor = null;
  connect();
}

async function takeOff() {
  const screen = shared.open;
  if (!confirm(`Take ${shared.name} off the wall? Its window on the computer closes too.`)) return;
  shared.leaving = screen;
  const went = await askLumap('/api/page/close', { screen });
  if (went.ok) {
    if (shared.open === screen) closeWindow();
    return;
  }
  shared.leaving = null;
  shared.heard = went.error;
  if (shared.open === screen) windowSays(went.error, false);
}

// ---- the picture --------------------------------------------------------------------------

function startLooking() {
  if (look.timer === null && look.asking === null && !document.hidden) takeLook();
}

function stopLooking() {
  if (look.timer !== null) clearTimeout(look.timer);
  if (look.asking) look.asking.abort();
  look.timer = null;
  look.asking = null;
}

function forgetPicture() {
  const img = $('window-picture');
  img.hidden = true;
  img.removeAttribute('src');
  look.n = null;
  look.hidden = '';
}

// One at a time, the next only after the last came: a slow Wi-Fi gets fewer pictures, not a
// queue of old ones. lumap makes them only while somebody asks.
async function takeLook() {
  const screen = shared.open;
  const asking = new AbortController();
  look.timer = null;
  look.asking = asking;
  let got = null;
  if (sync.online) {
    const slow = setTimeout(drawView, PICTURE_LATE_MS); // say so while it is still waited for
    const late = setTimeout(() => asking.abort(), PICTURE_GIVE_UP_MS);
    try {
      const res = await fetch(`/api/window/picture?screen=${encodeURIComponent(screen)}`, {
        cache: 'no-store', signal: asking.signal,
      });
      got = await res.json();
    } catch (e) { /* the next one may come */ }
    clearTimeout(slow);
    clearTimeout(late);
  }
  if (look.asking !== asking) return;
  look.asking = null;
  if (got) showPicture(got);
  drawView();
  look.timer = setTimeout(takeLook, PICTURE_MS);
}

function showPicture(got) {
  if (typeof got.hidden === 'string') {
    // Perhaps the yes ended: ask lumap once what this phone may do now.
    const news = look.hidden !== got.hidden;
    forgetPicture();
    look.hidden = got.hidden;
    if (news) readMine();
    return;
  }
  if (typeof got.png !== 'string' || !got.png.startsWith('data:image/png;base64,')) return;
  look.hidden = '';
  if (got.n === look.n) return;
  const img = $('window-picture');
  img.src = got.png;
  img.hidden = false;
  look.n = got.n;
  look.at = Date.now();
}

const isCovered = id => (Array.isArray(state.screens) ? state.screens : []).some(s => s.id === id && s.covered);

function drawView() {
  const late = look.n !== null && Date.now() - look.at > PICTURE_LATE_MS;
  let says = '';
  if (!sync.online) says = 'No word from lumap. What you see may be old.';
  else if (look.hidden) says = look.hidden;
  else if (look.n === null) says = 'The picture is on its way...';
  else if (late) says = 'The picture is late. What you see may be old.';
  setText($('window-wait'), says);
  $('window-wait').hidden = !says;
  $('window-view').classList.toggle('old', !sync.online || late);
  $('window-show').hidden = !look.hidden || !sync.online || isCovered(shared.open);
}

async function turnPictureOn() {
  const went = await askLumap('/api/screens/remote-preview', { enabled: true });
  windowSays(went.ok ? '' : went.error, went.ok);
}

// ---- tapping and scrolling on it ------------------------------------------------------------

// Does one thing to the open window. What came of it stands in the sheet's line.
async function act(route, body, screen = shared.open) {
  const here = () => shared.open === screen;
  const went = await askLumap(`/api/window/${route}`, { screen, ...body }, () => {
    if (here()) windowSays(NO_ANSWER, false);
  });
  if (!went.ok) shared.heard = went.error;
  if (here()) windowSays(went.ok ? '' : went.error, went.ok);
  return went;
}

// Where on the picture a finger is, 0 to 1 each way, or null beside it. The picture's own black
// edges count: lumap knows what of it is window.
function spotOn(rect, x, y) {
  const at = { x: (x - rect.left) / rect.width, y: (y - rect.top) / rect.height };
  if (!(at.x >= 0 && at.x <= 1 && at.y >= 0 && at.y <= 1)) return null;
  return { x: Number(at.x.toFixed(4)), y: Number(at.y.toFixed(4)) };
}

// The tap shows at once where the finger was, long before the picture does.
function putMark(x, y) {
  const view = $('window-view').getBoundingClientRect();
  const mark = document.createElement('span');
  mark.className = 'window-mark';
  mark.style.left = `${x - view.left}px`;
  mark.style.top = `${y - view.top}px`;
  $('window-marks').appendChild(mark);
  setTimeout(() => mark.remove(), MARK_MOST_MS);
  return mark;
}

async function tapAt(x, y, rect) {
  if (look.n === null) {
    windowSays('Wait for the picture first, so you can see what you press.', false);
    return;
  }
  const spot = spotOn(rect, x, y);
  if (!spot) {
    windowSays('That was beside the picture. Tap on the picture itself.', false);
    return;
  }
  buzz(8);
  const mark = putMark(x, y);
  const went = await act('tap', {
    ...spot, button: shared.press === 'right' ? 'right' : 'left', double: shared.press === 'double',
  });
  mark.classList.add(went.ok ? 'landed' : 'missed');
  setTimeout(() => mark.remove(), MARK_MS);
}

const within = n => Math.max(-MOST_NOTCHES, Math.min(MOST_NOTCHES, n));

// Notches wait for the answer to the ones before and then go together, so a long drag never
// leaves the page scrolling on after the finger stopped.
function scrollWindow(axis, notches, at) {
  const s = shared.scroll;
  s[axis] += notches;
  s.at = at;
  if (s.since === null || Date.now() - s.since > SCROLL_STUCK_MS) sendScroll(s);
}

async function sendScroll(s) {
  while ((s.x || s.y) && shared.scroll === s && shared.open) {
    const by = { dx: within(s.x), dy: within(s.y) };
    s.x = 0;
    s.y = 0;
    s.since = Date.now();
    const went = await act('scroll', { ...s.at, ...by });
    if (!went.ok) {
      s.x = 0;
      s.y = 0;
    }
  }
  s.since = null;
}

function viewDown(event) {
  // A second finger zooms the page: that is the browser's, and presses nothing.
  if (event.isPrimary === false) {
    shared.finger = null;
    return;
  }
  if (event.button > 0) return;
  const rect = $('window-picture').getBoundingClientRect();
  shared.finger = {
    id: event.pointerId, x: event.clientX, y: event.clientY, rect, axis: null, sent: 0,
    step: Math.max(NOTCH_MIN_PX, rect.height * NOTCH_SHARE),
  };
  const view = $('window-view');
  if (event.pointerId !== undefined && typeof view.setPointerCapture === 'function') {
    try { view.setPointerCapture(event.pointerId); } catch (e) { /* already up */ }
  }
}

function viewMove(event) {
  const f = shared.finger;
  if (!f || event.pointerId !== f.id) return;
  const gone = { x: event.clientX - f.x, y: event.clientY - f.y };
  if (!f.axis) {
    if (Math.hypot(gone.x, gone.y) <= TAP_SLIP_PX) return;
    f.axis = Math.abs(gone.x) > Math.abs(gone.y) ? 'x' : 'y';
  }
  const at = spotOn(f.rect, f.x, f.y);
  if (!at || look.n === null) return;
  // The page goes with the finger: down shows what is above, right what is to the left.
  const notches = Math.trunc(gone[f.axis] / f.step);
  if (notches === f.sent) return;
  const more = notches - f.sent;
  f.sent = notches;
  scrollWindow(f.axis, f.axis === 'y' ? more : -more, at);
}

function viewUp(event) {
  const f = shared.finger;
  if (!f || event.pointerId !== f.id) return;
  shared.finger = null;
  if (!f.axis) tapAt(f.x, f.y, f.rect);
}

function choosePress(kind) {
  shared.press = kind;
  document.querySelectorAll('#window-press button').forEach(btn => setLit(btn, btn.dataset.press === kind));
  setText($('window-hint'), PRESS_HINTS[kind]);
}

// ---- buttons and typing ---------------------------------------------------------------------

async function pressButton(button, btn) {
  btn.classList.add('sent');
  await act('button', { button });
  btn.classList.remove('sent');
}

const bytesOf = letter => {
  const code = letter.codePointAt(0);
  return code < 0x80 ? 1 : code < 0x800 ? 2 : code < 0x10000 ? 3 : 4;
};

function partsOf(text) {
  const parts = [];
  let room = 0;
  for (const letter of text) {
    const size = bytesOf(letter);
    if (size > room) {
      parts.push('');
      room = MOST_TYPED;
    }
    parts[parts.length - 1] += letter;
    room -= size;
  }
  return parts;
}

// Each thing typed waits for the one before it. Anything still waiting when the window's
// controls are left is not sent.
function inLine(job) {
  const screen = shared.open;
  shared.line = shared.line.then(() => (shared.open === screen ? job(screen) : undefined)).catch(() => {});
}

const typeKey = key => inLine(screen => act('type', { key }, screen));

// Sends what is in the box, and Enter after it when asked. The box is empty at once: what was
// typed may be a password, and nothing on this page keeps it. Words that were not hidden come
// back when they did not get there.
function typeText(enter) {
  const field = $('window-text');
  const parts = partsOf(field.value);
  const { masked } = shared;
  field.value = '';
  if (!parts.length && !enter) {
    windowSays('Write something in the box first.', false);
    return;
  }
  inLine(async screen => {
    while (parts.length) {
      const went = await act('type', { text: parts[0] }, screen);
      if (!went.ok) {
        if (shared.open !== screen) return;
        if (masked || shared.masked) windowSays(`${went.error} The box was emptied, so type it again.`, false);
        else if (!field.value) field.value = parts.join('');
        return;
      }
      parts.shift();
    }
    if (enter) await act('type', { key: 'enter' }, screen);
  });
}

function setMask(on) {
  shared.masked = on;
  $('window-text').classList.toggle('masked', on);
  setLit($('window-mask'), on);
}

// Over the phone's keyboard, so what is typed and where it goes are both in sight. A pinch also
// changes what is visible, which is not a keyboard.
function fitKeyboard() {
  const seen = window.visualViewport;
  if (!seen) return;
  const typing = $('window-sheet').classList.contains('typing') && Math.abs(seen.scale - 1) < 0.05;
  const under = typing ? Math.max(0, window.innerHeight - seen.height - seen.offsetTop) : 0;
  $('window-sheet').style.setProperty('--keys', `${Math.round(under)}px`);
}

function bindTyping() {
  const field = $('window-text');
  const typing = on => {
    $('window-sheet').classList.toggle('typing', on);
    fitKeyboard();
  };
  field.addEventListener('focus', () => typing(true));
  field.addEventListener('blur', () => typing(false));
  field.addEventListener('keydown', event => {
    // The Enter that takes a word from an input method is not the person's Enter.
    if (event.key !== 'Enter' || event.isComposing) return;
    event.preventDefault();
    typeText(true);
  });
  onTap($('window-type'), () => typeText(false));
  onTap($('window-mask'), () => setMask(!shared.masked));
  document.querySelectorAll('#window-keys button').forEach(btn => onTap(btn, () => typeKey(btn.dataset.key)));
  // Pressing these leaves the keyboard up and everything where it is.
  ['window-view', 'window-type', 'window-mask', 'window-more'].forEach(id => {
    $(id).addEventListener('mousedown', event => {
      if (document.activeElement === field) event.preventDefault();
    });
  });
  if (window.visualViewport) {
    window.visualViewport.addEventListener('resize', fitKeyboard);
    window.visualViewport.addEventListener('scroll', fitKeyboard);
  }
}

function bindWindow() {
  $('page-link').addEventListener('input', pageTyped);
  $('page-link').addEventListener('keydown', event => {
    if (event.key !== 'Enter' || event.isComposing) return;
    event.preventDefault();
    if ($('page-open').dataset.off) toast($('page-open').dataset.off);
    else openPage();
  });
  $('page-surface').addEventListener('change', renderWindow);
  $('page-paste').hidden = !(navigator.clipboard && typeof navigator.clipboard.readText === 'function');
  onTap($('page-paste'), pasteLink);
  onTap($('page-open'), openPage);
  onTap($('page-code'), linkAsCode);

  onTap($('window-close'), closeWindow);
  $('window-sheet-backdrop').addEventListener('click', closeWindow);
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' && shared.open) closeWindow();
  });
  onTap($('window-ask-go'), askForWindow);
  onTap($('window-pair-go'), pairHere);
  $('window-pin').addEventListener('keydown', event => {
    if (event.key === 'Enter') pairHere();
  });
  onTap($('window-off'), takeOff);
  onTap($('window-show'), turnPictureOn);

  const view = $('window-view');
  view.addEventListener('pointerdown', viewDown);
  view.addEventListener('pointermove', viewMove);
  view.addEventListener('pointerup', viewUp);
  view.addEventListener('pointercancel', () => { shared.finger = null; });
  view.addEventListener('contextmenu', event => event.preventDefault());
  document.querySelectorAll('#window-press button').forEach(btn => onTap(btn, () => choosePress(btn.dataset.press)));
  onTap($('window-page-up'), () => scrollWindow('y', PAGE_STEP, { x: 0.5, y: 0.5 }));
  onTap($('window-page-down'), () => scrollWindow('y', -PAGE_STEP, { x: 0.5, y: 0.5 }));
  bindTyping();

  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) {
      if (shared.open && mayWork(shared.open)) startLooking();
      return;
    }
    stopLooking();
    shared.finger = null;
    if (shared.masked) $('window-text').value = '';
  });
}
