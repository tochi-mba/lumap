// lumap phone remote: a photo or a film for a wall. It is chosen, seen, and sent to a wall the
// button names; nothing leaves the phone before that press. It loads after remote.js, and sends
// through the same door as the panel that casts links and notes (remote-cast.js).
'use strict';

const PHOTO_UNDO_MS = 5000; // as long as lumap offers it on the computer
const photo = {
  file: null, kind: 'image', fits: false, url: null, wall: '',
  sending: false, flight: null, sentTo: '', castId: '', undoTimer: null,
};

const localUrls = typeof URL === 'function' && typeof URL.createObjectURL === 'function';
const photoWalls = () => (Array.isArray(state.room_surfaces) ? state.room_surfaces : []);
const wallName = id => (photoWalls().find(w => w.id === id) || {}).name || id;

function photoSays(text, bad) {
  const says = $('photo-says');
  setText(says, text);
  says.classList.toggle('bad', !!bad);
  says.hidden = !text;
}

function kindOfFile(file) {
  const film = /^video\//.test(file.type || '') || /\.(mp4|mov|webm|mkv)$/i.test(file.name || '');
  return film ? 'video' : 'image';
}

// The picture is shown from the phone itself; nothing is sent to show it.
function drawPhoto() {
  const { file, kind } = photo;
  const view = $('photo-view');
  if (photo.url) URL.revokeObjectURL(photo.url);
  photo.url = localUrls ? URL.createObjectURL(file) : null;
  const name = document.createElement('div');
  name.className = 'muted';
  name.textContent = file.name;
  if (!photo.url) {
    view.replaceChildren(name);
    return;
  }
  const el = document.createElement(kind === 'video' ? 'video' : 'img');
  if (kind === 'video') {
    ['controls', 'playsinline', 'muted'].forEach(a => el.setAttribute(a, ''));
    el.muted = true;
    el.setAttribute('aria-label', 'The film you chose');
  } else {
    el.setAttribute('alt', 'The photo you chose');
  }
  el.src = photo.url;
  view.replaceChildren(el, name);
}

function forgetPhoto() {
  if (photo.url) URL.revokeObjectURL(photo.url);
  if (photo.undoTimer !== null) clearTimeout(photo.undoTimer);
  Object.assign(photo, { file: null, url: null, sending: false, sentTo: '', castId: '', undoTimer: null });
  $('photo-view').replaceChildren();
  photoSays('');
}

function choosePhoto() {
  const input = $('photo-file');
  input.value = ''; // so the same file can be chosen twice
  if (typeof input.click === 'function') input.click();
}

function takePhoto() {
  const [file] = $('photo-file').files || [];
  if (!file) return;
  forgetPhoto();
  photo.file = file;
  photo.kind = kindOfFile(file);
  setText($('photo-title'), photo.kind === 'video' ? 'Send a film' : 'Send a photo');
  drawPhoto();
  const fits = globalThis.LumapCast.validateUploadFile(photo.kind, file);
  photoSays(fits.ok ? '' : `This one cannot go to a wall. ${fits.error}`, !fits.ok);
  photo.fits = fits.ok;
  if ($('photo-sheet').hidden) {
    $('photo-sheet-backdrop').hidden = false;
    openSheet($('photo-sheet'), $('photo-title'));
  }
  renderPhoto();
}

function closePhoto() {
  if ($('photo-sheet').hidden) return;
  $('photo-sheet-backdrop').hidden = true;
  closeSheet($('photo-sheet'), $('photo-start'));
  // One on its way is given up: what nobody waits for must not appear on a wall.
  if (photo.flight) photo.flight.end('');
  forgetPhoto();
}

function renderPhoto() {
  if ($('photo-sheet').hidden) return;
  if (state.role !== 'full' && state.role !== 'room') {
    closePhoto();
    return;
  }
  const walls = photoWalls();
  if (!walls.some(w => w.id === photo.wall)) photo.wall = walls.length ? walls[0].id : '';
  syncList($('photo-walls'), walls, w => w.id, now => {
    const chip = document.createElement('button');
    chip.className = 'chip';
    onTap(chip, () => {
      photo.wall = now().id;
      renderPhoto();
    });
    return chip;
  }, (chip, w) => {
    setText(chip, w.name || w.id);
    setLit(chip, w.id === photo.wall);
    chip.disabled = photo.sending;
  });
  const done = !!photo.sentTo;
  $('photo-pick').hidden = done || !photo.fits || !walls.length;
  const send = $('photo-send');
  send.hidden = done || !photo.fits;
  send.disabled = photo.sending || !photo.wall;
  const idle = photo.wall ? `Send to ${wallName(photo.wall)}` : 'There is no wall to send it to yet';
  setText(send, photo.sending ? `Sending to ${wallName(photo.wall)}...` : idle);
  setText($('photo-again'), done ? 'Send another' : 'Choose another');
  $('photo-again').disabled = photo.sending;
  $('photo-undo').hidden = !done || !photo.castId || photo.undoTimer === null;
  setText($('photo-close'), done ? 'Done' : 'Cancel');
}

async function sendPhoto() {
  if (photo.sending || !photo.file || !photo.wall) return;
  const { file, kind, wall } = photo;
  photo.sending = true;
  photoSays('');
  renderPhoto();
  // Given up when the link drops or the page goes out of sight, so it never lands late.
  const flight = droppable(null);
  photo.flight = flight;
  let went;
  try {
    went = await globalThis.LumapCast.uploadCastMedia(pageFetch, kind, file, wall, null, flight ? flight.signal : undefined);
  } catch (e) {
    went = { ok: false, error: (flight && flight.why) || 'lumap cannot be reached.' };
  } finally {
    answered(flight);
    if (photo.flight === flight) photo.flight = null;
  }
  if (photo.file !== file) return; // closed, or another one chosen, meanwhile
  photo.sending = false;
  if (!went.ok) {
    photoSays(`It was not sent. ${went.error || 'lumap did not say why.'}`, true);
    renderPhoto();
    return;
  }
  buzz([20, 30, 20]);
  photo.sentTo = wall;
  photo.castId = (went.data && went.data.cast_id) || '';
  photoSays(`Sent to ${wallName(wall)}. Look at the wall.`);
  photo.undoTimer = setTimeout(() => {
    photo.undoTimer = null;
    if (photo.sentTo) photoSays(`Sent to ${wallName(wall)}. To take it off later, open On the walls.`);
    renderPhoto();
  }, PHOTO_UNDO_MS);
  renderPhoto();
  focusOn($('photo-close'));
}

// Takes back the photo this sheet sent, named by the id lumap gave it, and nothing else.
async function undoPhoto() {
  if (photo.undoTimer === null || !photo.castId) return;
  clearTimeout(photo.undoTimer);
  photo.undoTimer = null;
  const { file, sentTo, castId } = photo;
  renderPhoto();
  focusOn($('photo-close'));
  const went = await askLumap('/api/cast/undo', { cast_id: castId });
  if (photo.file !== file) return;
  const why = went.said ? went.error : `It may still be up. ${went.error} Look at the wall.`;
  photoSays(went.ok ? `Taken off ${wallName(sentTo)} again.` : why, !went.ok);
}

function bindPhoto() {
  onTap($('photo-start'), choosePhoto);
  onTap($('photo-again'), choosePhoto);
  onTap($('photo-send'), sendPhoto);
  onTap($('photo-undo'), undoPhoto);
  onTap($('photo-close'), closePhoto);
  $('photo-sheet-backdrop').addEventListener('click', closePhoto);
  $('photo-file').addEventListener('change', takePhoto);
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape') closePhoto();
  });
}
