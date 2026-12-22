// lumap Phone Remote: Ultra-dim pure #000000 OLED Bedside Nightstand Dock.
// Zero blue light (#8b261d crimson / #a35424 amber glyphs), 4 edge-to-edge thumb quadrants,
// dimmer slider, large dim clock, Sunrise Wake control wired to last_light, and Blackout
// accidental-tap guard (hold or double-tap). Standalone UMD module without HTML string sinks.
(function (root) {
  'use strict';

  const OLED_BG = '#000000';
  const GLYPH_CRIMSON = '#8b261d';
  const GLYPH_AMBER = '#a35424';
  const BORDER_DIM = '#260b08';
  const ACTIVE_SURFACE = '#140504';
  const HOLD_BLACKOUT_MS = 450;
  const DOUBLE_TAP_WINDOW_MS = 1800;

  function clamp(v, lo, hi) {
    const n = Number(v);
    if (!Number.isFinite(n)) return lo;
    return Math.min(hi, Math.max(lo, n));
  }

  function formatClock(ms) {
    const d = new Date(Number.isFinite(ms) ? ms : Date.now());
    const hh = String(d.getHours()).padStart(2, '0');
    const mm = String(d.getMinutes()).padStart(2, '0');
    return `${hh}:${mm}`;
  }

  function formatWakeTime(hour, minute) {
    const h = String(clamp(Math.floor(hour), 0, 23)).padStart(2, '0');
    const m = String(clamp(Math.floor(minute), 0, 59)).padStart(2, '0');
    return `${h}:${m}`;
  }

  function wakeHourMinuteFromSlider(minutesFromMidnight) {
    const mins = Math.round(clamp(minutesFromMidnight, 0, 1435) / 15) * 15;
    return { hour: Math.floor(mins / 60) % 24, minute: mins % 60 };
  }

  // Normalizes both server DockState (fractional sunrise_wake_hour + sunrise_wake_time)
  // and unit-test integers ({ sunrise_wake_hour, sunrise_wake_minute }) without NaN.
  function normalizeDockState(raw) {
    const next = { ...(raw || {}) };
    const hourNum = Number(next.sunrise_wake_hour);
    const hasFractionalHour =
      Number.isFinite(hourNum) && Math.abs(hourNum - Math.trunc(hourNum)) > 1e-6;
    const hm = String(next.sunrise_wake_time || '').match(/^(\d{1,2}):(\d{2})$/);
    if (next.sunrise_wake_minute !== undefined && Number.isFinite(Number(next.sunrise_wake_minute)) && !hasFractionalHour && !hm) {
      next.sunrise_wake_hour = clamp(Math.floor(Number(next.sunrise_wake_hour ?? 7)), 0, 23);
      next.sunrise_wake_minute = clamp(Math.floor(Number(next.sunrise_wake_minute)), 0, 59);
    } else if (hm) {
      next.sunrise_wake_hour = clamp(Number(hm[1]), 0, 23);
      next.sunrise_wake_minute = clamp(Number(hm[2]), 0, 59);
    } else if (Number.isFinite(hourNum)) {
      const totalMins = Math.round(clamp(hourNum, 0, 23.99) * 60);
      next.sunrise_wake_hour = Math.floor(totalMins / 60) % 24;
      next.sunrise_wake_minute = totalMins % 60;
    } else {
      next.sunrise_wake_hour = 7;
      next.sunrise_wake_minute = 0;
    }
    if (!Number.isFinite(Number(next.oled_dimmer))) next.oled_dimmer = 0.35;
    if (!Number.isFinite(Number(next.path_light_remaining_secs))) next.path_light_remaining_secs = 0;
    return next;
  }

  function triggerHaptic(nav, pattern) {
    if (nav && typeof nav.vibrate === 'function') {
      try {
        nav.vibrate(pattern);
        return true;
      } catch (_err) {
        return false;
      }
    }
    return false;
  }

  // Accidental-tap guard for Blackout: requires hold >= 450ms or double-tap when enabled.
  function createBlackoutGuard(opts = {}) {
    const holdMs = Number(opts.holdMs || HOLD_BLACKOUT_MS);
    const doubleTapMs = Number(opts.doubleTapMs || DOUBLE_TAP_WINDOW_MS);
    const nowFn = typeof opts.now === 'function' ? opts.now : () => Date.now();
    const setTimer = typeof opts.setTimeout === 'function' ? opts.setTimeout : setTimeout;
    const clearTimer = typeof opts.clearTimeout === 'function' ? opts.clearTimeout : clearTimeout;

    let enabled = opts.enabled !== false;
    let armedUntil = 0;
    let armTimer = null;
    let holdTimer = null;
    let heldFired = false;

    function clearArm() {
      armedUntil = 0;
      if (armTimer !== null) {
        clearTimer(armTimer);
        armTimer = null;
      }
      if (typeof opts.onDisarm === 'function') opts.onDisarm();
    }

    function clearHold() {
      if (holdTimer !== null) {
        clearTimer(holdTimer);
        holdTimer = null;
      }
    }

    function fire() {
      clearHold();
      clearArm();
      if (typeof opts.onTrigger === 'function') opts.onTrigger();
    }

    return {
      isEnabled: () => enabled,
      isArmed: () => enabled && nowFn() < armedUntil,
      setEnabled(next) {
        enabled = Boolean(next);
        if (!enabled) clearArm();
      },
      pointerDown() {
        heldFired = false;
        if (!enabled) return;
        clearHold();
        holdTimer = setTimer(() => {
          holdTimer = null;
          heldFired = true;
          fire();
        }, holdMs);
      },
      pointerUp() {
        clearHold();
      },
      tap() {
        if (heldFired) {
          heldFired = false;
          return { fired: true, armed: false, via: 'hold' };
        }
        if (!enabled) {
          fire();
          return { fired: true, armed: false, via: 'direct' };
        }
        const t = nowFn();
        if (t < armedUntil) {
          fire();
          return { fired: true, armed: false, via: 'double_tap' };
        }
        armedUntil = t + doubleTapMs;
        if (armTimer !== null) clearTimer(armTimer);
        armTimer = setTimer(() => {
          armTimer = null;
          armedUntil = 0;
          if (typeof opts.onDisarm === 'function') opts.onDisarm();
        }, doubleTapMs);
        if (typeof opts.onArm === 'function') opts.onArm();
        return { fired: false, armed: true, via: 'armed' };
      },
      destroy() {
        clearHold();
        clearArm();
      },
    };
  }

  function applyOledStyle(el, styles) {
    Object.assign(el.style, styles);
  }

  function styleQuadrantButton(btn, active) {
    applyOledStyle(btn, {
      backgroundColor: active ? ACTIVE_SURFACE : OLED_BG,
      color: active ? GLYPH_AMBER : GLYPH_CRIMSON,
      border: `1px solid ${active ? GLYPH_AMBER : BORDER_DIM}`,
      borderRadius: '14px',
      minWidth: '44px',
      minHeight: '112px',
      width: '100%',
      padding: '16px 12px',
      display: 'flex',
      flexDirection: 'column',
      alignItems: 'center',
      justifyContent: 'center',
      gap: '6px',
      fontSize: '18px',
      fontWeight: '700',
      letterSpacing: '0.02em',
      touchAction: 'manipulation',
      cursor: 'pointer',
    });
  }

  function makeQuadrant(doc, opts) {
    const btn = doc.createElement('button');
    btn.id = opts.id;
    btn.type = 'button';
    btn.className = 'dock-quad';
    btn.setAttribute('aria-label', opts.ariaLabel);
    btn.setAttribute('aria-pressed', 'false');
    btn.dataset.dockAction = opts.action;

    const title = doc.createElement('span');
    title.className = 'dock-quad-title';
    title.textContent = opts.label;

    const sub = doc.createElement('span');
    sub.className = 'dock-quad-sub';
    sub.textContent = opts.sublabel || '';
    applyOledStyle(sub, {
      fontSize: '12px',
      fontWeight: '500',
      color: GLYPH_AMBER,
    });

    btn.append(title, sub);
    styleQuadrantButton(btn, false);
    return { btn, title, sub };
  }

  function renderNightstandDock(doc, host, options = {}) {
    const nav = options.navigator || (typeof navigator !== 'undefined' ? navigator : null);
    const nowFn = typeof options.now === 'function' ? options.now : () => Date.now();
    const postFn = typeof options.post === 'function'
      ? options.post
      : (url, body) => fetch(url, {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(body),
        });

    let dockState = normalizeDockState({
      oled_dimmer: 0.35,
      accidental_tap_guard: true,
      wind_down: false,
      muted: false,
      path_light_active: false,
      path_light_remaining_secs: 0,
      blackout: false,
      sunrise_wake_enabled: false,
      ...(options.initialState || {}),
    });

    const shell = doc.createElement('section');
    shell.id = 'nightstand-dock';
    shell.className = 'nightstand-dock';
    shell.setAttribute('aria-label', 'Nightstand Dock');
    shell.dataset.oledBg = OLED_BG;
    shell.dataset.crimson = GLYPH_CRIMSON;
    shell.dataset.amber = GLYPH_AMBER;
    applyOledStyle(shell, {
      backgroundColor: OLED_BG,
      color: GLYPH_CRIMSON,
      minHeight: '100vh',
      width: '100%',
      padding: '12px',
      display: 'flex',
      flexDirection: 'column',
      justifyContent: 'space-between',
      gap: '12px',
      opacity: String(clamp(dockState.oled_dimmer, 0.10, 1.0)),
    });

    // Header: subtle dim large clock + mode hint
    const header = doc.createElement('header');
    applyOledStyle(header, {
      display: 'flex',
      justifyContent: 'space-between',
      alignItems: 'baseline',
      padding: '4px 4px 0',
    });

    const clockEl = doc.createElement('div');
    clockEl.id = 'dock-clock';
    clockEl.className = 'dock-clock';
    clockEl.setAttribute('aria-label', 'Current time');
    clockEl.textContent = formatClock(nowFn());
    applyOledStyle(clockEl, {
      fontSize: '44px',
      fontWeight: '700',
      fontVariantNumeric: 'tabular-nums',
      color: GLYPH_AMBER,
      lineHeight: '1',
    });

    const statusEl = doc.createElement('div');
    statusEl.id = 'dock-status';
    statusEl.setAttribute('role', 'status');
    statusEl.textContent = 'OLED Zero-Blue Dock';
    applyOledStyle(statusEl, {
      fontSize: '12px',
      color: GLYPH_CRIMSON,
    });
    header.append(clockEl, statusEl);

    // 4 giant edge-to-edge thumb quadrants
    const grid = doc.createElement('div');
    grid.id = 'dock-quad-grid';
    grid.className = 'dock-quad-grid';
    applyOledStyle(grid, {
      display: 'grid',
      gridTemplateColumns: '1fr 1fr',
      gap: '10px',
      flex: '1',
      alignItems: 'stretch',
    });

    const qWind = makeQuadrant(doc, {
      id: 'dock-btn-wind-down',
      action: 'wind_down',
      label: 'Wind-Down',
      sublabel: 'Warm room',
      ariaLabel: 'Wind-Down',
    });
    const qMute = makeQuadrant(doc, {
      id: 'dock-btn-mute-room',
      action: 'mute_room',
      label: 'Mute Room',
      sublabel: 'Audio & voice',
      ariaLabel: 'Mute Room',
    });
    const qPath = makeQuadrant(doc, {
      id: 'dock-btn-path-light',
      action: 'path_light',
      label: 'Path Light (60 s)',
      sublabel: 'Floor amber glow',
      ariaLabel: 'Path Light (60 s)',
    });
    const qBlackout = makeQuadrant(doc, {
      id: 'dock-btn-blackout',
      action: 'blackout',
      label: 'Blackout',
      sublabel: 'Hold or double-tap',
      ariaLabel: 'Blackout',
    });
    grid.append(qWind.btn, qMute.btn, qPath.btn, qBlackout.btn);

    // Bottom bedside sliders: OLED dimmer + Sunrise Wake (wired to last_light) + Tap Guard toggle
    const footer = doc.createElement('div');
    footer.className = 'dock-controls';
    applyOledStyle(footer, {
      display: 'flex',
      flexDirection: 'column',
      gap: '10px',
      borderTop: `1px solid ${BORDER_DIM}`,
      paddingTop: '10px',
    });

    const dimRow = doc.createElement('div');
    applyOledStyle(dimRow, { display: 'flex', alignItems: 'center', gap: '10px' });
    const dimLabel = doc.createElement('label');
    dimLabel.setAttribute('for', 'dock-dimmer');
    dimLabel.textContent = 'Dock dimmer';
    applyOledStyle(dimLabel, { color: GLYPH_CRIMSON, fontSize: '13px', minWidth: '98px' });
    const dimSlider = doc.createElement('input');
    dimSlider.id = 'dock-dimmer';
    dimSlider.setAttribute('type', 'range');
    dimSlider.setAttribute('min', '0.10');
    dimSlider.setAttribute('max', '1.0');
    dimSlider.setAttribute('step', '0.05');
    dimSlider.value = String(dockState.oled_dimmer);
    dimSlider.setAttribute('aria-label', 'Dock dimmer brightness');
    applyOledStyle(dimSlider, { flex: '1', minHeight: '44px', accentColor: GLYPH_AMBER });
    const dimPct = doc.createElement('span');
    dimPct.id = 'dock-dimmer-pct';
    dimPct.textContent = `${Math.round(dockState.oled_dimmer * 100)}%`;
    applyOledStyle(dimPct, { color: GLYPH_AMBER, fontSize: '12px', minWidth: '38px', textAlign: 'right' });
    dimRow.append(dimLabel, dimSlider, dimPct);

    const wakeRow = doc.createElement('div');
    applyOledStyle(wakeRow, { display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' });
    const wakeToggle = doc.createElement('button');
    wakeToggle.id = 'dock-wake-toggle';
    wakeToggle.type = 'button';
    wakeToggle.textContent = 'Sunrise Wake';
    wakeToggle.setAttribute('aria-label', 'Toggle Sunrise Wake');
    wakeToggle.setAttribute('aria-pressed', String(dockState.sunrise_wake_enabled));
    applyOledStyle(wakeToggle, {
      minHeight: '44px',
      minWidth: '44px',
      backgroundColor: OLED_BG,
      color: GLYPH_CRIMSON,
      border: `1px solid ${BORDER_DIM}`,
      borderRadius: '8px',
      padding: '8px 10px',
    });
    const wakeSlider = doc.createElement('input');
    wakeSlider.id = 'dock-wake-slider';
    wakeSlider.setAttribute('type', 'range');
    wakeSlider.setAttribute('min', '300');
    wakeSlider.setAttribute('max', '600');
    wakeSlider.setAttribute('step', '15');
    wakeSlider.value = String(dockState.sunrise_wake_hour * 60 + dockState.sunrise_wake_minute);
    wakeSlider.setAttribute('aria-label', 'Sunrise Wake time');
    applyOledStyle(wakeSlider, { flex: '1', minHeight: '44px', accentColor: GLYPH_AMBER });
    const wakeTime = doc.createElement('span');
    wakeTime.id = 'dock-wake-time';
    wakeTime.textContent = formatWakeTime(dockState.sunrise_wake_hour, dockState.sunrise_wake_minute);
    applyOledStyle(wakeTime, { color: GLYPH_AMBER, fontSize: '13px', minWidth: '46px', textAlign: 'right' });
    wakeRow.append(wakeToggle, wakeSlider, wakeTime);

    const guardRow = doc.createElement('div');
    applyOledStyle(guardRow, { display: 'flex', justifyContent: 'space-between', alignItems: 'center' });
    const guardBtn = doc.createElement('button');
    guardBtn.id = 'dock-guard-toggle';
    guardBtn.type = 'button';
    guardBtn.setAttribute('aria-label', 'Toggle Blackout accidental-tap guard');
    guardBtn.setAttribute('aria-pressed', String(dockState.accidental_tap_guard));
    guardBtn.textContent = dockState.accidental_tap_guard
      ? 'Blackout guard: Hold or double-tap'
      : 'Blackout guard: Instant 1-tap';
    applyOledStyle(guardBtn, {
      minHeight: '44px',
      minWidth: '44px',
      width: '100%',
      backgroundColor: OLED_BG,
      color: GLYPH_CRIMSON,
      border: `1px solid ${BORDER_DIM}`,
      borderRadius: '8px',
      padding: '8px 10px',
      fontSize: '12px',
    });
    guardRow.append(guardBtn);

    footer.append(dimRow, wakeRow, guardRow);
    shell.append(header, grid, footer);
    host.replaceChildren(shell);

    const blackoutGuard = createBlackoutGuard({
      enabled: dockState.accidental_tap_guard,
      now: nowFn,
      setTimeout: options.setTimeout,
      clearTimeout: options.clearTimeout,
      onArm() {
        triggerHaptic(nav, [14]);
        qBlackout.sub.textContent = 'Tap again or hold';
        statusEl.textContent = 'Tap Blackout again to confirm';
      },
      onDisarm() {
        qBlackout.sub.textContent = blackoutGuard.isEnabled() ? 'Hold or double-tap' : 'Instant 1-tap';
      },
      onTrigger() {
        triggerHaptic(nav, [32, 36, 32]);
        dockState.blackout = !dockState.blackout;
        syncUI();
        postFn('/api/dock/blackout', { enabled: dockState.blackout });
      },
    });

    function syncUI() {
      clockEl.textContent = formatClock(nowFn());
      shell.style.opacity = String(clamp(dockState.oled_dimmer, 0.10, 1.0));
      dimSlider.value = String(dockState.oled_dimmer);
      dimPct.textContent = `${Math.round(dockState.oled_dimmer * 100)}%`;

      qWind.btn.setAttribute('aria-pressed', String(Boolean(dockState.wind_down)));
      styleQuadrantButton(qWind.btn, Boolean(dockState.wind_down));
      const windOn = dockState.wind_down_waiting ? 'On, waiting for the show to end' : 'Active';
      qWind.sub.textContent = dockState.wind_down ? windOn : 'Warm room';

      qMute.btn.setAttribute('aria-pressed', String(Boolean(dockState.muted)));
      styleQuadrantButton(qMute.btn, Boolean(dockState.muted));
      qMute.sub.textContent = dockState.muted ? 'Room muted' : 'Audio & voice';

      qPath.btn.setAttribute('aria-pressed', String(Boolean(dockState.path_light_active)));
      styleQuadrantButton(qPath.btn, Boolean(dockState.path_light_active));
      const rem = Math.ceil(Number(dockState.path_light_remaining_secs || 0));
      const glow = dockState.path_light_active && rem > 0 ? `${rem} s left` : 'Floor amber glow';
      qPath.sub.textContent = dockState.live_show ? 'Not during a show' : glow;

      qBlackout.btn.setAttribute('aria-pressed', String(Boolean(dockState.blackout)));
      styleQuadrantButton(qBlackout.btn, Boolean(dockState.blackout));
      if (!blackoutGuard.isArmed()) {
        qBlackout.sub.textContent = dockState.accidental_tap_guard ? 'Hold or double-tap' : 'Instant 1-tap';
      }

      wakeToggle.setAttribute('aria-pressed', String(Boolean(dockState.sunrise_wake_enabled)));
      wakeToggle.style.borderColor = dockState.sunrise_wake_enabled ? GLYPH_AMBER : BORDER_DIM;
      wakeToggle.style.color = dockState.sunrise_wake_enabled ? GLYPH_AMBER : GLYPH_CRIMSON;
      wakeTime.textContent = formatWakeTime(dockState.sunrise_wake_hour, dockState.sunrise_wake_minute);
      wakeSlider.value = String(dockState.sunrise_wake_hour * 60 + dockState.sunrise_wake_minute);

      guardBtn.setAttribute('aria-pressed', String(Boolean(dockState.accidental_tap_guard)));
      guardBtn.textContent = dockState.accidental_tap_guard
        ? 'Blackout guard: Hold or double-tap'
        : 'Blackout guard: Instant 1-tap';
    }

    qWind.btn.addEventListener('click', () => {
      triggerHaptic(nav, 24);
      dockState.wind_down = !dockState.wind_down;
      syncUI();
      postFn('/api/dock/wind_down', { enabled: dockState.wind_down });
    });

    qMute.btn.addEventListener('click', () => {
      triggerHaptic(nav, 24);
      dockState.muted = !dockState.muted;
      syncUI();
      postFn('/api/dock/mute_room', { enabled: dockState.muted });
    });

    qPath.btn.addEventListener('click', () => {
      // The button says why; a glow nobody would see is not started.
      if (dockState.live_show) return;
      triggerHaptic(nav, [22, 24, 22]);
      dockState.path_light_active = true;
      dockState.path_light_remaining_secs = 60;
      syncUI();
      postFn('/api/dock/path_light', { duration_secs: 60 });
    });

    qBlackout.btn.addEventListener('pointerdown', () => blackoutGuard.pointerDown());
    qBlackout.btn.addEventListener('pointerup', () => blackoutGuard.pointerUp());
    qBlackout.btn.addEventListener('pointercancel', () => blackoutGuard.pointerUp());
    qBlackout.btn.addEventListener('click', () => blackoutGuard.tap());

    const lastPostAt = { dim: 0, wake: 0 };
    const postTimers = { dim: null, wake: null };
    const pendingPosts = { dim: null, wake: null };
    const setIntFn = typeof options.setInterval === 'function' ? options.setInterval : setInterval;
    const clearIntFn = typeof options.clearInterval === 'function' ? options.clearInterval : clearInterval;
    const setTimeoutFn = typeof options.setTimeout === 'function' ? options.setTimeout : setTimeout;
    const clearTimeoutFn = typeof options.clearTimeout === 'function' ? options.clearTimeout : clearTimeout;

    function flushPost(kind) {
      if (postTimers[kind] !== null) {
        clearTimeoutFn(postTimers[kind]);
        postTimers[kind] = null;
      }
      const next = pendingPosts[kind];
      pendingPosts[kind] = null;
      if (next) {
        lastPostAt[kind] = nowFn();
        postFn(next.url, next.body);
      }
    }

    function queuePost(kind, url, body) {
      const elapsed = nowFn() - lastPostAt[kind];
      if (elapsed >= 80 && postTimers[kind] === null) {
        lastPostAt[kind] = nowFn();
        postFn(url, body);
        return;
      }
      pendingPosts[kind] = { url, body };
      if (postTimers[kind] === null) {
        postTimers[kind] = setTimeoutFn(() => {
          postTimers[kind] = null;
          flushPost(kind);
        }, Math.max(0, 80 - elapsed));
      }
    }

    dimSlider.addEventListener('input', () => {
      dockState.oled_dimmer = clamp(dimSlider.value, 0.10, 1.0);
      syncUI();
      queuePost('dim', '/api/dock/dimmer', { oled_dimmer: dockState.oled_dimmer });
    });
    dimSlider.addEventListener('change', () => flushPost('dim'));

    wakeToggle.addEventListener('click', () => {
      triggerHaptic(nav, 18);
      dockState.sunrise_wake_enabled = !dockState.sunrise_wake_enabled;
      syncUI();
      postFn('/api/dock/sunrise', {
        enabled: dockState.sunrise_wake_enabled,
        hour: dockState.sunrise_wake_hour,
        minute: dockState.sunrise_wake_minute,
      });
    });

    wakeSlider.addEventListener('input', () => {
      const hm = wakeHourMinuteFromSlider(wakeSlider.value);
      dockState.sunrise_wake_hour = hm.hour;
      dockState.sunrise_wake_minute = hm.minute;
      dockState.sunrise_wake_enabled = true;
      syncUI();
      queuePost('wake', '/api/dock/sunrise', {
        enabled: dockState.sunrise_wake_enabled,
        hour: dockState.sunrise_wake_hour,
        minute: dockState.sunrise_wake_minute,
      });
    });
    wakeSlider.addEventListener('change', () => flushPost('wake'));

    guardBtn.addEventListener('click', () => {
      triggerHaptic(nav, 16);
      dockState.accidental_tap_guard = !dockState.accidental_tap_guard;
      blackoutGuard.setEnabled(dockState.accidental_tap_guard);
      syncUI();
      postFn('/api/dock/tap_guard', { enabled: dockState.accidental_tap_guard });
    });

    const tickTimer = setIntFn(() => {
      if (dockState.path_light_active && dockState.path_light_remaining_secs > 0) {
        dockState.path_light_remaining_secs = Math.max(0, dockState.path_light_remaining_secs - 1);
        if (dockState.path_light_remaining_secs <= 0) dockState.path_light_active = false;
      }
      syncUI();
    }, 1000);
    if (tickTimer && typeof tickTimer.unref === 'function') tickTimer.unref();

    syncUI();

    return {
      update(next) {
        if (next && typeof next === 'object') {
          const merged = { ...dockState, ...next };
          if (next.sunrise_wake_hour !== undefined && next.sunrise_wake_minute === undefined && next.sunrise_wake_time === undefined) {
            delete merged.sunrise_wake_minute;
            delete merged.sunrise_wake_time;
          }
          dockState = normalizeDockState(merged);
          blackoutGuard.setEnabled(dockState.accidental_tap_guard);
          syncUI();
        }
      },
      state: () => ({ ...dockState }),
      destroy: () => {
        blackoutGuard.destroy();
        clearIntFn(tickTimer);
        if (postTimers.dim !== null) clearTimeoutFn(postTimers.dim);
        if (postTimers.wake !== null) clearTimeoutFn(postTimers.wake);
      },
    };
  }

  // Auto-mount when loaded on /dock in a browser, syncing GET /api/dock cleanly.
  if (typeof document !== 'undefined' && document.getElementById('nightstand-dock-root')) {
    const dockHandle = renderNightstandDock(document, document.getElementById('nightstand-dock-root'));
    if (typeof fetch === 'function') {
      const pullDock = () => {
        if (document.hidden) return;
        fetch('/api/dock', { cache: 'no-store' })
          .then(r => (r.ok ? r.json() : null))
          .then(d => { if (d && dockHandle) dockHandle.update(d); })
          .catch(() => {});
      };
      pullDock();
      const pollTimer = setInterval(pullDock, 2000);
      if (pollTimer && typeof pollTimer.unref === 'function') pollTimer.unref();
    }
  }

  const api = {
    OLED_BG,
    GLYPH_CRIMSON,
    GLYPH_AMBER,
    BORDER_DIM,
    HOLD_BLACKOUT_MS,
    DOUBLE_TAP_WINDOW_MS,
    formatClock,
    formatWakeTime,
    wakeHourMinuteFromSlider,
    createBlackoutGuard,
    renderNightstandDock,
  };

  if (typeof module !== 'undefined' && module.exports) {
    module.exports = api;
  }
  root.LumapDock = api;
})(typeof globalThis !== 'undefined' ? globalThis : this);
