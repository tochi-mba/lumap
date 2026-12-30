// lumap Phone Remote: Offline "Phone Pocket" ("Take with me"), Private Second Screen
// (owner inbox + per-seat party hands), and Phones-as-Players touch pad (30 Hz coalesced
// drag with monotonic seq, 2 Hz heartbeat, per-game pad kinds, and guest control isolation).
// Safe DOM construction only (textContent, createElement, replaceChildren).
(function initLumapPocketAndPlayers(globalScope) {
  'use strict';

  // remote-live.js leaves a list alone while it would look the same or has a finger on it.
  const redraw = (host, looks, make) => (typeof globalThis.redrawList === 'function'
    ? globalThis.redrawList(host, looks, make)
    : host.replaceChildren(...make()));

  const POCKET_KEY = 'lumap.phone_pocket.v1';
  const DRAG_HZ_MS = 33; // 30 Hz max coalesced touch send rate
  const HEARTBEAT_MS = 500; // 2 Hz keepalive while playing
  const MAX_POCKET_ITEMS = 100;

  let memoryPocket = [];

  // ---- Strict URL sanitizer (http:// and https:// only) ----------------------------------

  function sanitizeUrl(raw) {
    if (typeof raw !== 'string') return null;
    const trimmed = raw.trim();
    if (!trimmed) return null;
    if (/[\s\u0000-\u001f\u007f]/.test(trimmed)) return null;
    const lower = trimmed.toLowerCase();
    if (!lower.startsWith('http://') && !lower.startsWith('https://')) return null;
    const rest = lower.replace(/^https?:\/\//, '');
    const authority = rest.split(/[/?#]/)[0] || '';
    const host = (authority.includes('@') ? authority.split('@').pop() : authority).split(':')[0] || '';
    if (!host || host.startsWith('.') || host.includes('..')) return null;
    return trimmed;
  }

  // ---- Offline Phone Pocket (localStorage) -----------------------------------------------

  function getStorage(storageOverride) {
    if (storageOverride) return storageOverride;
    try {
      if (typeof globalScope.localStorage !== 'undefined') return globalScope.localStorage;
    } catch (_e) { /* private mode or unavailable */ }
    return null;
  }

  function loadPocket(storageOverride) {
    const store = getStorage(storageOverride);
    if (!store) return memoryPocket.slice();
    try {
      const raw = store.getItem(POCKET_KEY);
      if (!raw) return [];
      const parsed = JSON.parse(raw);
      if (!Array.isArray(parsed)) return [];
      return parsed
        .filter(item => item && typeof item === 'object' && typeof item.id === 'string')
        .map(item => ({
          id: String(item.id),
          title: String(item.title || 'Saved item'),
          body: String(item.body || ''),
          url: sanitizeUrl(item.url),
          source_wall: String(item.source_wall || ''),
          captured_at: Number(item.captured_at || 0),
          kind: String(item.kind || 'pin'),
          archived: Boolean(item.archived),
        }));
    } catch (_e) {
      return [];
    }
  }

  function savePocket(items, storageOverride) {
    const clean = (Array.isArray(items) ? items : []).slice(0, MAX_POCKET_ITEMS).map(item => ({
      id: String(item.id || `pkt-${Date.now()}`),
      title: String(item.title || 'Saved item'),
      body: String(item.body || ''),
      url: sanitizeUrl(item.url),
      source_wall: String(item.source_wall || ''),
      captured_at: Number(item.captured_at || Math.floor(Date.now() / 1000)),
      kind: String(item.kind || 'pin'),
      archived: Boolean(item.archived),
    }));
    memoryPocket = clean;
    const store = getStorage(storageOverride);
    if (store) {
      try { store.setItem(POCKET_KEY, JSON.stringify(clean)); } catch (_e) { /* quota */ }
    }
    return clean;
  }

  function addPacket(packet, storageOverride) {
    if (!packet || typeof packet !== 'object') return loadPocket(storageOverride);
    const id = String(packet.id || `pkt-${Date.now()}`);
    const entry = {
      id,
      title: String(packet.title || 'Saved item'),
      body: String(packet.body || ''),
      url: sanitizeUrl(packet.url),
      source_wall: String(packet.source_wall || 'Wall'),
      captured_at: Number(packet.captured_at || Math.floor(Date.now() / 1000)),
      kind: String(packet.kind || 'pin'),
      archived: false,
    };
    const existing = loadPocket(storageOverride).filter(it => it.id !== id);
    return savePocket([entry, ...existing], storageOverride);
  }

  function archiveItem(id, storageOverride) {
    const next = loadPocket(storageOverride).map(it => (it.id === id ? { ...it, archived: true } : it));
    return savePocket(next, storageOverride);
  }

  function clearPocket(onlyArchived, storageOverride) {
    if (onlyArchived) {
      return savePocket(loadPocket(storageOverride).filter(it => !it.archived), storageOverride);
    }
    return savePocket([], storageOverride);
  }

  function notifyUser(text, kind) {
    if (typeof globalScope.toast === 'function') globalScope.toast(text, kind);
  }

  async function copyItem(item) {
    const safeUrl = sanitizeUrl(item.url);
    const lines = [item.title, item.body, safeUrl].filter(Boolean);
    const text = lines.join('\n');
    try {
      if (globalScope.navigator && globalScope.navigator.clipboard && typeof globalScope.navigator.clipboard.writeText === 'function') {
        await globalScope.navigator.clipboard.writeText(text);
        notifyUser('Copied to clipboard');
        return true;
      }
    } catch (_e) { /* clipboard denied */ }
    notifyUser('Copy ready');
    return false;
  }

  async function shareItem(item) {
    const safeUrl = sanitizeUrl(item.url);
    if (globalScope.navigator && typeof globalScope.navigator.share === 'function') {
      const payload = { title: item.title || 'lumap note', text: item.body || '' };
      if (safeUrl) payload.url = safeUrl;
      try {
        await globalScope.navigator.share(payload);
        return true;
      } catch (_e) {
        return false;
      }
    }
    return copyItem(item);
  }

  function openItem(item) {
    const safeUrl = sanitizeUrl(item.url);
    if (!safeUrl) {
      notifyUser('Blocked unsafe link', 'bad');
      return false;
    }
    if (typeof globalScope.open === 'function') {
      globalScope.open(safeUrl, '_blank', 'noopener,noreferrer');
    }
    return true;
  }

  async function pullItem(req, options = {}) {
    const fetchFn = options.fetch || globalScope.fetch;
    if (typeof fetchFn !== 'function') return { ok: false, error: 'fetch unavailable' };
    const body = {
      kind: req.kind || undefined,
      id: req.id || undefined,
      dismiss_pin_after_take: Boolean(req.dismiss_pin_after_take),
    };
    let res;
    try {
      res = await fetchFn('/api/pocket/pull', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(body),
      });
    } catch (_e) {
      notifyUser('Offline -- saved items remain in Phone Pocket', 'bad');
      return { ok: false, error: 'network error' };
    }
    let data = null;
    try { data = await res.json(); } catch (_e) { data = null; }
    if (!res.ok || !data || !data.packet) {
      const err = (data && data.error) || 'Could not save to Phone Pocket';
      notifyUser(err, 'bad');
      return { ok: false, error: err };
    }
    const items = addPacket(data.packet, options.storage);
    if (options.container && options.doc) {
      renderPocket(options.container, items, options);
    }
    notifyUser('Saved to Phone Pocket');
    return { ok: true, packet: data.packet, dismissed_pin: Boolean(data.dismissed_pin), items };
  }

  // ---- Safe DOM rendering for Phone Pocket -----------------------------------------------

  function mkBtn(doc, label, aria, cls, handler) {
    const btn = doc.createElement('button');
    btn.className = cls || 'chip';
    btn.textContent = label;
    btn.setAttribute('aria-label', aria);
    btn.addEventListener('click', handler);
    return btn;
  }

  function renderPocket(container, itemsOverride, options = {}) {
    const doc = options.doc || globalScope.document;
    if (!container || !doc) return;
    const all = Array.isArray(itemsOverride) ? itemsOverride : loadPocket(options.storage);
    const active = all.filter(it => !it.archived);
    if (!active.length) {
      const empty = doc.createElement('div');
      empty.className = 'empty';
      empty.textContent = 'Nothing here yet. Open something on a wall and choose Take with me.';
      redraw(container, 'none', () => [empty]);
      return;
    }
    redraw(container, JSON.stringify(active), () => pocketNodes(doc, container, active, options));
  }

  function pocketNodes(doc, container, active, options) {
    const cards = active.map(item => {
      const card = doc.createElement('div');
      card.className = 'pocket-item';
      card.dataset.pocketId = item.id;

      const head = doc.createElement('div');
      head.className = 'pocket-item-head';
      const title = doc.createElement('strong');
      title.textContent = item.title || 'Saved item';
      const meta = doc.createElement('small');
      meta.className = 'muted';
      meta.textContent = [item.kind, item.source_wall].filter(Boolean).join(' -- ');
      head.append(title, meta);

      const body = doc.createElement('p');
      body.className = 'pocket-item-body';
      body.textContent = item.body || '';

      const actions = doc.createElement('div');
      actions.className = 'chips pocket-actions';
      actions.appendChild(mkBtn(doc, 'Copy', `Copy ${item.title}`, 'chip', () => copyItem(item)));

      const safeUrl = sanitizeUrl(item.url);
      if (safeUrl) {
        const link = doc.createElement('a');
        link.className = 'chip';
        link.href = safeUrl;
        link.target = '_blank';
        link.rel = 'noopener noreferrer';
        link.textContent = 'Open link';
        link.setAttribute('aria-label', `Open link for ${item.title}`);
        actions.appendChild(link);
      }

      actions.appendChild(mkBtn(doc, 'Share', `Share ${item.title}`, 'chip', () => shareItem(item)));
      actions.appendChild(mkBtn(doc, 'Archive', `Archive ${item.title}`, 'chip', () => {
        const updated = archiveItem(item.id, options.storage);
        renderPocket(container, updated, options);
      }));

      card.append(head, body, actions);
      return card;
    });

    const clearRow = doc.createElement('div');
    clearRow.className = 'chips pocket-footer';
    clearRow.appendChild(mkBtn(doc, 'Clear Pocket', 'Clear all saved items from Phone Pocket', 'chip danger', () => {
      const updated = clearPocket(false, options.storage);
      renderPocket(container, updated, options);
    }));
    return [...cards, clearRow];
  }

  // ---- Private Second Screen rendering (owner inbox & per-seat player hand) --------------

  function isOwnerRoomRole(role) {
    return role === 'full' || role === 'room';
  }

  function renderPrivateInbox(container, inboxData, role, options = {}) {
    const doc = options.doc || globalScope.document;
    if (!container || !doc) return;
    if (!isOwnerRoomRole(role)) {
      container.hidden = true;
      container.replaceChildren();
      return;
    }
    container.hidden = false;
    const notes = inboxData && Array.isArray(inboxData.notes) ? inboxData.notes : [];
    if (!notes.length) {
      const empty = doc.createElement('div');
      empty.className = 'empty';
      empty.textContent = inboxData && inboxData.keep_personal
        ? 'Personal messages and full answers appear here only, not on the walls.'
        : 'Turn on Keep personal messages here, and they stay off the walls.';
      container.replaceChildren(empty);
      return;
    }
    const rows = notes.map(n => {
      const row = doc.createElement('div');
      row.className = 'private-note';
      const title = doc.createElement('strong');
      title.textContent = n.title || n.topic || 'Private note';
      const body = doc.createElement('p');
      body.textContent = n.body || '';
      row.append(title, body);
      return row;
    });
    container.replaceChildren(...rows);
  }

  function renderPlayerPrivateHand(container, hand, activeSeat, role, options = {}) {
    const doc = options.doc || globalScope.document;
    if (!container || !doc) return;
    const allowedRole = role === 'full' || role === 'guest' || role === 'game';
    if (!allowedRole || !hand || typeof hand.seat !== 'number' || hand.seat !== activeSeat) {
      container.hidden = true;
      container.replaceChildren();
      return;
    }
    container.hidden = false;
    const nodes = [];
    if (hand.hidden_role) {
      const badge = doc.createElement('div');
      badge.className = 'role-tag';
      badge.textContent = `Secret role: ${hand.hidden_role}`;
      nodes.push(badge);
    }
    if (hand.prompt) {
      const prompt = doc.createElement('p');
      prompt.className = 'private-prompt';
      prompt.textContent = hand.prompt;
      nodes.push(prompt);
    }
    const cards = Array.isArray(hand.cards) ? hand.cards : [];
    if (cards.length) {
      const deck = doc.createElement('div');
      deck.className = 'chips';
      cards.forEach(card => {
        const btn = doc.createElement('button');
        btn.className = card.selected ? 'chip lit' : 'chip';
        btn.textContent = card.label || card.id || 'Card';
        btn.setAttribute('aria-pressed', String(Boolean(card.selected)));
        if (typeof options.onSelectCard === 'function') {
          btn.addEventListener('click', () => options.onSelectCard(card));
        }
        deck.appendChild(btn);
      });
      nodes.push(deck);
    }
    container.replaceChildren(...nodes);
  }

  // ---- Phones-as-Players Controller (30 Hz drag, seq, 2 Hz heartbeat, vibrate) ----------

  function createPlayerPad(config = {}) {
    const fetchFn = config.fetch || globalScope.fetch;
    const nav = config.navigator || globalScope.navigator;
    const setTimer = config.setTimeout || globalScope.setTimeout;
    const clearTimer = config.clearTimeout || globalScope.clearTimeout;
    const setInt = config.setInterval || globalScope.setInterval;
    const clearInt = config.clearInterval || globalScope.clearInterval;
    const nowFn = config.now || (() => Date.now());
    // The Party's over count the page was given; sent with every join and packet so lumap
    // drops one from a party that has ended.
    const partyFn = typeof config.party === 'function' ? config.party : () => null;
    const stamped = body => {
      const party = partyFn();
      return typeof party === 'number' ? { ...body, party } : body;
    };

    // lumap drops a packet numbered lower than the last. The clock keeps a page opened again, and
    // a second tab of the same phone, counting on from there.
    let seq = 0;
    const nextSeq = () => {
      seq = Math.max(seq + 1, nowFn());
      return seq;
    };
    let lastDragAt = -Infinity;
    let dragTimer = null;
    let pendingDrag = null;
    let hbTimer = null;
    let activeSeat = null;
    let dragging = false;
    let dragOrigin = null;

    function vibrate(pattern) {
      if (!nav || typeof nav.vibrate !== 'function') return false;
      if (nav.userActivation && !nav.userActivation.hasBeenActive) return false;
      try {
        nav.vibrate(pattern);
        return true;
      } catch (_e) {
        return false;
      }
    }

    async function sendPacket(payload) {
      if (typeof fetchFn !== 'function') return false;
      const packet = stamped({ ...payload, seq: nextSeq() });
      try {
        const res = await fetchFn('/api/game/input', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(packet),
        });
        return Boolean(res && res.ok);
      } catch (_e) {
        return false;
      }
    }

    function flushDrag() {
      if (dragTimer !== null) {
        clearTimer(dragTimer);
        dragTimer = null;
      }
      if (!pendingDrag) return;
      const payload = pendingDrag;
      pendingDrag = null;
      lastDragAt = nowFn();
      sendPacket(payload);
    }

    function sendCoalescedMove(payload) {
      const elapsed = nowFn() - lastDragAt;
      if (elapsed >= DRAG_HZ_MS && dragTimer === null) {
        lastDragAt = nowFn();
        sendPacket(payload);
        return;
      }
      pendingDrag = payload;
      if (dragTimer === null) {
        const wait = Math.max(0, DRAG_HZ_MS - elapsed);
        dragTimer = setTimer(() => {
          dragTimer = null;
          flushDrag();
        }, wait);
      }
    }

    function pointerDown(x, y, rect) {
      dragging = true;
      dragOrigin = { x, y };
      vibrate(8);
      const nx = rect && rect.width > 0 ? Math.min(1, Math.max(0, (x - rect.left) / rect.width)) : 0.5;
      const ny = rect && rect.height > 0 ? Math.min(1, Math.max(0, (y - rect.top) / rect.height)) : 0.5;
      sendCoalescedMove({ pointer_x: Number(nx.toFixed(3)), pointer_y: Number(ny.toFixed(3)) });
    }

    function pointerMove(x, y, rect, padKind) {
      if (!dragging) return;
      const w = rect && rect.width > 0 ? rect.width : 200;
      const h = rect && rect.height > 0 ? rect.height : 200;
      const nx = Math.min(1, Math.max(0, (x - (rect ? rect.left : 0)) / w));
      const ny = Math.min(1, Math.max(0, (y - (rect ? rect.top : 0)) / h));
      const dx = dragOrigin ? Math.max(-1, Math.min(1, (x - dragOrigin.x) / (w * 0.35))) : 0;
      const dy = dragOrigin ? Math.max(-1, Math.min(1, (dragOrigin.y - y) / (h * 0.35))) : 0;
      if (padKind === 'paddle') {
        sendCoalescedMove({ steer: Number(dx.toFixed(3)), pointer_x: Number(nx.toFixed(3)) });
      } else {
        sendCoalescedMove({
          steer: Number(dx.toFixed(3)),
          steer_y: Number(dy.toFixed(3)),
          pointer_x: Number(nx.toFixed(3)),
          pointer_y: Number(ny.toFixed(3)),
        });
      }
    }

    function pointerUp() {
      if (!dragging) return;
      dragging = false;
      dragOrigin = null;
      flushDrag();
      sendPacket({ steer: 0, steer_y: 0 });
    }

    function pressAction() {
      vibrate(18);
      return sendPacket({ launch: true });
    }

    function startHeartbeat() {
      stopHeartbeat();
      hbTimer = setInt(() => {
        if (typeof fetchFn !== 'function') return;
        fetchFn('/api/game/input', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(stamped({ heartbeat: true, seq: nextSeq() })),
        }).catch(() => {});
      }, HEARTBEAT_MS);
    }

    function stopHeartbeat() {
      if (hbTimer !== null) {
        clearInt(hbTimer);
        hbTimer = null;
      }
    }

    async function join() {
      if (typeof fetchFn !== 'function') return null;
      const res = await fetchFn('/api/game/join', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(stamped({})),
      });
      if (!res || !res.ok) return null;
      const info = await res.json();
      activeSeat = info.seat;
      startHeartbeat();
      return info;
    }

    return {
      join,
      pointerDown,
      pointerMove,
      pointerUp,
      pressAction,
      startHeartbeat,
      stopHeartbeat,
      vibrate,
      getSeq: () => seq,
      nextSeq,
      getSeat: () => activeSeat,
    };
  }

  function applyGuestRoundControls(elements, role, game, seatInfo) {
    const roundRunning = Boolean(game && game.active && !game.game_over);
    const isFull = role === 'full';
    const isHost = isFull || Boolean(seatInfo && seatInfo.is_host);
    const showRoundAdmin = isFull || (!roundRunning && isHost);
    if (elements.restartBtn) elements.restartBtn.hidden = !showRoundAdmin;
    if (elements.difficultyRow) elements.difficultyRow.hidden = !game || !showRoundAdmin;
    if (elements.nextGameBtn) elements.nextGameBtn.hidden = !isHost;
    if (elements.pauseBtn) {
      elements.pauseBtn.hidden = !(game && game.active && (isFull || Boolean(seatInfo)));
    }
  }

  globalScope.LumapPocket = {
    POCKET_KEY,
    DRAG_HZ_MS,
    HEARTBEAT_MS,
    sanitizeUrl,
    loadPocket,
    savePocket,
    addPacket,
    archiveItem,
    clearPocket,
    pullItem,
    copyItem,
    shareItem,
    openItem,
    renderPocket,
    renderPrivateInbox,
    renderPlayerPrivateHand,
    createPlayerPad,
    applyGuestRoundControls,
  };
})(typeof window !== 'undefined' ? window : globalThis);
