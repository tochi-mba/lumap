// lumap Phone Remote: Cast to Wall (Direct Pick & Aim-and-Flick), Cast Rules drawer,
// and WidgetControlDeck bottom-sheet renderer.
// Standalone module: mounts cleanly into remote-wall.js / remote.html via window.LumapCast.
(function (root) {
  'use strict';

  // remote-live.js leaves a list alone while it would look the same or has a finger on it.
  const redraw = (host, looks, make) => (typeof globalThis.redrawList === 'function'
    ? globalThis.redrawList(host, looks, make)
    : host.replaceChildren(...make()));

  const MAX_IMAGE_BYTES = 25 * 1024 * 1024;
  const MAX_VIDEO_BYTES = 250 * 1024 * 1024;
  const FLICK_DY_PX = -90;
  const FLICK_VEL_PX_MS = -0.35;
  const VOLUME_THROTTLE_MS = 60;
  const UNDO_TOAST_MS = 5000;

  const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'webp', 'gif']);
  const VIDEO_EXTS = new Set(['mp4', 'mov', 'webm', 'mkv']);

  const CONFLICT_POLICIES = [
    { slug: 'auto_replace_existing', label: 'Replace existing' },
    { slug: 'side_by_side_split', label: 'Tile alongside (split / PiP)' },
    { slug: 'stack_queue', label: 'Queue next' },
    { slug: 'route_to_free_wall', label: 'Bump to free wall' },
    { slug: 'temporary_overlay', label: 'Temporary overlay' },
    { slug: 'ask_each_time', label: 'Ask each time' },
  ];

  function validateCastUrl(raw) {
    const trimmed = String(raw || '').trim();
    if (!trimmed) return { ok: false, error: 'Enter a web link starting with http:// or https://.' };
    if (/[\s\u0000-\u001f]/.test(trimmed)) {
      return { ok: false, error: 'Web link cannot contain spaces or control characters.' };
    }
    const lower = trimmed.toLowerCase();
    if (!lower.startsWith('http://') && !lower.startsWith('https://')) {
      return { ok: false, error: 'Only http:// and https:// links are allowed.' };
    }
    const host = lower.replace(/^https?:\/\//, '').split(/[/?#]/)[0] || '';
    if (!host || host.startsWith('.') || host.includes('..')) {
      return { ok: false, error: 'Web link is missing a valid host name.' };
    }
    return { ok: true, url: trimmed };
  }

  function validateUploadFile(kind, file) {
    if (!file || typeof file.name !== 'string') {
      return { ok: false, error: 'Choose a file to upload.' };
    }
    const size = Number(file.size || 0);
    if (size <= 0) return { ok: false, error: 'Uploaded file is empty.' };
    const ext = (file.name.split('.').pop() || '').toLowerCase();
    if (kind === 'image') {
      if (!IMAGE_EXTS.has(ext)) {
        return { ok: false, error: 'Unsupported image format. Use PNG, JPG, WebP, or GIF.' };
      }
      if (size > MAX_IMAGE_BYTES) return { ok: false, error: 'Image exceeds 25 MB limit.' };
      return { ok: true };
    }
    if (kind === 'video') {
      if (!VIDEO_EXTS.has(ext)) {
        return { ok: false, error: 'Unsupported video format. Use MP4, MOV, WebM, or MKV.' };
      }
      if (size > MAX_VIDEO_BYTES) return { ok: false, error: 'Video exceeds 250 MB limit.' };
      return { ok: true };
    }
    return { ok: false, error: 'Unsupported upload type.' };
  }

  // Locks target surface at touchstart so wrist wobble mid-swipe never picks the wrong wall.
  function createFlickTracker(getAimSurface, onLaunch) {
    let startY = 0;
    let startX = 0;
    let startMs = 0;
    let lockedSurface = null;

    return {
      touchStart(x, y, nowMs) {
        startX = Number(x || 0);
        startY = Number(y || 0);
        startMs = Number(nowMs || Date.now());
        lockedSurface = typeof getAimSurface === 'function' ? getAimSurface() : null;
        return lockedSurface;
      },
      touchEnd(x, y, nowMs) {
        const dx = Number(x || 0) - startX;
        const dy = Number(y || 0) - startY;
        const dt = Math.max(1, Number(nowMs || Date.now()) - startMs);
        const vel = dy / dt;
        const upwardDominant = Math.abs(dy) > Math.abs(dx) * 1.25;
        const launched = Boolean(lockedSurface) && dy < FLICK_DY_PX && vel <= FLICK_VEL_PX_MS && upwardDominant;
        const surface = lockedSurface;
        lockedSurface = null;
        if (launched && typeof onLaunch === 'function') {
          onLaunch({ surface, dx, dy, dt_ms: dt, locked_surface: surface });
        }
        return { launched, surface, dx, dy, dt_ms: dt };
      },
      locked() {
        return lockedSurface;
      },
    };
  }

  function createTrailingThrottle(ms, fn) {
    let last = -Infinity;
    let timer = null;
    let pendingArgs = null;
    return function throttled(...args) {
      const now = Date.now();
      const wait = ms - (now - last);
      if (wait <= 0 && timer === null) {
        last = now;
        fn(...args);
        return;
      }
      pendingArgs = args;
      if (timer === null) {
        timer = setTimeout(() => {
          timer = null;
          last = Date.now();
          const a = pendingArgs;
          pendingArgs = null;
          if (a) fn(...a);
        }, Math.max(0, wait));
      }
    };
  }

  async function sendCast(fetchImpl, payload) {
    const res = await fetchImpl('/api/cast', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const data = await res.json().catch(() => ({}));
    return { ok: res.ok, status: res.status, data };
  }

  async function uploadCastMedia(fetchImpl, kind, file, surface, onProgress, signal) {
    const check = validateUploadFile(kind, file);
    if (!check.ok) return { ok: false, error: check.error };
    if (typeof onProgress === 'function') onProgress(0);
    const headers = {
      'x-lumap-cast-kind': kind,
      'x-lumap-cast-filename': encodeURIComponent(file.name),
      'x-lumap-cast-surface': encodeURIComponent(surface || ''),
      'x-lumap-cast-size': String(file.size || 0),
    };
    const res = await fetchImpl('/api/cast/upload', {
      method: 'POST',
      headers,
      body: file,
      signal,
    });
    if (typeof onProgress === 'function') onProgress(100);
    const data = await res.json().catch(() => ({}));
    if (!res.ok) return { ok: false, status: res.status, error: data.error || 'Upload failed.' };
    return { ok: true, status: res.status, data };
  }

  function renderWidgetDeckSheet(doc, container, deck, handlers) {
    if (!container || !deck) return;
    container.replaceChildren();

    const header = doc.createElement('div');
    header.className = 'deck-header';
    const title = doc.createElement('h3');
    title.textContent = deck.title || deck.item_id || 'Widget';
    const kindBadge = doc.createElement('span');
    kindBadge.className = 'deck-kind';
    kindBadge.textContent = deck.kind_label || deck.kind || '';
    header.append(title, kindBadge);
    container.appendChild(header);

    const primaryRow = doc.createElement('div');
    primaryRow.className = 'deck-primary-row';
    const actions = Array.isArray(deck.primary_actions) ? deck.primary_actions : [];
    actions.forEach((act, idx) => {
      const btn = doc.createElement('button');
      btn.type = 'button';
      btn.className = idx === 0 ? 'primary deck-hero-btn' : 'chip deck-btn';
      btn.dataset.actionId = act.id;
      btn.textContent = act.label;
      if (act.active) btn.setAttribute('aria-pressed', 'true');
      btn.addEventListener('click', () => {
        if (typeof handlers?.onAction === 'function') handlers.onAction(deck.item_id, act);
      });
      primaryRow.appendChild(btn);
    });
    container.appendChild(primaryRow);

    if (deck.supports_volume_slider) {
      const volRow = doc.createElement('div');
      volRow.className = 'row deck-vol-row';
      const lbl = doc.createElement('label');
      lbl.textContent = 'Volume';
      const slider = doc.createElement('input');
      slider.type = 'range';
      slider.min = '0';
      slider.max = '100';
      slider.value = String(deck.state?.volume_pct ?? 75);
      slider.setAttribute('aria-label', 'Widget volume');
      const sendVol = createTrailingThrottle(VOLUME_THROTTLE_MS, v => {
        if (typeof handlers?.onVolume === 'function') handlers.onVolume(deck.item_id, Number(v));
      });
      slider.addEventListener('input', () => sendVol(slider.value));
      volRow.append(lbl, slider);
      container.appendChild(volRow);
    }

    if (Array.isArray(deck.preset_chips) && deck.preset_chips.length > 0) {
      const chipRow = doc.createElement('div');
      chipRow.className = 'chips deck-presets';
      deck.preset_chips.forEach(name => {
        const chip = doc.createElement('button');
        chip.type = 'button';
        chip.className = 'chip';
        chip.textContent = name;
        chip.addEventListener('click', () => {
          if (typeof handlers?.onPreset === 'function') handlers.onPreset(deck.item_id, name);
        });
        chipRow.appendChild(chip);
      });
      container.appendChild(chipRow);
    }

    if (Array.isArray(deck.arrange_actions) && deck.arrange_actions.length > 0) {
      const drawer = doc.createElement('details');
      drawer.className = 'deck-arrange-drawer';
      const summary = doc.createElement('summary');
      summary.textContent = 'Arrange & surface';
      const list = doc.createElement('div');
      list.className = 'chips';
      deck.arrange_actions.forEach(act => {
        const btn = doc.createElement('button');
        btn.type = 'button';
        btn.className = act.destructive ? 'chip danger' : 'chip';
        btn.dataset.actionId = act.id;
        btn.textContent = act.label;
        btn.addEventListener('click', () => {
          if (typeof handlers?.onAction === 'function') handlers.onAction(deck.item_id, act);
        });
        list.appendChild(btn);
      });
      drawer.append(summary, list);
      container.appendChild(drawer);
    }
  }

  function mountCastPanel(container, deps) {
    if (!container) return null;
    const doc = deps?.doc || deps?.document || (typeof document !== 'undefined' ? document : null);
    if (!doc) return null;
    const fetchImpl = deps?.fetchImpl || deps?.fetch || (typeof fetch === 'function' ? fetch.bind(globalThis) : null);
    const getSurfaces = deps?.getSurfaces || (() => []);
    const getAimSurface = deps?.getAimSurface || (() => null);
    const onToast = deps?.onToast || deps?.toast || (() => {});
    const onBuzz = deps?.buzz || (() => {});
    const canOpenPage = deps?.canOpenPage || (() => false);

    let selectedKind = 'url';
    let selectedSurface = null;
    let activeAbort = null;
    let lastCastId = null;
    let undoTimer = null;

    container.replaceChildren();
    const card = doc.createElement('div');
    card.className = 'card cast-card';
    const heading = doc.createElement('h2');
    heading.textContent = 'Send to a wall';
    const kindRow = doc.createElement('div');
    kindRow.className = 'chips cast-kinds';
    const kinds = [
      ['url', 'Link'],
      ['text_note', 'Note'],
      ['image', 'Photo'],
      ['video', 'Video'],
      ['ambient_preset', 'Preset'],
    ];
    const input = doc.createElement('input');
    input.type = 'text';
    input.id = 'cast-payload-input';
    input.placeholder = 'https://... or note text';
    input.setAttribute('aria-label', 'Link or note for the wall');

    const fileInput = doc.createElement('input');
    fileInput.type = 'file';
    fileInput.id = 'cast-file-input';
    fileInput.accept = 'image/*,video/*';
    fileInput.hidden = true;
    fileInput.setAttribute('aria-label', 'Choose a photo or a film');
    const fileBtn = doc.createElement('button');
    fileBtn.type = 'button';
    fileBtn.className = 'chip wide';
    fileBtn.id = 'cast-file-btn';
    fileBtn.textContent = 'Choose a photo or a film';
    fileBtn.hidden = true;
    // What was chosen, seen before it goes: choosing a file sends nothing.
    const preview = doc.createElement('div');
    preview.className = 'photo-view';
    preview.id = 'cast-preview';
    preview.hidden = true;
    let previewUrl = null;

    const wallChips = doc.createElement('div');
    wallChips.className = 'chips cast-walls';
    const flickPad = doc.createElement('div');
    flickPad.className = 'cast-flick-pad';
    const sendBtn = doc.createElement('button');
    sendBtn.type = 'button';
    sendBtn.className = 'primary wide';
    sendBtn.id = 'cast-send-btn';
    sendBtn.textContent = 'Send to wall';

    // A link is cast as a code to scan. Whoever wants the page itself is one tap from it.
    const pageBtn = doc.createElement('button');
    pageBtn.type = 'button';
    pageBtn.className = 'chip wide';
    pageBtn.id = 'cast-page-btn';
    pageBtn.textContent = 'Open the page itself instead';
    pageBtn.hidden = true;

    const statusLine = doc.createElement('div');
    statusLine.className = 'empty cast-status';
    const undoBtn = doc.createElement('button');
    undoBtn.type = 'button';
    undoBtn.className = 'chip';
    undoBtn.id = 'cast-undo-btn';
    undoBtn.textContent = 'Take it off again';
    undoBtn.hidden = true;
    const pinBtn = doc.createElement('button');
    pinBtn.type = 'button';
    pinBtn.className = 'chip';
    pinBtn.id = 'cast-pin-btn';
    pinBtn.textContent = 'Keep in room';
    pinBtn.hidden = true;

    const nameOf = id => (getSurfaces().find(s => s.id === id) || {}).name || id;

    function showChosen() {
      const file = fileInput.files?.[0];
      const urls = typeof URL === 'function' && typeof URL.createObjectURL === 'function' ? URL : null;
      if (previewUrl && urls) urls.revokeObjectURL(previewUrl);
      previewUrl = file && urls ? urls.createObjectURL(file) : null;
      const isMedia = selectedKind === 'image' || selectedKind === 'video';
      preview.hidden = !isMedia || !file;
      const parts = [];
      if (previewUrl && isMedia) {
        const pic = doc.createElement(selectedKind === 'video' ? 'video' : 'img');
        if (selectedKind === 'video') pic.setAttribute('controls', '');
        else pic.setAttribute('alt', 'The photo you chose');
        pic.src = previewUrl;
        parts.push(pic);
      }
      if (file) {
        const name = doc.createElement('div');
        name.className = 'muted';
        name.textContent = file.name;
        parts.push(name);
      }
      preview.replaceChildren(...parts);
      fileBtn.textContent = file ? 'Choose another' : 'Choose a photo or a film';
    }

    function refreshWallLabel() {
      const target = nameOf(selectedSurface || getAimSurface());
      sendBtn.textContent = target ? `Send to ${target}` : 'Pick a wall above';
      flickPad.textContent = target ? `Or flick up here to throw it to ${target}` : 'Pick a wall first';
    }

    function renderWalls() {
      const surfaces = getSurfaces();
      redraw(wallChips, JSON.stringify([selectedSurface, surfaces]), () => surfaces.map(s => {
        const chip = doc.createElement('button');
        chip.type = 'button';
        chip.className = 'chip';
        chip.textContent = s.occupant ? `${s.name} (${s.occupant})` : s.name;
        const on = selectedSurface === s.id;
        chip.classList.toggle('lit', on);
        chip.setAttribute('aria-pressed', String(on));
        chip.addEventListener('click', () => {
          selectedSurface = s.id;
          renderWalls();
          refreshWallLabel();
        });
        return chip;
      }));
      refreshWallLabel();
      pageBtn.hidden = selectedKind !== 'url' || !canOpenPage();
    }

    // No answer, or given up because the page went out of sight: said like any other refusal.
    const sendImpl = (url, init) => Promise.resolve(fetchImpl(url, init)).catch(() => ({
      ok: false, status: 0, json: async () => ({ error: 'It was not sent: lumap did not answer.' }),
    }));

    // What both buttons act on: the one just sent, by the id lumap gave it.
    function wasSent(castId) {
      lastCastId = castId || null;
      undoBtn.hidden = !lastCastId;
      pinBtn.hidden = !lastCastId;
      if (undoTimer !== null) clearTimeout(undoTimer);
      undoTimer = setTimeout(() => { undoBtn.hidden = true; }, UNDO_TOAST_MS);
    }

    // lumap's own word on whether it did it; without the page's `ask`, the reply is all there is.
    const ask = deps?.ask || (async (url, body) => {
      const res = await sendImpl(url, {
        method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body),
      });
      if (res.ok) return { ok: true, error: '', said: true };
      const data = await res.json().catch(() => ({}));
      return { ok: false, error: data.error || 'lumap did not say why.', said: res.status > 0 };
    });

    async function castNow(targetSurface, flickData) {
      const surface = targetSurface || selectedSurface || getAimSurface();
      if (!surface) {
        statusLine.textContent = 'Pick a wall first.';
        return { ok: false };
      }
      if (selectedKind === 'image' || selectedKind === 'video') {
        const file = fileInput.files?.[0];
        if (!file) {
          statusLine.textContent = 'Choose a photo or a film first.';
          onToast(statusLine.textContent, 'bad');
          return { ok: false };
        }
        activeAbort = typeof AbortController === 'function' ? new AbortController() : null;
        const up = await uploadCastMedia(
          sendImpl,
          selectedKind,
          file,
          surface,
          pct => { statusLine.textContent = pct < 100 ? `Uploading ${pct}%...` : 'Finishing...'; },
          activeAbort?.signal,
        );
        if (!up.ok) {
          statusLine.textContent = up.error || 'Upload failed.';
          onToast(statusLine.textContent, 'bad');
          return up;
        }
        onBuzz([20, 30, 20]);
        wasSent(up.data?.cast_id);
        statusLine.textContent = `Sent to ${nameOf(surface)}.`;
        return up;
      }
      if (selectedKind === 'url') {
        const check = validateCastUrl(input.value);
        if (!check.ok) {
          statusLine.textContent = check.error;
          onToast(check.error, 'bad');
          return { ok: false };
        }
      }
      const res = await sendCast(sendImpl, {
        kind: selectedKind,
        surface,
        payload: input.value,
        flick: flickData || undefined,
      });
      if (!res.ok) {
        statusLine.textContent = res.data?.error || 'It was not sent.';
        onToast(statusLine.textContent, 'bad');
        return res;
      }
      onBuzz([20, 30, 20]);
      wasSent(res.data?.cast_id);
      statusLine.textContent = `Sent to ${nameOf(surface)}.`;
      return res;
    }

    // One at a time: a second press while the first is on its way would put it up twice.
    async function submitCast(targetSurface, flickData) {
      if (sendBtn.disabled) return { ok: false };
      sendBtn.disabled = true;
      try {
        return await castNow(targetSurface, flickData);
      } finally {
        sendBtn.disabled = false;
      }
    }

    const kindButtons = [];
    function refreshKindUi() {
      const isMedia = selectedKind === 'image' || selectedKind === 'video';
      input.hidden = isMedia;
      fileBtn.hidden = !isMedia;
      pageBtn.hidden = selectedKind !== 'url' || !canOpenPage();
      if (selectedKind === 'url') input.placeholder = 'https://...';
      else if (selectedKind === 'text_note') input.placeholder = 'Write a note for the wall...';
      else if (selectedKind === 'ambient_preset') input.placeholder = 'Ambient preset name...';
      fileInput.accept = selectedKind === 'video'
        ? 'video/mp4,video/quicktime,video/webm' : 'image/png,image/jpeg,image/webp,image/gif';
      showChosen();
      kindButtons.forEach(({ btn, kind }) => {
        const active = kind === selectedKind;
        btn.setAttribute('aria-pressed', active ? 'true' : 'false');
        btn.classList.toggle('lit', active);
      });
    }
    kinds.forEach(([k, label]) => {
      const btn = doc.createElement('button');
      btn.type = 'button';
      btn.className = 'chip';
      btn.textContent = label;
      btn.setAttribute('aria-pressed', k === selectedKind ? 'true' : 'false');
      if (k === selectedKind) btn.classList.add('lit');
      btn.addEventListener('click', () => {
        if (k !== selectedKind) fileInput.value = ''; // a film is no photo
        selectedKind = k;
        refreshKindUi();
      });
      kindButtons.push({ btn, kind: k });
      kindRow.appendChild(btn);
    });
    fileBtn.addEventListener('click', () => fileInput.click?.());
    fileInput.addEventListener('change', showChosen);

    const tracker = createFlickTracker(
      () => selectedSurface || getAimSurface(),
      flick => submitCast(flick.surface, flick),
    );
    flickPad.addEventListener('touchstart', e => {
      const t = e.touches?.[0] || e;
      tracker.touchStart(t.clientX, t.clientY, Date.now());
    });
    flickPad.addEventListener('touchend', e => {
      const t = e.changedTouches?.[0] || e;
      tracker.touchEnd(t.clientX, t.clientY, Date.now());
    });

    sendBtn.addEventListener('click', () => submitCast(null, null));
    pageBtn.addEventListener('click', () => deps.openPage(input.value, selectedSurface || getAimSurface()));
    undoBtn.addEventListener('click', async () => {
      if (!lastCastId) return;
      const castId = lastCastId;
      undoBtn.hidden = true;
      const went = await ask('/api/cast/undo', { cast_id: castId });
      if (lastCastId !== castId) return; // another one was sent meanwhile: the line is about that
      pinBtn.hidden = went.ok || pinBtn.hidden;
      const why = went.said ? went.error : 'It may still be up: lumap did not answer. Look at the wall.';
      statusLine.textContent = went.ok ? 'Taken off again.' : why;
    });
    pinBtn.addEventListener('click', async () => {
      if (!lastCastId) return;
      const res = await fetchImpl('/api/cast/pin', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ cast_id: lastCastId }),
      }).catch(() => null);
      if (!res || res.ok === false) {
        statusLine.textContent = 'lumap did not answer, so it may still go by itself.';
        return;
      }
      pinBtn.hidden = true;
      statusLine.textContent = 'It stays in the room.';
    });

    card.append(heading, kindRow, wallChips, input, preview, fileInput, fileBtn, flickPad, sendBtn, pageBtn, statusLine, undoBtn, pinBtn);
    container.appendChild(card);
    renderWalls();

    return {
      refresh: renderWalls,
      cancelUpload() { if (activeAbort) activeAbort.abort(); },
      setAbort(ctrl) { activeAbort = ctrl; },
      tracker,
      submitCast,
    };
  }

  const api = {
    MAX_IMAGE_BYTES,
    MAX_VIDEO_BYTES,
    FLICK_DY_PX,
    FLICK_VEL_PX_MS,
    VOLUME_THROTTLE_MS,
    CONFLICT_POLICIES,
    validateCastUrl,
    validateUploadFile,
    createFlickTracker,
    createTrailingThrottle,
    sendCast,
    uploadCastMedia,
    renderWidgetDeckSheet,
    mountCastPanel,
  };

  root.LumapCast = api;
  if (typeof module !== 'undefined' && module.exports) {
    module.exports = api;
  }
})(typeof globalThis !== 'undefined' ? globalThis : this);
