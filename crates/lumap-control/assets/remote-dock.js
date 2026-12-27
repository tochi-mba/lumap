// lumap phone remote: the bedside screen. Black, with amber words and almost no blue light: a
// clock, four large buttons, and the sliders for this screen and the Sunrise Wake. It dims itself
// when nobody touches it, never below what can be read, and the touch that wakes it presses
// nothing but Blackout. Blackout asks for a hold or two taps. No HTML string sinks.
(function (root) {
  'use strict';

  const OLED_BG = '#000000';
  const GLYPH_AMBER = '#ff9040';
  const BORDER_DIM = '#7a3018';
  const ACTIVE_SURFACE = '#2a1006';
  const REST_AFTER_MS = 20000; // untouched this long, the page dims itself
  const POST_LIMIT_MS = 5000;
  const SAID_MS = 6000;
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

  function el(doc, tag, id, className, text) {
    const node = doc.createElement(tag);
    if (id) node.id = id;
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  function button(doc, id, className, text, ariaLabel) {
    const btn = el(doc, 'button', id, className, text);
    btn.type = 'button';
    if (ariaLabel) btn.setAttribute('aria-label', ariaLabel);
    Object.assign(btn.style, { minWidth: '44px', minHeight: '44px', backgroundColor: OLED_BG, color: GLYPH_AMBER });
    return btn;
  }

  function makeQuadrant(doc, id, label) {
    const btn = button(doc, id, 'dock-quad', undefined, label);
    btn.setAttribute('aria-pressed', 'false');
    btn.style.minHeight = '88px';
    const sub = el(doc, 'span', `${id}-says`, 'dock-quad-sub', '');
    btn.setAttribute('aria-describedby', sub.id);
    btn.append(el(doc, 'span', null, 'dock-quad-title', label), sub);
    return { btn, sub };
  }

  function makeSlider(doc, id, min, max, step, ariaLabel) {
    const slider = el(doc, 'input', id, 'dock-slider');
    Object.entries({ type: 'range', min, max, step, 'aria-label': ariaLabel }).forEach(([k, v]) => slider.setAttribute(k, v));
    slider.style.minHeight = '44px';
    return slider;
  }

  function buildDock(doc) {
    const shell = el(doc, 'section', 'nightstand-dock', 'nightstand-dock');
    shell.setAttribute('aria-label', 'Bedside screen');
    Object.assign(shell.style, { backgroundColor: OLED_BG, color: GLYPH_AMBER });

    const header = el(doc, 'header', null, 'dock-head');
    const clock = el(doc, 'div', 'dock-clock', 'dock-clock');
    clock.setAttribute('role', 'timer');
    clock.setAttribute('aria-label', 'Current time');
    const back = el(doc, 'a', 'dock-back', 'dock-back', 'Back to the remote');
    back.setAttribute('href', '/');
    Object.assign(back.style, { color: GLYPH_AMBER, minHeight: '44px' });
    header.append(clock, back);
    const status = el(doc, 'p', 'dock-status', 'dock-status', '');
    status.setAttribute('role', 'status');

    const grid = el(doc, 'div', 'dock-quad-grid', 'dock-quad-grid');
    const wind = makeQuadrant(doc, 'dock-btn-wind-down', 'Good night');
    const mute = makeQuadrant(doc, 'dock-btn-mute-room', 'Mute the room');
    const path = makeQuadrant(doc, 'dock-btn-path-light', 'Path Light');
    const blackout = makeQuadrant(doc, 'dock-btn-blackout', 'Blackout');
    grid.append(wind.btn, mute.btn, path.btn, blackout.btn);

    const footer = el(doc, 'div', null, 'dock-controls');
    const dimRow = el(doc, 'div', null, 'dock-row');
    const dimLabel = el(doc, 'label', null, 'dock-label', 'This screen');
    dimLabel.setAttribute('for', 'dock-dimmer');
    const dimmer = makeSlider(doc, 'dock-dimmer', '0.10', '1.0', '0.05', 'Brightness of this screen');
    const dimPct = el(doc, 'span', 'dock-dimmer-pct', 'dock-value');
    dimRow.append(dimLabel, dimmer, dimPct);
    const wakeRow = el(doc, 'div', null, 'dock-row');
    const wakeToggle = button(doc, 'dock-wake-toggle', 'dock-label dock-small', 'Sunrise Wake');
    const wakeSlider = makeSlider(doc, 'dock-wake-slider', '300', '600', '15', 'Sunrise Wake time');
    const wakeTime = el(doc, 'span', 'dock-wake-time', 'dock-value');
    const wakeNote = el(doc, 'span', 'dock-wake-note', 'dock-quad-sub', '');
    wakeRow.append(wakeToggle, wakeSlider, wakeTime, wakeNote);
    const guard = button(doc, 'dock-guard-toggle', 'dock-small dock-wide', '');
    // remote.js writes here whether the phone keeps its screen on (keepAwake).
    const awake = el(doc, 'small', 'awake', 'dock-awake', '');
    footer.append(dimRow, wakeRow, guard, awake);

    shell.append(header, status, grid, footer);
    return {
      shell, clock, status, wind, mute, path, blackout, footer, dimmer, dimPct, wakeToggle, wakeSlider, wakeTime, wakeNote, guard,
    };
  }

  // How bright the page is drawn, 0 to 1. The slider never takes it below what can be read: in
  // use every word keeps a contrast of 4.5 to 1 on black, at rest the large words keep 3 to 1.
  function litness(dimmer, resting) {
    const share = (clamp(dimmer, 0.10, 1.0) - 0.10) / 0.90;
    return Math.round((resting ? 0.55 + 0.13 * share : 0.68 + 0.32 * share) * 1000) / 1000;
  }

  function lightQuad(quad, on, says) {
    quad.btn.setAttribute('aria-pressed', String(Boolean(on)));
    quad.btn.style.backgroundColor = on ? ACTIVE_SURFACE : OLED_BG;
    quad.btn.style.borderColor = on ? GLYPH_AMBER : BORDER_DIM;
    if (quad.sub.textContent !== says) quad.sub.textContent = says;
  }

  // Sends one press. Given up after 5 seconds or when the page goes out of sight, so nothing
  // lands on a wall later, when nobody expects it.
  function postInTime(url, body) {
    const stop = typeof AbortController === 'function' ? new AbortController() : null;
    const end = () => { if (stop) stop.abort(); };
    const onHide = () => { if (document.hidden) end(); };
    const timer = setTimeout(end, POST_LIMIT_MS);
    document.addEventListener('visibilitychange', onHide);
    return fetch(url, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(body),
      ...(stop ? { signal: stop.signal } : {}),
    }).finally(() => {
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', onHide);
    });
  }

  // Sends a dragged slider at most every 80 ms, and always where it stopped.
  function createSliderPosts(nowFn, setTimer, clearTimer, send) {
    const kinds = {};
    const of = kind => {
      if (!kinds[kind]) kinds[kind] = { at: 0, timer: null, next: null };
      return kinds[kind];
    };
    function flush(kind) {
      const k = of(kind);
      if (k.timer !== null) clearTimer(k.timer);
      k.timer = null;
      const { next } = k;
      k.next = null;
      if (!next) return;
      k.at = nowFn();
      send(next.url, next.body);
    }
    return {
      flush,
      queue(kind, url, body) {
        const k = of(kind);
        const elapsed = nowFn() - k.at;
        k.next = { url, body };
        if (elapsed >= 80 && k.timer === null) flush(kind);
        else if (k.timer === null) k.timer = setTimer(() => flush(kind), Math.max(0, 80 - elapsed));
      },
      stop: () => Object.values(kinds).forEach(k => { if (k.timer !== null) clearTimer(k.timer); }),
    };
  }

  function drawDock(ui, state, resting, armed, nowMs) {
    ui.clock.textContent = formatClock(nowMs);
    ui.shell.style.opacity = String(litness(state.oled_dimmer, resting));
    ui.shell.className = resting ? 'nightstand-dock resting' : 'nightstand-dock';
    ui.dimmer.value = String(state.oled_dimmer);
    ui.dimPct.textContent = `${Math.round(state.oled_dimmer * 100)}%`;

    const windOn = state.wind_down_waiting ? 'On, waiting for the show to end' : 'On. Press again to end it';
    lightQuad(ui.wind, state.wind_down, state.wind_down ? windOn : 'The walls go warm and dim');
    lightQuad(ui.mute, state.muted, state.muted ? 'Muted. Press for sound' : 'Music and voice');
    const rem = Math.ceil(Number(state.path_light_remaining_secs || 0));
    const glow = state.path_light_active && rem > 0 ? `${rem} s left` : 'A glow on the floor for 60 s';
    lightQuad(ui.path, state.path_light_active, state.live_show ? 'Not during a show' : glow);
    const twice = state.accidental_tap_guard ? 'Hold it, or tap twice' : 'One tap';
    const lit = state.blackout ? `The walls are black. ${twice} for light` : twice;
    lightQuad(ui.blackout, state.blackout, armed ? 'Tap once more' : lit);

    const wakeMissing = state.sunrise_wake_available === false;
    const wakeOn = Boolean(state.sunrise_wake_enabled) && !wakeMissing;
    ui.wakeToggle.setAttribute('aria-pressed', String(wakeOn));
    ui.wakeToggle.style.borderColor = wakeOn ? GLYPH_AMBER : BORDER_DIM;
    ui.wakeToggle.textContent = wakeOn ? 'Sunrise Wake: on' : 'Sunrise Wake: off';
    ui.wakeTime.textContent = formatWakeTime(state.sunrise_wake_hour, state.sunrise_wake_minute);
    ui.wakeSlider.value = String(state.sunrise_wake_hour * 60 + state.sunrise_wake_minute);
    const note = wakeMissing ? 'Needs the Last Light piece on a wall' : '';
    if (ui.wakeNote.textContent !== note) ui.wakeNote.textContent = note;
    if (wakeMissing) ui.wakeToggle.setAttribute('aria-describedby', ui.wakeNote.id);
    else ui.wakeToggle.removeAttribute('aria-describedby');
    ui.guard.setAttribute('aria-pressed', String(Boolean(state.accidental_tap_guard)));
    ui.guard.textContent = state.accidental_tap_guard
      ? 'Blackout asks for a hold or two taps' : 'Blackout works with one tap';
  }

  function renderNightstandDock(doc, host, options = {}) {
    const nav = options.navigator || (typeof navigator !== 'undefined' ? navigator : null);
    const pick = (name, fallback) => (typeof options[name] === 'function' ? options[name] : fallback);
    const nowFn = pick('now', () => Date.now());
    const postFn = pick('post', postInTime);
    const setTimer = pick('setTimeout', setTimeout);
    const clearTimer = pick('clearTimeout', clearTimeout);
    const setEvery = pick('setInterval', setInterval);
    const clearEvery = pick('clearInterval', clearInterval);

    let dockState = normalizeDockState({
      oled_dimmer: 0.35, accidental_tap_guard: true, wind_down: false, muted: false, path_light_active: false,
      path_light_remaining_secs: 0, blackout: false, sunrise_wake_enabled: false, ...(options.initialState || {}),
    });
    let resting = false;
    let restTimer = null;
    let wakingTouch = false; // the touch that woke the page presses nothing, but for Blackout
    let saidUntil = 0; // a press that failed is read before lumap being back wipes it away
    let guard = null;

    const ui = buildDock(doc);
    host.replaceChildren(ui.shell);
    const draw = () => drawDock(ui, dockState, resting, Boolean(guard && guard.isArmed()), nowFn());
    const say = text => { if (ui.status.textContent !== text) ui.status.textContent = text; };

    function wake() {
      resting = false;
      if (restTimer !== null) clearTimer(restTimer);
      restTimer = setTimer(() => {
        restTimer = null;
        resting = true;
        draw();
      }, REST_AFTER_MS);
      draw();
    }

    // Shows the press at once, and takes it back when lumap did not get it.
    async function send(url, body, back) {
      let went = true;
      try {
        const res = await postFn(url, body);
        went = !res || res.ok !== false;
      } catch (_err) {
        went = false;
      }
      if (went) {
        say('');
        return;
      }
      if (back) Object.assign(dockState, back);
      say('That did not reach lumap. Look at the wall before you press it again.');
      saidUntil = nowFn() + SAID_MS;
      draw();
    }

    function change(patch, url, body) {
      const back = {};
      Object.keys(patch).forEach(key => { back[key] = dockState[key]; });
      Object.assign(dockState, patch);
      draw();
      send(url, body, back);
    }

    function onPress(btn, buzz, act) {
      btn.addEventListener('click', () => {
        if (wakingTouch) {
          wakingTouch = false;
          return;
        }
        wake();
        triggerHaptic(nav, buzz);
        act();
      });
    }

    guard = createBlackoutGuard({
      enabled: dockState.accidental_tap_guard,
      now: nowFn,
      setTimeout: options.setTimeout,
      clearTimeout: options.clearTimeout,
      onArm() {
        triggerHaptic(nav, [14]);
        draw();
      },
      onDisarm: () => { if (guard) draw(); },
      onTrigger() {
        triggerHaptic(nav, [32, 36, 32]);
        const next = !dockState.blackout;
        change({ blackout: next }, '/api/dock/blackout', { enabled: next });
      },
    });

    ui.shell.addEventListener('pointerdown', () => {
      wakingTouch = resting;
      wake();
    });
    ui.shell.addEventListener('keydown', wake);

    onPress(ui.wind.btn, 24, () => {
      const next = !dockState.wind_down;
      change({ wind_down: next }, '/api/dock/wind_down', { enabled: next });
    });
    onPress(ui.mute.btn, 24, () => {
      const next = !dockState.muted;
      change({ muted: next }, '/api/dock/mute_room', { enabled: next });
    });
    onPress(ui.path.btn, [22, 24, 22], () => {
      // The button says why; a glow nobody would see is not started.
      if (dockState.live_show) return;
      change({ path_light_active: true, path_light_remaining_secs: 60 }, '/api/dock/path_light', { duration_secs: 60 });
    });
    // Blackout never waits for the page to wake: the first touch counts.
    ui.blackout.btn.addEventListener('pointerdown', () => guard.pointerDown());
    ['pointerup', 'pointercancel', 'pointerleave'].forEach(name => {
      ui.blackout.btn.addEventListener(name, () => guard.pointerUp());
    });
    ui.blackout.btn.addEventListener('contextmenu', event => event.preventDefault());
    ui.blackout.btn.addEventListener('click', () => {
      wakingTouch = false;
      guard.tap();
    });

    const sliders = createSliderPosts(nowFn, setTimer, clearTimer, (url, body) => { send(url, body); });
    const sunrise = () => ({
      enabled: dockState.sunrise_wake_enabled, hour: dockState.sunrise_wake_hour, minute: dockState.sunrise_wake_minute,
    });
    ui.dimmer.addEventListener('input', () => {
      dockState.oled_dimmer = clamp(ui.dimmer.value, 0.10, 1.0);
      wake();
      sliders.queue('dim', '/api/dock/dimmer', { oled_dimmer: dockState.oled_dimmer });
    });
    ui.dimmer.addEventListener('change', () => sliders.flush('dim'));
    ui.wakeSlider.addEventListener('input', () => {
      const hm = wakeHourMinuteFromSlider(ui.wakeSlider.value);
      Object.assign(dockState, { sunrise_wake_hour: hm.hour, sunrise_wake_minute: hm.minute, sunrise_wake_enabled: true });
      wake();
      sliders.queue('wake', '/api/dock/sunrise', sunrise());
    });
    ui.wakeSlider.addEventListener('change', () => sliders.flush('wake'));
    onPress(ui.wakeToggle, 18, () => {
      const next = !dockState.sunrise_wake_enabled;
      change({ sunrise_wake_enabled: next }, '/api/dock/sunrise', { ...sunrise(), enabled: next });
    });
    onPress(ui.guard, 16, () => {
      const next = !dockState.accidental_tap_guard;
      guard.setEnabled(next);
      change({ accidental_tap_guard: next }, '/api/dock/tap_guard', { enabled: next });
    });

    const tickTimer = setEvery(() => {
      if (dockState.path_light_active && dockState.path_light_remaining_secs > 0) {
        dockState.path_light_remaining_secs = Math.max(0, dockState.path_light_remaining_secs - 1);
        if (dockState.path_light_remaining_secs <= 0) dockState.path_light_active = false;
      }
      draw();
    }, 1000);
    if (tickTimer && typeof tickTimer.unref === 'function') tickTimer.unref();
    wake();

    return {
      update(next) {
        if (!next || typeof next !== 'object') return;
        const merged = { ...dockState, ...next };
        if (next.sunrise_wake_hour !== undefined && next.sunrise_wake_minute === undefined && next.sunrise_wake_time === undefined) {
          delete merged.sunrise_wake_minute;
          delete merged.sunrise_wake_time;
        }
        dockState = normalizeDockState(merged);
        guard.setEnabled(dockState.accidental_tap_guard);
        draw();
      },
      say: text => { if (text || nowFn() >= saidUntil) say(text); },
      resting: () => resting,
      state: () => ({ ...dockState }),
      destroy: () => {
        guard.destroy();
        clearEvery(tickTimer);
        if (restTimer !== null) clearTimer(restTimer);
        sliders.stop();
      },
    };
  }

  // Mounts itself on /dock in a browser and reads how things stand every two seconds.
  if (typeof document !== 'undefined' && document.getElementById('nightstand-dock-root')) {
    const dock = renderNightstandDock(document, document.getElementById('nightstand-dock-root'));
    const pullDock = async () => {
      if (document.hidden) return;
      let res = null;
      try { res = await fetch('/api/dock', { cache: 'no-store' }); } catch (_err) { /* said below */ }
      if (res && res.ok) {
        dock.update(await res.json().catch(() => null));
        dock.say('');
      } else if (res && (res.status === 401 || res.status === 403)) {
        dock.say('lumap does not let this phone in any more. Go back to the remote.');
      } else {
        dock.say('lumap cannot be reached. What you press may not arrive.');
      }
    };
    pullDock();
    const pollTimer = setInterval(pullDock, 2000);
    if (pollTimer && typeof pollTimer.unref === 'function') pollTimer.unref();
    // A clock beside the bed is no use on a dark screen (remote.js).
    if (typeof keepAwake === 'function') {
      keepAwake();
      document.addEventListener('pointerdown', keepAwake);
      document.addEventListener('visibilitychange', () => (document.hidden ? letSleep() : keepAwake()));
    }
  }

  const api = {
    OLED_BG,
    GLYPH_AMBER,
    BORDER_DIM,
    REST_AFTER_MS,
    litness,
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
