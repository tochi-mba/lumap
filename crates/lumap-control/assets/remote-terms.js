// lumap phone remote: the "?" on a card. A card that names things (data-terms="GO|blackout")
// gets one small "?" at its top right; a tap opens, under the card's title, the sentence the
// docs and the editor say for each name, and a link to its page. The sentences come from lumap
// on the computer (/remote-terms.json, made from docs/terms.json), fetched on the first tap
// only. A "?" never sends anything to the wall, and a page with no network still works: the
// link is dead then, nothing else.
(function (root) {
  'use strict';

  const LIST_URL = '/remote-terms.json';
  const SEP = '|';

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

  function mount(doc, deps = {}) {
    const fetchFn = deps.fetch || (typeof fetch === 'function' ? fetch : null);
    let list = null;
    let loading = null;

    async function load() {
      if (list) return list;
      if (!loading) {
        loading = (async () => {
          const res = await fetchFn(LIST_URL, { cache: 'no-cache' });
          if (!res || !res.ok) throw new Error('no list');
          const body = await res.json();
          if (!Array.isArray(body)) throw new Error('no list');
          list = body;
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
        if (entry.url) {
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
      p.textContent = 'Cannot reach lumap for this right now. The controls still work.';
      panel.appendChild(p);
    }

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
        const wanted = namesOf(card, doc);
        try {
          fill(panel, resolve(await load(), wanted), wanted);
        } catch (e) {
          unreachable(panel);
        }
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
