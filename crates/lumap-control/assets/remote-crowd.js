// lumap Phone Remote: Crowd voting and cheering pad (LumapCrowdPad).
// Non-playing phones (overflow > max seats or user tapped Watch) get two large >= 44x44 px
// choice buttons with a live progress bar, a giant heart Cheer button (max 1 cheer/sec),
// and a Watch toggle. Safe DOM construction only (createElement, textContent); ASCII dashes only.
(function initLumapCrowdPad(globalScope) {
  'use strict';

  const CHEER_COOLDOWN_MS = 1000;
  const MIN_HIT_PX = 44;

  function createHeartNode(doc) {
    if (typeof doc.createElementNS === 'function') {
      const svg = doc.createElementNS('http://www.w3.org/2000/svg', 'svg');
      svg.setAttribute('viewBox', '0 0 24 24');
      svg.setAttribute('aria-hidden', 'true');
      svg.setAttribute('class', 'crowd-heart-svg');
      const path = doc.createElementNS('http://www.w3.org/2000/svg', 'path');
      path.setAttribute(
        'd',
        'M12 21s-7-4.5-9.5-8.5C.6 9.3 2 5.2 5.6 4.3c2.2-.5 4.5.4 6.4 2.4 1.9-2 4.2-2.9 6.4-2.4 3.6.9 5 5 3.1 8.2C19 16.5 12 21 12 21z',
      );
      svg.appendChild(path);
      return svg;
    }
    const icon = doc.createElement('span');
    icon.className = 'crowd-heart-icon';
    icon.setAttribute('aria-hidden', 'true');
    icon.textContent = '<3';
    return icon;
  }

  function formatSplitText(votes, pctFirst) {
    const a = Number(votes && votes[0]) || 0;
    const b = Number(votes && votes[1]) || 0;
    const total = a + b;
    if (total === 0) return 'No votes yet -- game decides';
    if (a === b) return `Tied ${a} -- ${b} (game decides)`;
    return `${pctFirst}% -- ${100 - pctFirst}% (${a} -- ${b})`;
  }

  function createCrowdPad(config = {}) {
    const fetchFn = config.fetch || globalScope.fetch;
    const nav = config.navigator || globalScope.navigator;
    const setTimer = config.setTimeout || globalScope.setTimeout;
    const clearTimer = config.clearTimeout || globalScope.clearTimeout;
    const nowFn = config.now || (() => Date.now());
    // The Party's over count the page was given; sent with every vote, cheer and Watch so
    // lumap drops one from a party that has ended.
    const partyFn = typeof config.party === 'function' ? config.party : () => null;
    const stamped = body => {
      const party = partyFn();
      return typeof party === 'number' ? { ...body, party } : body;
    };

    let latestState = {
      round_id: 0,
      prompt: '',
      choices: null,
      votes: [0, 0],
      share_first: 0.5,
      seconds_left: 0,
      cheers: 0,
      crowd_count: 0,
      watching: false,
      overflowed_to_crowd: false,
    };
    let votedRoundId = 0;
    let votedChoice = -1;
    let lastCheerAt = -Infinity;
    let cheerTimer = null;
    let lastContainer = null;
    let lastOptions = {};
    let hasUserWatchChoice = false;
    let note = '';
    let parts = null; // the card's own nodes, made once and updated in place

    // `{ok, error}` of a request. The page's own way also hears what lumap thought of it after
    // it answered; without it the answer's status is all there is.
    async function ask(url, body, onWait) {
      const whole = stamped(body);
      if (typeof config.ask === 'function') return config.ask(url, whole, onWait);
      if (typeof fetchFn !== 'function') return { ok: true, error: '' };
      try {
        const res = await fetchFn(url, {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(whole),
        });
        if (res && res.ok) return { ok: true, error: '' };
        const said = res && typeof res.json === 'function' ? await res.json().catch(() => ({})) : {};
        return { ok: false, error: (said && said.error) || '' };
      } catch (_e) {
        return { ok: false, error: 'lumap cannot be reached.', reason: 'network' };
      }
    }

    function sentence(text) {
      const plain = String(text || '').trim() || 'lumap did not say why';
      const first = plain.startsWith('lumap') ? plain : plain[0].toUpperCase() + plain.slice(1);
      return /[.!?]$/.test(first) ? first : `${first}.`;
    }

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

    function rerender() {
      if (lastContainer) render(lastContainer, latestState, lastOptions);
    }

    async function vote(choiceIdx) {
      const roundId = Number(latestState.round_id || 0);
      if (roundId <= 0 || !Array.isArray(latestState.choices)) {
        return { ok: false, reason: 'inactive' };
      }
      if (choiceIdx !== 0 && choiceIdx !== 1) {
        return { ok: false, reason: 'invalid' };
      }
      if (votedRoundId === roundId) {
        return { ok: false, reason: 'already_voted' };
      }
      votedRoundId = roundId;
      votedChoice = choiceIdx;
      note = 'Sending your vote...';
      vibrate(10);
      rerender();

      const mine = () => votedRoundId === roundId && Number(latestState.round_id || 0) === roundId;
      const { ok, error, reason } = await ask(
        '/api/game/crowd/vote',
        { round_id: roundId, choice: choiceIdx },
        () => {
          if (!mine()) return;
          note = 'lumap has not answered yet. Your vote may not count.';
          rerender();
        },
      );
      if (!mine()) return { ok, reason };
      if (ok) {
        note = 'lumap has your vote.';
      } else if (/already voted/i.test(error)) {
        // An earlier vote whose answer was lost did count. Which one it was is not known here.
        votedChoice = -1;
        note = 'lumap already has a vote from this phone in this round.';
      } else {
        votedRoundId = 0;
        votedChoice = -1;
        note = `Your vote did not count. ${sentence(error)}`;
      }
      rerender();
      return ok ? { ok } : { ok, reason: reason || 'refused' };
    }

    async function cheer() {
      const now = nowFn();
      const elapsed = now - lastCheerAt;
      if (elapsed < CHEER_COOLDOWN_MS) {
        return {
          ok: false,
          rateLimited: true,
          retryAfterMs: Math.ceil(CHEER_COOLDOWN_MS - elapsed),
        };
      }
      lastCheerAt = now;
      latestState = { ...latestState, cheers: (Number(latestState.cheers) || 0) + 1 };
      vibrate(14);
      rerender();

      if (typeof setTimer === 'function') {
        if (cheerTimer !== null && typeof clearTimer === 'function') clearTimer(cheerTimer);
        cheerTimer = setTimer(() => {
          cheerTimer = null;
          rerender();
        }, CHEER_COOLDOWN_MS);
      }

      const { ok, error, reason } = await ask('/api/game/crowd/cheer', {});
      if (!ok) {
        latestState = { ...latestState, cheers: Math.max(0, (Number(latestState.cheers) || 0) - 1) };
        note = `Your cheer did not arrive. ${sentence(error)}`;
        rerender();
      }
      return { ok, reason };
    }

    // `seq` numbers a leaving of the game after all this phone's input, so lumap knows that input
    // which comes in later was sent before.
    async function setWatch(wantWatch, seq) {
      const watch = Boolean(wantWatch);
      const before = { watching: latestState.watching, chosen: hasUserWatchChoice };
      hasUserWatchChoice = true;
      latestState = { ...latestState, watching: watch };
      note = '';
      rerender();
      // Not through `ask`: this request is the one that gives the phone its place in the crowd,
      // and lumap answers it at once.
      if (typeof fetchFn !== 'function') return { ok: true, watching: watch };
      let ok = false;
      try {
        const res = await fetchFn('/api/game/crowd/watch', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(stamped(seq === undefined ? { watch } : { watch, seq })),
        });
        ok = Boolean(res && res.ok);
      } catch (_e) { /* said below */ }
      if (!ok) {
        hasUserWatchChoice = before.chosen;
        latestState = { ...latestState, watching: before.watching };
        note = watch ? 'lumap did not hear that you want to watch. Try again.' : 'lumap did not hear that. Try again.';
        rerender();
      }
      return { ok, watching: latestState.watching };
    }

    function toggleWatch() {
      if (latestState.overflowed_to_crowd) return Promise.resolve({ ok: false, overflowed: true });
      return setWatch(!latestState.watching);
    }

    function make(doc, tag, className, attrs = {}) {
      const el = doc.createElement(tag);
      el.className = className;
      Object.entries(attrs).forEach(([key, value]) => el.setAttribute(key, value));
      return el;
    }

    const say = (el, text) => {
      if (el.textContent !== text) el.textContent = text;
    };

    // The card, once: what changes is written into these nodes, so a finger on a button and a
    // screen reader's place in the card outlive every second of the countdown.
    function build(doc) {
      const hit = { 'data-min-hit': `${MIN_HIT_PX}x${MIN_HIT_PX}` };
      const p = { doc };
      p.count = make(doc, 'small', 'crowd-count');
      const title = doc.createElement('strong');
      title.textContent = 'Crowd';
      const titleWrap = make(doc, 'div', 'crowd-title-wrap');
      titleWrap.append(title, p.count);
      p.watch = make(doc, 'button', 'chip crowd-watch-btn', hit);
      p.watch.addEventListener('click', () => { toggleWatch(); });
      const header = make(doc, 'div', 'crowd-header');
      header.append(titleWrap, p.watch);

      // The question is read out when it is new; the seconds are for the eye only.
      p.prompt = make(doc, 'div', 'crowd-prompt', { 'aria-live': 'polite' });
      p.clock = make(doc, 'div', 'crowd-countdown', { 'aria-hidden': 'true' });
      const promptRow = make(doc, 'div', 'crowd-prompt-row');
      promptRow.append(p.prompt, p.clock);

      p.choices = make(doc, 'div', 'crowd-choices');
      p.votes = [0, 1].map(idx => {
        const btn = make(doc, 'button', 'crowd-choice-btn', { ...hit, 'data-choice': String(idx) });
        const label = make(doc, 'span', 'crowd-choice-label');
        const count = make(doc, 'span', 'crowd-choice-count');
        btn.append(label, count);
        btn.addEventListener('click', () => { vote(idx); });
        p.choices.appendChild(btn);
        return { btn, label, count };
      });
      p.note = make(doc, 'div', 'crowd-note', { role: 'status' });

      p.progress = make(doc, 'progress', 'crowd-progress', {
        role: 'progressbar', 'aria-label': 'Crowd vote split', 'aria-valuemin': '0', 'aria-valuemax': '100',
      });
      p.progress.max = 100;
      p.split = make(doc, 'div', 'crowd-bar-label');
      p.bar = make(doc, 'div', 'crowd-bar-wrap');
      p.bar.append(p.progress, p.split);

      p.cheer = make(doc, 'button', 'crowd-heart-btn', { ...hit, 'aria-label': 'Cheer for the players' });
      const cheerLabel = make(doc, 'span', 'crowd-heart-label');
      cheerLabel.textContent = 'Cheer';
      p.cheers = make(doc, 'span', 'crowd-cheer-count');
      p.cheer.append(createHeartNode(doc), cheerLabel, p.cheers);
      p.cheer.addEventListener('click', () => { cheer(); });

      p.card = make(doc, 'div', 'crowd-pad');
      p.card.append(header, promptRow, p.choices, p.note, p.bar, p.cheer);
      return p;
    }

    function drawHeader(p, state) {
      const crowdNum = Number(state.crowd_count || 0);
      say(p.count, crowdNum === 1 ? '1 watching' : `${crowdNum} watching`);
      const full = Boolean(state.overflowed_to_crowd);
      p.watch.disabled = full;
      p.watch.className = state.watching && !full ? 'chip crowd-watch-btn lit' : 'chip crowd-watch-btn';
      p.watch.setAttribute('aria-pressed', String(Boolean(state.watching)));
      if (full) {
        say(p.watch, 'Crowd (seats full)');
        p.watch.setAttribute('aria-label', 'Player seats are full -- you are in the Crowd');
      } else {
        say(p.watch, state.watching ? 'Stop watching' : 'Watch');
        p.watch.setAttribute('aria-label', state.watching ? 'Stop watching' : 'Watch and vote in the Crowd');
      }
    }

    function drawVote(p, state) {
      const roundId = Number(state.round_id || 0);
      const open = Array.isArray(state.choices) && state.choices.length === 2 && roundId > 0;
      const inCrowd = Boolean(state.watching || state.overflowed_to_crowd);
      const secs = Math.max(0, Math.ceil(Number(state.seconds_left || 0)));
      say(p.prompt, open ? state.prompt || 'Crowd vote' : 'The next vote opens during the game.');
      say(p.clock, open ? `${secs} s left` : '');
      p.clock.hidden = !open;

      const votes = Array.isArray(state.votes) ? state.votes : [0, 0];
      const voted = open && votedRoundId === roundId;
      p.choices.hidden = !(inCrowd && open);
      p.votes.forEach(({ btn, label, count }, idx) => {
        const name = (open && state.choices[idx].label) || `Option ${idx + 1}`;
        const picked = voted && votedChoice === idx;
        btn.className = picked ? 'crowd-choice-btn lit' : 'crowd-choice-btn';
        btn.disabled = !open || voted;
        btn.setAttribute('aria-pressed', String(picked));
        btn.setAttribute('aria-label', `Vote for ${name}`);
        const n = Number(votes[idx]) || 0;
        say(label, name);
        say(count, picked ? `Your vote (${n})` : n === 1 ? '1 vote' : `${n} votes`);
      });
      say(p.note, note);
      p.note.hidden = !note;

      const share = Number.isFinite(Number(state.share_first)) ? Number(state.share_first) : 0.5;
      const pct = Math.max(0, Math.min(100, Math.round(share * 100)));
      p.bar.hidden = !open;
      p.progress.value = pct;
      p.progress.setAttribute('aria-valuenow', String(pct));
      say(p.split, formatSplitText(votes, pct));

      const cooling = nowFn() - lastCheerAt < CHEER_COOLDOWN_MS;
      p.cheer.hidden = !inCrowd;
      p.cheer.disabled = cooling;
      p.cheer.className = cooling ? 'crowd-heart-btn cooling' : 'crowd-heart-btn';
      const cheers = Number(state.cheers || 0);
      say(p.cheers, cheers > 0 ? String(cheers) : '');
    }

    function render(container, crowdState, options = {}) {
      const doc = options.doc || globalScope.document;
      if (!container || !doc) return;
      const incoming = crowdState && typeof crowdState === 'object' ? crowdState : {};
      const nextWatching = (hasUserWatchChoice && !options.authoritativeWatch && incoming.watching === false)
        ? latestState.watching
        : (incoming.watching !== undefined ? incoming.watching : latestState.watching);
      const roundBefore = Number(latestState.round_id || 0);
      latestState = { ...latestState, ...incoming, watching: nextWatching };
      const round = Number(latestState.round_id || 0);
      if (round !== votedRoundId && votedRoundId > 0) votedChoice = -1;
      if (round !== roundBefore) note = '';

      if (!parts || parts.doc !== doc || lastContainer !== container) {
        parts = build(doc);
        container.replaceChildren(parts.card);
      }
      lastContainer = container;
      lastOptions = options;
      drawHeader(parts, latestState);
      drawVote(parts, latestState);
    }

    return {
      render,
      vote,
      cheer,
      setWatch,
      toggleWatch,
      vibrate,
      getState: () => ({ ...latestState, votedRoundId, votedChoice }),
    };
  }

  globalScope.LumapCrowdPad = {
    CHEER_COOLDOWN_MS,
    MIN_HIT_PX,
    createCrowdPad,
    formatSplitText,
  };
})(typeof window !== 'undefined' ? window : globalThis);
