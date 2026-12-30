// lumap phone remote: how a live update meets a person's hands. It loads after remote.js, and
// every part of the page that draws what lumap says uses these instead of writing over a field
// or building a list again:
//   showField   a text field or a picker: words being typed and an open picker are never touched
//   showRange   a slider (remote.js): the finger's value wins while it is held
//   syncList    a list updated in place, so a focused or pressed button stays where it is
//   redrawList  a list that is built again, but only when it changed and nothing in it is in use
//   openSheet / closeSheet   focus goes into a sheet, stays in it, and goes back where it was
'use strict';

const fields = new WeakMap(); // field -> what lumap last said it holds, and what a person did to it
const press = { on: null, waiting: false }; // the control under a finger, and lists waiting for it
const HELD = 'finger'; // the hold that keeps a slider's list still a moment after it moved

const holdsNode = (host, el) => !!(host && el && typeof host.contains === 'function' && host.contains(el));
const focusOn = el => { if (el && typeof el.focus === 'function') el.focus({ preventScroll: true }); };

// ---- fields ---------------------------------------------------------------------------

function fieldOf(el) {
  let f = fields.get(el);
  if (f) return f;
  f = { key: null, given: null, dirty: false, open: false, sent: null, note: null, what: '' };
  fields.set(el, f);
  el.addEventListener('focus', () => { f.open = true; });
  el.addEventListener('input', () => {
    if (el.tagName === 'SELECT') return;
    f.dirty = el.value !== f.given;
    f.sent = null;
    if (!f.dirty) dropNote(f);
  });
  el.addEventListener('change', () => {
    if (el.tagName !== 'SELECT') return;
    f.open = false;
    hold(el, DRAG_HOLD_MS);
  });
  el.addEventListener('blur', () => {
    f.open = false;
    if (!f.dirty && f.given !== null && el.value !== f.given && !held(el)) render();
  });
  return f;
}

function dropNote(f) {
  if (f.note) f.note.remove();
  f.note = null;
}

const shorten = text => (text.length > 60 ? `${text.slice(0, 57)}...` : text);

// Says beside the field, not over it, that lumap has something else now.
function noteBeside(el, f) {
  const says = f.given.trim() ? `now says "${shorten(f.given)}"` : 'is now empty';
  const words = `${f.what} was changed somewhere else and ${says}. What you typed is still here.`;
  if (!f.note) {
    const row = el.parentNode;
    if (!row || !row.parentNode) return;
    const note = document.createElement('div');
    note.className = 'notice field-note';
    note.setAttribute('role', 'status');
    const line = document.createElement('span');
    const take = document.createElement('button');
    take.className = 'chip';
    take.textContent = 'Use the new words';
    take.addEventListener('click', () => {
      forgetField(el);
      el.value = f.given;
      focusOn(el);
    });
    note.append(line, take);
    const box = row.parentNode;
    box.insertBefore(note, box.children[Array.from(box.children).indexOf(row) + 1] || null);
    f.note = note;
  }
  if (f.note.children[0].textContent !== words) f.note.children[0].textContent = words;
}

// Shows what lumap says a field holds, unless a person is using it. `key` names the thing the
// field is about (a new one starts clean), `what` is what the note calls it.
function showField(el, value, { key = '', what = 'This' } = {}) {
  const f = fieldOf(el);
  const given = String(value ?? '');
  if (f.key !== key) {
    forgetField(el);
    f.key = key;
    f.given = null;
  }
  f.what = what;
  const changed = f.given !== given;
  const first = f.given === null;
  f.given = given;
  if (el.value === given) {
    f.dirty = false;
    f.sent = null;
    dropNote(f);
    return;
  }
  const select = el.tagName === 'SELECT';
  const used = select
    ? f.open || held(el) || el.dataset.tapId !== undefined
    : f.dirty || document.activeElement === el;
  // Words this phone sent may come back tidied: those are not somebody else's change.
  const mine = changed && f.sent !== null && f.sent === el.value;
  if (first || !used || mine) {
    el.value = given;
    forgetField(el);
  } else if (!select && changed) {
    noteBeside(el, f);
  }
}

// The words in `el` were sent: whatever lumap makes of them is what the field shows next.
function sentField(el) {
  fieldOf(el).sent = el.value;
}

// The person is done with what they typed (saved, closed, or took the new words).
function forgetField(el) {
  const f = fieldOf(el);
  f.dirty = false;
  f.sent = null;
  dropNote(f);
}

const typedIn = el => !!(el && fields.has(el) && fields.get(el).dirty);

// A picker's choices, built again only when they differ, and never while it is open.
function showOptions(select, pairs) {
  const f = fieldOf(select);
  const has = Array.from(select.children).map(o => `${o.value}=${o.textContent}`).join('\n');
  if (f.open || has === pairs.map(pair => pair.join('=')).join('\n')) return;
  const keep = select.value;
  select.replaceChildren(...pairs.map(([value, textContent]) => (
    Object.assign(document.createElement('option'), { value, textContent }))));
  select.value = pairs.some(([value]) => value === keep) ? keep : (pairs[0] ? pairs[0][0] : '');
}

// ---- lists ----------------------------------------------------------------------------

// Makes `host` show `items` in order, keeping the element of every item that stays.
// `make(now, item)` builds one, where `now()` is the item as lumap last sent it, so a button always
// acts on what is true; `update(el, item)` draws it.
function syncList(host, items, keyOf, make, update) {
  const focused = holdsNode(host, document.activeElement) ? document.activeElement : null;
  const was = focused ? Array.from(host.children).findIndex(el => el === focused || holdsNode(el, focused)) : -1;
  const old = new Map(Array.from(host.children).map(el => [el.dataset.liveKey, el]));
  const seen = new Map();
  const wanted = items.map(item => {
    const key = String(keyOf(item));
    const nth = (seen.get(key) || 0) + 1;
    seen.set(key, nth);
    return nth === 1 ? key : `${key}#${nth}`;
  });
  const keep = new Set(wanted);
  Array.from(host.children).forEach(el => {
    if (el.dataset.liveKey === undefined || !keep.has(el.dataset.liveKey)) el.remove();
  });
  items.forEach((item, i) => {
    let el = old.get(wanted[i]);
    if (!el) {
      el = make(() => el.liveItem, item);
      el.dataset.liveKey = wanted[i];
    }
    el.liveItem = item;
    update(el, item);
    if (host.children[i] !== el) host.insertBefore(el, host.children[i] || null);
  });
  if (!focused || document.activeElement === focused) return;
  if (focused.isConnected) {
    focusOn(focused);
    return;
  }
  // What was focused is gone: the nearest one left, so nobody is thrown to the top of the page.
  const near = host.children[Math.min(was, host.children.length - 1)];
  if (near) focusOn(near.tagName === 'BUTTON' ? near : near.querySelector?.('button, input'));
}

const setText = (el, text) => { if (el.textContent !== text) el.textContent = text; };
const setClass = (el, name) => { if (el.className !== name) el.className = name; };

const nameOf = el => el.getAttribute('aria-label') || el.textContent;

// For the lists that are built from scratch: nothing happens while they would look the same,
// and a list with a finger on it waits until the finger is up. `make()` returns the elements.
function redrawList(host, looks, make) {
  if (host.liveLooks === looks) return;
  if (holdsNode(host, press.on)) {
    press.waiting = true;
    return;
  }
  const focused = holdsNode(host, document.activeElement) ? nameOf(document.activeElement) : null;
  host.liveLooks = looks;
  host.replaceChildren(...make());
  if (focused === null) return;
  const again = Array.from(host.querySelectorAll('button, input, select, a')).find(el => nameOf(el) === focused);
  focusOn(again);
}

function letGo() {
  if (press.on === null) return;
  // The click comes after the finger goes up, and must still find the button it pressed.
  setTimeout(() => {
    if (held(HELD)) return;
    press.on = null;
    if (press.waiting) {
      press.waiting = false;
      render();
    }
  }, 60);
}

function bindLive() {
  document.addEventListener('pointerdown', event => { press.on = (event && event.target) || null; });
  document.addEventListener('pointerup', letGo);
  document.addEventListener('pointercancel', letGo);
  // The press is over once it is a click: what the button does may draw its own list again.
  document.addEventListener('click', () => { if (!held(HELD)) press.on = null; }, true);
  // A browser may cancel the pointer of a slider it goes on moving.
  document.addEventListener('input', event => {
    if (!event || !event.target || event.target.type !== 'range') return;
    press.on = event.target;
    press.waiting = true;
    hold(HELD, DRAG_HOLD_MS);
  });
  document.addEventListener('change', event => {
    if (event && event.target === press.on && held(HELD)) release(HELD);
  });
}

// Called on every draw: a slider's hold that ran out lets its list be drawn.
function settlePress() {
  if (press.on && press.on.type === 'range' && press.waiting && !held(HELD)) {
    press.on = null;
    press.waiting = false;
  }
}

// ---- sheets ---------------------------------------------------------------------------

const sheet = { el: null, from: null };
const BEHIND_SHEET = ['.topbar', '#wall-line', '#tabs', 'main'];

function behindSheet(off) {
  BEHIND_SHEET.forEach(what => document.querySelectorAll(what).forEach(el => { el.inert = off; }));
  document.body.classList.toggle('sheet-open', off);
}

// Shows `el` over the page. Focus goes to its title (never to a field: that would bring the
// keyboard up over the sheet). Whoever opens a sheet closes it on Escape.
function openSheet(el, title) {
  if (sheet.el !== el) sheet.from = document.activeElement || null;
  sheet.el = el;
  el.hidden = false;
  behindSheet(true);
  title.setAttribute('tabindex', '-1');
  focusOn(title);
}

// Hides it and puts focus back on what opened it, or on `fallback` when that is gone.
function closeSheet(el, fallback) {
  el.hidden = true;
  if (sheet.el !== el) return;
  behindSheet(false);
  const { from } = sheet;
  sheet.el = null;
  sheet.from = null;
  focusOn(from && from !== document.body && from.isConnected ? from : fallback);
}

const canFocus = el => !el.disabled && !el.closest('[hidden], .role-off') && el.getAttribute('tabindex') !== '-1';

function sheetKeys(event) {
  if (!sheet.el || !event || event.key !== 'Tab' || typeof sheet.el.querySelectorAll !== 'function') return;
  // Blackout stays in reach: it is the one control outside the sheet that Tab still finds.
  const inside = Array.from(sheet.el.querySelectorAll('button, input, select, textarea, summary, a, [tabindex]'));
  const stops = [...inside, $('blackout')].filter(canFocus);
  const at = stops.indexOf(document.activeElement);
  const next = event.shiftKey ? at - 1 : at + 1;
  event.preventDefault();
  focusOn(stops[(next + stops.length) % stops.length]);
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
