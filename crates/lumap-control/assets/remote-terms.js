// lumap phone remote: the "?" on a card. A card that names things (data-terms="GO|blackout")
// gets one small "?" at its top right; a tap opens, under the card's title, the sentence the
// docs and the editor say for each name, and a link to its page. The sentences come from lumap
// on the computer (/remote-terms.json, made from docs/terms.json), fetched on the first tap
// only and then kept on the phone for as long as lumap has the same list. A "?" never sends
// anything to the wall, and a page with no network still works from the kept list: the link is
// dead then, nothing else.
//
// The thumb bar has no "?": a near miss there would press GO. Its words (data-word) stand in a
// sheet, "Words on this page", opened from the name of this phone's link at the top (a long
// press, a tap or Enter) and from the "?" of the cards nearest the bar (data-bar-words).
(function (root) {
  'use strict';

  const LIST_URL = '/remote-terms.json';
  const SEP = '|';
  const KEPT_KEY = 'lumap.terms.v1';
  const PRESS_MS = 600;
  const SLIP_PX = 12;
  const NOT_LOADED = "The word list could not be loaded. Try again when the wall's computer is back.";

  // The names a card asks for: its data-terms, then the words of the element named by
  // data-term-from (the game pad's title, which is the game being played).
  function namesOf(card, doc) {
    const names = String(card.dataset.terms || '').split(SEP).map(n => n.trim()).filter(Boolean);
    const from = card.dataset.termFrom;
    if (from && doc && typeof doc.getElementById === 'function') {
      const el = doc.getElementById(from);
      const text = el ? String(el.textContent || '').trim() : '';
      if (text) names.push(text);
    }
    return names;
  }

  // The entries of `list` for `names`, each once, in the card's order. A name the list does not
  // know is left out (a Rust test makes sure the page names none).
  function resolve(list, names) {
    const out = [];
    const seen = new Set();
    names.forEach(name => {
      const q = name.toLowerCase();
      const hit = list.find(t => String(t.name).toLowerCase() === q)
        || list.find(t => (t.also || []).some(a => String(a).toLowerCase() === q));
      if (hit && !seen.has(hit.name)) {
        seen.add(hit.name);
        out.push(hit);
      }
    });
    return out;
  }

  const isList = body => Array.isArray(body) && body.length > 0
    && body.every(t => t && typeof t.name === 'string' && typeof t.says === 'string');

  // The list kept on this phone, by the number lumap gave it (LUMAP_WORDS): another list is
  // thrown away.
  // A phone that keeps nothing (a private window) asks lumap each visit, as before.
  function keeper(words, store) {
    return {
      read() {
        try {
          const text = words && store ? store.getItem(KEPT_KEY) : null;
          if (!text) return null;
          const kept = JSON.parse(text);
          if (kept && kept.words === words && isList(kept.list)) return kept.list;
          store.removeItem(KEPT_KEY);
        } catch (_e) { /* not readable: the same as none */ }
        return null;
      },
      write(list) {
        try {
          if (words && store) store.setItem(KEPT_KEY, JSON.stringify({ words, list }));
        } catch (_e) { /* full or not allowed */ }
      },
    };
  }

  function phoneStore() {
    try {
      return root.localStorage || null;
    } catch (_e) {
      return null;
    }
  }

  // "Words on this page": the thumb bar's words, those this phone's link has. `show` puts the
  // sentences for some names into an element.
  function bindWords(doc, show) {
    const $ = id => doc.getElementById(id);
    const sheet = $('words-sheet');
    const backdrop = $('words-sheet-backdrop');

    // A button is this link's when neither it nor the tab its part of the bar belongs to is off.
    const has = el => {
      if (el.closest('.role-off')) return false;
      const set = el.closest('.thumb-set');
      return !set || !Array.from(doc.querySelectorAll('.tab'))
        .some(tab => tab.dataset.tab === set.dataset.for && tab.classList.contains('role-off'));
    };

    function open(from) {
      if (!sheet.hidden) return;
      from.focus(); // a touch does not everywhere, and closing goes back to it
      backdrop.hidden = false;
      root.openSheet(sheet, $('words-title'));
      show($('words-list'), Array.from(doc.querySelectorAll('[data-word]')).filter(has).map(el => el.dataset.word));
    }

    function close() {
      if (sheet.hidden) return;
      backdrop.hidden = true;
      root.closeSheet(sheet, $('role-tag'));
    }

    const tag = $('role-tag');
    let press = null;
    const letGo = () => {
      if (press) clearTimeout(press.timer);
      press = null;
    };
    tag.addEventListener('pointerdown', event => {
      letGo();
      press = { x: event.clientX, y: event.clientY, timer: setTimeout(() => { press = null; open(tag); }, PRESS_MS) };
    });
    tag.addEventListener('pointermove', event => {
      if (press && Math.hypot(event.clientX - press.x, event.clientY - press.y) > SLIP_PX) letGo();
    });
    ['pointerup', 'pointercancel', 'pointerleave'].forEach(type => tag.addEventListener(type, letGo));
    tag.addEventListener('contextmenu', event => event.preventDefault());
    tag.addEventListener('click', () => open(tag)); // a tap, Enter, a switch or a screen reader

    // Only a touch that began outside closes: the finger that held the tag lets go over the shade.
    let began = false;
    backdrop.addEventListener('pointerdown', () => { began = true; });
    backdrop.addEventListener('click', () => {
      if (began) close();
      began = false;
    });
    $('words-close').addEventListener('click', close);
    doc.addEventListener('keydown', event => { if (event.key === 'Escape') close(); });

    return {
      button() {
        const btn = doc.createElement('button');
        btn.className = 'chip words-open';
        btn.setAttribute('type', 'button');
        btn.setAttribute('aria-haspopup', 'dialog');
        btn.textContent = 'Words on this page';
        btn.addEventListener('click', () => open(btn));
        return btn;
      },
    };
  }

  function mount(doc, deps = {}) {
    const fetchFn = deps.fetch || (typeof fetch === 'function' ? fetch : null);
    const kept = keeper(deps.words || root.LUMAP_WORDS, deps.store || phoneStore());
    let list = kept.read();
    let loading = null;

    async function load() {
      if (list) return list;
      if (!loading) {
        loading = (async () => {
          const res = await fetchFn(LIST_URL, { cache: 'no-cache' });
          if (!res || !res.ok) throw new Error('no list');
          const body = await res.json();
          if (!isList(body)) throw new Error('no list');
          list = body;
          kept.write(list);
          return list;
        })().finally(() => { loading = null; });
      }
      return loading;
    }

    function fill(panel, entries, names) {
      panel.replaceChildren();
      if (!entries.length) {
        const p = doc.createElement('p');
        p.className = 'empty';
        p.textContent = `No explanation for ${names.join(', ')} yet.`;
        panel.appendChild(p);
        return;
      }
      entries.forEach(entry => {
        const p = doc.createElement('p');
        p.className = 'term-says';
        const name = doc.createElement('strong');
        name.textContent = entry.name;
        p.append(name);
        const says = doc.createElement('span');
        says.textContent = ` ${entry.says} `;
        p.append(says);
        // A kept list is only as good as the phone it was kept on: no link but a web page's.
        if (/^https:\/\//.test(entry.url)) {
          const a = doc.createElement('a');
          a.className = 'term-link';
          a.setAttribute('href', entry.url);
          a.setAttribute('target', '_blank');
          a.setAttribute('rel', 'noopener noreferrer');
          a.setAttribute('aria-label', `Read more about ${entry.name} in the lumap docs`);
          a.textContent = 'Read more';
          p.append(a);
        }
        panel.appendChild(p);
      });
    }

    function unreachable(panel) {
      panel.replaceChildren();
      const p = doc.createElement('p');
      p.className = 'empty';
      p.textContent = NOT_LOADED;
      panel.appendChild(p);
    }

    async function show(panel, names) {
      try {
        fill(panel, resolve(await load(), names), names);
        return true;
      } catch (e) {
        unreachable(panel);
        return false;
      }
    }

    const words = bindWords(doc, show);
    const marks = [];
    doc.querySelectorAll('[data-terms]').forEach((card, index) => {
      const names = namesOf(card, null);
      if (!names.length) return;
      const panel = doc.createElement('div');
      panel.className = 'term-panel';
      const panelId = `term-panel-${index}`;
      panel.setAttribute('id', panelId);
      panel.setAttribute('role', 'note');
      panel.hidden = true;
      const btn = doc.createElement('button');
      btn.className = 'term-mark';
      btn.setAttribute('type', 'button');
      btn.setAttribute('aria-label', `What is ${names.join(', ')}?`);
      btn.setAttribute('aria-expanded', 'false');
      btn.setAttribute('aria-controls', panelId);
      btn.textContent = '?';
      // The "?" sits before the title (floated right) and the sentences after it, so a title
      // the page rewrites (the game pad's) never takes the "?" with it.
      const kids = Array.from(card.children);
      const title = kids.find(c => c.tagName === 'H2');
      const after = title ? kids[kids.indexOf(title) + 1] : kids[0];
      card.insertBefore(btn, kids[0] || null);
      card.insertBefore(panel, after || null);
      btn.addEventListener('click', async event => {
        if (event && typeof event.stopPropagation === 'function') event.stopPropagation();
        const open = panel.hidden;
        panel.hidden = !open;
        btn.setAttribute('aria-expanded', open ? 'true' : 'false');
        if (!open) return;
        const told = await show(panel, namesOf(card, doc));
        if (told && 'barWords' in card.dataset) panel.appendChild(words.button());
      });
      marks.push({ card, btn, panel });
    });
    return { marks, load, resolve };
  }

  const api = { mount, resolve, namesOf, LIST_URL };
  root.LumapTerms = api;
  if (typeof module !== 'undefined' && module.exports) {
    module.exports = api;
  } else if (typeof document !== 'undefined' && document && typeof document.querySelectorAll === 'function') {
    mount(document);
  }
})(typeof globalThis !== 'undefined' ? globalThis : this);
