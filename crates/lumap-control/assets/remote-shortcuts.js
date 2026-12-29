// lumap Phone Remote: Room Shortcuts, NFC Stickers, and One-Tap Home-Screen Icons.
// Standalone module: mounts cleanly into remote-wall.js / remote.html via window.LumapShortcuts.
(function (root) {
  'use strict';

  // remote-live.js leaves a list alone while it would look the same or has a finger on it.
  const redraw = (host, looks, make) => (typeof globalThis.redrawList === 'function'
    ? globalThis.redrawList(host, looks, make)
    : host.replaceChildren(...make()));

  function supportsWebNfc(win, nav) {
    const w = win || (typeof window !== 'undefined' ? window : globalThis);
    const secure = w && w.isSecureContext !== false;
    if (!secure) return false;
    const readerCtor = (w && w.NDEFReader) || (typeof NDEFReader === 'function' ? NDEFReader : null);
    return typeof readerCtor === 'function';
  }

  function buildWebhookUrl(origin, id) {
    const base = String(origin || '').replace(/\/+$/, '');
    return `${base}/api/shortcut/${encodeURIComponent(String(id || ''))}`;
  }

  function buildNfcUrl(origin, id, secret) {
    const base = String(origin || '').replace(/\/+$/, '');
    return `${base}/go/${encodeURIComponent(String(id || ''))}?k=${encodeURIComponent(String(secret || ''))}`;
  }

  function buildPinUrl(origin, id, secret) {
    const base = String(origin || '').replace(/\/+$/, '');
    return `${base}/api/shortcut/${encodeURIComponent(String(id || ''))}/pin?k=${encodeURIComponent(String(secret || ''))}`;
  }

  async function copyText(text, deps) {
    const nav = deps?.navigator || (typeof navigator !== 'undefined' ? navigator : null);
    if (nav?.clipboard && typeof nav.clipboard.writeText === 'function') {
      try {
        await nav.clipboard.writeText(text);
        return true;
      } catch (_e) {
        return false;
      }
    }
    if (typeof deps?.onCopy === 'function') {
      deps.onCopy(text);
      return true;
    }
    return false;
  }

  async function writeNfcTag(url, deps) {
    const win = deps?.window || (typeof window !== 'undefined' ? window : globalThis);
    if (!supportsWebNfc(win, deps?.navigator)) {
      return {
        ok: false,
        reason: 'Web NFC writing requires Chrome on Android over HTTPS. Copy the NFC URL instead.',
      };
    }
    const ReaderCtor = win.NDEFReader || NDEFReader;
    try {
      const ndef = new ReaderCtor();
      await ndef.write({
        records: [{ recordType: 'url', data: String(url || '') }],
      });
      return { ok: true };
    } catch (err) {
      return {
        ok: false,
        reason: (err && err.message) ? err.message : 'Could not write NFC tag.',
      };
    }
  }

  function defaultActionOptions(getState) {
    const st = typeof getState === 'function' ? (getState() || {}) : {};
    const out = [
      { label: 'Toggle Focus mode', target: { kind: 'toggle_focus' } },
      { label: 'Start Evening wind-down', target: { kind: 'set_wind_down', id: true } },
      { label: 'End Evening wind-down', target: { kind: 'set_wind_down', id: false } },
      { label: 'Toggle Blackout', target: { kind: 'toggle_blackout' } },
      { label: 'Path light', target: { kind: 'path_light' } },
      { label: 'Next cue (GO)', target: { kind: 'cue_go', id: null } },
    ];
    const atmos = st?.ambient?.custom_atmospheres || [];
    atmos.forEach(([id, name]) => {
      out.push({ label: `Recall Atmosphere: ${name}`, target: { kind: 'recall_atmosphere', id } });
    });
    const cues = Array.isArray(st?.cues) ? st.cues : [];
    cues.forEach(c => {
      out.push({ label: `Go cue: ${c.name || c.id}`, target: { kind: 'cue_go', id: c.id } });
    });
    return out;
  }

  function mountShortcutsPanel(container, deps) {
    if (!container) return null;
    const doc = deps?.doc || deps?.document || (typeof document !== 'undefined' ? document : null);
    if (!doc) return null;
    const fetchImpl = deps?.fetchImpl || deps?.fetch || (typeof fetch === 'function' ? fetch.bind(globalThis) : null);
    const getOrigin = deps?.getOrigin || (() => (typeof location !== 'undefined' && location.origin) ? location.origin : 'http://lumap.local:3000');
    const getState = deps?.getState || (() => ({}));
    const getShortcuts = deps?.getShortcuts || (() => []);
    const onToast = deps?.onToast || deps?.toast || (() => {});
    const win = deps?.window || (typeof window !== 'undefined' ? window : globalThis);

    let localShortcuts = null;

    container.replaceChildren();
    const card = doc.createElement('div');
    card.className = 'card shortcuts-card';

    const heading = doc.createElement('h2');
    heading.textContent = 'Shortcuts and tags';

    const note = doc.createElement('div');
    note.className = 'empty';
    note.textContent = 'A link that does one thing, for a sticker you touch with a phone or an icon on its home screen. You can end each one.';

    const formRow = doc.createElement('div');
    formRow.className = 'row shortcuts-create-row';
    const actionSelect = doc.createElement('select');
    actionSelect.id = 'shortcut-action-select';
    actionSelect.setAttribute('aria-label', 'Shortcut action');

    const labelInput = doc.createElement('input');
    labelInput.type = 'text';
    labelInput.id = 'shortcut-label-input';
    labelInput.maxLength = 60;
    labelInput.placeholder = 'Welcome Home, Bedtime...';
    labelInput.setAttribute('aria-label', 'Shortcut label');

    const createBtn = doc.createElement('button');
    createBtn.type = 'button';
    createBtn.id = 'shortcut-create-btn';
    createBtn.className = 'primary sb-touch-target';
    createBtn.textContent = 'Create shortcut';
    formRow.append(actionSelect, labelInput, createBtn);

    const nfcHint = doc.createElement('div');
    nfcHint.className = 'notice';
    const nfcSupported = supportsWebNfc(win, deps?.navigator);
    nfcHint.hidden = nfcSupported;
    nfcHint.textContent = 'This browser cannot write a tag itself. Copy the link below into a tag app.';

    const listHost = doc.createElement('div');
    listHost.id = 'shortcuts-list';
    listHost.className = 'shortcuts-list';

    async function postShortcut(url, body) {
      if (!fetchImpl) return { ok: false };
      try {
        const res = await fetchImpl(url, {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(body || {}),
        });
        if (!res.ok) {
          const err = await res.json().catch(() => ({}));
          onToast(err.error || 'Shortcut request failed.', 'bad');
          return { ok: false, status: res.status };
        }
        return { ok: true, status: res.status };
      } catch (err) {
        if (err && (err.name === 'AbortError' || err.message === 'AbortError')) {
          const msg = doc.hidden
            ? 'This page went out of sight before lumap answered. Look at the wall.'
            : 'The link dropped before lumap answered. Look at the wall.';
          onToast(msg, 'bad');
        } else {
          onToast('Shortcut request failed.', 'bad');
        }
        return { ok: false, status: 0 };
      }
    }

    async function reloadFromServer() {
      if (!fetchImpl) return;
      try {
        const res = await fetchImpl('/api/shortcuts', { method: 'GET' });
        if (res.ok) {
          const data = await res.json();
          if (Array.isArray(data)) {
            localShortcuts = data;
            renderList();
          }
        }
      } catch (_e) { /* offline */ }
    }

    function renderActions() {
      const opts = defaultActionOptions(getState);
      // The choice survives an update: the list is built again only when it is another list.
      const chosen = actionSelect.value;
      redraw(actionSelect, JSON.stringify(opts), () => opts.map((opt, idx) => {
        const el = doc.createElement('option');
        el.value = String(idx);
        el.textContent = opt.label;
        return el;
      }));
      if (chosen && Number(chosen) < opts.length) actionSelect.value = chosen;
    }

    function renderList() {
      const items = localShortcuts !== null ? localShortcuts : getShortcuts();
      if (!Array.isArray(items) || !items.length) {
        const empty = doc.createElement('div');
        empty.className = 'empty';
        empty.textContent = 'No shortcuts created yet.';
        redraw(listHost, 'none', () => [empty]);
        return;
      }

      const origin = getOrigin();
      redraw(listHost, JSON.stringify([origin, items]), () => items.map(sc => {
        const row = doc.createElement('div');
        row.className = 'shortcut-row';
        row.dataset.shortcutId = sc.id;

        const head = doc.createElement('div');
        head.className = 'row shortcut-head';
        const title = doc.createElement('span');
        title.className = 'wall-row-label';
        title.textContent = sc.label || sc.id;
        const targetText = doc.createElement('span');
        targetText.className = 'muted';
        targetText.textContent = sc.target_label || '';
        const statusBadge = doc.createElement('span');
        statusBadge.className = sc.enabled === false ? 'role-tag revoked' : 'role-tag';
        statusBadge.textContent = sc.enabled === false ? 'Revoked' : 'Active';
        head.append(title, targetText, statusBadge);

        const webhookUrl = sc.webhook_url?.startsWith('http')
          ? sc.webhook_url
          : buildWebhookUrl(origin, sc.id);
        const nfcUrl = sc.nfc_url?.startsWith('http')
          ? sc.nfc_url
          : buildNfcUrl(origin, sc.id, sc.secret_token || '');
        const pinUrl = sc.pin_url?.startsWith('http')
          ? sc.pin_url
          : buildPinUrl(origin, sc.id, sc.secret_token || '');

        const preview = doc.createElement('div');
        preview.className = 'muted shortcut-url-preview';
        preview.textContent = nfcUrl;

        const btns = doc.createElement('div');
        btns.className = 'chips shortcut-actions';

        const copyWebhook = doc.createElement('button');
        copyWebhook.type = 'button';
        copyWebhook.className = 'chip sb-touch-target';
        copyWebhook.textContent = 'Copy the link for an iPhone shortcut';
        copyWebhook.disabled = sc.enabled === false;
        copyWebhook.addEventListener('click', async () => {
          const ok = await copyText(`${webhookUrl}?k=${encodeURIComponent(sc.secret_token || '')}`, deps);
          onToast(ok ? `Copied webhook URL for ${sc.label}` : 'Copy failed.');
        });

        const copyNfc = doc.createElement('button');
        copyNfc.type = 'button';
        copyNfc.className = 'chip sb-touch-target';
        copyNfc.textContent = 'Copy the link for a tag';
        copyNfc.disabled = sc.enabled === false;
        copyNfc.addEventListener('click', async () => {
          const ok = await copyText(nfcUrl, deps);
          onToast(ok ? `Copied NFC URL for ${sc.label}` : 'Copy failed.');
        });

        btns.append(copyWebhook, copyNfc);

        if (nfcSupported) {
          const writeBtn = doc.createElement('button');
          writeBtn.type = 'button';
          writeBtn.className = 'chip primary sb-touch-target';
          writeBtn.textContent = 'Write it to a tag';
          writeBtn.disabled = sc.enabled === false;
          writeBtn.addEventListener('click', async () => {
            const out = await writeNfcTag(nfcUrl, deps);
            onToast(out.ok ? `NFC tag written for ${sc.label}` : out.reason, out.ok ? undefined : 'bad');
          });
          btns.appendChild(writeBtn);
        }

        const pinLink = doc.createElement('a');
        pinLink.className = 'chip sb-touch-target';
        pinLink.setAttribute('href', pinUrl);
        pinLink.href = pinUrl;
        pinLink.textContent = 'Put it on the home screen';
        btns.appendChild(pinLink);

        const revokeBtn = doc.createElement('button');
        revokeBtn.type = 'button';
        revokeBtn.className = 'chip sb-touch-target';
        revokeBtn.textContent = 'End this link';
        revokeBtn.addEventListener('click', async () => {
          const res = await postShortcut('/api/shortcuts/revoke', { id: sc.id });
          if (res.ok) await reloadFromServer();
        });

        const regenBtn = doc.createElement('button');
        regenBtn.type = 'button';
        regenBtn.className = 'chip sb-touch-target';
        regenBtn.textContent = 'Make a new link';
        regenBtn.addEventListener('click', async () => {
          const res = await postShortcut('/api/shortcuts/regenerate', { id: sc.id });
          if (res.ok) await reloadFromServer();
        });

        btns.append(revokeBtn, regenBtn);
        row.append(head, preview, btns);
        return row;
      }));
    }

    createBtn.addEventListener('click', async () => {
      const opts = defaultActionOptions(getState);
      const idx = Math.max(0, Math.min(opts.length - 1, Number(actionSelect.value || 0)));
      const chosen = opts[idx] || opts[0];
      const label = (labelInput.value || '').trim() || chosen.label;
      const res = await postShortcut('/api/shortcuts', { label, target: chosen.target });
      if (res.ok) {
        labelInput.value = '';
        await reloadFromServer();
      }
    });

    card.append(heading, note, formRow, nfcHint, listHost);
    container.appendChild(card);
    renderActions();
    renderList();

    let lastShortcutCount = -1;
    return {
      refresh() {
        renderActions();
        renderList();
        const st = typeof getState === 'function' ? getState() : null;
        const role = String(st?.role || '').toLowerCase();
        const summaryCount = Array.isArray(getShortcuts()) ? getShortcuts().length : 0;
        if ((role === 'full' || role === 'room') && (localShortcuts === null || summaryCount !== lastShortcutCount)) {
          lastShortcutCount = summaryCount;
          void reloadFromServer();
        }
      },
      reloadFromServer,
      supportsWebNfc: () => nfcSupported,
    };
  }

  const api = {
    supportsWebNfc,
    buildWebhookUrl,
    buildNfcUrl,
    buildPinUrl,
    writeNfcTag,
    mountShortcutsPanel,
  };

  root.LumapShortcuts = api;
  if (typeof module !== 'undefined' && module.exports) {
    module.exports = api;
  }
})(typeof globalThis !== 'undefined' ? globalThis : this);
