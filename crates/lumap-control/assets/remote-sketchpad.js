// lumap Phone Remote: Dark-mode Live Wall Sketchpad & Laser Ink.
// Captures pointer input strictly in clamped surface-local UV coordinates [0..1]^2 inside
// an aspect-matched wall canvas, coalesces moves at ~30 Hz, previews Laser Ink 4 s fade-out
// and wall item outlines, and enforces host/guest sketching permissions.
(function (root) {
  'use strict';

  const LASER_INK_TTL_MS = 4000;
  const POINTER_THROTTLE_MS = 33;
  const MIN_UV_STEP = 0.004;
  const MAX_POINTS_PER_STROKE = 128;

  const PROJECTOR_PALETTE = [
    { rgb: [215, 255, 63], label: 'Signal lime' },
    { rgb: [56, 189, 248], label: 'Cyan' },
    { rgb: [255, 188, 110], label: 'Warm amber' },
    { rgb: [255, 119, 77], label: 'Coral' },
    { rgb: [217, 70, 239], label: 'Violet' },
    { rgb: [242, 245, 238], label: 'Pure ice' },
  ];

  function clamp01(value) {
    const n = Number(value);
    if (!Number.isFinite(n)) return 0.5;
    return Math.max(0, Math.min(1, n));
  }

  function rgbCss(rgb) {
    const arr = Array.isArray(rgb) && rgb.length >= 3 ? rgb : [215, 255, 63];
    return `rgb(${Number(arr[0]) || 0}, ${Number(arr[1]) || 0}, ${Number(arr[2]) || 0})`;
  }

  // Maps client pointer coordinates inside `rect` strictly into clamped [0..1]^2 surface UV.
  function normalizeCanvasPoint(clientX, clientY, rect) {
    if (!rect || !Number.isFinite(rect.width) || !Number.isFinite(rect.height) || rect.width <= 0 || rect.height <= 0) {
      return { u: 0.5, v: 0.5 };
    }
    const u = clamp01((Number(clientX) - Number(rect.left || 0)) / rect.width);
    const v = clamp01((Number(clientY) - Number(rect.top || 0)) / rect.height);
    return { u, v };
  }

  // Fits a canvas box cleanly within containerWidth x maxHeight matching `aspect` (w / h).
  function computeAspectCanvasBox(containerWidth, aspect, maxHeight) {
    const safeW = Math.max(120, Number(containerWidth) || 320);
    const safeAspect = Math.max(0.1, Math.min(10, Number(aspect) || (16 / 9)));
    const safeMaxH = Math.max(120, Number(maxHeight) || 420);
    let width = safeW;
    let height = width / safeAspect;
    if (height > safeMaxH) {
      height = safeMaxH;
      width = height * safeAspect;
    }
    return {
      width: Math.round(width),
      height: Math.round(height),
      aspect: safeAspect,
    };
  }

  // Smooth fade curve matching lumap-core::sketchpad::SketchStroke::laser_opacity (4.0 s TTL).
  function computeLaserOpacity(ageMs) {
    const age = Number(ageMs);
    if (!Number.isFinite(age) || age < 0) return 1;
    if (age >= LASER_INK_TTL_MS) return 0;
    const hold = LASER_INK_TTL_MS * 0.25;
    if (age <= hold) return 1;
    const t = Math.max(0, Math.min(1, (age - hold) / (LASER_INK_TTL_MS - hold)));
    const fade = t * t * (3 - 2 * t);
    return Math.max(0, Math.min(1, 1 - fade));
  }

  // Evaluates whether the current remote link role is allowed to sketch on `surfaceId`.
  function canGuestSketch(stateObj, surfaceId) {
    const role = String(stateObj?.role || 'full').toLowerCase();
    if (role === 'full' || role === 'room') {
      return { allowed: true, reason: '' };
    }
    if (role !== 'guest') {
      return { allowed: false, reason: 'Sketching is not available on this link.' };
    }
    const sketch = stateObj?.sketch || {};
    if (!sketch.allow_guest_sketch) {
      return { allowed: false, reason: 'The host has not opened drawing for guests.' };
    }
    const whitelist = Array.isArray(sketch.allowed_surfaces) ? sketch.allowed_surfaces : [];
    if (whitelist.length > 0 && surfaceId && !whitelist.includes(surfaceId)) {
      return { allowed: false, reason: 'Guest sketching is restricted to selected walls.' };
    }
    return { allowed: true, reason: '' };
  }

  // Coalesces rapid pointermove events at ~30 Hz and caps vertices to MAX_POINTS_PER_STROKE.
  function createPointerCoalescer(opts) {
    const throttleMs = Number(opts?.throttleMs) || POINTER_THROTTLE_MS;
    const minStep = Number(opts?.minStep) || MIN_UV_STEP;
    const maxPoints = Math.max(2, Number(opts?.maxPoints) || MAX_POINTS_PER_STROKE);
    const onEmit = typeof opts?.onEmit === 'function' ? opts.onEmit : () => {};

    let active = false;
    let points = [];
    let lastEmitAt = -Infinity;
    let pendingPt = null;

    function pushPoint(u, v) {
      const cu = clamp01(u);
      const cv = clamp01(v);
      const last = points[points.length - 1];
      if (last && Math.hypot(cu - last[0], cv - last[1]) < minStep) {
        return false;
      }
      if (points.length >= maxPoints) {
        const thinned = [];
        for (let i = 0; i < points.length; i += 2) thinned.push(points[i]);
        if (thinned[thinned.length - 1] !== points[points.length - 1]) {
          thinned.push(points[points.length - 1]);
        }
        points = thinned;
      }
      points.push([cu, cv]);
      return true;
    }

    return {
      begin(u, v, nowMs) {
        active = true;
        points = [[clamp01(u), clamp01(v)]];
        pendingPt = null;
        lastEmitAt = Number(nowMs ?? Date.now());
      },
      move(u, v, nowMs) {
        if (!active) return false;
        const now = Number(nowMs ?? Date.now());
        const pt = [clamp01(u), clamp01(v)];
        if (now - lastEmitAt < throttleMs) {
          pendingPt = pt;
          return false;
        }
        const added = pushPoint(pt[0], pt[1]);
        pendingPt = null;
        if (added) {
          lastEmitAt = now;
          onEmit(points.slice(), false);
        }
        return added;
      },
      end(u, v, nowMs) {
        if (!active) return [];
        if (pendingPt) {
          pushPoint(pendingPt[0], pendingPt[1]);
          pendingPt = null;
        }
        if (u !== undefined && v !== undefined) {
          pushPoint(u, v);
        }
        active = false;
        lastEmitAt = Number(nowMs ?? Date.now());
        const finalPts = points.slice();
        points = [];
        onEmit(finalPts, true);
        return finalPts;
      },
      isActive() {
        return active;
      },
      pointCount() {
        return points.length;
      },
    };
  }

  function applyTouchTargetSize(el) {
    el.style.minWidth = '44px';
    el.style.minHeight = '44px';
  }

  function mountSketchpadPanel(container, opts) {
    const doc = opts?.document || opts?.doc || root.document;
    const fetchImpl = opts?.fetch || opts?.fetchImpl || root.fetch?.bind(root);
    const nowFn = typeof opts?.now === 'function' ? opts.now : () => Date.now();
    // The Party's over count the page was given (a guest's event stream says it).
    const partyFn = typeof opts?.party === 'function' ? opts.party : () => null;
    const clientId = opts?.clientId || `sk-${Math.random().toString(36).slice(2, 10)}`;

    let remoteState = opts?.initialState || { role: 'full', sketch: { surfaces: [], strokes: [] } };
    let selectedSurfaceId = '';
    let activeBrush = 'laser_ink';
    let activeThickness = 'medium';
    let activeColor = PROJECTOR_PALETTE[0].rgb;
    let draftKeepStroke = null;
    let activeLaserEntry = null;
    const localLaserStrokes = [];

    const card = doc.createElement('div');
    card.className = 'card sketchpad-card';
    card.id = 'sketchpad-card';

    const header = doc.createElement('h2');
    const titleSpan = doc.createElement('span');
    titleSpan.textContent = 'Draw on a wall';
    const accentBadge = doc.createElement('span');
    accentBadge.id = 'sketch-accent-badge';
    accentBadge.className = 'role-tag';
    accentBadge.textContent = 'Your colour';
    header.append(titleSpan, accentBadge);

    const guestNote = doc.createElement('div');
    guestNote.id = 'sketch-guest-note';
    guestNote.className = 'notice warn';
    guestNote.hidden = true;

    const surfaceRow = doc.createElement('div');
    surfaceRow.className = 'row';
    const surfaceLabel = doc.createElement('label');
    surfaceLabel.textContent = 'Wall';
    surfaceLabel.setAttribute('for', 'sketch-surface-select');
    const surfaceSelect = doc.createElement('select');
    surfaceSelect.id = 'sketch-surface-select';
    surfaceSelect.setAttribute('aria-label', 'Wall for sketchpad');
    surfaceRow.append(surfaceLabel, surfaceSelect);

    const modeRow = doc.createElement('div');
    modeRow.className = 'chips';
    modeRow.setAttribute('role', 'group');
    modeRow.setAttribute('aria-label', 'Brush mode');
    const laserBtn = doc.createElement('button');
    laserBtn.id = 'sketch-mode-laser';
    laserBtn.className = 'chip lit';
    laserBtn.textContent = 'Fades away';
    applyTouchTargetSize(laserBtn);
    const keepBtn = doc.createElement('button');
    keepBtn.id = 'sketch-mode-keep';
    keepBtn.className = 'chip';
    keepBtn.textContent = 'Stays';
    applyTouchTargetSize(keepBtn);
    modeRow.append(laserBtn, keepBtn);

    const sizeRow = doc.createElement('div');
    sizeRow.className = 'chips';
    sizeRow.setAttribute('role', 'group');
    sizeRow.setAttribute('aria-label', 'Brush thickness and eraser');
    const sizeBtns = new Map();
    for (const [slug, label] of [['fine', 'Fine'], ['medium', 'Medium'], ['marker', 'Marker']]) {
      const btn = doc.createElement('button');
      btn.id = `sketch-size-${slug}`;
      btn.className = slug === activeThickness ? 'chip lit' : 'chip';
      btn.textContent = label;
      btn.setAttribute('aria-pressed', String(slug === activeThickness));
      applyTouchTargetSize(btn);
      sizeBtns.set(slug, btn);
      sizeRow.appendChild(btn);
    }
    const eraserBtn = doc.createElement('button');
    eraserBtn.id = 'sketch-eraser';
    eraserBtn.className = 'chip';
    eraserBtn.textContent = 'Eraser';
    eraserBtn.setAttribute('aria-pressed', 'false');
    applyTouchTargetSize(eraserBtn);
    sizeRow.appendChild(eraserBtn);

    const swatchRow = doc.createElement('div');
    swatchRow.className = 'swatches';
    swatchRow.setAttribute('role', 'group');
    swatchRow.setAttribute('aria-label', 'Ink colour');
    const swatchBtns = PROJECTOR_PALETTE.map((entry, idx) => {
      const btn = doc.createElement('button');
      btn.className = idx === 0 ? 'swatch lit' : 'swatch';
      btn.setAttribute('aria-label', entry.label);
      btn.setAttribute('aria-pressed', String(idx === 0));
      btn.style.backgroundColor = rgbCss(entry.rgb);
      applyTouchTargetSize(btn);
      btn.addEventListener('click', () => {
        activeColor = entry.rgb;
        if (activeBrush === 'eraser') activeBrush = 'keep_sketch';
        syncToolbar();
      });
      swatchRow.appendChild(btn);
      return { btn, rgb: entry.rgb };
    });

    const canvasWrap = doc.createElement('div');
    canvasWrap.className = 'sketchpad-stage';
    const canvas = doc.createElement('div');
    canvas.id = 'sketch-canvas';
    canvas.className = 'oled-pad sketchpad-canvas';
    canvas.setAttribute('role', 'application');
    canvas.setAttribute('aria-label', 'Wall sketchpad surface');
    canvas.setAttribute('tabindex', '0');
    canvas.style.touchAction = 'none';
    canvas.style.position = 'relative';

    const wallWatermark = doc.createElement('div');
    wallWatermark.id = 'sketch-wall-label';
    wallWatermark.className = 'sketchpad-watermark';

    const itemOutlines = doc.createElement('div');
    itemOutlines.id = 'sketch-item-outlines';
    itemOutlines.className = 'sketchpad-outlines';

    const strokesLayer = doc.createElement('div');
    strokesLayer.id = 'sketch-strokes-layer';
    strokesLayer.className = 'sketchpad-strokes';

    canvas.append(wallWatermark, itemOutlines, strokesLayer);
    canvasWrap.appendChild(canvas);

    const actionRow = doc.createElement('div');
    actionRow.className = 'chips';
    const saveBtn = doc.createElement('button');
    saveBtn.id = 'sketch-save';
    saveBtn.className = 'chip primary';
    saveBtn.textContent = 'Save';
    applyTouchTargetSize(saveBtn);

    const undoBtn = doc.createElement('button');
    undoBtn.id = 'sketch-undo';
    undoBtn.className = 'chip';
    undoBtn.textContent = 'Undo';
    applyTouchTargetSize(undoBtn);

    const clearBtn = doc.createElement('button');
    clearBtn.id = 'sketch-clear';
    clearBtn.className = 'chip';
    clearBtn.textContent = 'Clear';
    applyTouchTargetSize(clearBtn);
    actionRow.append(saveBtn, undoBtn, clearBtn);

    const hostRow = doc.createElement('div');
    hostRow.id = 'sketch-host-row';
    hostRow.className = 'chips';
    const guestToggleBtn = doc.createElement('button');
    guestToggleBtn.id = 'sketch-guest-toggle';
    guestToggleBtn.className = 'chip';
    guestToggleBtn.textContent = 'Let guests draw';
    applyTouchTargetSize(guestToggleBtn);
    hostRow.appendChild(guestToggleBtn);

    const statusLine = doc.createElement('div');
    statusLine.id = 'sketch-status';
    statusLine.className = 'empty';

    card.append(
      header,
      guestNote,
      surfaceRow,
      modeRow,
      sizeRow,
      swatchRow,
      canvasWrap,
      actionRow,
      hostRow,
      statusLine,
    );
    container.appendChild(card);

    function currentSurfaces() {
      const skSurfs = remoteState?.sketch?.surfaces;
      if (Array.isArray(skSurfs) && skSurfs.length) return skSurfs;
      const roomSurfs = remoteState?.room_surfaces;
      if (Array.isArray(roomSurfs) && roomSurfs.length) {
        return roomSurfs.map(s => ({ id: s.id, name: s.name || s.id, aspect: 16 / 9, items: [] }));
      }
      return [];
    }

    function currentSurface() {
      const list = currentSurfaces();
      if (!list.length) return null;
      return list.find(s => s.id === selectedSurfaceId) || list[0];
    }

    async function sendJson(url, payload) {
      if (typeof fetchImpl !== 'function') return { ok: false, status: 0 };
      // A guest's page says which party it belongs to, so lumap drops a stroke sent just
      // before Party's over.
      const party = partyFn();
      const res = await fetchImpl(url, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(typeof party === 'number' ? { ...payload, party } : payload),
      });
      return res;
    }

    function syncToolbar() {
      const isLaser = activeBrush === 'laser_ink';
      const isKeep = activeBrush === 'keep_sketch';
      const isEraser = activeBrush === 'eraser';
      laserBtn.setAttribute('aria-pressed', String(isLaser));
      keepBtn.setAttribute('aria-pressed', String(isKeep));
      eraserBtn.setAttribute('aria-pressed', String(isEraser));
      laserBtn.className = isLaser ? 'chip lit' : 'chip';
      keepBtn.className = isKeep ? 'chip lit' : 'chip';
      eraserBtn.className = isEraser ? 'chip lit' : 'chip';

      for (const [slug, btn] of sizeBtns.entries()) {
        const on = activeThickness === slug;
        btn.className = on ? 'chip lit' : 'chip';
        btn.setAttribute('aria-pressed', String(on));
      }
      for (const sw of swatchBtns) {
        const same = sw.rgb[0] === activeColor[0] && sw.rgb[1] === activeColor[1] && sw.rgb[2] === activeColor[2];
        sw.btn.className = same && !isEraser ? 'swatch lit' : 'swatch';
        sw.btn.setAttribute('aria-pressed', String(same && !isEraser));
      }
    }

    function buildStrokeNode(points, colorRgb, thicknessSlug, brush, opacity) {
      const pts = Array.isArray(points) ? points : [];
      const col = rgbCss(colorRgb || activeColor);
      const sw = thicknessSlug === 'broad' ? 24 : (thicknessSlug === 'marker' ? 12 : 6);
      if (typeof doc.createElementNS === 'function' && pts.length > 0) {
        const ns = 'http://www.w3.org/2000/svg';
        const svg = doc.createElementNS(ns, 'svg');
        svg.setAttribute('class', brush === 'laser_ink' ? 'sketchpad-stroke-pill laser' : 'sketchpad-stroke-pill');
        svg.setAttribute('viewBox', '0 0 1000 1000');
        svg.setAttribute('preserveAspectRatio', 'none');
        svg.dataset.brush = brush;
        svg.style.position = 'absolute';
        svg.style.inset = '0';
        svg.style.width = '100%';
        svg.style.height = '100%';
        svg.style.pointerEvents = 'none';
        svg.style.opacity = String(opacity);
        const poly = doc.createElementNS(ns, 'polyline');
        poly.setAttribute('fill', 'none');
        poly.setAttribute('stroke', col);
        poly.setAttribute('stroke-width', String(sw));
        poly.setAttribute('stroke-linecap', 'round');
        poly.setAttribute('stroke-linejoin', 'round');
        poly.setAttribute(
          'points',
          pts.map(p => `${(clamp01(p[0]) * 1000).toFixed(1)},${(clamp01(p[1]) * 1000).toFixed(1)}`).join(' '),
        );
        svg.appendChild(poly);
        return svg;
      }
      const dot = doc.createElement('div');
      dot.className = brush === 'laser_ink' ? 'sketchpad-stroke-pill laser' : 'sketchpad-stroke-pill';
      dot.dataset.brush = brush;
      dot.dataset.points = String(pts.length);
      dot.style.opacity = String(opacity);
      return dot;
    }

    function renderLaserPreview(nowMs) {
      const keepList = Array.isArray(remoteState?.sketch?.strokes) ? remoteState.sketch.strokes : [];
      const nodes = [];
      for (let i = localLaserStrokes.length - 1; i >= 0; i -= 1) {
        const age = nowMs - localLaserStrokes[i].createdMs;
        if (age >= LASER_INK_TTL_MS) localLaserStrokes.splice(i, 1);
      }
      for (const s of keepList) {
        if (s.surface_id !== selectedSurfaceId) continue;
        nodes.push(buildStrokeNode(s.points, s.color_rgb || s.color, s.thickness, s.brush, '1'));
      }
      for (const ls of localLaserStrokes) {
        if (ls.surface !== selectedSurfaceId) continue;
        const alpha = computeLaserOpacity(nowMs - ls.createdMs);
        if (alpha <= 0) continue;
        nodes.push(buildStrokeNode(ls.points, ls.color, ls.thickness, 'laser_ink', alpha.toFixed(3)));
      }
      strokesLayer.replaceChildren(...nodes);
      syncLaserTimer();
    }

    let laserFadeTimer = null;
    function syncLaserTimer() {
      const active = localLaserStrokes.some(ls => ls.surface === selectedSurfaceId);
      if (active && laserFadeTimer === null && typeof setInterval === 'function') {
        laserFadeTimer = setInterval(() => {
          renderLaserPreview(nowFn());
        }, 100);
        if (laserFadeTimer && typeof laserFadeTimer.unref === 'function') laserFadeTimer.unref();
      } else if (!active && laserFadeTimer !== null && typeof clearInterval === 'function') {
        clearInterval(laserFadeTimer);
        laserFadeTimer = null;
      }
    }

    function renderSurfaceChrome() {
      const list = currentSurfaces();
      const looks = JSON.stringify(list.map(s => [s.id, s.name]));
      if (surfaceSelect.liveLooks !== looks) { // an open picker is not shut by every update
        surfaceSelect.liveLooks = looks;
        surfaceSelect.replaceChildren(...list.map(s => {
          const opt = doc.createElement('option');
          opt.value = s.id;
          opt.textContent = s.name || s.id;
          return opt;
        }));
      }
      const surf = currentSurface();
      selectedSurfaceId = surf ? surf.id : '';
      if (surfaceSelect.value !== selectedSurfaceId) surfaceSelect.value = selectedSurfaceId;

      const aspect = surf ? (Number(surf.aspect) || (16 / 9)) : (16 / 9);
      const rectW = canvas.parentNode?.getBoundingClientRect?.().width || 320;
      const box = computeAspectCanvasBox(rectW, aspect, 420);
      canvas.style.width = `${box.width}px`;
      canvas.style.height = `${box.height}px`;
      canvas.style.aspectRatio = String(box.aspect);
      canvas.dataset.aspect = box.aspect.toFixed(3);
      wallWatermark.textContent = surf ? (surf.name || surf.id) : 'No mapped wall';

      const items = Array.isArray(surf?.items) ? surf.items : [];
      const outlineNodes = items.map(it => {
        const el = doc.createElement('div');
        el.className = 'sketchpad-item-outline';
        el.textContent = it.label || it.id;
        if (Array.isArray(it.zone) && it.zone.length >= 4) {
          el.style.left = `${clamp01(it.zone[0]) * 100}%`;
          el.style.top = `${clamp01(it.zone[1]) * 100}%`;
          el.style.width = `${clamp01(it.zone[2]) * 100}%`;
          el.style.height = `${clamp01(it.zone[3]) * 100}%`;
        }
        return el;
      });
      itemOutlines.replaceChildren(...outlineNodes);

      const perm = canGuestSketch(remoteState, selectedSurfaceId);
      guestNote.hidden = perm.allowed;
      guestNote.textContent = perm.reason;
      canvas.dataset.disabled = String(!perm.allowed);
      saveBtn.disabled = !perm.allowed;
      undoBtn.disabled = !perm.allowed;

      const role = String(remoteState?.role || 'full').toLowerCase();
      const canHost = role === 'full' || role === 'room';
      clearBtn.hidden = !canHost;
      hostRow.hidden = !canHost;
      const guestOn = Boolean(remoteState?.sketch?.allow_guest_sketch);
      guestToggleBtn.setAttribute('aria-pressed', String(guestOn));
      guestToggleBtn.className = guestOn ? 'chip lit' : 'chip';

      const accent = remoteState?.sketch?.client_accent || activeColor;
      accentBadge.style.borderColor = rgbCss(accent);
      accentBadge.style.color = rgbCss(accent);
      renderLaserPreview(nowFn());
    }

    const coalescer = createPointerCoalescer({
      onEmit(pts, isEnd) {
        if (!selectedSurfaceId || !pts.length) return;
        if (activeBrush === 'laser_ink') {
          const ts = nowFn();
          if (activeLaserEntry) {
            activeLaserEntry.points = pts;
            activeLaserEntry.createdMs = ts;
          } else {
            activeLaserEntry = {
              surface: selectedSurfaceId,
              points: pts,
              color: activeColor,
              thickness: activeThickness,
              createdMs: ts,
            };
            localLaserStrokes.push(activeLaserEntry);
          }
          renderLaserPreview(ts);
          if (isEnd || pts.length >= 2) {
            void sendJson('/api/sketch/stroke', {
              surface: selectedSurfaceId,
              brush: 'laser_ink',
              thickness: activeThickness,
              color: activeColor,
              points: pts,
              client_id: clientId,
            });
          }
          if (isEnd) activeLaserEntry = null;
          return;
        }
        draftKeepStroke = {
          surface: selectedSurfaceId,
          brush: activeBrush,
          thickness: activeThickness,
          color: activeColor,
          points: pts,
          client_id: clientId,
        };
        if (isEnd) {
          void sendJson('/api/sketch/stroke', draftKeepStroke);
          draftKeepStroke = null;
        }
      },
    });

    canvas.addEventListener('pointerdown', ev => {
      if (!canGuestSketch(remoteState, selectedSurfaceId).allowed) return;
      if (typeof canvas.setPointerCapture === 'function' && ev.pointerId !== undefined) {
        try { canvas.setPointerCapture(ev.pointerId); } catch (_e) { /* unsupported */ }
      }
      const pt = normalizeCanvasPoint(ev.clientX, ev.clientY, canvas.getBoundingClientRect());
      coalescer.begin(pt.u, pt.v, nowFn());
    });
    canvas.addEventListener('pointermove', ev => {
      if (!coalescer.isActive()) return;
      const pt = normalizeCanvasPoint(ev.clientX, ev.clientY, canvas.getBoundingClientRect());
      coalescer.move(pt.u, pt.v, nowFn());
    });
    const finishStroke = ev => {
      if (!coalescer.isActive()) return;
      const pt = normalizeCanvasPoint(ev.clientX, ev.clientY, canvas.getBoundingClientRect());
      coalescer.end(pt.u, pt.v, nowFn());
    };
    canvas.addEventListener('pointerup', finishStroke);
    canvas.addEventListener('pointercancel', finishStroke);

    surfaceSelect.addEventListener('change', () => {
      selectedSurfaceId = surfaceSelect.value;
      renderSurfaceChrome();
    });
    laserBtn.addEventListener('click', () => {
      activeBrush = 'laser_ink';
      syncToolbar();
    });
    keepBtn.addEventListener('click', () => {
      activeBrush = 'keep_sketch';
      syncToolbar();
    });
    eraserBtn.addEventListener('click', () => {
      activeBrush = 'eraser';
      syncToolbar();
    });
    for (const [slug, btn] of sizeBtns.entries()) {
      btn.addEventListener('click', () => {
        activeThickness = slug;
        syncToolbar();
      });
    }
    saveBtn.addEventListener('click', async () => {
      if (!selectedSurfaceId || !canGuestSketch(remoteState, selectedSurfaceId).allowed) return;
      if (draftKeepStroke) {
        await sendJson('/api/sketch/stroke', draftKeepStroke);
        draftKeepStroke = null;
      }
      statusLine.textContent = 'Your drawing is on the wall.';
    });
    undoBtn.addEventListener('click', async () => {
      if (!selectedSurfaceId || !canGuestSketch(remoteState, selectedSurfaceId).allowed) return;
      await sendJson('/api/sketch/undo', { surface: selectedSurfaceId });
      statusLine.textContent = 'Last stroke undone.';
    });
    clearBtn.addEventListener('click', async () => {
      if (!selectedSurfaceId) return;
      await sendJson('/api/sketch/clear', { surface: selectedSurfaceId });
      localLaserStrokes.length = 0;
      renderLaserPreview(nowFn());
      statusLine.textContent = 'The wall is clear again.';
    });
    guestToggleBtn.addEventListener('click', async () => {
      const next = !Boolean(remoteState?.sketch?.allow_guest_sketch);
      await sendJson('/api/sketch/guest', { allow_guest_sketch: next });
    });

    syncToolbar();
    renderSurfaceChrome();

    return {
      refresh(nextState) {
        remoteState = nextState || remoteState;
        syncToolbar();
        renderSurfaceChrome();
      },
      setSurface(id) {
        selectedSurfaceId = id || '';
        renderSurfaceChrome();
      },
      tickLaserFade(ms) {
        renderLaserPreview(Number.isFinite(ms) ? ms : nowFn());
      },
      getSnapshot() {
        return {
          surfaceId: selectedSurfaceId,
          brush: activeBrush,
          thickness: activeThickness,
          color: activeColor,
          activeLaserCount: localLaserStrokes.length,
        };
      },
    };
  }

  const api = {
    LASER_INK_TTL_MS,
    POINTER_THROTTLE_MS,
    MIN_UV_STEP,
    MAX_POINTS_PER_STROKE,
    PROJECTOR_PALETTE,
    clamp01,
    normalizeCanvasPoint,
    computeAspectCanvasBox,
    computeLaserOpacity,
    canGuestSketch,
    createPointerCoalescer,
    mountSketchpadPanel,
  };

  root.LumapSketchpad = api;
  if (typeof module !== 'undefined' && module.exports) {
    module.exports = api;
  }
})(typeof globalThis !== 'undefined' ? globalThis : this);
