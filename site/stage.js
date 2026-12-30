// Interactive multi-projector mapped wall stage: beam/spark/scan FX, per-surface look cycling,
// live camera preview with tracking-model vision overlay, and 100%-tested pure helpers.
// Pure helpers are exported for tests/site/stage.test.mjs; startStage() wires the page safely.

export const LOOK_POOL = [
  { label: 'Abyssal hallway', src: 'images/looks/abyssal-hallway.jpg' },
  { label: 'Monolith rift', src: 'images/looks/monolith-rift.jpg' },
  { label: 'Floating Saturn', src: 'images/looks/floating-saturn.jpg' },
  { label: 'Orbital airlock', src: 'images/looks/orbital-airlock.jpg' },
  { label: 'Nocturnal alley', src: 'images/looks/nocturnal-alley.jpg' },
  { label: 'Bioluminescent jelly', src: 'images/looks/bioluminescent-jelly.jpg' },
];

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

export const SURFACE_BOXES = [
  { key: 'door', label: 'Door', x: 0.12, y: 0.295, w: 0.25, h: 0.568, cx: 0.245, cy: 0.585 },
  { key: 'frame', label: 'Frame', x: 0.46, y: 0.18, w: 0.2, h: 0.334, cx: 0.56, cy: 0.347 },
  { key: 'lamp', label: 'Lamp', x: 0.72, y: 0.4, w: 0.17, h: 0.2125, cx: 0.805, cy: 0.506 },
];

export const SURFACE_LABELS = { door: 'Door', frame: 'Frame', lamp: 'Lamp' };
export const CAM_W = 64;
export const CAM_H = 48;
export const GRID_COLS = 16;
export const GRID_ROWS = 12;
export const PRIVACY_NOTE = 'Optional camera mode runs only in your browser. Nothing is recorded or sent anywhere.';
export const CAMERA_ACTIVE_NOTE = 'Camera live in your browser only. Wave a hand or shine a light; the monitor shows what the tracker sees.';
export const CAMERA_FALLBACK_NOTE = 'Camera not available or permission declined. Move across the wall to drive the simulated tracker.';

export function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

/** Return the mapped surface key closest to normalized wall coordinates (x, y). */
export function nearestSurface(x, y) {
  let best = SURFACE_BOXES[0];
  let bestDist = Infinity;
  for (const surface of SURFACE_BOXES) {
    const dx = x - surface.cx;
    const dy = y - surface.cy;
    const dist = dx * dx + dy * dy;
    if (dist < bestDist) {
      bestDist = dist;
      best = surface;
    }
  }
  return best.key;
}

/** Build a simulated 16x12 activation grid around a normalized point for Vision View without a webcam. */
export function buildSimulatedGrid(x, y, energy) {
  const grid = new Array(GRID_COLS * GRID_ROWS);
  const cx = x * GRID_COLS;
  const cy = y * GRID_ROWS;
  for (let row = 0; row < GRID_ROWS; row += 1) {
    for (let col = 0; col < GRID_COLS; col += 1) {
      const dx = col + 0.5 - cx;
      const dy = row + 0.5 - cy;
      const falloff = clamp(1 - Math.hypot(dx, dy) / 2.8, 0, 1);
      grid[row * GRID_COLS + col] = {
        level: falloff * energy,
        kind: falloff > 0.65 ? 'bright' : 'motion',
      };
    }
  }
  return grid;
}

/**
 * Compare two RGBA camera frames and locate motion or bright-spot light (mirrored on X).
 * Returns { luma, grid, target } where target has { x, y, energy, box } or null when still.
 */
export function analyzeFrame(current, previous, width, height) {
  const count = width * height;
  const luma = new Float32Array(count);
  const gridSum = new Float32Array(GRID_COLS * GRID_ROWS);
  const gridBright = new Float32Array(GRID_COLS * GRID_ROWS);
  const cellW = width / GRID_COLS;
  const cellH = height / GRID_ROWS;
  let sumW = 0;
  let sumX = 0;
  let sumY = 0;
  let minX = 1;
  let minY = 1;
  let maxX = 0;
  let maxY = 0;
  for (let i = 0; i < count; i += 1) {
    const o = i * 4;
    const lum = 0.299 * current[o] + 0.587 * current[o + 1] + 0.114 * current[o + 2];
    luma[i] = lum;
    const diff = previous ? Math.abs(lum - previous[i]) : 0;
    const motion = diff > 22 ? diff : 0;
    const bright = lum > 215 ? (lum - 200) * 1.4 : 0;
    const weight = motion + bright;
    if (weight > 0) {
      const rawX = i % width;
      const rawY = Math.floor(i / width);
      const mx = 1 - rawX / width;
      const my = rawY / height;
      sumW += weight;
      sumX += mx * weight;
      sumY += my * weight;
      if (mx < minX) minX = mx;
      if (mx > maxX) maxX = mx;
      if (my < minY) minY = my;
      if (my > maxY) maxY = my;
      const gx = clamp(Math.floor((width - 1 - rawX) / cellW), 0, GRID_COLS - 1);
      const gy = clamp(Math.floor(rawY / cellH), 0, GRID_ROWS - 1);
      const gi = gy * GRID_COLS + gx;
      gridSum[gi] += weight;
      gridBright[gi] += bright;
    }
  }
  const grid = new Array(GRID_COLS * GRID_ROWS);
  for (let gi = 0; gi < grid.length; gi += 1) {
    grid[gi] = {
      level: clamp(gridSum[gi] / 1400, 0, 1),
      kind: gridBright[gi] > 0 ? 'bright' : 'motion',
    };
  }
  if (sumW < 280) return { luma, grid, target: null };
  return {
    luma,
    grid,
    target: {
      x: clamp(sumX / sumW, 0.06, 0.94),
      y: clamp(sumY / sumW, 0.08, 0.86),
      energy: clamp(sumW / 18000, 0.15, 1),
      box: { minX, minY, maxX, maxY },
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

/** Advance gravity sparks and bounce them off the top edges of the mapped surfaces. */
export function stepSparks(sparks, spawn, countSeed = 0) {
  const out = [];
  for (const s of sparks) {
    const x = s.x + s.vx;
    const y = s.y + s.vy;
    let vy = s.vy + 0.0012;
    let ny = y;
    const alpha = s.alpha - 0.032;
    for (const box of SURFACE_BOXES) {
      if (s.y <= box.y && y >= box.y && x >= box.x && x <= box.x + box.w && vy > 0) {
        ny = box.y;
        vy = -vy * 0.58;
      }
    }
    if (alpha > 0.04 && ny < 0.92) {
      out.push({ x, y: ny, vx: s.vx * 0.985, vy, alpha, color: s.color });
    }
  }
  if (spawn) {
    for (let i = 0; i < 3; i += 1) {
      const angle = ((countSeed * 3 + i) % 12) * (Math.PI / 6) - Math.PI * 0.85;
      const speed = 0.004 + (i % 2) * 0.003;
      out.push({
        x: spawn.x,
        y: spawn.y,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed - 0.004,
        alpha: 0.95,
        color: i === 1 ? 'live' : 'signal',
      });
    }
  }
  return out.length > 48 ? out.slice(out.length - 48) : out;
}

/** Draw volumetric beam pools, light-paint ribbons, physics sparks, or calibration scan stripes. */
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

  if (state.fx === 'scan') {
    const stripeCount = 12;
    const stripeW = width / stripeCount;
    const shift = (state.phase % 2) * stripeW * 0.5;
    for (let i = 0; i < stripeCount; i += 2) {
      ctx.fillStyle = 'rgba(215,255,63,0.11)';
      ctx.fillRect(i * stripeW + shift, 0, stripeW * 0.48, height * 0.86);
    }
    const lineY = ((state.phase * 0.08) % 0.82) * height + height * 0.04;
    ctx.beginPath();
    ctx.moveTo(0, lineY);
    ctx.lineTo(width, lineY);
    ctx.lineWidth = 2;
    ctx.strokeStyle = 'rgba(255,119,77,0.75)';
    ctx.stroke();
    return;
  }

  if (state.fx === 'sparks') {
    for (const s of state.sparks) {
      ctx.beginPath();
      ctx.arc(s.x * width, s.y * height, Math.max(1.5, s.alpha * 4.5), 0, Math.PI * 2);
      ctx.fillStyle = s.color === 'live'
        ? `rgba(255,119,77,${s.alpha.toFixed(3)})`
        : `rgba(215,255,63,${s.alpha.toFixed(3)})`;
      ctx.fill();
    }
    return;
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

/** Render what the tracking model sees: heatmap cells, mapped surface boxes, bbox, and reticle. */
export function drawVisionOverlay(ctx, width, height, view) {
  ctx.clearRect(0, 0, width, height);
  if (!view.cameraLive) {
    ctx.fillStyle = 'rgba(8,10,9,0.92)';
    ctx.fillRect(0, 0, width, height);
  }
  const cw = width / GRID_COLS;
  const ch = height / GRID_ROWS;
  for (let row = 0; row < GRID_ROWS; row += 1) {
    for (let col = 0; col < GRID_COLS; col += 1) {
      const cell = view.grid[row * GRID_COLS + col];
      if (cell.level > 0.08) {
        ctx.fillStyle = cell.kind === 'bright'
          ? `rgba(255,119,77,${(cell.level * 0.52).toFixed(3)})`
          : `rgba(215,255,63,${(cell.level * 0.42).toFixed(3)})`;
        ctx.fillRect(col * cw + 0.5, row * ch + 0.5, cw - 1, ch - 1);
      }
    }
  }
  ctx.setLineDash([3, 3]);
  ctx.lineWidth = 1;
  for (const box of SURFACE_BOXES) {
    ctx.strokeStyle = box.key === view.lit ? 'rgba(215,255,63,0.95)' : 'rgba(242,245,238,0.28)';
    ctx.strokeRect(box.x * width, box.y * height, box.w * width, box.h * height);
  }
  ctx.setLineDash([]);
  if (view.box) {
    ctx.strokeStyle = 'rgba(255,119,77,0.9)';
    ctx.lineWidth = 1.4;
    ctx.strokeRect(
      view.box.minX * width,
      view.box.minY * height,
      Math.max(8, (view.box.maxX - view.box.minX) * width),
      Math.max(8, (view.box.maxY - view.box.minY) * height),
    );
  }
  const rx = view.x * width;
  const ry = view.y * height;
  ctx.beginPath();
  ctx.arc(rx, ry, view.locked ? 5 : 3.5, 0, Math.PI * 2);
  ctx.strokeStyle = view.locked ? '#D7FF3F' : 'rgba(242,245,238,0.5)';
  ctx.lineWidth = 1.5;
  ctx.stroke();
  ctx.beginPath();
  ctx.moveTo(rx - 9, ry);
  ctx.lineTo(rx + 9, ry);
  ctx.moveTo(rx, ry - 9);
  ctx.lineTo(rx, ry + 9);
  ctx.stroke();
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

export function applyFx(fxButtons, fx) {
  for (const button of fxButtons) {
    button.setAttribute('aria-pressed', String(button.getAttribute('data-fx') === fx));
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
  const visionCanvas = root.querySelector('.vision-canvas');
  const visionPip = root.querySelector('.vision-pip');
  const video = root.querySelector('.stage-video');
  const status = root.querySelector('.stage-status');
  const hudSurface = root.querySelector('.stage-hud-surface');
  const hudTrack = root.querySelector('.stage-hud-track');
  const modeButtons = [...root.querySelectorAll('[data-mode]')];
  const fxButtons = [...root.querySelectorAll('[data-fx]')];
  const replayButton = root.querySelector('[data-action="replay"]');
  const swapButton = root.querySelector('[data-action="swap"]');
  const visionButton = root.querySelector('[data-action="vision"]');
  const cameraButton = root.querySelector('[data-action="camera"]');
  const surfaceNodes = [...wall.querySelectorAll('[data-surface]')];

  const ctx = canvas.getContext('2d');
  const visionCtx = visionCanvas.getContext('2d');
  const sampler = win.document.createElement('canvas');
  sampler.width = CAM_W;
  sampler.height = CAM_H;
  const samplerCtx = sampler.getContext('2d');
  const reducedMotion = Boolean(win.matchMedia('(prefers-reduced-motion: reduce)').matches);
  const schedule = win.requestAnimationFrame.bind(win);
  const cancel = win.cancelAnimationFrame.bind(win);

  const state = {
    mode: '2',
    fx: 'beams',
    preset: 0,
    surfacePicks: { door: 0, frame: 1, lamp: 2 },
    x: 0.56,
    y: 0.35,
    targetX: 0.56,
    targetY: 0.35,
    energy: 0.35,
    box: null,
    grid: buildSimulatedGrid(0.56, 0.35, 0.35),
    active: false,
    visionOpen: false,
    interacted: false,
    phase: 0,
    trail: [],
    sparks: [],
    stream: null,
    prevFrame: null,
    raf: 0,
  };

  const setStatus = text => {
    status.textContent = text;
  };

  const markInteracted = () => {
    state.interacted = true;
    wall.classList.add('has-interacted');
  };

  const setVisionOpen = open => {
    state.visionOpen = open;
    visionPip.hidden = !open;
    visionButton.setAttribute('aria-pressed', String(open));
  };

  const syncWall = () => {
    const lit = nearestSurface(state.x, state.y);
    for (const node of surfaceNodes) {
      node.classList.toggle('is-lit', node.getAttribute('data-surface') === lit);
    }
    wall.style.setProperty('--beam-x', `${(state.x * 100).toFixed(1)}%`);
    wall.style.setProperty('--beam-y', `${(state.y * 100).toFixed(1)}%`);
    wall.style.setProperty('--blend-shift', `${((state.x - 0.5) * 8).toFixed(2)}%`);
    hudSurface.textContent = `Surface: ${SURFACE_LABELS[lit]}`;
    const source = state.stream ? 'Live' : 'Sim';
    hudTrack.textContent = `${source} ${Math.round(state.x * 100)},${Math.round(state.y * 100)} · ${Math.round(state.energy * 100)}%`;
    drawStage(ctx, canvas.width, canvas.height, state);
    if (state.visionOpen) {
      drawVisionOverlay(visionCtx, visionCanvas.width, visionCanvas.height, {
        cameraLive: Boolean(state.stream),
        grid: state.grid,
        lit,
        box: state.box,
        x: state.x,
        y: state.y,
        locked: Boolean(state.stream && state.box) || state.active,
      });
    }
  };

  const sampleCamera = () => {
    if (!state.stream || video.readyState < 2) return null;
    samplerCtx.drawImage(video, 0, 0, CAM_W, CAM_H);
    const frame = samplerCtx.getImageData(0, 0, CAM_W, CAM_H).data;
    const result = analyzeFrame(frame, state.prevFrame, CAM_W, CAM_H);
    state.prevFrame = result.luma;
    state.grid = result.grid;
    state.box = result.target ? result.target.box : null;
    return result.target;
  };

  const tick = () => {
    state.raf = 0;
    state.phase += 0.14;
    const camTarget = sampleCamera();
    if (camTarget) {
      state.targetX = camTarget.x;
      state.targetY = camTarget.y;
      state.energy = camTarget.energy;
    } else if (!state.stream) {
      state.energy = state.active ? 0.85 : 0.28;
      state.grid = buildSimulatedGrid(state.x, state.y, state.energy);
      state.box = null;
    }
    state.x += (state.targetX - state.x) * 0.22;
    state.y += (state.targetY - state.y) * 0.22;
    const nextPoint = camTarget
      ? { x: state.x, y: state.y, alpha: camTarget.energy }
      : (state.active ? { x: state.x, y: state.y, alpha: 0.78 } : null);
    state.trail = stepTrail(state.trail, nextPoint);
    state.sparks = stepSparks(state.sparks, state.fx === 'sparks' ? nextPoint : null, Math.floor(state.phase * 7));
    syncWall();
    if (state.stream || state.active || state.trail.length > 0 || state.sparks.length > 0 || state.fx === 'scan') {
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
    state.box = null;
    wall.classList.remove('camera-live');
    cameraButton.setAttribute('aria-pressed', 'false');
    cameraButton.textContent = 'Try with your camera';
    setStatus(message);
  };

  const toggleCamera = async () => {
    markInteracted();
    if (state.stream) {
      stopCamera();
      syncWall();
      return;
    }
    const getUserMedia = win.navigator?.mediaDevices?.getUserMedia;
    if (!getUserMedia) {
      setVisionOpen(true);
      setStatus(CAMERA_FALLBACK_NOTE);
      syncWall();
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
      setVisionOpen(true);
      cameraButton.setAttribute('aria-pressed', 'true');
      cameraButton.textContent = 'Stop camera';
      setStatus(CAMERA_ACTIVE_NOTE);
      ensureLoop();
    } catch {
      stopCamera(CAMERA_FALLBACK_NOTE);
      setVisionOpen(true);
      syncWall();
    }
  };

  const handlePointer = event => {
    if (state.stream) return;
    markInteracted();
    const rect = wall.getBoundingClientRect();
    state.targetX = clamp((event.clientX - rect.left) / Math.max(1, rect.width), 0.05, 0.95);
    state.targetY = clamp((event.clientY - rect.top) / Math.max(1, rect.height), 0.08, 0.88);
    state.active = true;
    if (reducedMotion) {
      state.x = state.targetX;
      state.y = state.targetY;
      state.grid = buildSimulatedGrid(state.x, state.y, 0.85);
      syncWall();
    } else {
      ensureLoop();
    }
  };

  for (const button of modeButtons) {
    button.addEventListener('click', () => {
      markInteracted();
      state.mode = button.getAttribute('data-mode');
      applyMode(wall, modeButtons, state.mode);
      syncWall();
      setStatus(state.mode === '2' ? 'Two projectors blended together across the centre wall.' : 'One projector lighting the wall.');
    });
  }

  for (const button of fxButtons) {
    button.addEventListener('click', () => {
      markInteracted();
      state.fx = button.getAttribute('data-fx');
      applyFx(fxButtons, state.fx);
      syncWall();
      const descriptions = {
        beams: 'Beams mode: move across the wall to paint light across the mapped surfaces.',
        sparks: 'Sparks mode: light particles bounce off the top edges of the door, frame and lamp.',
        scan: 'Scan mode: calibration stripes map where every projector pixel lands.',
      };
      setStatus(descriptions[state.fx]);
      ensureLoop();
    });
  }

  for (const node of surfaceNodes) {
    node.addEventListener('click', event => {
      event.stopPropagation();
      markInteracted();
      const key = node.getAttribute('data-surface');
      const next = (state.surfacePicks[key] + 1) % LOOK_POOL.length;
      state.surfacePicks[key] = next;
      const pick = LOOK_POOL[next];
      const img = node.querySelector('img');
      if (img) img.setAttribute('src', pick.src);
      setStatus(`${SURFACE_LABELS[key]} now shows ${pick.label}.`);
    });
  }

  replayButton.addEventListener('click', () => {
    markInteracted();
    wall.classList.remove('is-replaying');
    void wall.offsetWidth;
    wall.classList.add('is-replaying');
    setStatus('Replaying the fit across the door, frame and lamp.');
  });

  swapButton.addEventListener('click', () => {
    markInteracted();
    state.preset = (state.preset + 1) % LOOK_PRESETS.length;
    const preset = applyPreset(wall, state.preset);
    setStatus(`Showing ${preset.label}.`);
  });

  visionButton.addEventListener('click', () => {
    markInteracted();
    setVisionOpen(!state.visionOpen);
    syncWall();
    setStatus(state.visionOpen ? 'Model view open: showing motion heatmap, surface zones and tracking reticle.' : PRIVACY_NOTE);
  });

  cameraButton.addEventListener('click', toggleCamera);
  wall.addEventListener('pointermove', handlePointer);
  wall.addEventListener('pointerdown', handlePointer);
  wall.addEventListener('pointerleave', () => { state.active = false; });

  applyMode(wall, modeButtons, '2');
  applyFx(fxButtons, 'beams');
  setVisionOpen(false);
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
