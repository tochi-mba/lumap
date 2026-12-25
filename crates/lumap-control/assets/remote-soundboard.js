// lumap Phone Remote: Mini-Map Spatial Soundboard ("Throw Sound to a Wall").
// Standalone module: mounts cleanly into remote-wall.js / remote.html via window.LumapSoundboard.
(function (root) {
  'use strict';

  // remote-live.js leaves a list alone while it would look the same or has a finger on it.
  const redraw = (host, looks, make) => (typeof globalThis.redrawList === 'function'
    ? globalThis.redrawList(host, looks, make)
    : host.replaceChildren(...make()));

  const VOLUME_THROTTLE_MS = 60;

  const BANNERS = {
    surround: 'Surround sound detected -- throwing sounds to front, side, or rear walls places them around your room.',
    stereo: 'Stereo speakers -- placing sounds on walls moves them left <-> right across the front.',
    mono: 'Single speaker detected -- all sounds still play, centered. Connect stereo or surround speakers to hear wall placement.',
  };

  const BUILT_IN_LOOPS = [
    { id: 'rain', label: 'Rain', custom: false },
    { id: 'fireplace', label: 'Fireplace', custom: false },
    { id: 'train', label: 'Train', custom: false },
    { id: 'wind', label: 'Wind', custom: false },
    { id: 'chimes', label: 'Chimes', custom: false },
  ];

  const BUILT_IN_SFX = [
    { id: 'door_knock', label: 'Door Knock', custom: false },
    { id: 'bell', label: 'Bell', custom: false },
    { id: 'thunder', label: 'Thunder', custom: false },
    { id: 'sparkle', label: 'Sparkle', custom: false },
    { id: 'chime', label: 'Chime', custom: false },
  ];

  function describeSpeakerCapability(soundboard) {
    const sp = soundboard?.speaker || soundboard || {};
    const raw = String(sp.speaker_layout || 'stereo').toLowerCase();
    const layout = raw === 'mono' || raw === 'surround' ? raw : 'stereo';
    const banner = sp.banner || BANNERS[layout] || BANNERS.stereo;
    const channelLabels = Array.isArray(sp.channel_labels) && sp.channel_labels.length
      ? sp.channel_labels
      : (layout === 'mono' ? ['M'] : ['FL', 'FR']);
    const channelCount = Number.isFinite(Number(sp.channel_count)) && Number(sp.channel_count) > 0
      ? Number(sp.channel_count)
      : channelLabels.length;
    return { layout, channelCount, channelLabels, banner };
  }

  function createThrottle(ms, fn) {
    let last = -Infinity;
    let timer = null;
    let pending = null;
    return function throttled(...args) {
      const now = Date.now();
      const wait = ms - (now - last);
      if (wait <= 0 && timer === null) {
        last = now;
        fn(...args);
        return;
      }
      pending = args;
      if (timer === null) {
        timer = setTimeout(() => {
          timer = null;
          last = Date.now();
          const next = pending;
          pending = null;
          if (next) fn(...next);
        }, Math.max(0, wait));
      }
    };
  }

  function computeSurfaceUv(surfaceEl, event) {
    const rect = typeof surfaceEl?.getBoundingClientRect === 'function'
      ? surfaceEl.getBoundingClientRect()
      : { left: 0, top: 0, width: 100, height: 100 };
    const w = Math.max(1, Number(rect.width || 100));
    const h = Math.max(1, Number(rect.height || 100));
    const cx = Number(event?.clientX);
    const cy = Number(event?.clientY);
    if (!Number.isFinite(cx) || !Number.isFinite(cy)) return [0.5, 0.5];
    const u = Math.max(0, Math.min(1, (cx - Number(rect.left || 0)) / w));
    const v = Math.max(0, Math.min(1, (cy - Number(rect.top || 0)) / h));
    return [Number(u.toFixed(3)), Number(v.toFixed(3))];
  }

  function mountSoundboardPanel(container, deps) {
    if (!container) return null;
    const doc = deps?.doc || deps?.document || (typeof document !== 'undefined' ? document : null);
    if (!doc) return null;
    const fetchImpl = deps?.fetchImpl || deps?.fetch || (typeof fetch === 'function' ? fetch.bind(globalThis) : null);
    const getSurfaces = deps?.getSurfaces || (() => []);
    const getSoundboard = deps?.getSoundboard || (() => ({}));
    const onToast = deps?.onToast || deps?.toast || (() => {});
    const isReadOnly = deps?.isReadOnly || (() => false);

    let mode = 'loops'; // 'loops' | 'sfx'
    let selectedLoop = 'rain';
    let selectedSfx = 'door_knock';
    let draggedLoop = null;
    let depthVal = 0.0;

    container.replaceChildren();
    const card = doc.createElement('div');
    card.className = 'card sb-card';

    const heading = doc.createElement('h2');
    heading.textContent = 'Sounds from a wall';

    const bannerEl = doc.createElement('div');
    bannerEl.className = 'notice sb-banner';
    bannerEl.setAttribute('role', 'status');

    const modeRow = doc.createElement('div');
    modeRow.className = 'chips sb-mode-switch';
    modeRow.setAttribute('role', 'group');
    modeRow.setAttribute('aria-label', 'Soundboard mode');

    const loopModeBtn = doc.createElement('button');
    loopModeBtn.type = 'button';
    loopModeBtn.id = 'sb-mode-loops';
    loopModeBtn.className = 'chip sb-touch-target lit';
    loopModeBtn.textContent = 'Keep playing';
    loopModeBtn.setAttribute('aria-pressed', 'true');

    const sfxModeBtn = doc.createElement('button');
    sfxModeBtn.type = 'button';
    sfxModeBtn.id = 'sb-mode-sfx';
    sfxModeBtn.className = 'chip sb-touch-target';
    sfxModeBtn.textContent = 'Play once';
    sfxModeBtn.setAttribute('aria-pressed', 'false');
    modeRow.append(loopModeBtn, sfxModeBtn);

    const paletteRow = doc.createElement('div');
    paletteRow.className = 'chips sb-palette';
    paletteRow.id = 'sb-palette';

    const depthRow = doc.createElement('div');
    depthRow.className = 'row sb-depth-row';
    const depthLbl = doc.createElement('label');
    depthLbl.textContent = 'How far away';
    const depthSlider = doc.createElement('input');
    depthSlider.type = 'range';
    depthSlider.id = 'sb-depth';
    depthSlider.min = '0';
    depthSlider.max = '1';
    depthSlider.step = '0.05';
    depthSlider.value = '0';
    depthSlider.setAttribute('aria-label', 'Soundboard wall depth');
    const depthPct = doc.createElement('span');
    depthPct.className = 'pct';
    depthPct.textContent = 'Near';
    depthSlider.addEventListener('input', () => {
      depthVal = Math.max(0, Math.min(1, parseFloat(depthSlider.value) || 0));
      depthPct.textContent = depthVal < 0.25 ? 'Near' : (depthVal > 0.7 ? 'Far' : `${Math.round(depthVal * 100)}%`);
    });
    depthRow.append(depthLbl, depthSlider, depthPct);

    const mapHost = doc.createElement('div');
    mapHost.id = 'sb-minimap';
    mapHost.className = 'wall-map sb-minimap';
    mapHost.setAttribute('role', 'region');
    mapHost.setAttribute('aria-label', 'Soundboard room mini-map');

    const activeList = doc.createElement('div');
    activeList.id = 'sb-active-loops';
    activeList.className = 'sb-active-loops';

    async function postJson(url, payload) {
      if (isReadOnly()) {
        onToast('Soundboard control is unavailable right now.', 'bad');
        return { ok: false, status: 403 };
      }
      if (!fetchImpl) return { ok: false, status: 0 };
      const res = await fetchImpl(url, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(payload),
      });
      if (!res.ok) {
        const err = await res.json().catch(() => ({}));
        onToast(err.error || 'Soundboard request failed.', 'bad');
      }
      return res;
    }

    function renderPalette() {
      const sb = getSoundboard() || {};
      const items = mode === 'loops'
        ? (Array.isArray(sb.loop_palette) && sb.loop_palette.length ? sb.loop_palette : BUILT_IN_LOOPS)
        : (Array.isArray(sb.sfx_palette) && sb.sfx_palette.length ? sb.sfx_palette : BUILT_IN_SFX);
      const selected = mode === 'loops' ? selectedLoop : selectedSfx;

      redraw(paletteRow, JSON.stringify([mode, selected, items]), () => items.map(item => {
        const btn = doc.createElement('button');
        btn.type = 'button';
        const active = item.id === selected;
        btn.className = active ? 'chip sb-chip sb-touch-target lit' : 'chip sb-chip sb-touch-target';
        btn.dataset.clipId = item.id;
        btn.textContent = item.label;
        btn.setAttribute('aria-pressed', active ? 'true' : 'false');
        if (mode === 'loops') {
          btn.setAttribute('draggable', 'true');
          btn.addEventListener('dragstart', () => { draggedLoop = item.id; });
          btn.addEventListener('pointerdown', () => { draggedLoop = item.id; });
        }
        btn.addEventListener('click', () => {
          if (mode === 'loops') selectedLoop = item.id;
          else selectedSfx = item.id;
          renderPalette();
        });
        return btn;
      }));
    }

    function renderMap() {
      const sb = getSoundboard() || {};
      const loops = Array.isArray(sb.loops) ? sb.loops : [];
      const surfaces = getSurfaces();
      const readonly = isReadOnly();

      if (!surfaces.length) {
        const empty = doc.createElement('div');
        empty.className = 'empty';
        empty.textContent = 'There is no wall yet. Map one in lumap on the computer.';
        redraw(mapHost, 'none', () => [empty]);
        return;
      }

      const looks = JSON.stringify([mode, selectedLoop, selectedSfx, readonly, surfaces, loops]);
      redraw(mapHost, looks, () => surfaces.map(s => {
        const r = Array.isArray(s.rect) && s.rect.length >= 4 ? s.rect : [0, 0, 1, 1];
        const wallLoops = loops.filter(l => l.surface_id === s.id);
        const hasAudible = wallLoops.some(l => !l.muted);
        const box = doc.createElement('button');
        box.type = 'button';
        box.className = hasAudible ? 'wall-tile sb-wall-target sb-wall-active' : 'wall-tile sb-wall-target';
        box.dataset.surfaceId = s.id;
        box.dataset.activeLoops = String(wallLoops.filter(l => !l.muted).length);
        box.disabled = readonly;
        box.setAttribute('aria-label', mode === 'loops'
          ? `Place ${selectedLoop} loop on ${s.name || s.id}`
          : `Throw ${selectedSfx} SFX to ${s.name || s.id}`);
        box.style.left = `${Math.max(0, Math.min(0.85, r[0])) * 100}%`;
        box.style.top = `${Math.max(0, Math.min(0.82, r[1])) * 100}%`;
        box.style.width = `${Math.max(0.14, Math.min(1, r[2])) * 100}%`;
        box.style.height = `${Math.max(0.18, Math.min(1, r[3])) * 100}%`;

        const lbl = doc.createElement('span');
        lbl.className = 'wall-tile-name';
        lbl.textContent = s.name || s.id;
        box.appendChild(lbl);

        if (hasAudible) {
          const ring = doc.createElement('span');
          ring.className = 'sb-audio-ring';
          ring.setAttribute('aria-hidden', 'true');
          box.appendChild(ring);
        }

        const handlePlaceOrThrow = (event, explicitClip) => {
          const uv = computeSurfaceUv(box, event);
          if (mode === 'sfx' && !explicitClip) {
            return postJson('/api/soundboard/sfx', {
              surface_id: s.id,
              uv,
              clip_id: selectedSfx,
            });
          }
          const clipId = explicitClip || draggedLoop || selectedLoop;
          draggedLoop = null;
          return postJson('/api/soundboard/loop', {
            clip_id: clipId,
            surface_id: s.id,
            uv,
            depth: depthVal,
          });
        };

        box.addEventListener('dragover', ev => { ev.preventDefault?.(); });
        box.addEventListener('drop', ev => {
          ev.preventDefault?.();
          const clip = draggedLoop || selectedLoop;
          handlePlaceOrThrow(ev, clip);
        });
        box.addEventListener('click', ev => { handlePlaceOrThrow(ev, null); });
        return box;
      }));
    }

    function renderActiveLoops() {
      const sb = getSoundboard() || {};
      const loops = Array.isArray(sb.loops) ? sb.loops : [];
      const readonly = isReadOnly();
      if (!loops.length) {
        const empty = doc.createElement('div');
        empty.className = 'empty';
        empty.textContent = 'Choose a sound, then tap the wall it should come from.';
        redraw(activeList, 'none', () => [empty]);
        return;
      }

      redraw(activeList, JSON.stringify([readonly, loops]), () => loops.map(loop => {
        const row = doc.createElement('div');
        row.className = 'sb-loop-row';
        row.dataset.loopId = loop.id;

        const top = doc.createElement('div');
        top.className = 'row sb-loop-head';
        const title = doc.createElement('span');
        title.className = 'wall-row-label';
        title.textContent = `${loop.label || loop.clip_id} on ${loop.surface_id}`;

        const muteBtn = doc.createElement('button');
        muteBtn.type = 'button';
        muteBtn.className = loop.muted ? 'chip sb-touch-target lit' : 'chip sb-touch-target';
        muteBtn.textContent = loop.muted ? 'Muted' : 'Mute';
        muteBtn.setAttribute('aria-pressed', loop.muted ? 'true' : 'false');
        muteBtn.setAttribute('aria-label', `${loop.muted ? 'Unmute' : 'Mute'} ${loop.label || loop.clip_id} on ${loop.surface_id}`);
        muteBtn.disabled = readonly;
        muteBtn.addEventListener('click', () => {
          postJson('/api/soundboard/loop/mute', { id: loop.id, muted: !loop.muted });
        });

        const remBtn = doc.createElement('button');
        remBtn.type = 'button';
        remBtn.className = 'chip danger sb-touch-target';
        remBtn.textContent = 'Remove';
        remBtn.setAttribute('aria-label', `Remove ${loop.label || loop.clip_id} from ${loop.surface_id}`);
        remBtn.disabled = readonly;
        remBtn.addEventListener('click', () => {
          postJson('/api/soundboard/loop/remove', { id: loop.id });
        });

        top.append(title, muteBtn, remBtn);

        const volRow = doc.createElement('div');
        volRow.className = 'row sb-vol-row';
        const volLbl = doc.createElement('label');
        volLbl.textContent = 'Volume';
        const slider = doc.createElement('input');
        slider.type = 'range';
        slider.min = '0';
        slider.max = '1';
        slider.step = '0.05';
        slider.value = String(Number.isFinite(loop.volume) ? loop.volume : 0.75);
        slider.disabled = readonly;
        slider.setAttribute('aria-label', `Volume for ${loop.label || loop.clip_id} on ${loop.surface_id}`);
        const pct = doc.createElement('span');
        pct.className = 'pct';
        pct.textContent = `${Math.round((Number(slider.value) || 0) * 100)}%`;
        const sendVol = createThrottle(VOLUME_THROTTLE_MS, v => {
          postJson('/api/soundboard/loop/volume', { id: loop.id, volume: v });
        });
        slider.addEventListener('input', () => {
          const v = Math.max(0, Math.min(1, parseFloat(slider.value) || 0));
          pct.textContent = `${Math.round(v * 100)}%`;
          sendVol(v);
        });
        volRow.append(volLbl, slider, pct);

        row.append(top, volRow);
        return row;
      }));
    }

    function refresh() {
      const cap = describeSpeakerCapability(getSoundboard());
      bannerEl.textContent = cap.banner;
      bannerEl.dataset.speakerLayout = cap.layout;
      depthRow.hidden = mode !== 'loops';
      loopModeBtn.setAttribute('aria-pressed', mode === 'loops' ? 'true' : 'false');
      loopModeBtn.classList.toggle('lit', mode === 'loops');
      sfxModeBtn.setAttribute('aria-pressed', mode === 'sfx' ? 'true' : 'false');
      sfxModeBtn.classList.toggle('lit', mode === 'sfx');
      renderPalette();
      renderMap();
      renderActiveLoops();
    }

    loopModeBtn.addEventListener('click', () => {
      mode = 'loops';
      refresh();
    });
    sfxModeBtn.addEventListener('click', () => {
      mode = 'sfx';
      refresh();
    });

    card.append(heading, bannerEl, modeRow, paletteRow, depthRow, mapHost, activeList);
    container.appendChild(card);
    refresh();

    return {
      refresh,
      getMode: () => mode,
      setMode(next) {
        mode = next === 'sfx' ? 'sfx' : 'loops';
        refresh();
      },
      selectClip(id) {
        if (mode === 'sfx') selectedSfx = id;
        else selectedLoop = id;
        renderPalette();
      },
    };
  }

  const api = {
    BANNERS,
    BUILT_IN_LOOPS,
    BUILT_IN_SFX,
    describeSpeakerCapability,
    computeSurfaceUv,
    mountSoundboardPanel,
  };

  root.LumapSoundboard = api;
  if (typeof module !== 'undefined' && module.exports) {
    module.exports = api;
  }
})(typeof globalThis !== 'undefined' ? globalThis : this);
