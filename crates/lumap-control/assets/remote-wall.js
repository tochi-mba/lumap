// lumap phone remote: "On the Wall" spatial map, grouped wall inventory, and contextual
// bottom sheet menu. Loads after remote-pointer.js and before remote-ask.js.
'use strict';

(function initWallInventory(globalScope) {
  const UNDO_MS = 5000;
  const widgetDecks = new Map();

  const wall = {
    selectedSurface: '',
    search: '',
    openKey: null, // `${kind}:${id}`
    openLabel: '',
    openSurface: '',
    leaving: null, // what this phone is taking away itself, so it is not told so
    moveTargetSurface: '',
    undoTimer: null,
  };

  function itemKey(item) {
    return `${item.kind}:${item.id}`;
  }

  function isReadOnly() {
    return state.role === 'guest' || state.role === 'game' || !sync.online;
  }

  function wallSurfaces() {
    if (Array.isArray(state.room_surfaces) && state.room_surfaces.length) {
      return state.room_surfaces;
    }
    const names = state.surface_names || {};
    const ids = Object.keys(names);
    if (!ids.length) return [];
    const w = 1 / ids.length;
    return ids.map((id, idx) => ({
      id,
      name: names[id] || id,
      rect: [idx * w, 0.08, Math.max(0.18, w - 0.02), 0.84],
    }));
  }

  function wallItems() {
    return Array.isArray(state.wall_items) ? state.wall_items : [];
  }

  function showUndoToast(text, onUndo) {
    const box = $('toasts');
    if (!box) return;
    while (box.children.length >= 3) box.children[0].remove();
    const el = document.createElement('div');
    el.className = 'toast';
    const span = document.createElement('span');
    span.textContent = text;
    const undoBtn = document.createElement('button');
    undoBtn.className = 'chip primary toast-undo';
    undoBtn.textContent = 'Undo';
    undoBtn.setAttribute('aria-label', `Undo ${text}`);
    onTap(undoBtn, () => {
      el.remove();
      onUndo();
    });
    el.append(span, undoBtn);
    box.appendChild(el);
    setTimeout(() => el.remove(), UNDO_MS);
  }

  function sendWallAction(payload, targetBtn) {
    if (state.role === 'guest' || state.role === 'game') {
      toast('Room control is restricted on guest links', 'bad');
      return Promise.resolve(false);
    }
    return post('/api/wall/item/action', payload, false, targetBtn);
  }

  function renderWallMap(surfaces, items) {
    const host = $('wall-map');
    const filters = $('wall-map-filters');
    if (!host || !filters) return;

    const allBtn = $('wall-filter-all');
    if (allBtn) {
      setLit(allBtn, !wall.selectedSurface);
    }

    host.hidden = !surfaces.length;
    if (!surfaces.length) {
      host.replaceChildren();
      return;
    }

    syncList(host, surfaces, s => s.id, now => {
      const tile = document.createElement('button');
      const name = document.createElement('span');
      name.className = 'wall-tile-name';
      const badges = document.createElement('div');
      badges.className = 'wall-tile-badges';
      tile.append(name, badges);
      onTap(tile, () => {
        const { id } = now();
        wall.selectedSurface = wall.selectedSurface === id ? '' : id;
        renderWallInventory();
      });
      return tile;
    }, (tile, s) => {
      const r = Array.isArray(s.rect) && s.rect.length >= 4 ? s.rect : [0, 0, 1, 1];
      const active = wall.selectedSurface === s.id;
      setClass(tile, active ? 'wall-tile lit' : 'wall-tile');
      tile.setAttribute('aria-pressed', String(active));
      tile.setAttribute('aria-label', `Filter wall ${s.name || s.id}`);
      tile.style.left = `${Math.max(0, Math.min(0.85, r[0])) * 100}%`;
      tile.style.top = `${Math.max(0, Math.min(0.82, r[1])) * 100}%`;
      tile.style.width = `${Math.max(0.14, Math.min(1, r[2])) * 100}%`;
      tile.style.height = `${Math.max(0.18, Math.min(1, r[3])) * 100}%`;
      setText(tile.children[0], s.name || s.id);
      syncList(tile.children[1], items.filter(it => it.surface_id === s.id), itemKey,
        () => document.createElement('span'), (dot, it) => {
          setClass(dot, `wall-badge ${it.kind}`);
          dot.setAttribute('aria-label', it.label);
        });
    });
  }

  // A wall with nothing on it offers what could go there.
  function makeEmptyWall(surfaceNow) {
    const row = document.createElement('div');
    row.className = 'chips';
    const pinBtn = document.createElement('button');
    pinBtn.className = 'chip';
    pinBtn.textContent = '+ Quick Pin';
    onTap(pinBtn, () => post('/api/pins', { surface: surfaceNow().id, text: 'Quick note' }, false, pinBtn));
    const moveBtn = document.createElement('button');
    moveBtn.className = 'chip';
    moveBtn.textContent = '+ Move something here';
    onTap(moveBtn, () => {
      wall.moveTargetSurface = surfaceNow().id;
      const first = wallItems()[0];
      if (first) openItemSheet(first);
    });
    row.append(pinBtn, moveBtn);
    return row;
  }

  function makeWallRow(now) {
    const row = document.createElement('button');
    row.className = 'wall-row';
    const main = document.createElement('div');
    main.className = 'wall-row-main';
    const label = document.createElement('span');
    label.className = 'wall-row-label';
    main.append(document.createElement('span'), label);
    const pills = document.createElement('div');
    pills.className = 'wall-row-pills';
    const chev = document.createElement('span');
    chev.className = 'muted';
    chev.textContent = '>';
    row.append(main, pills, chev);
    onTap(row, () => openItemSheet(now()));
    return row;
  }

  function drawWallRow(row, item) {
    row.setAttribute('aria-label', `${item.label} on ${item.surface_name || item.surface_id}`);
    row.disabled = !sync.online;
    const [badge, label] = row.children[0].children;
    setClass(badge, `wall-badge ${item.kind}`);
    setText(label, item.label || item.id);
    const pills = (Array.isArray(item.status_pills) ? item.status_pills : []).slice(0, 3);
    syncList(row.children[1], pills, text => text, () => {
      const pill = document.createElement('span');
      pill.className = 'wall-pill';
      return pill;
    }, setText);
  }

  function renderWallGroups(surfaces, items) {
    const list = $('wall-items-list');
    if (!list) return;
    const query = wall.search.trim().toLowerCase();
    const filtered = items.filter(it => {
      if (wall.selectedSurface && it.surface_id !== wall.selectedSurface) return false;
      if (!query) return true;
      return (it.label || '').toLowerCase().includes(query)
        || (it.surface_name || '').toLowerCase().includes(query)
        || (it.kind || '').toLowerCase().includes(query);
    });

    const groupSurfaces = wall.selectedSurface
      ? surfaces.filter(s => s.id === wall.selectedSurface)
      : surfaces;

    const extras = new Set(filtered.map(i => i.surface_id));
    groupSurfaces.forEach(s => extras.delete(s.id));
    const orderedGroups = [
      ...groupSurfaces,
      ...[...extras].map(id => ({ id, name: id })),
    ];

    if (!orderedGroups.length && !filtered.length) {
      list.replaceChildren();
      if ($('wall-empty')) $('wall-empty').hidden = false;
      return;
    }
    if ($('wall-empty')) $('wall-empty').hidden = true;

    const guest = state.role === 'guest' || state.role === 'game';
    const windows = typeof sharedScreens === 'function' && mayUseWindows() ? sharedScreens() : null;
    syncList(list, orderedGroups, surf => surf.id, () => {
      const group = document.createElement('div');
      group.className = 'wall-group';
      return group;
    }, (group, surf) => {
      const here = filtered.filter(it => it.surface_id === surf.id);
      const shown = (windows || []).filter(s => (s.surfaces || []).includes(surf.id)
        && (!query || (s.name || '').toLowerCase().includes(query)));
      const on = [...here, ...shown.map(s => ({ ...s, window: true }))];
      const rows = [{ title: surf.name || surf.id }, ...(on.length ? on : [{ empty: true, id: surf.id }])];
      const keyOf = row => {
        if (row.window) return `window:${row.id}`;
        if (row.kind) return itemKey(row);
        return row.empty ? 'empty' : 'title';
      };
      syncList(group, rows, keyOf, (now, row) => {
        if (row.window) return makeWindowRow(now);
        if (row.kind) return makeWallRow(now);
        if (row.empty) return makeEmptyWall(now);
        const title = document.createElement('div');
        title.className = 'wall-group-title';
        return title;
      }, (el, row) => {
        if (row.window) drawWindowRow(el, row);
        else if (row.kind) drawWallRow(el, row);
        else if (!row.empty) setText(el, row.title);
        else {
          el.children[1].hidden = !items.length;
          if (windows && !el.children[2]) {
            const pageBtn = document.createElement('button');
            pageBtn.className = 'chip';
            pageBtn.textContent = '+ Web page';
            onTap(pageBtn, () => startPage({ surface: el.liveItem.id }));
            el.appendChild(pageBtn);
          }
          Array.from(el.children).forEach(btn => { btn.disabled = guest || !sync.online; });
        }
      });
    });
  }

  function renderWidgetSlot(item) {
    const slot = $('sheet-widget-slot');
    if (!slot) return;
    const wk = item.widget_kind || '';
    if ((!wk && !item.widget_deck) || item.kind !== 'piece') {
      slot.hidden = true;
      slot.removeAttribute('data-widget-kind');
      slot.removeAttribute('data-item-id');
      slot.liveLooks = undefined;
      slot.replaceChildren();
      return;
    }
    slot.hidden = false;
    slot.setAttribute('data-widget-kind', wk || 'generic');
    slot.setAttribute('data-item-id', item.id);
    // Built again only when the widget says something new, and never under a finger.
    const looks = JSON.stringify([item, isReadOnly()]);
    if (slot.liveLooks === looks || (sheet.el && holdsNode(slot, press.on))) {
      press.waiting = press.waiting || slot.liveLooks !== looks;
      return;
    }
    slot.liveLooks = looks;
    const custom = widgetDecks.get(wk);
    if (typeof custom === 'function') {
      custom(slot, item, sendWallAction);
      return;
    }
    if (item.widget_deck && globalThis.LumapCast && typeof globalThis.LumapCast.renderWidgetDeckSheet === 'function') {
      globalThis.LumapCast.renderWidgetDeckSheet(document, slot, item.widget_deck, {
        onAction: (_id, act) => sendWallAction({
          kind: item.kind,
          id: item.id,
          action: 'widget_action',
          widget_action: act?.id || String(act || ''),
        }),
        onVolume: (_id, v) => sendWallAction({ kind: 'piece', id: item.id, action: 'audio_volume', volume: Number(v) / 100 }),
        onPreset: (_id, preset) => sendWallAction({ kind: 'piece', id: item.id, action: 'audio_preset', preset: String(preset).toLowerCase() }),
      });
      return;
    }
    const head = document.createElement('h3');
    head.textContent = 'Quick widget controls';
    const row = document.createElement('div');
    row.className = 'chips';
    if (wk === 'timer_pomodoro' || wk === 'audio_scope') {
      const toggle = document.createElement('button');
      toggle.className = 'chip';
      toggle.textContent = 'Play / Pause';
      onTap(toggle, () => setParam(`/source/${item.id}/paused`, false, toggle));
      row.appendChild(toggle);
    }
    if (wk === 'clock' || item.is_clock) {
      const chime = document.createElement('button');
      chime.className = 'chip';
      chime.textContent = 'Ring chime';
      onTap(chime, () => sendWallAction({ kind: 'piece', id: item.id, action: 'test_chime' }, chime));
      row.appendChild(chime);
    }
    slot.replaceChildren(head, row);
    if (row.children.length === 0) slot.hidden = true;
  }

  // The buttons of a sheet, each `{name, text, act(item, button)}` with `cls`, `lit` and
  // `offline` (works without lumap's leave). The item handed to `act` is the live one.
  function syncActions(host, actions, readonly) {
    syncList(host, actions, a => a.name, now => {
      const btn = document.createElement('button');
      onTap(btn, () => {
        const item = currentOpenItem();
        if (item) now().act(item, btn);
      });
      return btn;
    }, (btn, a) => {
      if (btn.dataset.tapId === undefined) setClass(btn, a.cls || 'chip');
      if (a.lit !== undefined) setLit(btn, !!a.lit);
      setButtonText(btn, a.text);
      btn.disabled = readonly && !a.offline;
    });
  }

  function togglePinned(item, btn) {
    sendWallAction({ kind: 'follower', id: item.id, action: item.pinned ? 'unpin' : 'pin' }, btn);
  }

  function toggleVisible(item, btn) {
    const nextVis = !item.visible;
    const visibleFollowers = wallItems().filter(x => x.kind === 'follower' && x.visible);
    const hidingLastFollower = item.kind === 'follower' && !nextVis && visibleFollowers.length <= 1;
    sendWallAction({
      kind: item.kind, id: item.id, action: nextVis ? 'show' : 'hide', visible: nextVis,
    }, btn).then(ok => {
      if (ok && hidingLastFollower) {
        showUndoToast(`Hid ${item.label || item.id}`, () => {
          sendWallAction({ kind: 'follower', id: item.id, action: 'show', visible: true });
        });
      }
    });
  }

  async function takeWithMe(item) {
    const pocketApi = globalThis.LumapPocket;
    const widget = item.widget_kind;
    const kind = item.kind !== 'piece'
      ? item.kind
      : ['checklist', 'cast_link', 'web_link'].includes(widget) ? widget : 'media';
    await pocketApi.pullItem({ kind, id: item.id }, {
      fetch: pageFetch,
      onToast: toast,
    });
    renderPocketList();
  }

  function removeItem(item, btn) {
    wall.leaving = itemKey(item);
    sendWallAction({ kind: item.kind, id: item.id, action: 'remove' }, btn).then(ok => {
      if (ok) closeItemSheet();
      else wall.leaving = null;
    });
  }

  const COMPANION_ACTIONS = [
    ['Move beside me', 'move_beside_me'],
    ['Look at me', 'look_at_me'],
    ['Quiet 1h', 'quiet_1h'],
    ['Open One-Box', 'open_one_box'],
  ];

  function specialActions(item) {
    const actions = [];
    const send = (kind, verb) => (it, btn) => sendWallAction({ kind, id: it.id, action: verb }, btn);
    if (item.kind === 'wall_button') {
      const enabled = item.button_enabled !== false;
      actions.push({ name: 'press', text: 'Press button', cls: 'primary chip', act: send('wall_button', 'press') });
      actions.push({ name: 'enable', text: enabled ? 'Disable' : 'Enable', act: send('wall_button', enabled ? 'disable' : 'enable') });
    } else if (item.kind === 'companion') {
      COMPANION_ACTIONS.forEach(([text, verb]) => actions.push({
        name: verb,
        text,
        act: (_it, btn) => {
          if (verb === 'open_one_box') {
            closeItemSheet();
            switchTab('companion');
          }
          sendWallAction({ kind: 'companion', id: 'companion', action: verb }, btn);
        },
      }));
    }
    const canTake = ['pin', 'piece', 'companion'].includes(item.kind);
    if (canTake && typeof globalThis.LumapPocket?.pullItem === 'function') {
      actions.push({ name: 'take', text: 'Take with me', offline: true, act: takeWithMe });
    }
    if (item.kind === 'piece' || item.kind === 'wall_button') {
      actions.push({ name: 'remove', text: 'Remove', cls: 'chip live', act: removeItem });
    }
    return actions;
  }

  // Someone else took away the note being typed in: the words stay, to copy or to pin again.
  function showGone(gone) {
    const note = $('sheet-gone');
    note.hidden = !gone;
    ['sheet-move-section', 'sheet-pin-zone-row', 'sheet-pin-snooze', 'sheet-pin-dismiss'].forEach(id => { $(id).hidden = gone; });
    setButtonText($('sheet-pin-save'), gone ? 'Pin it again' : 'Save');
    if (!gone) return;
    dropNote(fieldOf($('sheet-pin-text')));
    setText(note, `"${wall.openLabel}" was removed somewhere else. Your words are still here.`);
    ['sheet-pos-drawer', 'sheet-special-actions'].forEach(id => { $(id).hidden = true; });
  }

  function populateItemSheet(item) {
    const surfaces = wallSurfaces();
    const readonly = isReadOnly();
    showGone(false);
    setText($('item-sheet-title'), item.label || item.id);
    $('item-sheet-sub').textContent = `${item.surface_name || item.surface_id} -- ${item.kind.replace('_', ' ')}`;

    // Move to Wall chips
    const moveHost = $('sheet-move-chips');
    if (moveHost) {
      syncList(moveHost, surfaces, s => s.id, now => {
        const btn = document.createElement('button');
        btn.className = 'chip';
        onTap(btn, () => {
          const it = currentOpenItem();
          wall.moveTargetSurface = '';
          if (it) sendWallAction({ kind: it.kind, id: it.id, action: 'move_wall', surface: now().id }, btn);
        });
        return btn;
      }, (btn, s) => {
        const isCurrent = s.id === item.surface_id;
        setLit(btn, isCurrent || wall.moveTargetSurface === s.id);
        setButtonText(btn, s.name || s.id);
        btn.disabled = readonly || isCurrent;
      });
    }

    // Pin / Visibility toggles
    const toggles = $('sheet-toggles');
    if (toggles) {
      const btns = [];
      if (item.kind === 'follower') {
        btns.push({ name: 'pin', text: item.pinned ? 'Pinned here' : 'Auto-follow', lit: item.pinned, act: togglePinned });
      }
      if (item.kind === 'piece' || item.kind === 'follower' || item.kind === 'wall_button') {
        btns.push({ name: 'show', text: item.visible ? 'Shown' : 'Hidden', lit: item.visible, act: toggleVisible });
      }
      syncActions(toggles, btns, readonly);
      $('sheet-toggles-section').hidden = btns.length === 0;
    }

    // Position & size drawer
    const posDrawer = $('sheet-pos-drawer');
    if (posDrawer) {
      posDrawer.hidden = item.kind !== 'piece' && item.kind !== 'pin';
      const dot = $('sheet-nudge-dot');
      if (dot && Array.isArray(item.anchor)) {
        dot.style.left = `${Math.max(0, Math.min(1, item.anchor[0])) * 100}%`;
        dot.style.top = `${Math.max(0, Math.min(1, item.anchor[1])) * 100}%`;
      }
      [...document.querySelectorAll('#sheet-size-chips button'), $('sheet-z-front'), $('sheet-z-back')]
        .filter(Boolean)
        .forEach(b => {
          b.hidden = item.kind !== 'piece';
          b.disabled = readonly;
        });
    }

    // Piece audio & chimes
    const audioSec = $('sheet-audio-section');
    if (audioSec) {
      const hasAudio = item.kind === 'piece';
      audioSec.hidden = !hasAudio;
      if (hasAudio) {
        if ($('sheet-chime-pill')) $('sheet-chime-pill').textContent = item.chime_label || 'Off';
        const muteBtn = $('sheet-audio-mute');
        if (muteBtn) {
          setLit(muteBtn, !!item.audio_muted);
          setButtonText(muteBtn, item.audio_muted ? 'Muted' : 'Mute');
          muteBtn.disabled = readonly;
        }
        if ($('sheet-test-chime')) $('sheet-test-chime').disabled = readonly;
        document.querySelectorAll('#sheet-audio-presets button').forEach(btn => {
          setLit(btn, btn.dataset.preset === item.audio_preset);
          btn.disabled = readonly;
        });
        const vol = Number.isFinite(item.audio_volume) ? item.audio_volume : 0.7;
        if ($('sheet-audio-vol')) {
          showRange('sheet-audio-vol', 'sheet-audio-vol-pct', 'sheet-audio-vol', vol);
          $('sheet-audio-vol').disabled = readonly;
        }
      }
    }

    // Widget quick controls slot
    renderWidgetSlot(item);

    // Memory pin section
    const pinSec = $('sheet-pin-section');
    if (pinSec) {
      const isPin = item.kind === 'pin';
      pinSec.hidden = !isPin;
      if (isPin) {
        const about = { key: itemKey(item), what: 'This note' };
        showField($('sheet-pin-text'), item.pin_text || item.label || '', about);
        showField($('sheet-pin-zone'), item.pin_zone || '', about);
        ['sheet-pin-text', 'sheet-pin-save', 'sheet-pin-zone', 'sheet-pin-snooze', 'sheet-pin-dismiss'].forEach(id => {
          if ($(id)) $(id).disabled = readonly;
        });
      }
    }

    // Special actions (Wall Button, Companion, Remove)
    const spec = $('sheet-special-actions');
    if (spec) {
      const actions = specialActions(item);
      spec.hidden = actions.length === 0;
      syncActions(spec, actions, readonly);
    }
  }

  function openItemSheet(item) {
    if (!item) return;
    if (wall.openKey !== itemKey(item)) holds.delete('sheet-audio-vol');
    wall.openKey = itemKey(item);
    wall.openLabel = item.label || item.id;
    wall.openSurface = item.surface_id;
    wall.leaving = null;
    forgetField($('sheet-pin-text'));
    populateItemSheet(item);
    $('item-sheet-backdrop').hidden = false;
    openSheet($('item-sheet'), $('item-sheet-title'));
  }

  function closeItemSheet() {
    const row = Array.from(document.querySelectorAll('#wall-items-list .wall-row'))
      .find(el => el.dataset.liveKey === wall.openKey);
    wall.openKey = null;
    wall.openLabel = '';
    wall.moveTargetSurface = '';
    forgetField($('sheet-pin-text'));
    $('item-sheet-backdrop').hidden = true;
    closeSheet($('item-sheet'), row || $('wall-filter-all'));
  }

  function currentOpenItem() {
    if (!wall.openKey) return null;
    return wallItems().find(it => itemKey(it) === wall.openKey) || null;
  }

  function renderPocketList() {
    const pocketApi = globalThis.LumapPocket;
    if (!$('pocket-list') || typeof pocketApi?.renderPocket !== 'function') return;
    pocketApi.renderPocket($('pocket-list'), pocketApi.loadPocket(), { doc: document, onToast: toast });
  }

  function renderWallInventory() {
    const card = $('wall-inventory-card');
    if (!card) return;
    const surfaces = wallSurfaces();
    const items = wallItems();

    if ($('wall-offline-note')) $('wall-offline-note').hidden = sync.online;
    card.classList.toggle('dimmed', !sync.online);
    if ($('wall-item-count')) $('wall-item-count').textContent = items.length ? String(items.length) : '';
    if ($('wall-search-row')) $('wall-search-row').hidden = items.length <= 8;

    renderWallMap(surfaces, items);
    renderWallGroups(surfaces, items);
    if (wall.castHandle && typeof wall.castHandle.refresh === 'function') {
      wall.castHandle.refresh();
    }
    if (wall.paletteHandle && typeof wall.paletteHandle.setRole === 'function') {
      wall.paletteHandle.setRole(state.role);
    }
    if (wall.sketchHandle && typeof wall.sketchHandle.refresh === 'function') {
      wall.sketchHandle.refresh(state);
    }
    if (wall.soundboardHandle && typeof wall.soundboardHandle.refresh === 'function') {
      wall.soundboardHandle.refresh(state);
    }
    if (wall.shortcutsHandle && typeof wall.shortcutsHandle.refresh === 'function') {
      wall.shortcutsHandle.refresh();
    }
    if (wall.trackpadHandle && typeof wall.trackpadHandle.applyState === 'function') {
      wall.trackpadHandle.applyState({
        role: state.role,
        screens: state.screens || [],
        room_surfaces: surfaces,
        allow_phone_pointer: Boolean(state.allow_phone_pointer),
        allow_remote_keyboard: Boolean(state.allow_remote_keyboard),
        auto_locked: Boolean(state.auto_locked),
      });
    }
    if (wall.roomWalkHandle) {
      if (typeof wall.roomWalkHandle.setRole === 'function') wall.roomWalkHandle.setRole(state.role);
      if (typeof wall.roomWalkHandle.setSecurePort === 'function') wall.roomWalkHandle.setSecurePort(state.secure_port);
      if (typeof wall.roomWalkHandle.setSurfaces === 'function') wall.roomWalkHandle.setSurfaces(surfaces);
    }
    // Once for every time the page gets in touch: the phone may have been named, paired or
    // forgotten on the computer meanwhile.
    if (wall.identityHandle && sync.online && wall.identityFor !== (sync.clientId || 'page')) {
      wall.identityFor = sync.clientId || 'page';
      wall.identityHandle.load();
    }
    if (globalThis.LumapPocket) {
      renderPocketList();
      if ($('private-inbox-list') && typeof globalThis.LumapPocket.renderPrivateInbox === 'function') {
        const inbox = state.private_inbox || null;
        if ($('private-inbox-toggle')) {
          setLit($('private-inbox-toggle'), Boolean(inbox && inbox.keep_personal));
        }
        globalThis.LumapPocket.renderPrivateInbox($('private-inbox-list'), inbox, state.role, { doc: document });
      }
    }

    // SSE live reconciliation for open bottom sheet
    if (wall.openKey) {
      const live = currentOpenItem();
      if (!live && wall.openKey !== wall.leaving && typedIn($('sheet-pin-text'))) {
        showGone(true);
      } else if (!live) {
        const goneName = wall.openLabel || 'Item';
        const mine = wall.openKey === wall.leaving;
        closeItemSheet();
        if (!mine) toast(`${goneName} was removed`);
      } else {
        wall.openSurface = live.surface_id;
        wall.openLabel = live.label || live.id;
        populateItemSheet(live);
      }
    }
  }

  function bindWallInventory() {
    if ($('wall-filter-all')) {
      onTap($('wall-filter-all'), () => {
        wall.selectedSurface = '';
        renderWallInventory();
      });
    }
    if ($('wall-search')) {
      $('wall-search').addEventListener('input', () => {
        wall.search = $('wall-search').value || '';
        renderWallInventory();
      });
    }
    if ($('item-sheet-close')) onTap($('item-sheet-close'), closeItemSheet);
    if ($('item-sheet-backdrop')) $('item-sheet-backdrop').addEventListener('click', closeItemSheet);
    document.addEventListener('keydown', event => {
      if (event.key === 'Escape' && wall.openKey) closeItemSheet();
    });

    const nudgePad = $('sheet-nudge-pad');
    if (nudgePad) {
      nudgePad.addEventListener('pointerdown', event => {
        const item = currentOpenItem();
        if (!item || isReadOnly()) return;
        const rect = nudgePad.getBoundingClientRect();
        const x = Number(Math.max(0.04, Math.min(0.96, ((event.clientX || 0) - rect.left) / Math.max(40, rect.width))).toFixed(3));
        const y = Number(Math.max(0.04, Math.min(0.96, ((event.clientY || 0) - rect.top) / Math.max(40, rect.height))).toFixed(3));
        sendWallAction({ kind: item.kind, id: item.id, action: 'nudge', x, y });
      });
    }

    document.querySelectorAll('#sheet-size-chips button').forEach(btn => {
      onTap(btn, () => {
        const item = currentOpenItem();
        if (item) sendWallAction({ kind: item.kind, id: item.id, action: 'resize', size: btn.dataset.size }, btn);
      });
    });
    if ($('sheet-z-front')) {
      onTap($('sheet-z-front'), () => {
        const item = currentOpenItem();
        if (item) sendWallAction({ kind: item.kind, id: item.id, action: 'z_front' }, $('sheet-z-front'));
      });
    }
    if ($('sheet-z-back')) {
      onTap($('sheet-z-back'), () => {
        const item = currentOpenItem();
        if (item) sendWallAction({ kind: item.kind, id: item.id, action: 'z_back' }, $('sheet-z-back'));
      });
    }

    if ($('sheet-audio-mute')) {
      onTap($('sheet-audio-mute'), () => {
        const item = currentOpenItem();
        if (item) sendWallAction({ kind: 'piece', id: item.id, action: 'audio_mute', muted: !item.audio_muted }, $('sheet-audio-mute'));
      });
    }
    if ($('sheet-test-chime')) {
      onTap($('sheet-test-chime'), () => {
        const item = currentOpenItem();
        if (item) sendWallAction({ kind: 'piece', id: item.id, action: 'test_chime' }, $('sheet-test-chime'));
      });
    }
    document.querySelectorAll('#sheet-audio-presets button').forEach(btn => {
      onTap(btn, () => {
        const item = currentOpenItem();
        if (item) sendWallAction({ kind: 'piece', id: item.id, action: 'audio_preset', preset: btn.dataset.preset }, btn);
      });
    });
    if ($('sheet-audio-vol')) {
      bindRange($('sheet-audio-vol'), 'sheet-audio-vol', $('sheet-audio-vol-pct'), v => {
        const item = currentOpenItem();
        if (item) sendWallAction({ kind: 'piece', id: item.id, action: 'audio_volume', volume: v });
      });
    }

    if ($('sheet-pin-save')) {
      onTap($('sheet-pin-save'), () => {
        const item = currentOpenItem();
        const text = ($('sheet-pin-text')?.value || '').trim();
        if (item && text) {
          sentField($('sheet-pin-text'));
          sendWallAction({ kind: 'pin', id: item.id, action: 'edit_text', text }, $('sheet-pin-save'));
        } else if (text && wall.openKey) {
          post('/api/pins', { surface: wall.openSurface, text }, false, $('sheet-pin-save'))
            .then(ok => { if (ok) closeItemSheet(); });
        }
      });
    }
    if ($('sheet-pin-zone')) {
      $('sheet-pin-zone').addEventListener('change', () => {
        const item = currentOpenItem();
        if (item) sendWallAction({ kind: 'pin', id: item.id, action: 'set_zone', zone: $('sheet-pin-zone').value || null });
      });
    }
    if ($('sheet-pin-snooze')) {
      onTap($('sheet-pin-snooze'), () => {
        const item = currentOpenItem();
        if (item) sendWallAction({ kind: 'pin', id: item.id, action: 'snooze', minutes: 15 }, $('sheet-pin-snooze'));
      });
    }
    if ($('sheet-pin-dismiss')) {
      onTap($('sheet-pin-dismiss'), () => {
        const item = currentOpenItem();
        if (!item) return;
        const label = item.label || item.id;
        wall.leaving = itemKey(item);
        sendWallAction({ kind: 'pin', id: item.id, action: 'dismiss' }, $('sheet-pin-dismiss')).then(ok => {
          if (ok) {
            closeItemSheet();
            showUndoToast(`Dismissed "${label}"`, () => {
              sendWallAction({ kind: 'pin', id: item.id, action: 'undo_dismiss' });
            });
          }
        });
      });
    }

    // Save room atmosphere inline control
    if ($('ambient-save-atmo-btn')) {
      onTap($('ambient-save-atmo-btn'), () => {
        const nameEl = $('ambient-save-atmo-name');
        const subEl = $('ambient-save-atmo-submit');
        if (!nameEl || !subEl) return;
        const show = nameEl.hidden;
        nameEl.hidden = !show;
        subEl.hidden = !show;
      });
    }
    if ($('ambient-save-atmo-submit')) {
      onTap($('ambient-save-atmo-submit'), async () => {
        const nameEl = $('ambient-save-atmo-name');
        const name = (nameEl?.value || '').trim();
        if (!name) return;
        const ok = await post('/api/ambient/atmospheres/save', { name }, false, $('ambient-save-atmo-submit'));
        if (ok && nameEl) {
          nameEl.value = '';
          nameEl.hidden = true;
          if ($('ambient-save-atmo-submit')) $('ambient-save-atmo-submit').hidden = true;
        }
      });
    }

    const castSlot = $('cast-panel-slot');
    if (castSlot && !wall.castHandle && globalThis.LumapCast && typeof globalThis.LumapCast.mountCastPanel === 'function') {
      wall.castHandle = globalThis.LumapCast.mountCastPanel(castSlot, {
        doc: document,
        fetchImpl: pageFetch,
        ask: askLumap,
        getSurfaces: wallSurfaces,
        getAimSurface: () => (state.phone_pointers || []).find(p => p.active && p.aim_surface_id)?.aim_surface_id || (wallSurfaces()[0]?.id || ''),
        onToast: toast,
        // The link itself on the wall, not its code (remote-window.js).
        canOpenPage: () => typeof mayUseWindows === 'function' && mayUseWindows(),
        openPage: (link, surface) => startPage({ link, surface }),
      });
    }
    const palSlot = $('palette-sampler-mount');
    if (palSlot && !wall.paletteHandle && globalThis.LumapPalette && typeof globalThis.LumapPalette.mountPaletteSampler === 'function') {
      wall.paletteHandle = globalThis.LumapPalette.mountPaletteSampler(palSlot, {
        role: state.role,
        toast,
      });
    }
    const sketchSlot = $('sketchpad-panel-slot');
    if (sketchSlot && !wall.sketchHandle && globalThis.LumapSketchpad && typeof globalThis.LumapSketchpad.mountSketchpadPanel === 'function') {
      wall.sketchHandle = globalThis.LumapSketchpad.mountSketchpadPanel(sketchSlot, {
        doc: document,
        getState: () => state,
        party: () => sync.party,
        toast,
      });
    }
    const sbSlot = $('soundboard-panel-slot');
    if (sbSlot && !wall.soundboardHandle && globalThis.LumapSoundboard && typeof globalThis.LumapSoundboard.mountSoundboardPanel === 'function') {
      wall.soundboardHandle = globalThis.LumapSoundboard.mountSoundboardPanel(sbSlot, {
        doc: document,
        getState: () => state,
        getSurfaces: wallSurfaces,
        getSoundboard: () => state.soundboard || {},
        onToast: toast,
        isReadOnly: () => state.role === 'guest' || state.role === 'game' || !sync.online,
      });
    }
    const scSlot = $('shortcuts-panel-slot');
    if (scSlot && !wall.shortcutsHandle && globalThis.LumapShortcuts && typeof globalThis.LumapShortcuts.mountShortcutsPanel === 'function') {
      wall.shortcutsHandle = globalThis.LumapShortcuts.mountShortcutsPanel(scSlot, {
        doc: document,
        getState: () => state,
        getShortcuts: () => state.shortcuts || [],
        onToast: toast,
      });
    }
    const idSlot = $('phone-identity-slot');
    if (idSlot && !wall.identityHandle && globalThis.LumapRoomWalk && typeof globalThis.LumapRoomWalk.mountPhoneIdentity === 'function') {
      wall.identityHandle = globalThis.LumapRoomWalk.mountPhoneIdentity(idSlot, {
        document,
        fetch: pageFetch,
        toast,
        pair: pairWith,
        onPaired: () => connect(), // the stream has to be opened again under the new name
        onChange: () => renderCompanion(),
      });
    }
    const rwSlot = $('room-walk-slot');
    if (rwSlot && !wall.roomWalkHandle && globalThis.LumapRoomWalk && typeof globalThis.LumapRoomWalk.mountRoomWalk === 'function') {
      wall.roomWalkHandle = globalThis.LumapRoomWalk.mountRoomWalk(rwSlot, {
        document,
        window: globalThis,
        fetch: pageFetch,
        toast,
        role: state.role,
        securePort: state.secure_port,
        surfaces: wallSurfaces(),
      });
    }
    const tpSlot = $('trackpad-panel-slot');
    if (tpSlot && !wall.trackpadHandle && globalThis.LumapTrackpad && typeof globalThis.LumapTrackpad.mountTrackpadPanel === 'function') {
      wall.trackpadHandle = globalThis.LumapTrackpad.mountTrackpadPanel(tpSlot, {
        document,
        window: globalThis,
        fetch: pageFetch,
        initialState: {
          role: state.role,
          screens: state.screens || [],
          room_surfaces: wallSurfaces(),
          allow_phone_pointer: Boolean(state.allow_phone_pointer),
          allow_remote_keyboard: Boolean(state.allow_remote_keyboard),
          auto_locked: Boolean(state.auto_locked),
        },
        toast,
      });
    }
    if ($('private-inbox-toggle')) {
      onTap($('private-inbox-toggle'), () => {
        const next = !(state.private_inbox && state.private_inbox.keep_personal);
        post('/api/second-screen/privacy', { keep_personal: next }, false, $('private-inbox-toggle'));
      });
    }
    if ($('private-inbox-clear') && globalThis.LumapPocket) {
      onTap($('private-inbox-clear'), () => {
        post('/api/second-screen/clear', {}, false, $('private-inbox-clear'));
        if ($('private-inbox-list')) {
          globalThis.LumapPocket.renderPrivateInbox(
            $('private-inbox-list'),
            { keep_personal: Boolean(state.private_inbox && state.private_inbox.keep_personal), notes: [] },
            state.role,
            { doc: document },
          );
        }
      });
    }
  }

  function installStateHooks() {
    if (globalScope.__lumapWallStateHooked) return;
    globalScope.__lumapWallStateHooked = true;
    state.room_surfaces = state.room_surfaces || [];
    state.wall_items = state.wall_items || [];
    state.phone_pointers = state.phone_pointers || [];
    if (typeof globalScope.applyState === 'function') {
      const origApplyState = globalScope.applyState;
      globalScope.applyState = function wrappedApplyState(s) {
        state.room_surfaces = (s && s.room_surfaces) || [];
        state.wall_items = (s && s.wall_items) || [];
        state.phone_pointers = (s && s.phone_pointers) || [];
        if (s && s.sketch !== undefined) state.sketch = s.sketch;
        if (s && s.soundboard !== undefined) state.soundboard = s.soundboard;
        if (s && s.shortcuts !== undefined) state.shortcuts = s.shortcuts;
        if (s && s.private_inbox !== undefined) state.private_inbox = s.private_inbox;
        if (s && s.screens !== undefined) state.screens = s.screens;
        if (s && s.allow_phone_pointer !== undefined) state.allow_phone_pointer = s.allow_phone_pointer;
        if (s && s.allow_remote_keyboard !== undefined) state.allow_remote_keyboard = s.allow_remote_keyboard;
        if (s && s.auto_locked !== undefined) state.auto_locked = s.auto_locked;
        return origApplyState.call(this, s);
      };
    }
    if (typeof globalScope.applyPatch === 'function') {
      const origApplyPatch = globalScope.applyPatch;
      globalScope.applyPatch = function wrappedApplyPatch(patch) {
        const set = (patch && patch.set) || {};
        if (Object.prototype.hasOwnProperty.call(set, 'room_surfaces')) state.room_surfaces = set.room_surfaces || [];
        if (Object.prototype.hasOwnProperty.call(set, 'wall_items')) state.wall_items = set.wall_items || [];
        if (Object.prototype.hasOwnProperty.call(set, 'phone_pointers')) state.phone_pointers = set.phone_pointers || [];
        if (Object.prototype.hasOwnProperty.call(set, 'sketch')) state.sketch = set.sketch;
        if (Object.prototype.hasOwnProperty.call(set, 'soundboard')) state.soundboard = set.soundboard;
        if (Object.prototype.hasOwnProperty.call(set, 'shortcuts')) state.shortcuts = set.shortcuts;
        if (Object.prototype.hasOwnProperty.call(set, 'private_inbox')) state.private_inbox = set.private_inbox;
        if (Object.prototype.hasOwnProperty.call(set, 'screens')) state.screens = set.screens;
        if (Object.prototype.hasOwnProperty.call(set, 'allow_phone_pointer')) state.allow_phone_pointer = set.allow_phone_pointer;
        if (Object.prototype.hasOwnProperty.call(set, 'allow_remote_keyboard')) state.allow_remote_keyboard = set.allow_remote_keyboard;
        if (Object.prototype.hasOwnProperty.call(set, 'auto_locked')) state.auto_locked = set.auto_locked;
        return origApplyPatch.call(this, patch);
      };
    }
  }
  installStateHooks();

  const api = {
    openById(id) {
      const found = wallItems().find(it => it.id === id);
      if (found) openItemSheet(found);
      return !!found;
    },
    close: closeItemSheet,
    // Whether lumap knows this phone by name: true, false, or null while it has not said.
    phoneKnown: () => (wall.identityHandle ? wall.identityHandle.known() : null),
    registerWidgetDeck(kind, fn) {
      if (typeof kind === 'string' && typeof fn === 'function') widgetDecks.set(kind, fn);
    },
  };
  globalScope.lumapWallMenu = api;
  if (typeof window !== 'undefined') window.lumapWallMenu = api;
  globalScope.renderWallInventory = renderWallInventory;
  globalScope.bindWallInventory = bindWallInventory;
})(globalThis);
