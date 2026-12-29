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

function renderLastNight() {
  const box = $('last-night-banner');
  if (!box) return;
  const mayShow = state.role === 'full' || state.role === 'show';
  const text = mayShow && state.last_night ? String(state.last_night) : '';
  box.hidden = !text;
  if (text) setText($('last-night-text'), text);
}

// 'idle' | 'waiting' (tap sent, awaiting null) | 'done' (showing "Taken off.")
let toolTakeOffState = 'idle';

function renderToolOnWall() {
  const box = $('tool-bar');
  if (!box) return;
  const mayShow = state.role === 'full' || state.role === 'show' || state.role === 'room';
  const text = mayShow && state.tool_on_wall ? String(state.tool_on_wall) : '';
  const btn = $('tool-take-off');
  if (text && toolTakeOffState === 'done') toolTakeOffState = 'idle';
  if (!text && toolTakeOffState === 'waiting') toolTakeOffState = 'done';
  if (text) {
    box.hidden = false;
    setText($('tool-line'), text);
    if (btn) btn.hidden = false;
  } else if (mayShow && toolTakeOffState === 'done') {
    box.hidden = false;
    setText($('tool-line'), 'Taken off.');
    if (btn) btn.hidden = true;
  } else {
    toolTakeOffState = 'idle';
    box.hidden = true;
    setText($('tool-line'), '');
    if (btn) btn.hidden = true;
  }
}

function renderHome() {
  if (sync.locked) return;
  placePhoneCard();
  renderLastNight();
  renderToolOnWall();
  renderGuest();
  renderMore();
}

function bindHome() {
  onTap($('guest-play'), () => switchTab('game'));
  onTap($('guest-draw'), () => openMore('more-point', $('sketchpad-panel-slot')));
  const noted = $('last-night-noted');
  if (noted) onTap(noted, () => post('/api/last-night/noted', {}, false, noted));
  const takeOff = $('tool-take-off');
  if (takeOff) {
    onTap(takeOff, () => {
      toolTakeOffState = 'waiting';
      post('/api/tool/take-off', {}, false, takeOff);
    });
  }
}
