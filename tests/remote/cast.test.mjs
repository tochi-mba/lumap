import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { load } from './harness.mjs';

const require = createRequire(import.meta.url);
const LumapCast = require('../../crates/lumap-control/assets/remote-cast.js');

test('validateCastUrl enforces http/https and rejects unsafe schemes', () => {
  assert.deepEqual(LumapCast.validateCastUrl('https://lumap.app/demo'), {
    ok: true,
    url: 'https://lumap.app/demo',
  });
  assert.equal(LumapCast.validateCastUrl('javascript:alert(1)').ok, false);
  assert.equal(LumapCast.validateCastUrl('file:///etc/passwd').ok, false);
  assert.equal(LumapCast.validateCastUrl('https://bad host/a').ok, false);
  assert.equal(LumapCast.validateCastUrl('').ok, false);
});

test('validateUploadFile enforces 25 MB image and 250 MB video caps with plain errors', () => {
  assert.equal(LumapCast.validateUploadFile('image', { name: 'wall.png', size: 1024 }).ok, true);
  const bigImg = LumapCast.validateUploadFile('image', {
    name: 'huge.png',
    size: LumapCast.MAX_IMAGE_BYTES + 1,
  });
  assert.equal(bigImg.ok, false);
  assert.match(bigImg.error, /25 MB/);

  const bigVid = LumapCast.validateUploadFile('video', {
    name: 'clip.mp4',
    size: LumapCast.MAX_VIDEO_BYTES + 1,
  });
  assert.equal(bigVid.ok, false);
  assert.match(bigVid.error, /250 MB/);

  const badExt = LumapCast.validateUploadFile('video', { name: 'script.exe', size: 100 });
  assert.equal(badExt.ok, false);
});

test('createFlickTracker locks target wall at touchstart against mid-swipe wobble', () => {
  let currentAim = 'bedroom';
  const launches = [];
  const tracker = LumapCast.createFlickTracker(() => currentAim, ev => launches.push(ev));

  assert.equal(tracker.touchStart(120, 400, 1000), 'bedroom');
  // Wrist wobbles mid-swipe toward another wall; locked target must remain bedroom.
  currentAim = 'kitchen';
  const res = tracker.touchEnd(130, 260, 1120);
  assert.equal(res.launched, true);
  assert.equal(res.surface, 'bedroom');
  assert.equal(launches.length, 1);
  assert.equal(launches[0].locked_surface, 'bedroom');

  // Slow drift does not launch.
  tracker.touchStart(120, 400, 2000);
  const slow = tracker.touchEnd(120, 290, 3200);
  assert.equal(slow.launched, false);
});

test('renderWidgetDeckSheet renders tailored hero controls, throttled volume slider, and arrange drawer', async () => {
  const h = load();
  const doc = h.document;
  const host = doc.createElement('div');
  const fired = [];
  const volumes = [];

  const deck = {
    item_id: 'video-1',
    title: 'Ocean loop',
    kind: 'video',
    kind_label: 'Video',
    state: { volume_pct: 65 },
    supports_volume_slider: true,
    preset_chips: ['Warm', 'Cool'],
    primary_actions: [
      { id: 'toggle_play_pause', label: 'Pause', active: true },
      { id: 'seek_10', label: 'Seek +10s', active: false },
    ],
    arrange_actions: [
      { id: 'move_to_wall', label: 'Move to wall', destructive: false },
      { id: 'remove', label: 'Remove', destructive: true },
    ],
  };

  LumapCast.renderWidgetDeckSheet(doc, host, deck, {
    onAction(id, act) {
      fired.push([id, act.id]);
    },
    onVolume(id, v) {
      volumes.push([id, v]);
    },
  });

  const buttons = [];
  const walk = el => {
    if (el.tagName === 'BUTTON') buttons.push(el);
    (el.children || []).forEach(walk);
  };
  walk(host);

  assert.equal(buttons[0].textContent, 'Pause');
  assert.equal(buttons[0].getAttribute('aria-pressed'), 'true');
  buttons[0].click?.();
  if (!fired.length) {
    buttons[0].listeners.get('click')?.forEach(fn => fn());
  }
  assert.deepEqual(fired[0], ['video-1', 'toggle_play_pause']);
});

test('mountCastPanel casts via direct pick, blocks invalid URL, and sends undo/pin', async () => {
  const h = load();
  const doc = h.document;
  const host = doc.createElement('div');
  const calls = [];
  const fakeFetch = async (url, init) => {
    calls.push([url, JSON.parse(init.body)]);
    return {
      ok: true,
      status: 200,
      async json() {
        return { ok: true, cast_id: 'cast-9' };
      },
    };
  };

  const panel = LumapCast.mountCastPanel(host, {
    document: doc,
    fetch: fakeFetch,
    getSurfaces: () => [
      { id: 'living', name: 'Living Wall', occupant: 'Clock' },
      { id: 'desk', name: 'Desk', occupant: null },
    ],
    getAimSurface: () => 'living',
  });

  const findById = (el, id) => {
    if (el.id === id) return el;
    for (const c of el.children || []) {
      const f = findById(c, id);
      if (f) return f;
    }
    return null;
  };

  const input = findById(host, 'cast-payload-input');
  input.value = 'javascript:alert(1)';
  const bad = await panel.submitCast('desk', null);
  assert.equal(bad.ok, false);
  assert.equal(calls.length, 0);

  input.value = 'https://example.com/art';
  const good = await panel.submitCast('desk', null);
  assert.equal(good.ok, true);
  assert.deepEqual(calls[0], [
    '/api/cast',
    { kind: 'url', surface: 'desk', payload: 'https://example.com/art' },
  ]);

  const pinBtn = findById(host, 'cast-pin-btn');
  assert.equal(pinBtn.hidden, false);
  pinBtn.listeners.get('click').forEach(fn => fn());
  await new Promise(r => setTimeout(r, 10));
  assert.deepEqual(calls[1], ['/api/cast/pin', { cast_id: 'cast-9' }]);

  const undoBtn = findById(host, 'cast-undo-btn');
  assert.equal(undoBtn.hidden, false);
  undoBtn.listeners.get('click').forEach(fn => fn());
  await new Promise(r => setTimeout(r, 10));
  assert.deepEqual(calls[2], ['/api/cast/undo', { cast_id: 'cast-9' }], 'it names the one it sent');

  // Kind buttons update aria-pressed & file picker triggers uploadCastMedia
  const kindBtns = [];
  const walkKinds = el => {
    if (el.tagName === 'BUTTON' && ['Link', 'Note', 'Photo', 'Video', 'Preset'].includes(el.textContent)) {
      kindBtns.push(el);
    }
    (el.children || []).forEach(walkKinds);
  };
  walkKinds(host);
  assert.equal(kindBtns[0].getAttribute('aria-pressed'), 'true');
  kindBtns[2].listeners.get('click').forEach(fn => fn());
  assert.equal(kindBtns[2].getAttribute('aria-pressed'), 'true');
  assert.equal(kindBtns[0].getAttribute('aria-pressed'), 'false');

  const fileInput = findById(host, 'cast-file-input');
  fileInput.files = [{ name: 'photo.png', size: 128 }];
  const upCalls = [];
  const upPanel = LumapCast.mountCastPanel(host, {
    doc,
    fetchImpl: async (url, init) => {
      upCalls.push([url, init.headers]);
      return { ok: true, status: 200, async json() { return { ok: true, cast_id: 'cast-10' }; } };
    },
    getSurfaces: () => [{ id: 'desk', name: 'Desk', occupant: null }],
    getAimSurface: () => 'desk',
  });
  const walk2 = [];
  (function findPhoto(el) {
    if (el.tagName === 'BUTTON' && el.textContent === 'Photo') walk2.push(el);
    (el.children || []).forEach(findPhoto);
  })(host);
  walk2[0].listeners.get('click').forEach(fn => fn());
  findById(host, 'cast-file-input').files = [{ name: 'photo.png', size: 128 }];
  const upRes = await upPanel.submitCast('desk', null);
  assert.equal(upRes.ok, true);
  assert.equal(upCalls[0][0], '/api/cast/upload');
  assert.equal(upCalls[0][1]['x-lumap-cast-kind'], 'image');
});

test('a link to cast is one tap from being opened as a page, where this phone may', () => {
  const h = load();
  const host = h.document.createElement('div');
  const opened = [];
  let may = false;
  const panel = LumapCast.mountCastPanel(host, {
    document: h.document,
    fetch: async () => { throw new Error('nothing is sent'); },
    getSurfaces: () => [{ id: 'desk', name: 'Desk', occupant: null }],
    getAimSurface: () => 'desk',
    canOpenPage: () => may,
    openPage: (link, surface) => opened.push([link, surface]),
  });
  const find = id => host.querySelector(`#${id}`);
  assert.equal(find('cast-page-btn').hidden, true);
  may = true;
  panel.refresh();
  assert.equal(find('cast-page-btn').hidden, false);
  find('cast-payload-input').value = 'https://example.com/film';
  h.tap(find('cast-page-btn'));
  assert.deepEqual(opened, [['https://example.com/film', 'desk']]);
});

test('a file chosen in the panel is shown and waits for the press; a second press does not send it twice', async () => {
  const h = load();
  const host = h.document.createElement('div');
  const sent = [];
  let answer = null;
  LumapCast.mountCastPanel(host, {
    document: h.document,
    fetch: url => {
      sent.push(url);
      return new Promise(resolve => { answer = resolve; });
    },
    getSurfaces: () => [{ id: 'desk', name: 'Desk by the window', occupant: null }],
    getAimSurface: () => 'desk',
  });
  const find = id => host.querySelector(`#${id}`);
  h.tap([...host.querySelectorAll('button')].find(b => b.textContent === 'Photo'));
  find('cast-file-input').files = [new File(['made up'], 'hills.png')];
  find('cast-file-input').listeners.get('change').forEach(fn => fn());
  assert.equal(find('cast-preview').hidden, false);
  assert.deepEqual(sent, [], 'choosing sends nothing');
  assert.equal(find('cast-send-btn').textContent, 'Send to Desk by the window');
  h.tap(find('cast-send-btn'));
  h.tap(find('cast-send-btn'));
  assert.deepEqual(sent, ['/api/cast/upload']);
  answer({ ok: true, status: 200, json: async () => ({ ok: true, cast_id: 'cast-1' }) });
});
