// lumap Phone Remote: Phone camera palette sampler ("Match object").
// Standalone module: mounts cleanly into remote.html / remote.js via window.LumapPalette.
(function (root) {
  'use strict';

  const SAMPLE_SIZE = 64;
  const ALLOWED_ROLES = new Set(['full', 'room']);
  const TARGETS = [
    { key: 'lamp', label: 'Room Lamp', toggleField: 'apply_lamp' },
    { key: 'edge', label: 'Room Edge', toggleField: 'apply_edge' },
    { key: 'ambient', label: 'Ambient Tint', toggleField: 'apply_ambient' },
  ];

  function clamp01(v) {
    return Number.isFinite(v) ? Math.max(0, Math.min(1, v)) : 0;
  }

  function rgbToHex(r, g, b) {
    const byte = v => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, '0');
    return `#${byte(r)}${byte(g)}${byte(b)}`;
  }

  function rgbToHsv(r, g, b) {
    const rn = clamp01(r / 255);
    const gn = clamp01(g / 255);
    const bn = clamp01(b / 255);
    const max = Math.max(rn, gn, bn);
    const min = Math.min(rn, gn, bn);
    const d = max - min;
    let h = 0;
    if (d > 1e-6) {
      if (max === rn) h = 60 * (((gn - bn) / d + 6) % 6);
      else if (max === gn) h = 60 * ((bn - rn) / d + 2);
      else h = 60 * ((rn - gn) / d + 4);
    }
    const s = max < 1e-6 ? 0 : d / max;
    return [h, s, max];
  }

  function hsvToRgb(h, s, v) {
    const hh = ((h % 360) + 360) % 360;
    const sat = clamp01(s);
    const val = clamp01(v);
    const c = val * sat;
    const x = c * (1 - Math.abs(((hh / 60) % 2) - 1));
    const m = val - c;
    let r = 0;
    let g = 0;
    let b = 0;
    if (hh < 60) [r, g, b] = [c, x, 0];
    else if (hh < 120) [r, g, b] = [x, c, 0];
    else if (hh < 180) [r, g, b] = [0, c, x];
    else if (hh < 240) [r, g, b] = [0, x, c];
    else if (hh < 300) [r, g, b] = [x, 0, c];
    else [r, g, b] = [c, 0, x];
    return [Math.round((r + m) * 255), Math.round((g + m) * 255), Math.round((b + m) * 255)];
  }

  function collectWeightedSamples(rgba, width, height, includeClipped) {
    const w = Math.max(1, Number(width) || SAMPLE_SIZE);
    const h = Math.max(1, Number(height) || SAMPLE_SIZE);
    const samples = [];
    const total = Math.min(w * h, Math.floor((rgba?.length || 0) / 4));
    for (let i = 0; i < total; i += 1) {
      const idx = i * 4;
      const a = rgba[idx + 3];
      if (a !== undefined && a < 32) continue;
      const r = rgba[idx];
      const g = rgba[idx + 1];
      const b = rgba[idx + 2];
      const [, sat, val] = rgbToHsv(r, g, b);
      const luma = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
      if (!includeClipped) {
        const clippedWhite = luma > 0.94 && sat < 0.14;
        const clippedBlack = luma < 0.05 && sat < 0.15;
        if (clippedWhite || clippedBlack) continue;
      }
      const x = i % w;
      const y = Math.floor(i / w);
      const dx = (x + 0.5) / w - 0.5;
      const dy = (y + 0.5) / h - 0.5;
      const centerWeight = Math.max(0.25, 1.25 - Math.hypot(dx, dy) * 1.4);
      const chromaWeight = 0.6 + sat * 2.4;
      samples.push({ r, g, b, sat, val, luma, weight: centerWeight * chromaWeight });
    }
    return samples;
  }

  function colorDistSq(a, b) {
    const dr = a.r - b.r;
    const dg = a.g - b.g;
    const db = a.b - b.b;
    return dr * dr + dg * dg + db * db;
  }

  function seedThreeCentroids(samples) {
    let first = samples[0];
    for (let i = 1; i < samples.length; i += 1) {
      if (samples[i].weight > first.weight) first = samples[i];
    }
    let second = first;
    let bestD2 = -1;
    for (let i = 0; i < samples.length; i += 1) {
      const score = colorDistSq(samples[i], first) * (0.4 + samples[i].sat);
      if (score > bestD2) {
        bestD2 = score;
        second = samples[i];
      }
    }
    let third = second;
    let bestD3 = -1;
    for (let i = 0; i < samples.length; i += 1) {
      const d = Math.min(colorDistSq(samples[i], first), colorDistSq(samples[i], second));
      if (d > bestD3) {
        bestD3 = d;
        third = samples[i];
      }
    }
    return [
      { r: first.r, g: first.g, b: first.b },
      { r: second.r, g: second.g, b: second.b },
      { r: third.r, g: third.g, b: third.b },
    ];
  }

  function runWeightedKMeans(samples) {
    const centroids = seedThreeCentroids(samples);
    const sums = [
      { r: 0, g: 0, b: 0, w: 0 },
      { r: 0, g: 0, b: 0, w: 0 },
      { r: 0, g: 0, b: 0, w: 0 },
    ];
    for (let iter = 0; iter < 8; iter += 1) {
      for (let k = 0; k < 3; k += 1) {
        sums[k].r = 0;
        sums[k].g = 0;
        sums[k].b = 0;
        sums[k].w = 0;
      }
      for (let i = 0; i < samples.length; i += 1) {
        const s = samples[i];
        let best = 0;
        let bestD = colorDistSq(s, centroids[0]);
        for (let k = 1; k < 3; k += 1) {
          const d = colorDistSq(s, centroids[k]);
          if (d < bestD) {
            bestD = d;
            best = k;
          }
        }
        sums[best].r += s.r * s.weight;
        sums[best].g += s.g * s.weight;
        sums[best].b += s.b * s.weight;
        sums[best].w += s.weight;
      }
      for (let k = 0; k < 3; k += 1) {
        if (sums[k].w > 0) {
          centroids[k] = {
            r: sums[k].r / sums[k].w,
            g: sums[k].g / sums[k].w,
            b: sums[k].b / sums[k].w,
          };
        }
      }
    }
    return centroids.map((c, k) => {
      const [h, s, v] = rgbToHsv(c.r, c.g, c.b);
      return { r: c.r, g: c.g, b: c.b, weight: sums[k].w, h, s, v };
    });
  }

  // Weighted 3-bucket quantization producing Primary (dominant vivid), Accent (contrasting),
  // and Shadow (deepened low-luminance complement) #rrggbb swatches.
  function extractPalette(rgba, width, height) {
    let samples = collectWeightedSamples(rgba, width, height, false);
    const monochromeFallback = samples.length < 4;
    if (monochromeFallback) {
      samples = collectWeightedSamples(rgba, width, height, true);
    }
    if (!samples.length) {
      return { primary: '#d89b3c', accent: '#3d99b8', shadow: '#1c2436' };
    }
    const buckets = runWeightedKMeans(samples);
    if (monochromeFallback || buckets.every(b => b.s < 0.10)) {
      const sorted = [...buckets].sort((a, b) => b.v - a.v);
      const hi = sorted[0];
      const mid = sorted[1] || hi;
      const lo = sorted[2] || mid;
      return {
        primary: rgbToHex(...hsvToRgb(hi.h, Math.min(0.15, hi.s), Math.max(0.55, Math.min(0.88, hi.v)))),
        accent: rgbToHex(...hsvToRgb(mid.h, Math.min(0.20, mid.s), Math.max(0.38, Math.min(0.72, mid.v)))),
        shadow: rgbToHex(...hsvToRgb(lo.h, Math.min(0.18, lo.s), Math.max(0.14, Math.min(0.28, lo.v)))),
      };
    }

    const byVividWeight = [...buckets].sort(
      (a, b) => b.weight * (0.35 + b.s) - a.weight * (0.35 + a.s),
    );
    const primaryBucket = byVividWeight[0];
    const [ph, ps, pv] = rgbToHsv(primaryBucket.r, primaryBucket.g, primaryBucket.b);
    const primaryRgb = hsvToRgb(ph, Math.min(0.90, Math.max(0.22, ps)), Math.max(0.32, Math.min(0.94, pv)));

    const rest = byVividWeight.slice(1);
    rest.sort((a, b) => {
      const da = colorDistSq(a, primaryBucket) * (0.4 + a.s);
      const db = colorDistSq(b, primaryBucket) * (0.4 + b.s);
      return db - da;
    });
    const accentBucket = rest[0] || primaryBucket;
    const [ah, as, av] = rgbToHsv(accentBucket.r, accentBucket.g, accentBucket.b);
    const accentDistinct = colorDistSq(accentBucket, primaryBucket) > 1800;
    const accentRgb = accentDistinct
      ? hsvToRgb(ah, Math.min(0.92, Math.max(0.28, as)), Math.max(0.38, Math.min(0.94, av)))
      : hsvToRgb((ph + 150) % 360, Math.min(0.82, Math.max(0.35, ps)), 0.78);

    const darkest = [...buckets].sort((a, b) => a.v - b.v)[0] || primaryBucket;
    const [dh, ds, dv] = rgbToHsv(darkest.r, darkest.g, darkest.b);
    const shadowHue = colorDistSq(darkest, primaryBucket) > 2200 ? dh : (ph + 180) % 360;
    const shadowSat = Math.min(0.65, Math.max(0.22, (ds + ps) * 0.45));
    const shadowVal = Math.max(0.14, Math.min(0.32, dv * 0.65 + 0.10));
    const shadowRgb = hsvToRgb(shadowHue, shadowSat, shadowVal);

    return {
      primary: rgbToHex(...primaryRgb),
      accent: rgbToHex(...accentRgb),
      shadow: rgbToHex(...shadowRgb),
    };
  }

  function sampleSourceToRgba(source, canvas, size = SAMPLE_SIZE) {
    if (!source || !canvas) return null;
    canvas.width = size;
    canvas.height = size;
    const ctx = canvas.getContext && canvas.getContext('2d');
    if (!ctx) return null;
    const sw = Number(source.videoWidth || source.naturalWidth || source.width || size);
    const sh = Number(source.videoHeight || source.naturalHeight || source.height || size);
    const side = Math.max(1, Math.min(sw, sh) * 0.55);
    const sx = Math.max(0, (sw - side) * 0.5);
    const sy = Math.max(0, (sh - side) * 0.5);
    ctx.drawImage(source, sx, sy, side, side, 0, 0, size, size);
    const img = ctx.getImageData(0, 0, size, size);
    return img && img.data ? img.data : null;
  }

  function canUseLiveCamera(win) {
    return Boolean(
      win &&
      win.isSecureContext &&
      win.navigator &&
      win.navigator.mediaDevices &&
      typeof win.navigator.mediaDevices.getUserMedia === 'function',
    );
  }

  function isAllowedRole(role) {
    return ALLOWED_ROLES.has(String(role || 'full').toLowerCase());
  }

  function styleTouchTarget(el) {
    el.style.minWidth = '44px';
    el.style.minHeight = '44px';
    return el;
  }

  function mountPaletteSampler(host, opts = {}) {
    const doc = opts.document || root.document;
    const win = opts.window || root;
    const fetchFn = opts.fetch || root.fetch?.bind(root);
    const onToast = opts.toast || (() => {});
    const onApplied = opts.onApplied || (() => {});

    const model = {
      role: String(opts.role || 'full').toLowerCase(),
      open: false,
      stream: null,
      palette: { primary: '#d89b3c', accent: '#3d99b8', shadow: '#1c2436' },
      assignments: { lamp: 'primary', edge: 'accent', ambient: 'shadow' },
      toggles: { lamp: true, edge: true, ambient: true },
      selectedRole: null,
      hasSample: false,
      applying: false,
    };

    const card = doc.createElement('div');
    card.id = 'palette-sampler-card';
    card.className = 'card palette-sampler';
    card.setAttribute('data-roles', 'full room');

    const title = doc.createElement('h2');
    title.textContent = 'Match object';

    const launchRow = doc.createElement('div');
    launchRow.className = 'row palette-launch-row';

    const matchBtn = styleTouchTarget(doc.createElement('button'));
    matchBtn.id = 'palette-match-btn';
    matchBtn.type = 'button';
    matchBtn.className = 'chip primary';
    matchBtn.textContent = 'Look at it with the camera';
    matchBtn.setAttribute('aria-expanded', 'false');

    const fileWrap = doc.createElement('label');
    fileWrap.id = 'palette-fallback-label';
    fileWrap.className = 'chip palette-file-btn';
    fileWrap.textContent = 'Use a photo instead';
    styleTouchTarget(fileWrap);
    fileWrap.hidden = true;

    const fileInput = doc.createElement('input');
    fileInput.id = 'palette-file-input';
    fileInput.type = 'file';
    fileInput.accept = 'image/*';
    fileInput.setAttribute('type', 'file');
    fileInput.setAttribute('accept', 'image/*');
    fileInput.setAttribute('capture', 'environment');
    fileInput.setAttribute('aria-label', 'Use a photo instead');
    fileWrap.appendChild(fileInput);
    launchRow.append(matchBtn, fileWrap);

    const viewfinder = doc.createElement('div');
    viewfinder.id = 'palette-viewfinder';
    viewfinder.className = 'palette-viewfinder';
    viewfinder.hidden = true;

    const video = doc.createElement('video');
    video.id = 'palette-video';
    video.setAttribute('playsinline', '');
    video.setAttribute('autoplay', '');
    video.muted = true;

    const reticle = doc.createElement('div');
    reticle.id = 'palette-reticle';
    reticle.className = 'palette-reticle';
    reticle.setAttribute('aria-hidden', 'true');

    const vfActions = doc.createElement('div');
    vfActions.className = 'chips palette-vf-actions';

    const sampleBtn = styleTouchTarget(doc.createElement('button'));
    sampleBtn.id = 'palette-sample-btn';
    sampleBtn.type = 'button';
    sampleBtn.className = 'chip primary';
    sampleBtn.textContent = 'Take these colours';

    const closeBtn = styleTouchTarget(doc.createElement('button'));
    closeBtn.id = 'palette-close-btn';
    closeBtn.type = 'button';
    closeBtn.className = 'chip';
    closeBtn.textContent = 'Close';
    vfActions.append(sampleBtn, closeBtn);
    viewfinder.append(video, reticle, vfActions);

    const hiddenCanvas = doc.createElement('canvas');
    hiddenCanvas.id = 'palette-sample-canvas';
    hiddenCanvas.width = SAMPLE_SIZE;
    hiddenCanvas.height = SAMPLE_SIZE;
    hiddenCanvas.hidden = true;

    const swatchesBox = doc.createElement('div');
    swatchesBox.id = 'palette-swatches';
    swatchesBox.className = 'palette-swatches';
    swatchesBox.hidden = true;

    const swapHint = doc.createElement('div');
    swapHint.id = 'palette-swap-hint';
    swapHint.className = 'muted';
    swapHint.textContent = 'Tap one colour, then another, to swap them.';

    const swatchRow = doc.createElement('div');
    swatchRow.className = 'chips palette-swatch-row';

    const toggleRow = doc.createElement('div');
    toggleRow.id = 'palette-target-toggles';
    toggleRow.className = 'chips';

    const applyBtn = styleTouchTarget(doc.createElement('button'));
    applyBtn.id = 'palette-apply-btn';
    applyBtn.type = 'button';
    applyBtn.className = 'primary wide';
    applyBtn.textContent = 'Use them in the room';

    swatchesBox.append(swapHint, swatchRow, toggleRow, applyBtn);
    card.append(title, launchRow, viewfinder, hiddenCanvas, swatchesBox);
    host.appendChild(card);

    function targetForSwatchRole(swatchRole) {
      return TARGETS.find(t => model.assignments[t.key] === swatchRole) || TARGETS[0];
    }

    function swapTargets(roleA, roleB) {
      if (roleA === roleB) return;
      const targetA = targetForSwatchRole(roleA);
      const targetB = targetForSwatchRole(roleB);
      model.assignments[targetA.key] = roleB;
      model.assignments[targetB.key] = roleA;
    }

    function renderSwatches() {
      swatchesBox.hidden = !model.hasSample;
      swatchRow.replaceChildren(
        ...['primary', 'accent', 'shadow'].map(swatchRole => {
          const hex = model.palette[swatchRole];
          const target = targetForSwatchRole(swatchRole);
          const btn = styleTouchTarget(doc.createElement('button'));
          btn.type = 'button';
          btn.id = `palette-swatch-${swatchRole}`;
          btn.className = model.selectedRole === swatchRole ? 'palette-swatch lit' : 'palette-swatch';
          btn.style.backgroundColor = hex;
          btn.setAttribute('data-role', swatchRole);
          btn.setAttribute('data-hex', hex);
          btn.setAttribute('data-target', target.key);
          btn.setAttribute('aria-pressed', String(model.selectedRole === swatchRole));
          btn.setAttribute('aria-label', `${swatchRole} ${hex} for ${target.label}`);

          const roleLabel = doc.createElement('span');
          roleLabel.className = 'palette-swatch-role';
          roleLabel.textContent = swatchRole[0].toUpperCase() + swatchRole.slice(1);

          const hexLabel = doc.createElement('span');
          hexLabel.className = 'palette-swatch-hex';
          hexLabel.textContent = hex;

          const targetLabel = doc.createElement('span');
          targetLabel.className = 'palette-swatch-target';
          targetLabel.textContent = target.label;

          btn.append(roleLabel, hexLabel, targetLabel);
          btn.addEventListener('click', () => {
            if (!model.selectedRole) {
              model.selectedRole = swatchRole;
            } else if (model.selectedRole === swatchRole) {
              model.selectedRole = null;
            } else {
              swapTargets(model.selectedRole, swatchRole);
              model.selectedRole = null;
            }
            renderSwatches();
          });
          return btn;
        }),
      );

      toggleRow.replaceChildren(
        ...TARGETS.map(t => {
          const chip = styleTouchTarget(doc.createElement('button'));
          chip.type = 'button';
          chip.id = `palette-toggle-${t.key}`;
          const on = model.toggles[t.key];
          chip.className = on ? 'chip lit' : 'chip';
          chip.textContent = t.label;
          chip.setAttribute('aria-pressed', String(on));
          chip.addEventListener('click', () => {
            model.toggles[t.key] = !model.toggles[t.key];
            renderSwatches();
          });
          return chip;
        }),
      );
      applyBtn.disabled =
        model.applying || (!model.toggles.lamp && !model.toggles.edge && !model.toggles.ambient);
    }

    function stopCamera() {
      if (model.stream && typeof model.stream.getTracks === 'function') {
        model.stream.getTracks().forEach(track => {
          if (track && typeof track.stop === 'function') track.stop();
        });
      }
      model.stream = null;
      if (video) video.srcObject = null;
      viewfinder.hidden = true;
      model.open = false;
      matchBtn.setAttribute('aria-expanded', 'false');
    }

    function showFallbackPhotoInput() {
      stopCamera();
      fileWrap.hidden = false;
    }

    function setPalette(next) {
      model.palette = {
        primary: next.primary,
        accent: next.accent,
        shadow: next.shadow,
      };
      model.hasSample = true;
      model.selectedRole = null;
      renderSwatches();
    }

    async function openSampler() {
      if (!isAllowedRole(model.role)) return { mode: 'forbidden' };
      if (!canUseLiveCamera(win)) {
        showFallbackPhotoInput();
        return { mode: 'fallback' };
      }
      try {
        const stream = await win.navigator.mediaDevices.getUserMedia({
          video: { facingMode: 'environment' },
        });
        model.stream = stream;
        video.srcObject = stream;
        if (typeof video.play === 'function') {
          await video.play().catch(() => {});
        }
        fileWrap.hidden = true;
        viewfinder.hidden = false;
        model.open = true;
        matchBtn.setAttribute('aria-expanded', 'true');
        return { mode: 'camera' };
      } catch (_err) {
        // Seamless HTTP/denied fallback with zero broken error banner.
        showFallbackPhotoInput();
        return { mode: 'fallback' };
      }
    }

    function sampleCurrentVideoFrame() {
      const rgba = sampleSourceToRgba(video, hiddenCanvas, SAMPLE_SIZE);
      if (!rgba) return null;
      const pal = extractPalette(rgba, SAMPLE_SIZE, SAMPLE_SIZE);
      setPalette(pal);
      return pal;
    }

    async function handleFallbackFile(file) {
      if (!file) return null;
      if (typeof opts.decodeFileToRgba === 'function') {
        const decoded = await opts.decodeFileToRgba(file, SAMPLE_SIZE);
        if (decoded && decoded.data) {
          const pal = extractPalette(decoded.data, decoded.width || SAMPLE_SIZE, decoded.height || SAMPLE_SIZE);
          setPalette(pal);
          return pal;
        }
      }
      if (typeof win.createImageBitmap === 'function') {
        const bmp = await win.createImageBitmap(file);
        const rgba = sampleSourceToRgba(bmp, hiddenCanvas, SAMPLE_SIZE);
        if (typeof bmp.close === 'function') bmp.close();
        if (rgba) {
          const pal = extractPalette(rgba, SAMPLE_SIZE, SAMPLE_SIZE);
          setPalette(pal);
          return pal;
        }
      }
      return null;
    }

    function buildApplyPayload() {
      return {
        primary: model.palette[model.assignments.lamp],
        accent: model.palette[model.assignments.edge],
        shadow: model.palette[model.assignments.ambient],
        apply_lamp: Boolean(model.toggles.lamp),
        apply_edge: Boolean(model.toggles.edge),
        apply_ambient: Boolean(model.toggles.ambient),
      };
    }

    async function applyPalette() {
      if (!isAllowedRole(model.role)) {
        return { ok: false, error: 'Role not permitted' };
      }
      if (typeof fetchFn !== 'function') {
        return { ok: false, error: 'Network unavailable' };
      }
      const payload = buildApplyPayload();
      model.applying = true;
      renderSwatches();
      try {
        const res = await fetchFn('/api/room/palette', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(payload),
        });
        const ok = Boolean(res && res.ok);
        if (ok) {
          onToast('Room palette applied', 'good');
          onApplied(payload);
        }
        return { ok, status: res?.status, payload };
      } finally {
        model.applying = false;
        renderSwatches();
      }
    }

    function setRole(role) {
      model.role = String(role || 'full').toLowerCase();
      const allowed = isAllowedRole(model.role);
      card.hidden = !allowed;
      if (!allowed) stopCamera();
    }

    matchBtn.addEventListener('click', () => {
      openSampler();
    });
    closeBtn.addEventListener('click', () => {
      stopCamera();
    });
    sampleBtn.addEventListener('click', () => {
      sampleCurrentVideoFrame();
    });
    applyBtn.addEventListener('click', () => {
      applyPalette();
    });
    fileInput.addEventListener('change', () => {
      const f = fileInput.files && fileInput.files[0];
      if (f) handleFallbackFile(f);
    });

    if (doc && typeof doc.addEventListener === 'function') {
      doc.addEventListener('visibilitychange', () => {
        if (doc.hidden) stopCamera();
      });
    }
    if (win && typeof win.addEventListener === 'function') {
      win.addEventListener('pagehide', stopCamera);
      win.addEventListener('beforeunload', stopCamera);
    }

    setRole(model.role);
    if (!canUseLiveCamera(win)) {
      fileWrap.hidden = false;
    }

    return {
      openSampler,
      stopCamera,
      sampleCurrentVideoFrame,
      handleFallbackFile,
      setPalette,
      swapTargets,
      buildApplyPayload,
      applyPalette,
      setRole,
      getState: () => ({ ...model, palette: { ...model.palette }, assignments: { ...model.assignments }, toggles: { ...model.toggles } }),
    };
  }

  const api = {
    SAMPLE_SIZE,
    extractPalette,
    sampleSourceToRgba,
    canUseLiveCamera,
    isAllowedRole,
    mountPaletteSampler,
  };

  if (typeof module !== 'undefined' && module.exports) {
    module.exports = api;
  } else {
    root.LumapPalette = api;
  }
})(typeof window !== 'undefined' ? window : globalThis);
