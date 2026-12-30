// Interactive multi-projector mapped wall stage: two/one projector beam modes, look preset
// cycling, fit replay, pointer/touch light steering, and optional in-browser webcam tracking.
// Pure helpers are exported for tests/site/stage.test.mjs; startStage() wires the page safely.

export const LOOK_PRESETS = [
  {
    label: 'Abyssal hallway, Monolith rift and Floating Saturn',
    door: 'images/looks/abyssal-hallway.jpg',
    frame: 'images/looks/monolith-rift.jpg',
    lamp: 'images/looks/floating-saturn.jpg',
  },
  {
    label: 'Orbital airlock, Nocturnal alley and Bioluminescent jelly',
    door: 'images/looks/orbital-airlock.jpg',
    frame: 'images/looks/nocturnal-alley.jpg',
    lamp: 'images/looks/bioluminescent-jelly.jpg',
  },
  {
    label: 'Nocturnal alley, Abyssal hallway and Floating Saturn',
    door: 'images/looks/nocturnal-alley.jpg',
    frame: 'images/looks/abyssal-hallway.jpg',
    lamp: 'images/looks/floating-saturn.jpg',
  },
];

export const SURFACE_CENTRES = [
  { key: 'door', x: 0.245, y: 0.585 },
  { key: 'frame', x: 0.56, y: 0.347 },
  { key: 'lamp', x: 0.805, y: 0.506 },
];

export const CAM_W = 64;
export const CAM_H = 48;
export const PRIVACY_NOTE = 'Optional camera mode runs only in your browser. Nothing is recorded or sent anywhere.';
export const CAMERA_ACTIVE_NOTE = 'Camera active in your browser only. Wave a hand or shine a light to steer the beams.';
export const CAMERA_FALLBACK_NOTE = 'Camera not available or permission declined. Move across the wall to steer the light instead.';

export function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

/** Return the mapped surface key closest to normalized wall coordinates (x, y). */
export function nearestSurface(x, y) {
  let best = SURFACE_CENTRES[0];
  let bestDist = Infinity;
  for (const surface of SURFACE_CENTRES) {
    const dx = x - surface.x;
    const dy = y - surface.y;
    const dist = dx * dx + dy * dy;
    if (dist < bestDist) {
      bestDist = dist;
      best = surface;
    }
  }
  return best.key;
}

/**
 * Compare two RGBA camera frames and locate motion or bright-spot light (mirrored on X).
 * Returns normalized { x, y, energy } or null when the scene is still.
 */
export function analyzeFrame(current, previous, width, height) {
  const count = width * height;
  const luma = new Float32Array(count);
  let sumW = 0;
  let sumX = 0;
  let sumY = 0;
  for (let i = 0; i < count; i += 1) {
    const o = i * 4;
    const lum = 0.299 * current[o] + 0.587 * current[o + 1] + 0.114 * current[o + 2];
    luma[i] = lum;
    const diff = previous ? Math.abs(lum - previous[i]) : 0;
    const motion = diff > 22 ? diff : 0;
    const bright = lum > 215 ? (lum - 200) * 1.4 : 0;
    const weight = motion + bright;
    if (weight > 0) {
      sumW += weight;
      sumX += (i % width) * weight;
      sumY += Math.floor(i / width) * weight;
    }
  }
  if (sumW < 280) return { luma, target: null };
  return {
    luma,
    target: {
      x: clamp(1 - sumX / sumW / width, 0.06, 0.94),
      y: clamp(sumY / sumW / height, 0.08, 0.86),
      energy: clamp(sumW / 18000, 0.15, 1),
    },
  };
}

/** Advance fading light-paint ribbon points and optionally append the current target. */
export function stepTrail(points, next, decay = 0.055) {
  const out = [];
  for (const pt of points) {
    const alpha = pt.alpha - decay;
    if (alpha > 0.02) out.push({ x: pt.x, y: pt.y, alpha });
  }
  if (next) out.push({ x: next.x, y: next.y, alpha: next.alpha });
  return out.length > 28 ? out.slice(out.length - 28) : out;
}

/** Draw volumetric beam pools, overlap blend glow, and fading light-paint ribbons. */
export function drawStage(ctx, width, height, state) {
  ctx.clearRect(0, 0, width, height);
  const px = state.x * width;
  const py = state.y * height;

  const paintGlow = (cx, cy, radius, inner, mid) => {
    const grad = ctx.createRadialGradient(cx, cy, 0, cx, cy, radius);
    grad.addColorStop(0, inner);
    grad.addColorStop(0.45, mid);
    grad.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, width, height);
  };

  if (state.mode === '2') {
    paintGlow(px - width * 0.09, py, width * 0.34, 'rgba(215,255,63,0.16)', 'rgba(215,255,63,0.05)');
    paintGlow(px + width * 0.09, py, width * 0.34, 'rgba(255,119,77,0.14)', 'rgba(255,119,77,0.04)');
    const blendX = width * (0.5 + (state.x - 0.5) * 0.16);
    paintGlow(blendX, height * 0.42, width * 0.24, 'rgba(244,210,104,0.11)', 'rgba(215,255,63,0.03)');
  } else {
    paintGlow(px, py, width * 0.38, 'rgba(215,255,63,0.18)', 'rgba(215,255,63,0.05)');
  }

  for (let i = 1; i < state.trail.length; i += 1) {
    const a = state.trail[i - 1];
    const b = state.trail[i];
    ctx.beginPath();
    ctx.moveTo(a.x * width, a.y * height);
    ctx.lineTo(b.x * width, b.y * height);
    ctx.lineWidth = Math.max(1.5, b.alpha * 11);
    ctx.lineCap = 'round';
    ctx.strokeStyle = i % 2 === 0
      ? `rgba(215,255,63,${(b.alpha * 0.55).toFixed(3)})`
      : `rgba(255,119,77,${(b.alpha * 0.45).toFixed(3)})`;
    ctx.stroke();
  }
}

export function applyPreset(wall, index) {
  const preset = LOOK_PRESETS[index % LOOK_PRESETS.length];
  for (const key of ['door', 'frame', 'lamp']) {
    const img = wall.querySelector(`[data-surface="${key}"] img`);
    if (img) img.setAttribute('src', preset[key]);
  }
  return preset;
}

export function applyMode(wall, modeButtons, mode) {
  wall.setAttribute('data-projectors', mode);
  for (const button of modeButtons) {
    button.setAttribute('aria-pressed', String(button.getAttribute('data-mode') === mode));
  }
}

export function stopMediaStream(stream, video) {
  if (stream) {
    for (const track of stream.getTracks()) track.stop();
  }
  video.srcObject = null;
  video.hidden = true;
}

export function createStageController(root, win) {
  const wall = root.querySelector('.wall');
  const canvas = root.querySelector('.stage-canvas');
  const video = root.querySelector('.stage-video');
  const status = root.querySelector('.stage-status');
  const modeButtons = [...root.querySelectorAll('[data-mode]')];
  const replayButton = root.querySelector('[data-action="replay"]');
  const swapButton = root.querySelector('[data-action="swap"]');
  const cameraButton = root.querySelector('[data-action="camera"]');
  const surfaceNodes = [...wall.querySelectorAll('[data-surface]')];

  const ctx = canvas.getContext('2d');
  const sampler = win.document.createElement('canvas');
  sampler.width = CAM_W;
  sampler.height = CAM_H;
  const samplerCtx = sampler.getContext('2d');
  const reducedMotion = Boolean(win.matchMedia('(prefers-reduced-motion: reduce)').matches);
  const schedule = win.requestAnimationFrame.bind(win);
  const cancel = win.cancelAnimationFrame.bind(win);

  const state = {
    mode: '2',
    preset: 0,
    x: 0.5,
    y: 0.45,
    targetX: 0.5,
    targetY: 0.45,
    active: false,
    trail: [],
    stream: null,
    prevFrame: null,
    raf: 0,
  };

  const setStatus = text => {
    status.textContent = text;
  };

  const syncWall = () => {
    const lit = nearestSurface(state.x, state.y);
    for (const node of surfaceNodes) {
      node.classList.toggle('is-lit', node.getAttribute('data-surface') === lit);
    }
    wall.style.setProperty('--beam-x', `${(state.x * 100).toFixed(1)}%`);
    wall.style.setProperty('--beam-y', `${(state.y * 100).toFixed(1)}%`);
    wall.style.setProperty('--blend-shift', `${((state.x - 0.5) * 8).toFixed(2)}%`);
    drawStage(ctx, canvas.width, canvas.height, state);
  };

  const sampleCamera = () => {
    if (!state.stream || video.readyState < 2) return null;
    samplerCtx.drawImage(video, 0, 0, CAM_W, CAM_H);
    const frame = samplerCtx.getImageData(0, 0, CAM_W, CAM_H).data;
    const result = analyzeFrame(frame, state.prevFrame, CAM_W, CAM_H);
    state.prevFrame = result.luma;
    return result.target;
  };

  const tick = () => {
    state.raf = 0;
    const camTarget = sampleCamera();
    if (camTarget) {
      state.targetX = camTarget.x;
      state.targetY = camTarget.y;
    }
    state.x += (state.targetX - state.x) * 0.22;
    state.y += (state.targetY - state.y) * 0.22;
    const nextPoint = camTarget
      ? { x: state.x, y: state.y, alpha: camTarget.energy }
      : (state.active ? { x: state.x, y: state.y, alpha: 0.72 } : null);
    state.trail = stepTrail(state.trail, nextPoint);
    syncWall();
    if (state.stream || state.active || state.trail.length > 0) {
      state.raf = schedule(tick);
    }
  };

  const ensureLoop = () => {
    if (reducedMotion || state.raf) return;
    state.raf = schedule(tick);
  };

  const stopCamera = (message = PRIVACY_NOTE) => {
    stopMediaStream(state.stream, video);
    state.stream = null;
    state.prevFrame = null;
    wall.classList.remove('camera-live');
    cameraButton.setAttribute('aria-pressed', 'false');
    cameraButton.textContent = 'Try with your camera';
    setStatus(message);
  };

  const toggleCamera = async () => {
    if (state.stream) {
      stopCamera();
      return;
    }
    const getUserMedia = win.navigator?.mediaDevices?.getUserMedia;
    if (!getUserMedia) {
      setStatus(CAMERA_FALLBACK_NOTE);
      return;
    }
    try {
      const stream = await getUserMedia.call(win.navigator.mediaDevices, { video: { width: 320, height: 240 }, audio: false });
      state.stream = stream;
      state.prevFrame = null;
      video.srcObject = stream;
      video.hidden = false;
      await video.play();
      wall.classList.add('camera-live');
      cameraButton.setAttribute('aria-pressed', 'true');
      cameraButton.textContent = 'Stop camera';
      setStatus(CAMERA_ACTIVE_NOTE);
      ensureLoop();
    } catch {
      stopCamera(CAMERA_FALLBACK_NOTE);
    }
  };

  const handlePointer = event => {
    if (state.stream) return;
    const rect = wall.getBoundingClientRect();
    state.targetX = clamp((event.clientX - rect.left) / Math.max(1, rect.width), 0.05, 0.95);
    state.targetY = clamp((event.clientY - rect.top) / Math.max(1, rect.height), 0.08, 0.88);
    state.active = true;
    if (reducedMotion) {
      state.x = state.targetX;
      state.y = state.targetY;
      syncWall();
    } else {
      ensureLoop();
    }
  };

  for (const button of modeButtons) {
    button.addEventListener('click', () => {
      state.mode = button.getAttribute('data-mode');
      applyMode(wall, modeButtons, state.mode);
      syncWall();
      setStatus(state.mode === '2' ? 'Two projectors blended together across the centre wall.' : 'One projector lighting the wall.');
    });
  }

  replayButton.addEventListener('click', () => {
    wall.classList.remove('is-replaying');
    void wall.offsetWidth;
    wall.classList.add('is-replaying');
    setStatus('Replaying the fit across the door, frame and lamp.');
  });

  swapButton.addEventListener('click', () => {
    state.preset = (state.preset + 1) % LOOK_PRESETS.length;
    const preset = applyPreset(wall, state.preset);
    setStatus(`Showing ${preset.label}.`);
  });

  cameraButton.addEventListener('click', toggleCamera);
  wall.addEventListener('pointermove', handlePointer);
  wall.addEventListener('pointerdown', handlePointer);
  wall.addEventListener('pointerleave', () => { state.active = false; });

  applyMode(wall, modeButtons, '2');
  syncWall();

  return {
    state,
    syncWall,
    stopCamera,
    destroy: () => {
      if (state.raf) cancel(state.raf);
      state.raf = 0;
      stopCamera();
    },
  };
}

export function startStage(doc = globalThis.document, win = globalThis) {
  if (!doc) return null;
  const root = doc.querySelector('[data-stage]');
  if (!root) return null;
  return createStageController(root, win);
}

startStage();
