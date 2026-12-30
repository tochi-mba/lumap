// lumap Phone Remote: Screen Cover/Uncover bar, 60 Hz OS Trackpad, Collapsible Couch Keyboard
// (with OS voice dictation + >=44x44 special key pills), and 1-Tap Clipboard Drop.
// Coordinator hook for remote.html / remote.js: load <script src="/remote-trackpad.js"></script>
// and mount via window.LumapTrackpad.mountTrackpadPanel(host, opts).
(function (root) {
  'use strict';

  // remote-live.js leaves a list alone while it would look the same or has a finger on it.
  const redraw = (host, looks, make) => (typeof globalThis.redrawList === 'function'
    ? globalThis.redrawList(host, looks, make)
    : host.replaceChildren(...make()));

  const TRACKPAD_FLUSH_MS = 16; // <= 60 Hz coalesced pointer packets
  const KEY_BATCH_MS = 75;
  const MAX_KEY_BATCH_BYTES = 512;
  const DRAG_HOLD_MS = 320;
  const TAP_MOVE_MAX_PX = 8;
  const TAP_MAX_MS = 250;

  const SPECIAL_KEYS = [
    { slug: 'enter', label: 'Enter', aria: 'Send Enter key' },
    { slug: 'backspace', label: 'Backspace', aria: 'Send Backspace key' },
    { slug: 'tab', label: 'Tab', aria: 'Send Tab key' },
    { slug: 'esc', label: 'Esc', aria: 'Send Escape key' },
    { slug: 'space', label: 'Space', aria: 'Send Space key' },
    { slug: 'left', label: 'Left', aria: 'Send Left arrow key' },
    { slug: 'right', label: 'Right', aria: 'Send Right arrow key' },
    { slug: 'up', label: 'Up', aria: 'Send Up arrow key' },
    { slug: 'down', label: 'Down', aria: 'Send Down arrow key' },
  ];

  const TARGET_OPTIONS = [
    { kind: 'active_window', label: 'Active window', banner: 'Typing into: Active window' },
    { kind: 'cast_url', label: 'A link for the wall', banner: 'Typing into: a link for the wall' },
    { kind: 'memory_pin', label: 'Memory Pin', banner: 'Typing into: Memory Pin' },
    { kind: 'message_board', label: 'Message Board', banner: 'Typing into: Message Board' },
    { kind: 'companion', label: 'Companion', banner: 'Typing into: Companion' },
  ];

  function targetBannerFor(kind) {
    const found = TARGET_OPTIONS.find(t => t.kind === kind);
    return found ? found.banner : 'Typing into: Active window';
  }

  function sanitizeHttpUrl(raw) {
    const trimmed = String(raw || '').trim();
    if (!trimmed || /[\s\u0000-\u001f]/.test(trimmed)) return null;
    const lower = trimmed.toLowerCase();
    if (!lower.startsWith('http://') && !lower.startsWith('https://')) return null;
    const host = lower.replace(/^https?:\/\//, '').split(/[/?#]/)[0] || '';
    if (!host || host.startsWith('.') || host.includes('..')) return null;
    return trimmed;
  }

  function extractFirstSafeUrl(text) {
    const tokens = String(text || '').split(/\s+/);
    for (const raw of tokens) {
      const cleaned = raw.replace(/^[(\[<"']+|[)\]>,;"'.]+$/g, '');
      const safe = sanitizeHttpUrl(cleaned);
      if (safe) return safe;
    }
    return null;
  }

  function chunkUtf8(str, maxBytes) {
    const encoder = typeof TextEncoder !== 'undefined' ? new TextEncoder() : null;
    const text = String(str || '');
    if (!encoder || encoder.encode(text).length <= maxBytes) return text ? [text] : [];
    const chunks = [];
    let cur = '';
    for (const ch of text) {
      const next = cur + ch;
      if (encoder.encode(next).length > maxBytes && cur.length > 0) {
        chunks.push(cur);
        cur = ch;
      } else {
        cur = next;
      }
    }
    if (cur) chunks.push(cur);
    return chunks;
  }

  async function postJson(fetchImpl, url, payload) {
    const res = await fetchImpl(url, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const data = await res.json().catch(() => ({}));
    return { ok: Boolean(res && res.ok), status: res ? res.status : 0, data };
  }

  function makeEl(doc, tag, attrs, text) {
    const el = doc.createElement(tag);
    if (attrs) {
      for (const [k, v] of Object.entries(attrs)) {
        if (v !== undefined && v !== null) el.setAttribute(k, String(v));
      }
    }
    if (text !== undefined && text !== null) el.textContent = String(text);
    return el;
  }

  function createKeyBatcher(onSend) {
    let buffer = '';
    let timer = null;
    let composing = false;

    function flush() {
      if (timer !== null) {
        clearTimeout(timer);
        timer = null;
      }
      if (!buffer) return;
      const toSend = buffer;
      buffer = '';
      for (const part of chunkUtf8(toSend, MAX_KEY_BATCH_BYTES)) {
        onSend(part);
      }
    }

    function push(text) {
      if (!text) return;
      buffer += text;
      if (composing) return;
      if (timer === null) {
        timer = setTimeout(flush, KEY_BATCH_MS);
      }
    }

    return {
      push,
      flush,
      setComposing(active) {
        composing = Boolean(active);
        if (!composing && buffer) {
          if (timer === null) timer = setTimeout(flush, 10);
        }
      },
      clear() {
        if (timer !== null) {
          clearTimeout(timer);
          timer = null;
        }
        buffer = '';
      },
    };
  }

  function mountTrackpadPanel(container, opts) {
    const cfg = opts || {};
    const doc = cfg.document || root.document;
    const fetchImpl = cfg.fetch || root.fetch;
    const nav = cfg.navigator || root.navigator;
    const win = cfg.window || root;
    const clientId = cfg.clientId || ('tp-' + Math.random().toString(36).slice(2, 10));

    let currentState = Object.assign({
      role: 'full',
      allow_phone_pointer: false,
      allow_remote_keyboard: false,
      blackout: false,
      screens: [],
      room_surfaces: [],
      cover_all: false,
      auto_locked: false,
    }, cfg.initialState || cfg.state || {});

    let seq = 0;
    let pendingDx = 0;
    let pendingDy = 0;
    let pendingScrollDx = 0;
    let pendingScrollDy = 0;
    let flushTimer = null;
    let lastFlushAt = 0;
    let pointers = new Map();
    let downAt = 0;
    let downStart = null;
    let movedDist = 0;
    let dragging = false;
    let holdTimer = null;
    let lastTwoFingerMid = null;
    let detectedCastUrl = null;
    let prevInputVal = '';

    const card = makeEl(doc, 'div', { id: 'trackpad-card', class: 'card' });

    // -- Screens Cover / Uncover Bar --
    const coverBar = makeEl(doc, 'div', { id: 'screens-cover-bar', class: 'chips' });
    const coverAllBtn = makeEl(doc, 'button', { id: 'screens-cover-all', class: 'chip' }, 'Cover every screen');
    const uncoverAllBtn = makeEl(doc, 'button', { id: 'screens-uncover-all', class: 'chip' }, 'Uncover');
    const coverStatus = makeEl(doc, 'div', { id: 'screens-cover-status', class: 'empty', role: 'status' }, '');
    const screenList = makeEl(doc, 'div', { id: 'screens-cover-list', class: 'chips' });
    coverBar.append(coverAllBtn, uncoverAllBtn);

    // -- OS Trackpad Section (Full role + opt-in) --
    const tpSection = makeEl(doc, 'div', { id: 'trackpad-pointer-section' });
    const tpHeading = makeEl(doc, 'h2', null, 'Pointer');
    const tpGateNote = makeEl(doc, 'div', { id: 'trackpad-gate-note', class: 'notice' }, '');
    const tpStatus = makeEl(doc, 'div', { id: 'trackpad-status', class: 'notice warn', role: 'status' }, '');
    tpStatus.hidden = true;
    const tpPad = makeEl(doc, 'div', {
      id: 'trackpad-surface',
      class: 'oled-pad',
      role: 'application',
      'aria-label': 'Computer trackpad',
      tabindex: '0',
    }, 'Slide to move, tap to click, two fingers to scroll, hold to drag');
    const tpActions = makeEl(doc, 'div', { class: 'chips' });
    const bringWallBtn = makeEl(doc, 'button', { id: 'trackpad-bring-to-wall', class: 'chip' }, 'Bring it to the wall');
    tpActions.append(bringWallBtn);
    tpSection.append(tpHeading, tpGateNote, tpStatus, tpPad, tpActions);

    // -- Collapsible Couch Keyboard & 1-Tap Clipboard Drawer --
    const kbToggle = makeEl(doc, 'button', {
      id: 'keyboard-drawer-toggle',
      class: 'chip',
      'aria-expanded': 'false',
    }, 'Keyboard');
    const kbDrawer = makeEl(doc, 'div', { id: 'keyboard-drawer' });
    kbDrawer.hidden = true;

    const targetRow = makeEl(doc, 'div', { class: 'row' });
    const targetLabel = makeEl(doc, 'label', { for: 'keyboard-target-select' }, 'Target');
    const targetSelect = makeEl(doc, 'select', { id: 'keyboard-target-select', 'aria-label': 'Typing target' });
    for (const opt of TARGET_OPTIONS) {
      targetSelect.appendChild(makeEl(doc, 'option', { value: opt.kind }, opt.label));
    }
    targetRow.append(targetLabel, targetSelect);

    const targetBanner = makeEl(doc, 'div', { id: 'keyboard-target-banner', class: 'notice', role: 'status' }, 'Typing into: Active window');

    const inputRow = makeEl(doc, 'div', { class: 'row' });
    const dictationInput = makeEl(doc, 'input', {
      id: 'keyboard-dictation-input',
      type: 'text',
      placeholder: 'Type or use mic dictation...',
      'aria-label': 'Couch keyboard and dictation input',
    });
    const sendTextBtn = makeEl(doc, 'button', { id: 'keyboard-send-btn', class: 'primary chip' }, 'Send');
    inputRow.append(dictationInput, sendTextBtn);

    const pillsRow = makeEl(doc, 'div', { id: 'keyboard-special-pills', class: 'chips', role: 'group', 'aria-label': 'Special keys' });
    const pillButtons = SPECIAL_KEYS.map(k => {
      const btn = makeEl(doc, 'button', {
        id: 'key-pill-' + k.slug,
        class: 'chip key-pill',
        'data-key': k.slug,
        'data-min-px': '44',
        'aria-label': k.aria,
      }, k.label);
      pillsRow.appendChild(btn);
      return { def: k, btn };
    });

    const clipRow = makeEl(doc, 'div', { class: 'chips' });
    const pasteSendBtn = makeEl(doc, 'button', { id: 'clipboard-paste-send', class: 'chip' }, 'Paste & Send Clipboard');
    const castUrlPill = makeEl(doc, 'button', { id: 'clipboard-cast-url-pill', class: 'chip lit' }, 'Cast this URL to a wall instead?');
    castUrlPill.hidden = true;
    clipRow.append(pasteSendBtn, castUrlPill);

    const clipFallbackBox = makeEl(doc, 'div', { id: 'clipboard-fallback-box' });
    clipFallbackBox.hidden = true;
    const clipFallbackNote = makeEl(
      doc,
      'div',
      { id: 'clipboard-fallback-note', class: 'notice' },
      'Automatic clipboard reading is blocked over plain LAN HTTP. Paste into the box below and tap Send pasted text.'
    );
    const clipFallbackInput = makeEl(doc, 'textarea', {
      id: 'clipboard-fallback-input',
      rows: '2',
      placeholder: 'Paste clipboard text here...',
      'aria-label': 'Manual clipboard paste fallback',
    });
    const clipFallbackSend = makeEl(doc, 'button', { id: 'clipboard-fallback-send', class: 'primary chip' }, 'Send pasted text');
    clipFallbackBox.append(clipFallbackNote, clipFallbackInput, clipFallbackSend);

    const kbStatus = makeEl(doc, 'div', { id: 'keyboard-status', class: 'empty', role: 'status' }, '');
    kbDrawer.append(targetRow, targetBanner, inputRow, pillsRow, clipRow, clipFallbackBox, kbStatus);
    card.append(coverBar, screenList, coverStatus, tpSection, kbToggle, kbDrawer);
    container.appendChild(card);

    function setTrackpadError(msg) {
      if (!msg) {
        tpStatus.hidden = true;
        tpStatus.textContent = '';
      } else {
        tpStatus.hidden = false;
        tpStatus.textContent = msg;
      }
    }

    async function flushTrackpad(extra) {
      if (flushTimer !== null) {
        clearTimeout(flushTimer);
        flushTimer = null;
      }
      const payload = Object.assign({
        client_id: clientId,
        seq: ++seq,
        dx: pendingDx,
        dy: pendingDy,
        scroll_dx: pendingScrollDx,
        scroll_dy: pendingScrollDy,
        tap_click: false,
        right_click: false,
        drag: null,
        bring_to_wall: false,
        timestamp_ms: Date.now(),
      }, extra || {});
      pendingDx = 0;
      pendingDy = 0;
      pendingScrollDx = 0;
      pendingScrollDy = 0;
      lastFlushAt = Date.now();
      const res = await postJson(fetchImpl, '/api/trackpad', payload);
      if (!res.ok) {
        setTrackpadError(res.data && res.data.error ? res.data.error : 'Pointer unavailable.');
      } else {
        setTrackpadError('');
      }
      return res;
    }

    function scheduleTrackpadFlush() {
      if (flushTimer !== null) return;
      const wait = Math.max(0, TRACKPAD_FLUSH_MS - (Date.now() - lastFlushAt));
      flushTimer = setTimeout(() => { flushTrackpad(); }, wait);
    }

    function clearHoldTimer() {
      if (holdTimer !== null) {
        clearTimeout(holdTimer);
        holdTimer = null;
      }
    }

    function endDragIfHeld() {
      clearHoldTimer();
      if (dragging) {
        dragging = false;
        flushTrackpad({ drag: false });
      }
    }

    function handlePointerDown(e) {
      const id = e.pointerId !== undefined ? e.pointerId : 1;
      const x = Number(e.clientX || 0);
      const y = Number(e.clientY || 0);
      pointers.set(id, { x, y });
      if (pointers.size === 1) {
        downAt = Date.now();
        downStart = { x, y };
        movedDist = 0;
        clearHoldTimer();
        holdTimer = setTimeout(() => {
          holdTimer = null;
          if (pointers.size === 1 && movedDist <= TAP_MOVE_MAX_PX && !dragging) {
            dragging = true;
            flushTrackpad({ drag: true });
          }
        }, DRAG_HOLD_MS);
      } else if (pointers.size === 2) {
        clearHoldTimer();
        const pts = Array.from(pointers.values());
        lastTwoFingerMid = { x: (pts[0].x + pts[1].x) / 2, y: (pts[0].y + pts[1].y) / 2 };
      }
    }

    function handlePointerMove(e) {
      const id = e.pointerId !== undefined ? e.pointerId : 1;
      const prev = pointers.get(id);
      if (!prev) return;
      const x = Number(e.clientX || 0);
      const y = Number(e.clientY || 0);
      const dx = x - prev.x;
      const dy = y - prev.y;
      pointers.set(id, { x, y });
      if (pointers.size >= 2) {
        const pts = Array.from(pointers.values());
        const mid = { x: (pts[0].x + pts[1].x) / 2, y: (pts[0].y + pts[1].y) / 2 };
        if (lastTwoFingerMid) {
          pendingScrollDx += Math.round((mid.x - lastTwoFingerMid.x) / 8);
          pendingScrollDy += Math.round((lastTwoFingerMid.y - mid.y) / 8);
          scheduleTrackpadFlush();
        }
        lastTwoFingerMid = mid;
        return;
      }
      movedDist += Math.hypot(dx, dy);
      if (movedDist > TAP_MOVE_MAX_PX) clearHoldTimer();
      pendingDx += dx;
      pendingDy += dy;
      scheduleTrackpadFlush();
    }

    function handlePointerUp(e) {
      const id = e.pointerId !== undefined ? e.pointerId : 1;
      const wasTwo = pointers.size === 2 && movedDist <= TAP_MOVE_MAX_PX;
      pointers.delete(id);
      clearHoldTimer();
      if (pointers.size < 2) lastTwoFingerMid = null;
      if (dragging && pointers.size === 0) {
        endDragIfHeld();
        return;
      }
      if (pointers.size === 0 && downStart) {
        const dt = Date.now() - downAt;
        if (wasTwo) {
          flushTrackpad({ right_click: true });
        } else if (movedDist <= TAP_MOVE_MAX_PX && dt <= TAP_MAX_MS) {
          flushTrackpad({ tap_click: true });
        } else if (pendingDx !== 0 || pendingDy !== 0) {
          flushTrackpad();
        }
        downStart = null;
      }
    }

    tpPad.addEventListener('pointerdown', handlePointerDown);
    tpPad.addEventListener('pointermove', handlePointerMove);
    tpPad.addEventListener('pointerup', handlePointerUp);
    tpPad.addEventListener('pointercancel', endDragIfHeld);
    if (win && typeof win.addEventListener === 'function') {
      win.addEventListener('blur', endDragIfHeld);
    }
    if (doc && typeof doc.addEventListener === 'function') {
      doc.addEventListener('visibilitychange', () => {
        if (doc.hidden) endDragIfHeld();
      });
    }

    bringWallBtn.addEventListener('click', () => {
      flushTrackpad({ bring_to_wall: true });
    });

    // -- Screens Cover / Uncover Handlers --
    async function sendCover(cover, screenId) {
      const res = await postJson(fetchImpl, '/api/screens/cover', {
        cover: Boolean(cover),
        screen_id: screenId || null,
      });
      coverStatus.textContent = res.ok
        ? (cover ? 'Screens covered.' : 'Screens uncovered.')
        : (res.data && res.data.error ? res.data.error : 'Cover action failed.');
      return res;
    }

    coverAllBtn.addEventListener('click', () => { sendCover(true, null); });
    uncoverAllBtn.addEventListener('click', () => { sendCover(false, null); });

    // -- Couch Keyboard & Clipboard Handlers --
    async function sendKeyboardPayload(payload, url) {
      const targetKind = targetSelect.value || 'active_window';
      const body = Object.assign({ target_kind: targetKind }, payload);
      const res = await postJson(fetchImpl, url || '/api/keyboard', body);
      if (res.ok) {
        const urlFound = res.data && res.data.detected_url ? res.data.detected_url : extractFirstSafeUrl(payload.text || '');
        updateCastUrlPill(urlFound);
        kbStatus.textContent = (res.data && res.data.banner) || targetBannerFor(targetKind);
      } else {
        kbStatus.textContent = (res.data && res.data.error) || 'Could not send input.';
      }
      return res;
    }

    function updateCastUrlPill(url) {
      detectedCastUrl = url || null;
      castUrlPill.hidden = !detectedCastUrl;
    }

    const batcher = createKeyBatcher(chunk => {
      sendKeyboardPayload({ text: chunk }, '/api/keyboard');
    });

    kbToggle.addEventListener('click', () => {
      const open = kbDrawer.hidden;
      kbDrawer.hidden = !open;
      kbToggle.setAttribute('aria-expanded', open ? 'true' : 'false');
    });

    targetSelect.addEventListener('change', () => {
      targetBanner.textContent = targetBannerFor(targetSelect.value);
    });

    dictationInput.addEventListener('compositionstart', () => batcher.setComposing(true));
    dictationInput.addEventListener('compositionend', () => {
      batcher.setComposing(false);
      const cur = dictationInput.value || '';
      if (targetSelect.value !== 'active_window') {
        prevInputVal = cur;
        return;
      }
      const delta = cur.startsWith(prevInputVal) ? cur.slice(prevInputVal.length) : cur;
      prevInputVal = cur;
      if (delta) batcher.push(delta);
    });
    dictationInput.addEventListener('input', () => {
      const cur = dictationInput.value || '';
      if (targetSelect.value === 'active_window' || targetSelect.value === 'message_board') {
        if (cur.length >= prevInputVal.length && cur.startsWith(prevInputVal)) {
          const delta = cur.slice(prevInputVal.length);
          prevInputVal = cur;
          if (delta) batcher.push(delta);
          return;
        }
        if (targetSelect.value === 'active_window' && prevInputVal.startsWith(cur) && prevInputVal.length - cur.length === 1) {
          prevInputVal = cur;
          batcher.flush();
          sendKeyboardPayload({ special_key: 'backspace' }, '/api/keyboard');
          return;
        }
      }
      prevInputVal = cur;
    });

    sendTextBtn.addEventListener('click', () => {
      batcher.flush();
      const val = dictationInput.value || '';
      if (val && (targetSelect.value !== 'active_window' || val !== prevInputVal)) {
        sendKeyboardPayload({ text: val }, '/api/keyboard');
      }
      dictationInput.value = '';
      prevInputVal = '';
    });

    for (const { def, btn } of pillButtons) {
      btn.addEventListener('click', () => {
        batcher.flush();
        sendKeyboardPayload({ special_key: def.slug }, '/api/keyboard');
      });
    }

    async function submitClipboardText(text) {
      const trimmed = String(text || '');
      if (!trimmed) {
        kbStatus.textContent = 'Clipboard is empty.';
        return { ok: false };
      }
      const urlFound = extractFirstSafeUrl(trimmed);
      updateCastUrlPill(urlFound);
      return sendKeyboardPayload({ text: trimmed }, '/api/clipboard');
    }

    pasteSendBtn.addEventListener('click', async () => {
      if (!nav || !nav.clipboard || typeof nav.clipboard.readText !== 'function') {
        clipFallbackBox.hidden = false;
        kbStatus.textContent = 'Use the paste box below to send clipboard text.';
        return;
      }
      try {
        const text = await nav.clipboard.readText();
        clipFallbackBox.hidden = true;
        await submitClipboardText(text);
      } catch (_err) {
        clipFallbackBox.hidden = false;
        kbStatus.textContent = 'Clipboard read blocked over HTTP. Paste below instead.';
      }
    });

    clipFallbackSend.addEventListener('click', async () => {
      await submitClipboardText(clipFallbackInput.value || '');
    });

    castUrlPill.addEventListener('click', async () => {
      if (!detectedCastUrl) return;
      const surfaces = Array.isArray(currentState.room_surfaces) ? currentState.room_surfaces : [];
      const targetSurface = currentState.cast_surface || (surfaces[0] && surfaces[0].id) || 'wall';
      const res = await postJson(fetchImpl, '/api/cast', {
        kind: 'web',
        surface: targetSurface,
        payload: detectedCastUrl,
      });
      kbStatus.textContent = res.ok
        ? ('Cast URL to wall: ' + detectedCastUrl)
        : ((res.data && res.data.error) || 'Could not cast URL.');
    });

    function applyState(nextState) {
      currentState = Object.assign({}, currentState, nextState || {});
      const role = currentState.role || 'guest';
      const isFull = role === 'full';
      const isRoomOrFull = isFull || role === 'room';
      coverAllBtn.hidden = !isFull;
      uncoverAllBtn.hidden = !isFull;
      uncoverAllBtn.disabled = !isFull || Boolean(currentState.auto_locked);

      tpSection.hidden = !isFull;
      if (isFull) {
        tpGateNote.hidden = Boolean(currentState.allow_phone_pointer);
        tpGateNote.textContent = currentState.allow_phone_pointer
          ? ''
          : 'Turn on "Let phones move the pointer" on the computer to move the mouse from here.';
        tpPad.hidden = !currentState.allow_phone_pointer;
        bringWallBtn.hidden = !currentState.allow_phone_pointer;
      }

      kbToggle.hidden = !isRoomOrFull;
      if (!isRoomOrFull) kbDrawer.hidden = true;

      const screens = Array.isArray(currentState.screens) ? currentState.screens : [];
      redraw(screenList, JSON.stringify([isFull, screens]), () => screens.map(scr => {
        const wrap = makeEl(doc, 'span', { class: 'chip' });
        const label = scr.name + (scr.covered ? ' (covered)' : ' (uncovered)');
        wrap.appendChild(makeEl(doc, 'span', null, label));
        const btnLabel = scr.covered ? 'Uncover' : 'Cover';
        const btn = makeEl(doc, 'button', { class: 'chip' }, btnLabel);
        btn.disabled = scr.covered && !isFull;
        btn.addEventListener('click', () => { sendCover(!scr.covered, scr.id); });
        wrap.appendChild(btn);
        return wrap;
      }));
    }

    applyState(currentState);

    return {
      applyState,
      flushTrackpad,
      flushKeyboard: () => batcher.flush(),
      getState: () => currentState,
    };
  }

  const api = {
    TRACKPAD_FLUSH_MS,
    KEY_BATCH_MS,
    MAX_KEY_BATCH_BYTES,
    SPECIAL_KEYS,
    TARGET_OPTIONS,
    targetBannerFor,
    sanitizeHttpUrl,
    extractFirstSafeUrl,
    chunkUtf8,
    createKeyBatcher,
    mountTrackpadPanel,
  };

  root.LumapTrackpad = api;
  if (root.window && root.window !== root) {
    root.window.LumapTrackpad = api;
  }
  if (typeof module !== 'undefined' && module.exports) {
    module.exports = api;
  }
})(typeof globalThis !== 'undefined' ? globalThis : this);
