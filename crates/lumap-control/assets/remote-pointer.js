// lumap phone remote: Gyroscope air-mouse pointer with dark-room OLED touchpad fallback.
// Loads after remote-companion.js and before remote-wall.js / remote-ask.js.
'use strict';

(function initPhonePointer(globalScope) {
  const FLUSH_MS = 33; // ~30 Hz coalesced pointer transport
  const STILL_SLEEP_MS = 10000;
  const DOUBLE_TAP_MS = 320;
  const TAP_MOVE_PX = 10;

  const CURVE_PRESETS = {
    steady: { power: 1.35, gain: 0.78 },
    balanced: { power: 1.12, gain: 1.0 },
    snappy: { power: 0.92, gain: 1.35 },
  };

  function wrapDeltaDeg(next, prev) {
    if (!Number.isFinite(next) || !Number.isFinite(prev)) return 0;
    let d = (next - prev) % 360;
    if (d > 180) d -= 360;
    if (d < -180) d += 360;
    return d;
  }

  function screenAngleDeg() {
    if (typeof screen !== 'undefined' && screen.orientation && Number.isFinite(screen.orientation.angle)) {
      return ((screen.orientation.angle % 360) + 360) % 360;
    }
    if (typeof window !== 'undefined' && Number.isFinite(window.orientation)) {
      return ((window.orientation % 360) + 360) % 360;
    }
    return 0;
  }

  // Remaps device gyro angular velocity (deg/s) into pitch-clamped room yaw/pitch rates
  // based on screen.orientation.angle (0, 90, 180, 270) so ceiling/sideways tilt never flips.
  function remapRotationRate(rate, angleDeg) {
    if (!rate) return { yawRate: 0, pitchRate: 0 };
    const alpha = Number.isFinite(rate.alpha) ? rate.alpha : 0; // pitch around X
    const beta = Number.isFinite(rate.beta) ? rate.beta : 0;   // roll around Y
    const gamma = Number.isFinite(rate.gamma) ? rate.gamma : 0; // yaw around Z
    const angle = ((Number(angleDeg) || 0) % 360 + 360) % 360;
    if (angle === 90) return { yawRate: -gamma, pitchRate: beta };
    if (angle === 180) return { yawRate: gamma, pitchRate: -alpha };
    if (angle === 270) return { yawRate: gamma, pitchRate: -beta };
    return { yawRate: -gamma, pitchRate: alpha };
  }

  function remapOrientationDelta(dAlpha, dBeta, dGamma, angleDeg) {
    const yaw = Number.isFinite(dAlpha) ? -dAlpha : 0;
    const rawPitch = Number.isFinite(dBeta) ? dBeta : 0;
    const rawRoll = Number.isFinite(dGamma) ? dGamma : 0;
    const angle = ((Number(angleDeg) || 0) % 360 + 360) % 360;
    if (angle === 90) return { dYaw: yaw, dPitch: rawRoll };
    if (angle === 180) return { dYaw: yaw, dPitch: -rawPitch };
    if (angle === 270) return { dYaw: yaw, dPitch: -rawRoll };
    return { dYaw: yaw, dPitch: rawPitch };
  }

  function applyCurveAndDeadzone(dYawDeg, dPitchDeg, opts) {
    const cfg = opts || {};
    const deadzone = Math.max(0, Number(cfg.deadzoneDeg) || 0);
    const sens = Math.max(10, Math.min(90, Number(cfg.sensitivityDeg) || 35));
    const preset = CURVE_PRESETS[cfg.curve] || CURVE_PRESETS.balanced;
    const mag = Math.hypot(dYawDeg, dPitchDeg);
    if (!Number.isFinite(mag) || mag <= deadzone) return { dx: 0, dy: 0 };
    const effective = mag - deadzone;
    const shaped = Math.pow(effective / sens, preset.power) * preset.gain;
    const scale = shaped / mag;
    const invert = cfg.invertY ? -1 : 1;
    const dx = Math.max(-0.25, Math.min(0.25, dYawDeg * scale));
    const dy = Math.max(-0.25, Math.min(0.25, -dPitchDeg * scale * invert));
    return { dx, dy };
  }

  function isFaceDown(accel, betaDeg) {
    if (accel && Number.isFinite(accel.z) && accel.z < -7.5) return true;
    if (accel && Number.isFinite(accel.z) && accel.z < -0.75 && Math.abs(accel.z) <= 2.0) return true;
    if (Number.isFinite(betaDeg) && Math.abs(betaDeg) > 155) return true;
    return false;
  }

  const pointer = {
    clientId: `ptr-${Math.random().toString(36).slice(2, 10)}`,
    seq: 0,
    mode: 'touchpad',
    gyroReady: false,
    holdActive: false,
    lockedBeam: false,
    grabbing: false,
    pos: { x: 0.5, y: 0.5 },
    pendingDx: 0,
    pendingDy: 0,
    pendingAbs: false,
    flushTimer: null,
    lastFlushAt: 0,
    lastMotionAt: 0,
    lastActiveAt: 0,
    lastOri: null,
    lastSurface: null,
    curve: 'balanced',
    sensitivity: 35,
    deadzone: 2.0,
    invertY: false,
    soundEnabled: true,
    hapticsEnabled: true,
    touches: new Map(),
    lastTapAt: 0,
    gyroListening: false,
  };

  function pointerBuzz(ms) {
    if (!pointer.hapticsEnabled) return;
    if (typeof buzz === 'function') buzz(ms);
  }

  function isGuestSteerOnly() {
    return state.role === 'guest' || state.role === 'game';
  }

  function isBeamActive() {
    return pointer.holdActive || pointer.lockedBeam;
  }

  function markActivity() {
    pointer.lastActiveAt = Date.now();
  }

  function queueDelta(dx, dy) {
    if (!Number.isFinite(dx) || !Number.isFinite(dy)) return;
    pointer.pos.x = Math.max(0, Math.min(1, pointer.pos.x + dx));
    pointer.pos.y = Math.max(0, Math.min(1, pointer.pos.y + dy));
    pointer.pendingDx += dx;
    pointer.pendingDy += dy;
    markActivity();
    drawPointerPad();
    scheduleFlush();
  }

  function scheduleFlush() {
    if (pointer.flushTimer !== null) return;
    const elapsed = Date.now() - pointer.lastFlushAt;
    const wait = Math.max(0, FLUSH_MS - elapsed);
    pointer.flushTimer = setTimeout(() => {
      pointer.flushTimer = null;
      flushPointerPacket({});
    }, wait);
  }

  function flushPointerPacket(extra) {
    if (pointer.flushTimer !== null) {
      clearTimeout(pointer.flushTimer);
      pointer.flushTimer = null;
    }
    if (isGuestSteerOnly() && !(state.game && state.game.active)) return;
    pointer.seq += 1;
    pointer.lastFlushAt = Date.now();
    const body = {
      client_id: pointer.clientId,
      seq: pointer.seq,
      mode: pointer.mode,
      active: isBeamActive(),
      locked_beam: pointer.lockedBeam,
      recenter: false,
      sleep: false,
      ...extra,
    };
    if (pointer.pendingAbs) {
      body.abs_x = Number(pointer.pos.x.toFixed(4));
      body.abs_y = Number(pointer.pos.y.toFixed(4));
      pointer.pendingAbs = false;
      pointer.pendingDx = 0;
      pointer.pendingDy = 0;
    } else if (Math.abs(pointer.pendingDx) > 1e-6 || Math.abs(pointer.pendingDy) > 1e-6) {
      body.dx = Number(Math.max(-0.25, Math.min(0.25, pointer.pendingDx)).toFixed(4));
      body.dy = Number(Math.max(-0.25, Math.min(0.25, pointer.pendingDy)).toFixed(4));
      pointer.pendingDx = 0;
      pointer.pendingDy = 0;
    }
    if (typeof post === 'function') post('/api/pointer/phone', body, true);
  }

  function sleepPointer() {
    const hadActivity = isBeamActive() || pointer.grabbing;
    pointer.holdActive = false;
    pointer.lockedBeam = false;
    pointer.grabbing = false;
    pointer.pendingDx = 0;
    pointer.pendingDy = 0;
    pointer.lastOri = null;
    if (hadActivity) {
      flushPointerPacket({ active: false, locked_beam: false, grab: false, sleep: true });
    }
    drawPointerPad();
  }

  function recenterPointer() {
    pointer.pos = { x: 0.5, y: 0.5 };
    pointer.pendingDx = 0;
    pointer.pendingDy = 0;
    pointer.pendingAbs = true;
    markActivity();
    pointerBuzz(10);
    flushPointerPacket({ recenter: true, action: 'recenter', abs_x: 0.5, abs_y: 0.5 });
    drawPointerPad();
  }

  function setGyroNotice(msg) {
    const note = $('pointer-gyro-note');
    if (!note) return;
    note.hidden = !msg;
    note.textContent = msg || '';
  }

  function onDeviceMotion(event) {
    if (pointer.mode !== 'gyro' || !isBeamActive() || document.hidden) return;
    if (isFaceDown(event.accelerationIncludingGravity, null)) {
      sleepPointer();
      return;
    }
    const rate = event.rotationRate;
    if (!rate || (!Number.isFinite(rate.alpha) && !Number.isFinite(rate.beta) && !Number.isFinite(rate.gamma))) {
      return;
    }
    const now = Date.now();
    const dt = pointer.lastMotionAt > 0 ? Math.min(0.1, Math.max(0.001, (now - pointer.lastMotionAt) / 1000)) : 0.016;
    pointer.lastMotionAt = now;
    const { yawRate, pitchRate } = remapRotationRate(rate, screenAngleDeg());
    const dYaw = yawRate * dt;
    const dPitch = pitchRate * dt;
    const { dx, dy } = applyCurveAndDeadzone(dYaw, dPitch, {
      curve: pointer.curve,
      deadzoneDeg: pointer.deadzone * dt * 10,
      sensitivityDeg: pointer.sensitivity,
      invertY: pointer.invertY,
    });
    if (dx !== 0 || dy !== 0) queueDelta(dx, dy);
  }

  function onDeviceOrientation(event) {
    if (pointer.mode !== 'gyro' || !isBeamActive() || document.hidden) return;
    if (isFaceDown(null, event.beta)) {
      sleepPointer();
      return;
    }
    if (Date.now() - pointer.lastMotionAt < 120) return; // prefer DeviceMotionEvent.rotationRate when active
    if (!Number.isFinite(event.alpha) || !Number.isFinite(event.beta)) return;
    if (!pointer.lastOri) {
      pointer.lastOri = { alpha: event.alpha, beta: event.beta, gamma: event.gamma || 0 };
      return;
    }
    const dAlpha = wrapDeltaDeg(event.alpha, pointer.lastOri.alpha);
    const dBeta = wrapDeltaDeg(event.beta, pointer.lastOri.beta);
    const dGamma = wrapDeltaDeg(event.gamma || 0, pointer.lastOri.gamma);
    pointer.lastOri = { alpha: event.alpha, beta: event.beta, gamma: event.gamma || 0 };
    const { dYaw, dPitch } = remapOrientationDelta(dAlpha, dBeta, dGamma, screenAngleDeg());
    const { dx, dy } = applyCurveAndDeadzone(dYaw, dPitch, {
      curve: pointer.curve,
      deadzoneDeg: pointer.deadzone * 0.15,
      sensitivityDeg: pointer.sensitivity,
      invertY: pointer.invertY,
    });
    if (dx !== 0 || dy !== 0) queueDelta(dx, dy);
  }

  function attachMotionListeners() {
    if (pointer.gyroListening || typeof window.addEventListener !== 'function') return;
    pointer.gyroListening = true;
    window.addEventListener('devicemotion', onDeviceMotion);
    window.addEventListener('deviceorientation', onDeviceOrientation);
  }

  async function enableGyroMode() {
    const secure = window.isSecureContext !== false;
    if (!secure) {
      pointer.mode = 'touchpad';
      setGyroNotice('Aiming by moving the phone needs the secure page: aim with a finger instead');
      renderPointer();
      return;
    }
    const DME = globalScope.DeviceMotionEvent || window.DeviceMotionEvent;
    const DOE = globalScope.DeviceOrientationEvent || window.DeviceOrientationEvent;
    const hasSensor = Boolean(DME || DOE);
    if (!hasSensor) {
      pointer.mode = 'touchpad';
      setGyroNotice('This browser cannot tell how the phone moves: aim with a finger instead');
      renderPointer();
      return;
    }
    try {
      if (DME && typeof DME.requestPermission === 'function') {
        const res = await DME.requestPermission();
        if (res !== 'granted') {
          pointer.mode = 'touchpad';
          setGyroNotice('This browser may not use the motion sensor. Allow it in its settings, or aim with a finger instead');
          renderPointer();
          return;
        }
      } else if (DOE && typeof DOE.requestPermission === 'function') {
        const res = await DOE.requestPermission();
        if (res !== 'granted') {
          pointer.mode = 'touchpad';
          setGyroNotice('This browser may not use the motion sensor. Allow it in its settings, or aim with a finger instead');
          renderPointer();
          return;
        }
      }
    } catch (err) {
      pointer.mode = 'touchpad';
      setGyroNotice('This browser may not use the motion sensor. Allow it in its settings, or aim with a finger instead');
      renderPointer();
      return;
    }
    pointer.gyroReady = true;
    pointer.mode = 'gyro';
    setGyroNotice('');
    attachMotionListeners();
    markActivity();
    renderPointer();
  }

  function drawPointerPad() {
    const pad = $('pointer-pad');
    if (!pad) return;
    pad.classList.toggle('active', isBeamActive());
    const surfaces = Array.isArray(state.room_surfaces) ? state.room_surfaces : [];
    const serverPtr = (Array.isArray(state.phone_pointers) ? state.phone_pointers : [])
      .find(p => p && p.client_id === pointer.clientId);
    const hitSurf = serverPtr ? serverPtr.aim_surface_id : null;
    if (hitSurf && pointer.lastSurface && hitSurf !== pointer.lastSurface) {
      pointerBuzz(12);
    }
    if (hitSurf) pointer.lastSurface = hitSurf;

    const surfHost = $('pointer-pad-surfaces');
    if (surfHost) {
      surfHost.replaceChildren(...surfaces.map(s => {
        const r = Array.isArray(s.rect) && s.rect.length >= 4 ? s.rect : [0, 0, 1, 1];
        const box = document.createElement('div');
        box.className = hitSurf === s.id ? 'oled-surface-box hit' : 'oled-surface-box';
        box.textContent = s.name || s.id;
        box.style.left = `${Math.max(0, Math.min(1, r[0])) * 100}%`;
        box.style.top = `${Math.max(0, Math.min(1, r[1])) * 100}%`;
        box.style.width = `${Math.max(0.05, Math.min(1, r[2])) * 100}%`;
        box.style.height = `${Math.max(0.05, Math.min(1, r[3])) * 100}%`;
        return box;
      }));
    }

    const ret = $('pointer-reticle');
    if (ret) {
      const show = isBeamActive() || !!(serverPtr && serverPtr.active);
      ret.hidden = !show;
      ret.style.left = `${pointer.pos.x * 100}%`;
      ret.style.top = `${pointer.pos.y * 100}%`;
    }

    const pill = $('pointer-target-pill');
    if (pill) {
      if (!isBeamActive() && !(serverPtr && serverPtr.active)) {
        pill.textContent = 'The light is off';
      } else if (serverPtr && serverPtr.aim_piece_id) {
        const sName = surfaces.find(s => s.id === serverPtr.aim_surface_id)?.name || serverPtr.aim_surface_id || 'Wall';
        pill.textContent = `${serverPtr.aim_piece_id} - ${sName}`;
      } else if (serverPtr && serverPtr.aim_surface_id) {
        const sName = surfaces.find(s => s.id === serverPtr.aim_surface_id)?.name || serverPtr.aim_surface_id;
        pill.textContent = `Nothing there: ${sName}`;
      } else {
        pill.textContent = pointer.grabbing ? 'Moving it: aim at a wall' : 'The light is on';
      }
    }
  }

  function renderPointer() {
    const card = $('pointer-card');
    if (!card) return;
    const guestRestricted = isGuestSteerOnly() && !(state.game && state.game.active);
    card.hidden = guestRestricted;
    const guestHideActions = isGuestSteerOnly();
    ['pointer-menu', 'pointer-grab', 'pointer-quick-pin'].forEach(id => {
      if ($(id)) $(id).hidden = guestHideActions;
    });

    const port = Number(state.secure_port) || 0;
    const offerHttps = window.isSecureContext === false && port > 0 && port < 65536;
    const secPill = $('pointer-secure-pill');
    if (secPill) {
      secPill.hidden = !offerHttps;
      if (offerHttps && $('pointer-secure-link')) {
        $('pointer-secure-link').setAttribute('href', `https://${location.hostname}:${port}/`);
      }
    }

    if ($('pointer-mode-pill')) {
      $('pointer-mode-pill').textContent = pointer.mode === 'gyro' ? 'Moving the phone' : 'Finger';
    }
    if ($('pointer-mode-gyro')) {
      setLit($('pointer-mode-gyro'), pointer.mode === 'gyro');
      $('pointer-mode-gyro').textContent = 'Aim by moving the phone';
    }
    if ($('pointer-mode-touchpad')) setLit($('pointer-mode-touchpad'), pointer.mode === 'touchpad');
    if ($('pointer-lock-beam')) setLit($('pointer-lock-beam'), pointer.lockedBeam);
    if ($('pointer-grab')) setLit($('pointer-grab'), pointer.grabbing);
    if ($('pointer-invert-y')) setLit($('pointer-invert-y'), pointer.invertY);
    if ($('pointer-sound')) setLit($('pointer-sound'), pointer.soundEnabled);
    if ($('pointer-haptics')) setLit($('pointer-haptics'), pointer.hapticsEnabled);
    document.querySelectorAll('#pointer-curves button').forEach(btn => {
      setLit(btn, btn.dataset.curve === pointer.curve);
    });
    drawPointerPad();
  }

  function triggerMenuAction() {
    pointerBuzz(8);
    flushPointerPacket({ action: 'menu' });
    const serverPtr = (Array.isArray(state.phone_pointers) ? state.phone_pointers : [])
      .find(p => p && p.client_id === pointer.clientId);
    if (serverPtr && serverPtr.aim_piece_id && globalScope.lumapWallMenu?.openById) {
      globalScope.lumapWallMenu.openById(serverPtr.aim_piece_id);
    }
  }

  function bindPointer() {
    if ($('pointer-mode-gyro')) onTap($('pointer-mode-gyro'), () => { enableGyroMode(); });
    if ($('pointer-mode-touchpad')) {
      onTap($('pointer-mode-touchpad'), () => {
        pointer.mode = 'touchpad';
        setGyroNotice('');
        renderPointer();
      });
    }
    if ($('pointer-lock-beam')) {
      onTap($('pointer-lock-beam'), () => {
        pointer.lockedBeam = !pointer.lockedBeam;
        markActivity();
        flushPointerPacket({ locked_beam: pointer.lockedBeam, active: isBeamActive() });
        renderPointer();
      });
    }
    if ($('pointer-recenter')) onTap($('pointer-recenter'), recenterPointer);
    if ($('pointer-menu')) onTap($('pointer-menu'), triggerMenuAction);
    if ($('pointer-grab')) {
      onTap($('pointer-grab'), () => {
        pointer.grabbing = !pointer.grabbing;
        pointerBuzz(14);
        flushPointerPacket({ grab: pointer.grabbing, action: 'grab_toggle' });
        renderPointer();
      });
    }
    if ($('pointer-quick-pin')) {
      onTap($('pointer-quick-pin'), () => {
        pointerBuzz(10);
        flushPointerPacket({ action: 'quick_pin' });
      });
    }

    const pad = $('pointer-pad');
    if (pad) {
      pad.addEventListener('pointerdown', event => {
        event.preventDefault();
        const pid = event.pointerId ?? 0;
        pointer.touches.set(pid, {
          x: event.clientX || 0,
          y: event.clientY || 0,
          startX: event.clientX || 0,
          startY: event.clientY || 0,
          at: Date.now(),
        });
        pointer.holdActive = true;
        pointer.lastOri = null;
        markActivity();
        if (pointer.touches.size === 2) {
          triggerMenuAction();
        }
        drawPointerPad();
        flushPointerPacket({ active: true });
      });

      pad.addEventListener('pointermove', event => {
        const pid = event.pointerId ?? 0;
        const tracked = pointer.touches.get(pid);
        if (!tracked) return;
        const rect = pad.getBoundingClientRect();
        const cx = event.clientX || 0;
        const cy = event.clientY || 0;
        const rawDx = (cx - tracked.x) / Math.max(80, rect.width || 320);
        const rawDy = (cy - tracked.y) / Math.max(60, rect.height || 200);
        tracked.x = cx;
        tracked.y = cy;
        if (pointer.mode === 'touchpad' && isBeamActive()) {
          const sensScale = (pointer.sensitivity / 35) * (CURVE_PRESETS[pointer.curve]?.gain || 1);
          const dy = pointer.invertY ? -rawDy * sensScale : rawDy * sensScale;
          queueDelta(rawDx * sensScale, dy);
        }
      });

      const endTouch = event => {
        const pid = event.pointerId ?? 0;
        const tracked = pointer.touches.get(pid);
        pointer.touches.delete(pid);
        if (tracked && pointer.mode === 'touchpad') {
          const dist = Math.hypot((event.clientX || tracked.x) - tracked.startX, (event.clientY || tracked.y) - tracked.startY);
          const dt = Date.now() - tracked.at;
          if (dist <= TAP_MOVE_PX && dt < 280) {
            const now = Date.now();
            if (now - pointer.lastTapAt < DOUBLE_TAP_MS) {
              pointer.grabbing = !pointer.grabbing;
              pointerBuzz(14);
              flushPointerPacket({ grab: pointer.grabbing, action: 'grab_toggle' });
            } else if (!isGuestSteerOnly()) {
              // Pressing what is on the wall is the room's; a player's tap only aims.
              flushPointerPacket({ action: 'select' });
            }
            pointer.lastTapAt = now;
          }
        }
        if (pointer.touches.size === 0) {
          pointer.holdActive = false;
          flushPointerPacket({ active: isBeamActive() });
        }
        renderPointer();
      };
      ['pointerup', 'pointercancel', 'pointerleave'].forEach(name => pad.addEventListener(name, endTouch));

      pad.addEventListener('keydown', event => {
        if (event.key === 'r' || event.key === 'R') {
          event.preventDefault();
          recenterPointer();
        }
      });
    }

    document.querySelectorAll('#pointer-curves button').forEach(btn => {
      onTap(btn, () => {
        pointer.curve = btn.dataset.curve || 'balanced';
        renderPointer();
      });
    });
    if ($('pointer-sens')) {
      $('pointer-sens').addEventListener('input', () => {
        pointer.sensitivity = Number($('pointer-sens').value) || 35;
        if ($('pointer-sens-val')) $('pointer-sens-val').textContent = String(pointer.sensitivity);
      });
    }
    if ($('pointer-deadzone')) {
      $('pointer-deadzone').addEventListener('input', () => {
        pointer.deadzone = Number($('pointer-deadzone').value) || 0;
        if ($('pointer-deadzone-val')) $('pointer-deadzone-val').textContent = pointer.deadzone.toFixed(1);
      });
    }
    if ($('pointer-invert-y')) {
      onTap($('pointer-invert-y'), () => {
        pointer.invertY = !pointer.invertY;
        renderPointer();
      });
    }
    if ($('pointer-sound')) {
      onTap($('pointer-sound'), () => {
        pointer.soundEnabled = !pointer.soundEnabled;
        renderPointer();
      });
    }
    if ($('pointer-haptics')) {
      onTap($('pointer-haptics'), () => {
        pointer.hapticsEnabled = !pointer.hapticsEnabled;
        renderPointer();
      });
    }

    document.addEventListener('visibilitychange', () => {
      if (document.hidden) sleepPointer();
    });
    window.addEventListener('blur', sleepPointer);
    setInterval(() => {
      if ((isBeamActive() || pointer.grabbing) && pointer.lastActiveAt > 0 && Date.now() - pointer.lastActiveAt >= STILL_SLEEP_MS) {
        sleepPointer();
      }
    }, 1000);
  }

  const api = {
    wrapDeltaDeg,
    remapRotationRate,
    remapOrientationDelta,
    applyCurveAndDeadzone,
    isFaceDown,
    sleepPointer,
    recenterPointer,
    enableGyroMode,
    getState: () => pointer,
  };
  globalScope.lumapPointerMath = api;
  if (typeof window !== 'undefined') window.lumapPointerMath = api;
  globalScope.renderPointer = renderPointer;
  globalScope.bindPointer = bindPointer;
})(globalThis);
