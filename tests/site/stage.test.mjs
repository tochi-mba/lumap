// Tests for site/stage.js against a minimal stand-in DOM and Canvas 2D context.
// Run with: node --test --experimental-test-coverage --test-coverage-include='site/**' tests/site/*.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  CAM_W, CAM_H, LOOK_PRESETS, PRIVACY_NOTE, CAMERA_ACTIVE_NOTE, CAMERA_FALLBACK_NOTE,
  clamp, nearestSurface, analyzeFrame, stepTrail, drawStage, applyPreset, applyMode,
  stopMediaStream, createStageController, startStage,
} from '../../site/stage.js';
import { FakeDocument, FakeElement } from './fake-dom.mjs';

function makeCanvasContext() {
  const ops = [];
  const makeGrad = () => ({
    stops: [],
    addColorStop(at, colour) { this.stops.push([at, colour]); },
  });
  return {
    ops,
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 0,
    lineCap: '',
    clearRect(...args) { ops.push(['clearRect', ...args]); },
    createRadialGradient(...args) {
      const grad = makeGrad();
      ops.push(['createRadialGradient', args, grad]);
      return grad;
    },
    fillRect(...args) { ops.push(['fillRect', ...args]); },
    beginPath() { ops.push(['beginPath']); },
    moveTo(...args) { ops.push(['moveTo', ...args]); },
    lineTo(...args) { ops.push(['lineTo', ...args]); },
    stroke() { ops.push(['stroke', this.strokeStyle, this.lineWidth]); },
    drawImage(...args) { ops.push(['drawImage', ...args]); },
    getImageData() { return { data: this.imageData ?? new Uint8ClampedArray(CAM_W * CAM_H * 4) }; },
  };
}

function makeStageElement(attrs = {}) {
  const el = new FakeElement(attrs);
  const origToggle = el.classList.toggle;
  el.classList = {
    toggle: (name, on) => origToggle(name, on),
    add: name => el.classes.add(name),
    remove: name => el.classes.delete(name),
  };
  el.styleMap = {};
  el.style = {
    setProperty: (k, v) => { el.styleMap[k] = v; },
  };
  el.offsetWidth = 500;
  el.getBoundingClientRect = () => ({ left: 100, top: 50, width: 400, height: 320 });
  el.bySelector = {};
  el.querySelector = selector => (el.bySelector[selector] ?? [])[0] ?? null;
  el.querySelectorAll = selector => el.bySelector[selector] ?? [];
  return el;
}

function createFixture({ reducedMotion = false, mediaDevices = null } = {}) {
  const doc = new FakeDocument();
  const root = makeStageElement();
  const wall = makeStageElement({ 'data-projectors': '2' });
  const canvas = Object.assign(makeStageElement(), { width: 500, height: 400 });
  const canvasCtx = makeCanvasContext();
  canvas.getContext = () => canvasCtx;

  const samplerCtx = makeCanvasContext();
  const sampler = Object.assign(makeStageElement(), { width: 0, height: 0 });
  sampler.getContext = () => samplerCtx;
  doc.createElement = () => sampler;

  const video = Object.assign(makeStageElement({ hidden: true }), {
    srcObject: null,
    readyState: 0,
    playCalls: 0,
    async play() { this.playCalls += 1; },
  });
  const status = makeStageElement({ text: PRIVACY_NOTE });

  const modeTwo = makeStageElement({ 'data-mode': '2', 'aria-pressed': 'true' });
  const modeOne = makeStageElement({ 'data-mode': '1', 'aria-pressed': 'false' });
  const replay = makeStageElement({ 'data-action': 'replay' });
  const swap = makeStageElement({ 'data-action': 'swap' });
  const camera = makeStageElement({ 'data-action': 'camera', 'aria-pressed': 'false', text: 'Try with your camera' });

  const doorImg = makeStageElement({ src: LOOK_PRESETS[0].door });
  const frameImg = makeStageElement({ src: LOOK_PRESETS[0].frame });
  const lampImg = makeStageElement({ src: LOOK_PRESETS[0].lamp });
  const door = makeStageElement({ 'data-surface': 'door' });
  const frame = makeStageElement({ 'data-surface': 'frame' });
  const lamp = makeStageElement({ 'data-surface': 'lamp' });

  wall.bySelector['[data-surface]'] = [door, frame, lamp];
  wall.bySelector['[data-surface="door"] img'] = [doorImg];
  wall.bySelector['[data-surface="frame"] img'] = [frameImg];
  wall.bySelector['[data-surface="lamp"] img'] = [lampImg];

  root.bySelector['.wall'] = [wall];
  root.bySelector['.stage-canvas'] = [canvas];
  root.bySelector['.stage-video'] = [video];
  root.bySelector['.stage-status'] = [status];
  root.bySelector['[data-mode]'] = [modeTwo, modeOne];
  root.bySelector['[data-action="replay"]'] = [replay];
  root.bySelector['[data-action="swap"]'] = [swap];
  root.bySelector['[data-action="camera"]'] = [camera];
  doc.bySelector['[data-stage]'] = [root];

  let nextRaf = 1;
  const rafs = new Map();
  const cancelled = [];
  const win = {
    document: doc,
    navigator: mediaDevices === null ? {} : { mediaDevices },
    matchMedia: () => ({ matches: reducedMotion }),
    requestAnimationFrame(cb) {
      const id = nextRaf;
      nextRaf += 1;
      rafs.set(id, cb);
      return id;
    },
    cancelAnimationFrame(id) {
      cancelled.push(id);
      rafs.delete(id);
    },
    flushRaf() {
      const entries = [...rafs.entries()];
      rafs.clear();
      for (const [, cb] of entries) cb();
    },
  };

  return {
    doc, win, root, wall, canvas, canvasCtx, samplerCtx, video, status,
    modeTwo, modeOne, replay, swap, camera, door, frame, lamp, doorImg, frameImg, lampImg,
    rafs, cancelled,
  };
}

test('clamp and nearestSurface map wall coordinates cleanly', () => {
  assert.equal(clamp(5, 0, 1), 1);
  assert.equal(clamp(-2, 0, 1), 0);
  assert.equal(clamp(0.4, 0, 1), 0.4);
  assert.equal(nearestSurface(0.2, 0.6), 'door');
  assert.equal(nearestSurface(0.55, 0.35), 'frame');
  assert.equal(nearestSurface(0.82, 0.5), 'lamp');
});

test('analyzeFrame detects motion, bright spots, mirrored X, and ignores still rooms', () => {
  const still = new Uint8ClampedArray(CAM_W * CAM_H * 4).fill(30);
  const first = analyzeFrame(still, null, CAM_W, CAM_H);
  assert.equal(first.target, null);

  // Bright flashlight on the left side of the camera frame -> mirrored to right side of the wall
  const bright = new Uint8ClampedArray(still);
  for (let y = 10; y < 14; y += 1) {
    for (let x = 4; x < 10; x += 1) {
      const o = (y * CAM_W + x) * 4;
      bright[o] = 250;
      bright[o + 1] = 250;
      bright[o + 2] = 250;
    }
  }
  const detected = analyzeFrame(bright, first.luma, CAM_W, CAM_H);
  assert.ok(detected.target);
  assert.ok(detected.target.x > 0.75);
  assert.ok(detected.target.y > 0.15 && detected.target.y < 0.35);

  // Pure motion (mid brightness change > 22, below bright threshold 215)
  const moved = new Uint8ClampedArray(still);
  for (let y = 20; y < 24; y += 1) {
    for (let x = 40; x < 46; x += 1) {
      const o = (y * CAM_W + x) * 4;
      moved[o] = 120;
      moved[o + 1] = 120;
      moved[o + 2] = 120;
    }
  }
  const movedResult = analyzeFrame(moved, first.luma, CAM_W, CAM_H);
  assert.ok(movedResult.target);
  assert.ok(movedResult.target.x < 0.4);
});

test('stepTrail fades expired points, appends new points, and caps length at 28', () => {
  const faded = stepTrail([{ x: 0.1, y: 0.1, alpha: 0.03 }, { x: 0.2, y: 0.2, alpha: 0.5 }], null, 0.055);
  assert.equal(faded.length, 1);
  assert.ok(Math.abs(faded[0].alpha - 0.445) < 1e-6);

  let trail = [];
  for (let i = 0; i < 32; i += 1) {
    trail = stepTrail(trail, { x: i / 32, y: 0.5, alpha: 1 }, 0.005);
  }
  assert.equal(trail.length, 28);
});

test('drawStage paints dual blend glow, single glow, and alternating ribbon strokes', () => {
  const dualCtx = makeCanvasContext();
  drawStage(dualCtx, 400, 300, {
    mode: '2',
    x: 0.5,
    y: 0.4,
    trail: [
      { x: 0.2, y: 0.3, alpha: 0.6 },
      { x: 0.3, y: 0.35, alpha: 0.7 },
      { x: 0.4, y: 0.4, alpha: 0.8 },
    ],
  });
  assert.equal(dualCtx.ops.filter(o => o[0] === 'createRadialGradient').length, 3);
  assert.equal(dualCtx.ops.filter(o => o[0] === 'stroke').length, 2);

  const singleCtx = makeCanvasContext();
  drawStage(singleCtx, 400, 300, { mode: '1', x: 0.5, y: 0.5, trail: [] });
  assert.equal(singleCtx.ops.filter(o => o[0] === 'createRadialGradient').length, 1);
  assert.equal(singleCtx.ops.filter(o => o[0] === 'stroke').length, 0);
});

test('applyPreset, applyMode, and stopMediaStream handle present and missing nodes safely', () => {
  const emptyWall = makeStageElement();
  const preset = applyPreset(emptyWall, 1);
  assert.equal(preset.label, LOOK_PRESETS[1].label);

  const f = createFixture();
  applyPreset(f.wall, 2);
  assert.equal(f.doorImg.getAttribute('src'), LOOK_PRESETS[2].door);
  assert.equal(f.frameImg.getAttribute('src'), LOOK_PRESETS[2].frame);
  assert.equal(f.lampImg.getAttribute('src'), LOOK_PRESETS[2].lamp);

  applyMode(f.wall, [f.modeTwo, f.modeOne], '1');
  assert.equal(f.wall.getAttribute('data-projectors'), '1');
  assert.equal(f.modeTwo.getAttribute('aria-pressed'), 'false');
  assert.equal(f.modeOne.getAttribute('aria-pressed'), 'true');

  let stopped = 0;
  stopMediaStream({ getTracks: () => [{ stop: () => { stopped += 1; } }] }, f.video);
  assert.equal(stopped, 1);
  assert.equal(f.video.srcObject, null);
  assert.equal(f.video.hidden, true);
  stopMediaStream(null, f.video);
});

test('startStage returns null when document or stage container is missing', () => {
  assert.equal(startStage(undefined, {}), null);
  assert.equal(startStage(new FakeDocument(), {}), null);
});

test('controller handles mode switches, replay fit, swap looks, and pointer trails', async () => {
  const f = createFixture({ reducedMotion: false });
  const ctrl = startStage(f.doc, f.win);
  assert.ok(ctrl);
  assert.equal(f.wall.getAttribute('data-projectors'), '2');
  assert.ok(f.frame.classes.has('is-lit'));

  await f.modeOne.fire('click');
  assert.equal(f.wall.getAttribute('data-projectors'), '1');
  assert.match(f.status.textContent, /One projector/);

  await f.modeTwo.fire('click');
  assert.equal(f.wall.getAttribute('data-projectors'), '2');
  assert.match(f.status.textContent, /Two projectors/);

  await f.replay.fire('click');
  assert.ok(f.wall.classes.has('is-replaying'));

  await f.swap.fire('click');
  assert.equal(f.doorImg.getAttribute('src'), LOOK_PRESETS[1].door);

  // Move pointer near the door and tick multiple times (including duplicate ensureLoop call)
  await f.wall.fire('pointermove', { clientX: 160, clientY: 250 });
  await f.wall.fire('pointerdown', { clientX: 160, clientY: 250 });
  assert.equal(f.rafs.size, 1);
  f.win.flushRaf();
  assert.ok(ctrl.state.trail.length > 0);

  // Leave pointer so trail decays cleanly and loop stops
  await f.wall.fire('pointerleave');
  let guard = 0;
  while (f.rafs.size > 0 && guard < 40) {
    f.win.flushRaf();
    guard += 1;
  }
  assert.equal(f.rafs.size, 0);
  assert.equal(ctrl.state.trail.length, 0);
  ctrl.destroy();
  assert.equal(f.cancelled.length, 0);
});

test('controller respects prefers-reduced-motion without starting animation loops', async () => {
  const f = createFixture({ reducedMotion: true });
  const ctrl = startStage(f.doc, f.win);
  await f.wall.fire('pointermove', { clientX: 430, clientY: 210 });
  assert.equal(f.rafs.size, 0);
  assert.ok(f.lamp.classes.has('is-lit'));
  ctrl.destroy();
});

test('controller handles unavailable, denied, live tracking, and stopped camera states', async () => {
  // Missing mediaDevices
  const noCam = createFixture({ mediaDevices: null });
  createStageController(noCam.root, noCam.win);
  await noCam.camera.fire('click');
  assert.equal(noCam.status.textContent, CAMERA_FALLBACK_NOTE);

  // Permission rejected
  const denied = createFixture({
    mediaDevices: { getUserMedia: async () => { throw new Error('Permission denied'); } },
  });
  createStageController(denied.root, denied.win);
  await denied.camera.fire('click');
  assert.equal(denied.status.textContent, CAMERA_FALLBACK_NOTE);
  assert.equal(denied.camera.getAttribute('aria-pressed'), 'false');

  // Active camera with frame tracking, pointer ignored while live, and clean track stop on destroy
  let stoppedTracks = 0;
  const fakeStream = { getTracks: () => [{ stop: () => { stoppedTracks += 1; } }] };
  const live = createFixture({
    mediaDevices: { getUserMedia: async () => fakeStream },
  });
  const ctrl = createStageController(live.root, live.win);
  await live.camera.fire('click');
  assert.equal(live.camera.getAttribute('aria-pressed'), 'true');
  assert.equal(live.camera.textContent, 'Stop camera');
  assert.equal(live.status.textContent, CAMERA_ACTIVE_NOTE);
  assert.ok(live.wall.classes.has('camera-live'));

  // Pointer ignored while camera is active
  await live.wall.fire('pointermove', { clientX: 120, clientY: 120 });
  assert.equal(ctrl.state.active, false);

  // readyState < 2 skips sampling safely
  live.video.readyState = 1;
  live.win.flushRaf();

  // readyState >= 2 samples first frame (no prevFrame) then bright spot frame
  live.video.readyState = 2;
  const dark = new Uint8ClampedArray(CAM_W * CAM_H * 4).fill(20);
  live.samplerCtx.imageData = dark;
  live.win.flushRaf();

  const bright = new Uint8ClampedArray(dark);
  for (let y = 10; y < 16; y += 1) {
    for (let x = 8; x < 16; x += 1) {
      const o = (y * CAM_W + x) * 4;
      bright[o] = 255;
      bright[o + 1] = 255;
      bright[o + 2] = 255;
    }
  }
  live.samplerCtx.imageData = bright;
  live.win.flushRaf();
  assert.ok(ctrl.state.targetX > 0.65);

  // Clicking Stop camera stops tracks cleanly
  await live.camera.fire('click');
  assert.equal(stoppedTracks, 1);
  assert.equal(live.camera.getAttribute('aria-pressed'), 'false');
  assert.equal(live.camera.textContent, 'Try with your camera');
  assert.equal(live.status.textContent, PRIVACY_NOTE);

  // Start again and test destroy() cancelling a queued animation frame
  await live.camera.fire('click');
  assert.equal(live.rafs.size, 1);
  ctrl.destroy();
  assert.equal(live.cancelled.length, 1);
  assert.equal(stoppedTracks, 2);
});
