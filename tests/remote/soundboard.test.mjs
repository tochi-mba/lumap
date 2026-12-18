import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { load } from './harness.mjs';

const require = createRequire(import.meta.url);
const LumapSoundboard = require('../../crates/lumap-control/assets/remote-soundboard.js');

function walk(el, pred, out = []) {
  if (pred(el)) out.push(el);
  (el.children || []).forEach(c => walk(c, pred, out));
  return out;
}

function clickEl(el, extra = {}) {
  const listeners = el.listeners.get('click') || [];
  listeners.forEach(fn => fn({ type: 'click', target: el, preventDefault() {}, ...extra }));
}

test('describeSpeakerCapability honestly reports mono, stereo, and surround layouts', () => {
  const mono = LumapSoundboard.describeSpeakerCapability({ speaker_layout: 'mono' });
  assert.equal(mono.layout, 'mono');
  assert.match(mono.banner, /Single speaker detected -- all sounds still play, centered/);
  assert.doesNotMatch(mono.banner, /rear walls/);

  const stereo = LumapSoundboard.describeSpeakerCapability({ speaker_layout: 'stereo' });
  assert.equal(stereo.layout, 'stereo');
  assert.match(stereo.banner, /Stereo speakers -- placing sounds on walls moves them left <-> right/);
  assert.doesNotMatch(stereo.banner, /rear walls/);

  const surround = LumapSoundboard.describeSpeakerCapability({
    speaker: { speaker_layout: 'surround', channel_count: 6, channel_labels: ['FL', 'FR', 'C', 'LFE', 'BL', 'BR'] },
  });
  assert.equal(surround.layout, 'surround');
  assert.equal(surround.channelCount, 6);
  assert.match(surround.banner, /Surround sound detected -- throwing sounds to front, side, or rear walls/);
});

test('mountSoundboardPanel places loops, highlights active walls, controls volume/mute/remove, and throws one-shot SFX', async () => {
  const h = load();
  const doc = h.document;
  const host = doc.createElement('div');
  const calls = [];
  const soundboardState = {
    speaker: { speaker_layout: 'stereo', channel_count: 2, channel_labels: ['FL', 'FR'] },
    loops: [
      { id: 'sb-rain-1', clip_id: 'rain', label: 'Rain', surface_id: 'wall-left', uv: [0.3, 0.5], depth: 0.2, volume: 0.7, muted: false },
    ],
    loop_palette: LumapSoundboard.BUILT_IN_LOOPS,
    sfx_palette: LumapSoundboard.BUILT_IN_SFX,
  };

  const panel = LumapSoundboard.mountSoundboardPanel(host, {
    doc,
    fetchImpl: async (url, init) => {
      calls.push([url, JSON.parse(init.body)]);
      return { ok: true, status: 200, async json() { return { ok: true }; } };
    },
    getSurfaces: () => [
      { id: 'wall-left', name: 'Left Wall', rect: [0.05, 0.1, 0.4, 0.8] },
      { id: 'wall-right', name: 'Right Wall', rect: [0.55, 0.1, 0.4, 0.8] },
    ],
    getSoundboard: () => soundboardState,
  });

  // Honest stereo banner is rendered
  const banner = walk(host, el => el.classList.contains('sb-banner'))[0];
  assert.match(banner.textContent, /Stereo speakers/);

  // Active glowing audio ring class appears on wall-left, not wall-right
  const wallBtns = walk(host, el => el.classList.contains('sb-wall-target'));
  assert.equal(wallBtns[0].classList.contains('sb-wall-active'), true);
  assert.equal(wallBtns[1].classList.contains('sb-wall-active'), false);

  // Tap palette chip ("Fireplace") then tap wall-right to place loop
  const fireplaceChip = walk(host, el => el.dataset?.clipId === 'fireplace')[0];
  clickEl(fireplaceChip);
  clickEl(wallBtns[1], { clientX: 260, clientY: 290 });
  assert.equal(calls[0][0], '/api/soundboard/loop');
  assert.equal(calls[0][1].clip_id, 'fireplace');
  assert.equal(calls[0][1].surface_id, 'wall-right');
  assert.equal(calls[0][1].uv.length, 2);

  // Mute and Remove buttons on active loop row
  const muteBtn = walk(host, el => el.tagName === 'BUTTON' && el.textContent === 'Mute')[0];
  assert.equal(muteBtn.getAttribute('aria-pressed'), 'false');
  clickEl(muteBtn);
  assert.deepEqual(calls[1], ['/api/soundboard/loop/mute', { id: 'sb-rain-1', muted: true }]);

  const remBtn = walk(host, el => el.tagName === 'BUTTON' && el.textContent === 'Remove')[0];
  clickEl(remBtn);
  assert.deepEqual(calls[2], ['/api/soundboard/loop/remove', { id: 'sb-rain-1' }]);

  // Per-wall volume slider sends throttled volume update
  const volSlider = walk(host, el => el.tagName === 'INPUT' && (el.getAttribute('aria-label') || '').includes('Volume for Rain'))[0];
  volSlider.value = '0.45';
  (volSlider.listeners.get('input') || []).forEach(fn => fn({ type: 'input', target: volSlider }));
  assert.deepEqual(calls[3], ['/api/soundboard/loop/volume', { id: 'sb-rain-1', volume: 0.45 }]);

  // Switch to Tap to throw SFX mode, select Thunder, and tap corner of wall-left
  const sfxModeBtn = walk(host, el => el.id === 'sb-mode-sfx')[0];
  clickEl(sfxModeBtn);
  assert.equal(sfxModeBtn.getAttribute('aria-pressed'), 'true');
  assert.equal(panel.getMode(), 'sfx');

  const thunderChip = walk(host, el => el.dataset?.clipId === 'thunder')[0];
  clickEl(thunderChip);
  const leftWallAfter = walk(host, el => el.dataset?.surfaceId === 'wall-left')[0];
  clickEl(leftWallAfter, { clientX: 100, clientY: 200 });
  assert.equal(calls[4][0], '/api/soundboard/sfx');
  assert.equal(calls[4][1].surface_id, 'wall-left');
  assert.equal(calls[4][1].clip_id, 'thunder');
  assert.deepEqual(calls[4][1].uv, [0, 0]);
});
