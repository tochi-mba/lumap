// lumap phone remote: what the Room tab shows first. The scene, the lamp, the sound, Good night
// and Send a photo stay on the page; everything else waits under More, in groups with one line
// each. A guest is met with what works for a guest right now. It loads after remote.js and its
// panels, and decides nothing: lumap checks what each link may do.
'use strict';

const offThePage = el => el.hidden || el.classList.contains('role-off');

// Whether opening a group would show this part of it. A panel's empty place is not a part.
function hasSomething(el) {
  if (offThePage(el)) return false;
  return !/-(slot|mount)$/.test(el.id) || Array.from(el.children).some(hasSomething);
}

// A group with nothing in it for this link, or for this room, is not there at all.
function renderMore() {
  const groups = Array.from(document.querySelectorAll('.more-group'));
  groups.forEach(group => {
    group.hidden = !Array.from(group.querySelector('.more-body').children).some(hasSomething);
  });
  $('room-more-title').hidden = groups.every(offThePage);
  setText($('computer-says'), state.role === 'guest'
    ? 'Cover its screens' : 'Its mouse, its keyboard, and covering its screens');
}

function openMore(id, part) {
  const group = $(id);
  group.open = true;
  if (part && typeof part.scrollIntoView === 'function') part.scrollIntoView({ block: 'start' });
  focusOn(group.querySelector('summary'));
}

// Which walls a guest may draw on is the host's to say; an empty list with drawing on is every wall.
function guestMayDraw() {
  const sketch = state.sketch || {};
  return !!sketch.allow_guest_sketch && Array.isArray(sketch.surfaces) && sketch.surfaces.length > 0;
}

// What a guest asks the companion for. lumap decides, and the answer comes back to this phone alone.
const guestAsk = { busy: false, until: 0, timer: null };
const WAIT_SAID = /\(wait (\d+) s\)/; // how lumap says how long a guest's next change must wait
const NOT_FOR_GUESTS = /^Guests may only ask|not allowed to do that/;

// The seconds stand on the button alone: a screen reader is told once, not every second.
function showGuestSend() {
  const left = Math.ceil((guestAsk.until - performance.now()) / 1000);
  if (left > 0 && guestAsk.timer === null) guestAsk.timer = setInterval(showGuestSend, 1000);
  if (left <= 0 && guestAsk.timer !== null) {
    clearInterval(guestAsk.timer);
    guestAsk.timer = null;
    sayToGuest('You can ask again now.');
  }
  $('guest-ask-send').disabled = guestAsk.busy || left > 0;
  setText($('guest-ask-send'), left > 0 ? `Wait ${left} s` : 'Send');
}

function sayToGuest(text, refused) {
  setClass($('guest-ask-says'), refused ? 'notice warn' : 'empty');
  setText($('guest-ask-says'), text);
}

function guestRefused(why) {
  const wait = WAIT_SAID.exec(why);
  if (!wait) return NOT_FOR_GUESTS.test(why) ? 'Guests cannot change that. Ask the host.' : why;
  guestAsk.until = performance.now() + Number(wait[1]) * 1000;
  return 'Too soon. You can ask again when Send is back.';
}

async function sendGuestAsk() {
  const input = $('guest-ask-text');
  const text = input.value.trim();
  if (!text || $('guest-ask-send').disabled) return;
  guestAsk.busy = true;
  sayToGuest('');
  showGuestSend();
  const went = await askLumap('/api/companion/tell', withParty({ text }), () => {
    guestAsk.busy = false;
    sayToGuest(NO_ANSWER, true);
    showGuestSend();
  });
  guestAsk.busy = false;
  if (went.ok && input.value.trim() === text) input.value = '';
  if (went.ok) sayToGuest('Sent. Look at the wall for the answer.');
  else sayToGuest(guestRefused(went.error), true);
  showGuestSend();
}

function guestWords(playing, draws) {
  const lamp = !$('lamp-card').hidden && !state.params['/show/blackout'];
  const can = [];
  if (playing) can.push('A game is on. You can play it, or watch it from your phone.');
  if (draws) can.push('You may draw on the wall.');
  if (lamp) can.push('You can set the lamp below.');
  if (!playing && !draws) can.push('Keep this page open: it changes by itself when a game starts.');
  return can.join(' ');
}

function renderGuest() {
  const guest = state.role === 'guest';
  const playing = !!(state.game && state.game.active);
  const draws = guestMayDraw();
  $('sketchpad-panel-slot').hidden = guest && !draws;
  $('trackpad-panel-slot').hidden = guest && !(Array.isArray(state.screens) && state.screens.length);
  // With no lamp there is nothing in a guest's bar here: no empty strip over the page.
  $('thumbbar').hidden = guest && activeTab === 'room' && $('thumb-lamp').hidden;
  if (!guest) return;
  setText($('guest-says'), guestWords(playing, draws));
  $('guest-play').hidden = !playing;
  $('guest-draw').hidden = !draws;
  $('guest-ask-card').hidden = !state.guest_ask;
}

// A link without a Room tab keeps this phone's name at the end of the tab it has.
function placePhoneCard() {
  const slot = $('phone-identity-slot');
  const home = { show: $('tab-show'), game: $('tab-game') }[state.role] || $('more-phone').querySelector('.more-body');
  if (slot.parentNode !== home) home.appendChild(slot);
}

// true, false, or null while lumap has not said.
function phoneIsKnown() {
  const menu = globalThis.lumapWallMenu;
  return menu && typeof menu.phoneKnown === 'function' ? menu.phoneKnown() : null;
}

function renderHome() {
  if (sync.locked) return;
  placePhoneCard();
  renderGuest();
  renderMore();
}

function bindHome() {
  // The words go with it: a note that says something else by now has not been read, and stays.
  onTap($('last-night-noted'), () => {
    setParam('/show/last_night_noted', state.last_night, $('last-night-noted'));
  });
  onTap($('guest-play'), () => switchTab('game'));
  onTap($('guest-draw'), () => openMore('more-point', $('sketchpad-panel-slot')));
  onTap($('guest-ask-send'), sendGuestAsk);
  $('guest-ask-text').addEventListener('keydown', event => {
    if (event.key === 'Enter') sendGuestAsk();
  });
}
