// lumap Phone Remote: 3-step "Walk the Room" calibration wizard and remembered-phone
// nickname / 2-digit approval UI.
// Standalone module: mounts cleanly into remote.html / remote.js via window.LumapRoomWalk.
(function (root) {
  'use strict';

  // remote-live.js leaves a list alone while it would look the same or has a finger on it.
  const redraw = (host, looks, make) => (typeof globalThis.redrawList === 'function'
    ? globalThis.redrawList(host, looks, make)
    : host.replaceChildren(...make()));

  const ALLOWED_ROLES = new Set(['full', 'room']);

  const QUICK_NICKNAMES = ['bed wall', 'desk', 'door', 'kitchen counter', 'sofa wall'];

  const ZONE_TAGS = [
    { slug: 'desk', label: 'Desk' },
    { slug: 'bed', label: 'Bed' },
    { slug: 'door', label: 'Door' },
    { slug: 'kitchen', label: 'Kitchen' },
    { slug: 'sofa', label: 'Sofa' },
    { slug: 'wall', label: 'Wall' },
    { slug: 'ceiling', label: 'Ceiling' },
  ];

  const LIGHT_PRESETS = [
    { slug: 'pitch_dark', label: 'Pitch Dark', hint: 'Lights off, soft glow ceiling', lux: 1 },
    { slug: 'cozy_lamp', label: 'Cozy Lamp', hint: 'Warm evening lamp, balanced contrast', lux: 60 },
    { slug: 'bright_daylight', label: 'Bright Daylight', hint: 'Daylight room, strong contrast', lux: 650 },
  ];

  const CLOCK_ANGLES = [
    { label: 'Left (-90)', deg: -90 },
    { label: 'Front left (-30)', deg: -30 },
    { label: 'Front (0)', deg: 0 },
    { label: 'Front right (+30)', deg: 30 },
    { label: 'Right (+90)', deg: 90 },
    { label: 'Back left (-135)', deg: -135 },
    { label: 'Behind (180)', deg: 180 },
    { label: 'Back right (+135)', deg: 135 },
  ];

  const ROLE_WORDS = { full: 'Everything', show: 'The show', room: 'The room', guest: 'Guest', game: 'Games' };

  function isAllowedRole(role) {
    return ALLOWED_ROLES.has(String(role || 'full').toLowerCase());
  }

  function touchTarget(el) {
    if (el && el.style) {
      el.style.minWidth = '44px';
      el.style.minHeight = '44px';
    }
    return el;
  }

  function wrapSignedDeg(deg) {
    if (!Number.isFinite(deg)) return 0;
    const wrapped = ((((deg + 180) % 360) + 360) % 360) - 180;
    return Math.round(wrapped * 10) / 10;
  }

  function azimuthFromAlpha(alphaDeg, frontAlphaDeg) {
    return wrapSignedDeg((Number(frontAlphaDeg) || 0) - (Number(alphaDeg) || 0));
  }

  function el(doc, tag, id, cls, text) {
    const node = doc.createElement(tag);
    if (id) node.id = id;
    if (cls) node.className = cls;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  function makeBtn(doc, id, text, cls) {
    const btn = touchTarget(el(doc, 'button', id, cls || 'chip', text));
    btn.type = 'button';
    return btn;
  }

  function secureHttpsUrl(win, securePort) {
    const port = Number(securePort) || 0;
    if (port <= 0 || port >= 65536) return null;
    const host = win?.location?.hostname || 'localhost';
    return `https://${host}:${port}/`;
  }

  function createSecureNotice(doc, win, securePort, reasonText) {
    const box = el(doc, 'div', null, 'notice');
    box.appendChild(el(doc, 'span', null, null, reasonText));
    const url = secureHttpsUrl(win, securePort);
    if (url) {
      const link = touchTarget(el(doc, 'a', null, null, 'Open the secure page'));
      link.href = url;
      link.setAttribute('href', url);
      box.append(el(doc, 'span', null, null, ' '), link);
    }
    return box;
  }

  function buildPhoneIdentityDom(doc) {
    const card = el(doc, 'div', 'phone-identity-card', 'card phone-identity-card');
    const title = el(doc, 'h2', null, null, 'This phone');
    const rolePill = el(doc, 'span', 'phone-identity-role', 'role-tag');
    title.appendChild(rolePill);
    const statusLine = el(doc, 'div', 'phone-identity-status', 'empty');
    const pendingBox = el(doc, 'div', 'phone-pending-box', 'notice');
    pendingBox.hidden = true;
    const pendingCode = el(doc, 'div', 'phone-pending-code', 'approval-title');
    const pendingHint = el(doc, 'div', null, 'empty', 'Press Allow on the computer for this 2-digit code to enter.');
    pendingBox.append(pendingCode, pendingHint);
    const nameRow = el(doc, 'div', 'phone-name-row', 'row');
    const nameInput = touchTarget(el(doc, 'input', 'phone-name-input'));
    nameInput.type = 'text';
    nameInput.maxLength = 48;
    nameInput.placeholder = 'A name, such as Kitchen phone';
    nameInput.setAttribute('aria-label', 'Name of this phone');
    const saveBtn = makeBtn(doc, 'phone-name-save', 'Save name', 'chip primary');
    nameRow.append(nameInput, saveBtn);
    // A phone let in by the code everybody scans has no name with lumap. A PIN made for one phone
    // gives it one; only the computer makes those.
    const pinBox = el(doc, 'div', 'phone-pin-box');
    pinBox.hidden = true;
    const pinHint = el(doc, 'p', null, 'says', 'To give it a name, open Phone remote in lumap on the computer, press Make 10-minute PIN, and type the 8 digits here.');
    const pinRow = el(doc, 'div', null, 'row');
    const pinInput = touchTarget(el(doc, 'input', 'phone-pin-input'));
    pinInput.type = 'text';
    pinInput.maxLength = 12; // the space between the groups fits, pasted too
    pinInput.placeholder = '8 digits';
    pinInput.setAttribute('inputmode', 'numeric');
    pinInput.setAttribute('autocomplete', 'off');
    pinInput.setAttribute('aria-label', 'PIN from the computer');
    const pinBtn = makeBtn(doc, 'phone-pin-send', 'Use this PIN', 'chip primary');
    pinRow.append(pinInput, pinBtn);
    const pinSays = el(doc, 'div', 'phone-pin-says', 'says');
    pinSays.setAttribute('role', 'status');
    pinBox.append(pinHint, pinRow, pinSays);
    const homeHint = el(doc, 'div', 'phone-homescreen-hint', 'empty', 'Put this page on your home screen to find it again. lumap remembers this phone for 180 days.');
    card.append(title, statusLine, pendingBox, nameRow, pinBox, homeHint);
    return {
      card, rolePill, statusLine, pendingBox, pendingCode, nameRow, nameInput, saveBtn, pinBox, pinInput, pinBtn, pinSays, homeHint,
    };
  }

  function renderPhoneIdentityDom(dom, model) {
    const p = model.phone;
    const pend = model.pending;
    const role = String(p?.role || pend?.role || '');
    dom.rolePill.textContent = ROLE_WORDS[role] || role;
    dom.rolePill.hidden = !role;
    dom.pendingBox.hidden = !pend;
    if (pend) dom.pendingCode.textContent = `Confirmation code: ${pend.code}`;
    dom.nameRow.hidden = !p;
    if (p && !model.saving) {
      if (typeof globalThis.showField === 'function') globalThis.showField(dom.nameInput, p.name, { what: 'The name' });
      else if (dom.nameInput.value !== p.name) dom.nameInput.value = p.name || '';
    }
    if (p?.expires_unix) dom.statusLine.textContent = `lumap calls this phone "${p.name}". It is let in for 12 hours.`;
    else if (p) dom.statusLine.textContent = `lumap calls this phone "${p.name}". The computer shows this name.`;
    else if (pend) dom.statusLine.textContent = 'Waiting for somebody to press Allow in lumap...';
    else if (model.asked) dom.statusLine.textContent = 'lumap lets this phone in, but does not know it by name.';
    else dom.statusLine.textContent = 'Asking lumap...';
    dom.pinBox.hidden = !!p || !!pend || !model.asked || !model.canPair;
    dom.homeHint.hidden = !p || !!p.expires_unix;
    dom.saveBtn.disabled = model.saving || !p;
  }

  function mountPhoneIdentity(host, opts = {}) {
    if (!host) return null;
    const doc = opts.document || root.document;
    const fetchFn = opts.fetch || root.fetch?.bind(root);
    const onToast = opts.toast || (() => {});
    const model = { phone: opts.phone || null, pending: opts.pending || null, saving: false, asked: false, canPair: typeof opts.pair === 'function' };
    const dom = buildPhoneIdentityDom(doc);
    host.appendChild(dom.card);
    const renderIdentity = () => renderPhoneIdentityDom(dom, model);

    async function saveName(rawName) {
      const nextName = String(rawName ?? dom.nameInput.value).trim();
      if (!nextName) { onToast('Enter a name for this phone', 'bad'); return false; }
      if (typeof fetchFn !== 'function') return false;
      model.saving = true;
      renderIdentity();
      try {
        const res = await fetchFn('/api/phones/me', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify({ name: nextName }),
        });
        const data = await res.json().catch(() => ({}));
        if (res.ok && data.phone) { model.phone = data.phone; globalThis.sentField?.(dom.nameInput); onToast(`lumap now calls this phone "${data.phone.name}"`); return true; }
        onToast(data.error || 'Could not rename this phone', 'bad');
        return false;
      } catch (_err) {
        onToast('The name was not saved: lumap did not answer.', 'bad');
        return false;
      } finally { model.saving = false; renderIdentity(); }
    }

    // Asks lumap which phone this is. An answer that never comes changes nothing.
    async function load() {
      if (typeof fetchFn !== 'function') return;
      let res;
      try { res = await fetchFn('/api/phones/me', { cache: 'no-store' }); } catch (_err) { return; }
      if (!res.ok && res.status !== 401) return;
      const data = res.ok ? await res.json().catch(() => ({})) : {};
      model.phone = data.phone || null;
      model.asked = true;
      renderIdentity();
      if (typeof opts.onChange === 'function') opts.onChange();
    }

    async function usePin() {
      const pin = String(dom.pinInput.value || '').replace(/\s/g, '');
      if (!/^\d{8}$/.test(pin)) {
        dom.pinSays.textContent = 'Type the 8 digits the computer shows.';
        return;
      }
      dom.pinBtn.disabled = true;
      dom.pinSays.textContent = 'Asking lumap...';
      const got = await opts.pair(pin);
      dom.pinBtn.disabled = false;
      if (got.error) {
        dom.pinSays.textContent = got.error;
        return;
      }
      dom.pinInput.value = '';
      dom.pinSays.textContent = got.known ? '' : 'That PIN lets this phone in, but gives it no name. Use the one from Make 10-minute PIN.';
      await load();
      if (typeof opts.onPaired === 'function') opts.onPaired();
    }

    async function pollPendingOnce() {
      if (!model.pending || typeof fetchFn !== 'function') return null;
      const res = await fetchFn('/api/phones/pending', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ pending_id: model.pending.pending_id, claim_secret: model.pending.claim_secret }),
      });
      const data = await res.json().catch(() => ({}));
      if (res.ok && data.status === 'approved' && data.phone) {
        model.pending = null;
        model.phone = data.phone;
        renderIdentity();
        if (typeof opts.onApproved === 'function') opts.onApproved(data.phone);
      } else if (res.status === 403 || data.status === 'denied') {
        model.pending = null;
        renderIdentity();
        onToast('Request was not allowed on lumap', 'bad');
      }
      return data;
    }

    dom.saveBtn.addEventListener('click', () => { saveName(); });
    dom.nameInput.addEventListener('keydown', ev => { if (ev.key === 'Enter') saveName(); });
    dom.pinBtn.addEventListener('click', () => { usePin(); });
    dom.pinInput.addEventListener('keydown', ev => { if (ev.key === 'Enter') usePin(); });
    renderIdentity();
    return {
      load,
      known: () => (model.asked || model.phone ? !!model.phone : null),
      setPhone(phone) { model.phone = phone; renderIdentity(); },
      setPending(pending) { model.pending = pending; renderIdentity(); },
      saveName,
      pollPendingOnce,
      getState: () => ({ ...model }),
    };
  }

  function buildRoomWalkDom(doc) {
    const card = el(doc, 'div', 'room-walk-card', 'card room-walk-card');
    card.setAttribute('data-roles', 'full room');
    const head = el(doc, 'h2', null, null, 'Walk the Room');
    const stepPill = el(doc, 'span', 'walk-step-pill', 'role-tag');
    head.appendChild(stepPill);
    const intro = el(doc, 'div', null, 'empty', 'Three short steps: name each wall, say how bright the room is, and say where the speakers are.');
    const launchRow = el(doc, 'div', null, 'chips');
    const toggleBtn = makeBtn(doc, 'walk-start-btn', 'Start', 'chip primary');
    const step1Tab = makeBtn(doc, 'walk-tab-1', '1. Name walls', 'chip lit');
    const step2Tab = makeBtn(doc, 'walk-tab-2', '2. Room light', 'chip');
    const step3Tab = makeBtn(doc, 'walk-tab-3', '3. Speakers', 'chip');
    launchRow.append(toggleBtn, step1Tab, step2Tab, step3Tab);
    const bodyBox = el(doc, 'div', 'walk-wizard-body');
    bodyBox.hidden = true;
    const secureBox = el(doc, 'div', 'walk-secure-box');
    secureBox.hidden = true;

    const step1Panel = el(doc, 'div', 'walk-step-1');
    const surfaceTiles = el(doc, 'div', 'walk-surface-tiles', 'chips');
    const quickRow = el(doc, 'div', 'walk-quick-nicknames', 'chips');
    const nickRow = el(doc, 'div', null, 'row');
    const nickInput = touchTarget(el(doc, 'input', 'walk-nickname-input'));
    nickInput.type = 'text';
    nickInput.maxLength = 48;
    nickInput.placeholder = 'Wall nickname (e.g. bed wall, desk)';
    nickInput.setAttribute('aria-label', 'Wall nickname');
    nickRow.appendChild(nickInput);
    const zoneRow = el(doc, 'div', 'walk-zone-chips', 'chips');
    const step1Actions = el(doc, 'div', null, 'chips');
    const saveSurfaceBtn = makeBtn(doc, 'walk-surface-save', 'Save wall name', 'chip primary');
    const nextTo2Btn = makeBtn(doc, 'walk-next-2', 'Next: Room light', 'chip');
    step1Actions.append(saveSurfaceBtn, nextTo2Btn);
    step1Panel.append(el(doc, 'div', null, 'empty', 'Tap a wall tile below and give it a plain name and zone.'), surfaceTiles, quickRow, nickRow, zoneRow, step1Actions);

    const step2Panel = el(doc, 'div', 'walk-step-2');
    step2Panel.hidden = true;
    const sensorReadout = el(doc, 'div', 'walk-light-readout', 'notice', 'Pick the light level that matches your room right now.');
    const presetRow = el(doc, 'div', 'walk-light-presets', 'chips');
    const step2Actions = el(doc, 'div', null, 'chips');
    const sensorBtn = makeBtn(doc, 'walk-light-sensor-btn', 'Sample AmbientLightSensor', 'chip');
    const nextTo3Btn = makeBtn(doc, 'walk-next-3', 'Next: Speakers', 'chip');
    step2Actions.append(sensorBtn, nextTo3Btn);
    step2Panel.append(el(doc, 'div', null, 'empty', 'Say how bright the room is, so what is on the walls can be read and Good night is dark enough.'), sensorReadout, presetRow, step2Actions);

    const step3Panel = el(doc, 'div', 'walk-step-3');
    step3Panel.hidden = true;
    const speakerStatus = el(doc, 'div', 'walk-speaker-status', 'notice');
    const knockRow = el(doc, 'div', null, 'chips');
    const knockBtn = makeBtn(doc, 'walk-speaker-knock', 'Knock next speaker', 'chip primary');
    const setFrontBtn = makeBtn(doc, 'walk-speaker-front', 'Set front (0 deg)', 'chip');
    const saveAimBtn = makeBtn(doc, 'walk-speaker-aim', 'Save aimed angle', 'chip');
    const omitBtn = makeBtn(doc, 'walk-speaker-omit', 'Not heard', 'chip');
    knockRow.append(knockBtn, setFrontBtn, saveAimBtn, omitBtn);
    const clockRow = el(doc, 'div', 'walk-speaker-clock', 'chips');
    const finishBtn = makeBtn(doc, 'walk-speaker-apply', 'Finish & save speaker layout', 'primary wide');
    step3Panel.append(el(doc, 'div', null, 'empty', 'Sit in your main spot, press Knock next speaker, and aim toward the sound.'), speakerStatus, knockRow, clockRow, finishBtn);

    bodyBox.append(secureBox, step1Panel, step2Panel, step3Panel);
    card.append(head, intro, launchRow, bodyBox);
    return {
      card, stepPill, toggleBtn, step1Tab, step2Tab, step3Tab, bodyBox, secureBox,
      step1Panel, surfaceTiles, quickRow, nickInput, zoneRow, saveSurfaceBtn, nextTo2Btn,
      step2Panel, sensorReadout, presetRow, sensorBtn, nextTo3Btn,
      step3Panel, speakerStatus, knockBtn, setFrontBtn, saveAimBtn, omitBtn, clockRow, finishBtn,
    };
  }

  function renderStep1Panel(doc, dom, model, render) {
    redraw(dom.surfaceTiles, JSON.stringify([model.selectedSurfaceId, model.surfaces]), () => (
      model.surfaces.length
        ? model.surfaces.map(s => {
          const on = model.selectedSurfaceId === s.id;
          const btn = makeBtn(doc, `walk-surf-${s.id}`, s.name || s.id, on ? 'chip lit' : 'chip');
          btn.setAttribute('aria-pressed', String(on));
          btn.addEventListener('click', () => {
            model.selectedSurfaceId = s.id;
            if (!dom.nickInput.value && s.name) { dom.nickInput.value = s.name; model.nickname = s.name; }
            render();
          });
          return btn;
        })
        : [el(doc, 'span', null, 'empty', 'No mapped walls yet.')]));
    redraw(dom.quickRow, 'names', () => QUICK_NICKNAMES.map(name => {
      const btn = makeBtn(doc, null, name, 'chip');
      btn.addEventListener('click', () => { model.nickname = name; dom.nickInput.value = name; render(); });
      return btn;
    }));
    redraw(dom.zoneRow, String(model.zoneTag), () => ZONE_TAGS.map(z => {
      const on = model.zoneTag === z.slug;
      const btn = makeBtn(doc, `walk-zone-${z.slug}`, z.label, on ? 'chip lit' : 'chip');
      btn.setAttribute('aria-pressed', String(on));
      btn.addEventListener('click', () => { model.zoneTag = model.zoneTag === z.slug ? '' : z.slug; render(); });
      return btn;
    }));
  }

  function renderStep2Panel(doc, dom, win, model, onPreset) {
    const hasSensor = typeof win?.AmbientLightSensor === 'function' && win?.isSecureContext !== false;
    dom.sensorBtn.hidden = !hasSensor;
    if (model.lux !== null) {
      const safeTxt = model.safemapMinLight !== null ? `Never darker than ${Math.round(model.safemapMinLight * 100)}%` : '';
      const nightTxt = model.nightMaxLuminance !== null ? `Wind-down max ${Math.round(model.nightMaxLuminance * 100)}%` : '';
      dom.sensorReadout.textContent = [`Room light: ${Math.round(model.lux)} lux`, safeTxt, nightTxt].filter(Boolean).join(' -- ');
    }
    redraw(dom.presetRow, String(model.lightPreset), () => LIGHT_PRESETS.map(p => {
      const on = model.lightPreset === p.slug;
      const btn = makeBtn(doc, `walk-preset-${p.slug}`, p.label, on ? 'chip lit' : 'chip');
      btn.setAttribute('aria-pressed', String(on));
      btn.setAttribute('aria-label', `${p.label}: ${p.hint}`);
      btn.addEventListener('click', () => { onPreset(p.slug); });
      return btn;
    }));
  }

  function renderStep3Panel(doc, dom, model, currentSp, onAngle) {
    if (!currentSp) dom.speakerStatus.textContent = 'No directional speakers found.';
    else {
      const azText = model.liveAlpha !== null ? ` -- phone aiming ${azimuthFromAlpha(model.liveAlpha, model.frontAlpha)} deg` : '';
      const omitText = currentSp.omitted ? ' (omitted)' : ` (${currentSp.angle_deg} deg)`;
      dom.speakerStatus.textContent = `Speaker: ${currentSp.label || currentSp.id}${omitText}${azText}`;
    }
    redraw(dom.clockRow, JSON.stringify(currentSp || null), () => CLOCK_ANGLES.map(c => {
      const on = Boolean(currentSp && !currentSp.omitted && Math.abs(currentSp.angle_deg - c.deg) < 1);
      const btn = makeBtn(doc, null, c.label, on ? 'chip lit' : 'chip');
      btn.setAttribute('aria-pressed', String(on));
      btn.addEventListener('click', () => { if (currentSp) onAngle(currentSp.id, c.deg, false, true); });
      return btn;
    }));
  }

  function renderSecureBox(doc, dom, win, model) {
    if (win?.isSecureContext !== false) { dom.secureBox.hidden = true; dom.secureBox.replaceChildren(); return; }
    dom.secureBox.hidden = false;
    dom.secureBox.replaceChildren(createSecureNotice(
      doc, win, model.securePort,
      'Plain HTTP mode -- use tap tiles, light presets, and clock angles below (or open HTTPS for sensors).',
    ));
  }

  function initialWalkModel(opts) {
    return {
      role: String(opts.role || 'full').toLowerCase(),
      step: 1,
      open: false,
      securePort: opts.securePort || null,
      surfaces: Array.isArray(opts.surfaces) ? opts.surfaces.slice() : [],
      selectedSurfaceId: null,
      nickname: '',
      zoneTag: '',
      lightPreset: null,
      lux: null,
      safemapMinLight: null,
      nightMaxLuminance: null,
      speakers: Array.isArray(opts.speakers) ? opts.speakers.map(s => ({ ...s })) : [
        { id: 'FL', label: 'Front left', channel_index: 0, is_lfe: false, angle_deg: -30, omitted: false, heard: null },
        { id: 'FR', label: 'Front right', channel_index: 1, is_lfe: false, angle_deg: 30, omitted: false, heard: null },
      ],
      speakerIndex: 0,
      liveAlpha: null,
      frontAlpha: 0,
      knockStarted: false,
      sensor: null,
      oriHandler: null,
    };
  }

  async function postWalkJson(fetchFn, onToast, path, body) {
    if (typeof fetchFn !== 'function') return { ok: false };
    const res = await fetchFn(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body || {}) });
    const data = await res.json().catch(() => ({}));
    if (!res.ok) onToast(data.error || 'Walk the Room request failed', 'bad');
    return { ok: res.ok, status: res.status, data };
  }

  function sampleLightSensorWith(win, model, onToast, applyLightLux) {
    const SensorCtor = win?.AmbientLightSensor;
    if (typeof SensorCtor !== 'function' || win?.isSecureContext === false) {
      onToast('Use one of the 3 lighting presets on this page');
      return false;
    }
    try {
      if (model.sensor && typeof model.sensor.stop === 'function') model.sensor.stop();
      const sensor = new SensorCtor({ frequency: 1 });
      sensor.addEventListener('reading', () => {
        if (Number.isFinite(sensor.illuminance) && sensor.illuminance >= 0) {
          applyLightLux(sensor.illuminance);
          if (typeof sensor.stop === 'function') sensor.stop();
        }
      });
      sensor.start();
      model.sensor = sensor;
      return true;
    } catch (_err) { onToast('Light sensor unavailable -- pick a preset'); return false; }
  }

  function createWalkHandlers(doc, win, fetchFn, onToast, dom, model) {
    const activeSpeakers = () => model.speakers.filter(s => !s.is_lfe);
    const currentSpeaker = () => {
      const list = activeSpeakers();
      return list.length ? list[Math.max(0, Math.min(list.length - 1, model.speakerIndex))] : null;
    };
    const postWalk = (path, body) => postWalkJson(fetchFn, onToast, path, body);

    function render() {
      const allowed = isAllowedRole(model.role);
      dom.card.hidden = !allowed;
      if (!allowed) return;
      dom.stepPill.textContent = model.open ? `Step ${model.step} of 3` : '3 steps';
      dom.bodyBox.hidden = !model.open;
      dom.toggleBtn.textContent = model.open ? 'Close' : 'Start';
      [dom.step1Tab, dom.step2Tab, dom.step3Tab].forEach((tab, idx) => {
        const active = model.step === idx + 1;
        tab.classList.toggle('lit', active);
        tab.setAttribute('aria-pressed', String(active));
      });
      dom.step1Panel.hidden = model.step !== 1;
      dom.step2Panel.hidden = model.step !== 2;
      dom.step3Panel.hidden = model.step !== 3;
      renderSecureBox(doc, dom, win, model);
      renderStep1Panel(doc, dom, model, render);
      renderStep2Panel(doc, dom, win, model, applyLightPreset);
      renderStep3Panel(doc, dom, model, currentSpeaker(), saveSpeakerAngle);
    }

    async function saveSurfaceStep(override) {
      const out = await postWalk('/api/room-walk/surface', {
        surface_id: override?.surface_id ?? model.selectedSurfaceId,
        aim_x: override?.aim_x, aim_y: override?.aim_y,
        nickname: String(override?.nickname ?? (dom.nickInput.value || model.nickname)).trim(),
        zone_tag: override?.zone_tag ?? (model.zoneTag || null),
      });
      if (out.ok) {
        const surf = model.surfaces.find(s => s.id === out.data.surface_id);
        if (surf) surf.name = out.data.nickname;
        onToast(`Named wall: ${out.data.nickname}`);
      }
      render();
      return out;
    }

    async function applyLight(body, toastFn) {
      const out = await postWalk('/api/room-walk/light', body);
      if (out.ok) {
        model.lightPreset = out.data.preset; model.lux = out.data.lux;
        model.safemapMinLight = out.data.safemap_min_light; model.nightMaxLuminance = out.data.night_max_luminance;
        onToast(toastFn(out.data));
      }
      render();
      return out;
    }

    const applyLightPreset = slug => applyLight({ preset: slug }, d => `Room light set: ${d.label}`);
    const applyLightLux = lux => applyLight({ lux: Number(lux) }, d => `Sampled ${Math.round(d.lux)} lux`);
    const sampleAmbientLightSensor = () => sampleLightSensorWith(win, model, onToast, applyLightLux);

    async function knockNextSpeaker() {
      const list = activeSpeakers();
      if (list.length) {
        if (!model.knockStarted) {
          model.speakerIndex = 0;
          model.knockStarted = true;
        } else {
          model.speakerIndex = (model.speakerIndex + 1) % list.length;
        }
      }
      const sp = currentSpeaker();
      const out = await postWalk('/api/room-walk/speaker/knock', { speaker_id: sp?.id, channel_index: sp?.channel_index });
      render();
      return out;
    }

    async function saveSpeakerAngle(speakerId, angleDeg, omitted, heard) {
      const out = await postWalk('/api/room-walk/speaker/aim', {
        speaker_id: speakerId, azimuth_deg: wrapSignedDeg(angleDeg), omitted: Boolean(omitted), heard,
      });
      if (out.ok) {
        const target = model.speakers.find(s => s.id === speakerId);
        if (target) { target.angle_deg = out.data.angle_deg; target.omitted = Boolean(omitted); target.heard = heard ?? true; }
        onToast(`${speakerId}: ${out.data.clock_place || `${out.data.angle_deg} deg`}`);
      }
      render();
      return out;
    }

    async function applySpeakerLayout(bellWalk = true) {
      const out = await postWalk('/api/room-walk/speaker/apply', { speakers: model.speakers, bell_walk: Boolean(bellWalk) });
      if (out.ok) onToast('Saved speaker layout');
      render();
      return out;
    }

    return {
      render, activeSpeakers, currentSpeaker, saveSurfaceStep, applyLightPreset, applyLightLux,
      sampleAmbientLightSensor, knockNextSpeaker, saveSpeakerAngle, applySpeakerLayout,
    };
  }

  function bindWalkDomEvents(doc, win, onToast, dom, model, handlers) {
    const setStep = step => { model.step = Math.max(1, Math.min(3, Number(step) || 1)); model.open = true; handlers.render(); };
    const startOrientation = async () => {
      if (model.oriHandler || !win || typeof win.addEventListener !== 'function' || win.isSecureContext === false) return;
      if (win.DeviceOrientationEvent && typeof win.DeviceOrientationEvent.requestPermission === 'function') {
        try {
          const perm = await win.DeviceOrientationEvent.requestPermission();
          if (perm !== 'granted') {
            onToast('Compass permission denied -- use clock places instead');
            return;
          }
        } catch (_err) {
          onToast('Compass permission unavailable -- use clock places instead');
          return;
        }
      }
      model.oriHandler = ev => {
        if (Number.isFinite(ev?.alpha)) {
          model.liveAlpha = ev.alpha;
          if (model.step === 3 && model.open) renderStep3Panel(doc, dom, model, handlers.currentSpeaker(), handlers.saveSpeakerAngle);
        }
      };
      win.addEventListener('deviceorientation', model.oriHandler);
    };
    dom.toggleBtn.addEventListener('click', () => { model.open = !model.open; if (model.open) startOrientation(); handlers.render(); });
    dom.step1Tab.addEventListener('click', () => setStep(1));
    dom.step2Tab.addEventListener('click', () => setStep(2));
    dom.step3Tab.addEventListener('click', () => setStep(3));
    dom.nextTo2Btn.addEventListener('click', () => setStep(2));
    dom.nextTo3Btn.addEventListener('click', () => setStep(3));
    dom.nickInput.addEventListener('input', () => { model.nickname = dom.nickInput.value; });
    dom.saveSurfaceBtn.addEventListener('click', () => { handlers.saveSurfaceStep(); });
    dom.sensorBtn.addEventListener('click', () => { handlers.sampleAmbientLightSensor(); });
    dom.knockBtn.addEventListener('click', () => { handlers.knockNextSpeaker(); });
    dom.setFrontBtn.addEventListener('click', () => {
      if (model.liveAlpha !== null) { model.frontAlpha = model.liveAlpha; onToast('Front wall set (0 deg)'); handlers.render(); }
    });
    dom.saveAimBtn.addEventListener('click', () => {
      const sp = handlers.currentSpeaker();
      if (!sp) return;
      const az = model.liveAlpha !== null ? azimuthFromAlpha(model.liveAlpha, model.frontAlpha) : sp.angle_deg;
      handlers.saveSpeakerAngle(sp.id, az, false, true);
    });
    dom.omitBtn.addEventListener('click', () => {
      const sp = handlers.currentSpeaker();
      if (sp) handlers.saveSpeakerAngle(sp.id, sp.angle_deg, true, false);
    });
    dom.finishBtn.addEventListener('click', () => { handlers.applySpeakerLayout(true); });
    return { setStep };
  }

  function mountRoomWalk(host, opts = {}) {
    if (!host) return null;
    const doc = opts.document || root.document;
    const win = opts.window || root;
    const fetchFn = opts.fetch || root.fetch?.bind(root);
    const onToast = opts.toast || (() => {});
    const model = initialWalkModel(opts);
    const dom = buildRoomWalkDom(doc);
    host.appendChild(dom.card);
    if (model.surfaces[0]) model.selectedSurfaceId = model.surfaces[0].id;
    const handlers = createWalkHandlers(doc, win, fetchFn, onToast, dom, model);
    const { setStep } = bindWalkDomEvents(doc, win, onToast, dom, model, handlers);
    handlers.render();
    return {
      setStep,
      setSurfaces(surfaces) {
        model.surfaces = Array.isArray(surfaces) ? surfaces.slice() : [];
        if (!model.selectedSurfaceId && model.surfaces[0]) model.selectedSurfaceId = model.surfaces[0].id;
        handlers.render();
      },
      setRole(role) { model.role = String(role || 'full').toLowerCase(); handlers.render(); },
      setSecurePort: p => { model.securePort = p; handlers.render(); },
      saveSurfaceStep: handlers.saveSurfaceStep,
      applyLightPreset: handlers.applyLightPreset,
      applyLightLux: handlers.applyLightLux,
      sampleAmbientLightSensor: handlers.sampleAmbientLightSensor,
      knockNextSpeaker: handlers.knockNextSpeaker,
      saveSpeakerAngle: handlers.saveSpeakerAngle,
      applySpeakerLayout: handlers.applySpeakerLayout,
      getState: () => ({ ...model, surfaces: model.surfaces.slice(), speakers: model.speakers.map(s => ({ ...s })) }),
    };
  }

  const api = {
    ALLOWED_ROLES, QUICK_NICKNAMES, ZONE_TAGS, LIGHT_PRESETS, CLOCK_ANGLES,
    isAllowedRole, wrapSignedDeg, azimuthFromAlpha, mountPhoneIdentity, mountRoomWalk,
  };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.LumapRoomWalk = api;
})(typeof window !== 'undefined' ? window : globalThis);
