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
      vibrate(10);
      rerender();

      if (typeof fetchFn !== 'function') return { ok: true };
      try {
        const res = await fetchFn('/api/game/crowd/vote', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(stamped({ round_id: roundId, choice: choiceIdx })),
        });
        return { ok: Boolean(res && res.ok) };
      } catch (_e) {
        return { ok: false, reason: 'network' };
      }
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

      if (typeof fetchFn !== 'function') return { ok: true };
      try {
        const res = await fetchFn('/api/game/crowd/cheer', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(stamped({})),
        });
        return { ok: Boolean(res && res.ok) };
      } catch (_e) {
        return { ok: false, reason: 'network' };
      }
    }

    async function setWatch(wantWatch) {
      const watch = Boolean(wantWatch);
      hasUserWatchChoice = true;
      latestState = { ...latestState, watching: watch };
      rerender();
      if (typeof fetchFn !== 'function') return { ok: true, watching: watch };
      try {
        const res = await fetchFn('/api/game/crowd/watch', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(stamped({ watch })),
        });
        return { ok: Boolean(res && res.ok), watching: watch };
      } catch (_e) {
        return { ok: false, watching: watch };
      }
    }

    function toggleWatch() {
      if (latestState.overflowed_to_crowd) return Promise.resolve({ ok: false, overflowed: true });
      return setWatch(!latestState.watching);
    }

    function buildHeader(doc, state) {
      const head = doc.createElement('div');
      head.className = 'crowd-head';

      const titleWrap = doc.createElement('div');
      titleWrap.className = 'crowd-title-wrap';
      const title = doc.createElement('strong');
      title.textContent = 'Crowd';
      const count = doc.createElement('small');
      count.className = 'muted crowd-count';
      const crowdNum = Number(state.crowd_count || 0);
      count.textContent = crowdNum === 1 ? '1 watching' : `${crowdNum} watching`;
      titleWrap.append(title, count);

      const watchBtn = doc.createElement('button');
      watchBtn.className = state.watching ? 'chip crowd-watch-btn lit' : 'chip crowd-watch-btn';
      watchBtn.setAttribute('aria-pressed', String(Boolean(state.watching)));
      watchBtn.setAttribute('data-min-hit', `${MIN_HIT_PX}x${MIN_HIT_PX}`);
      if (state.overflowed_to_crowd) {
        watchBtn.textContent = 'Crowd (seats full)';
        watchBtn.disabled = true;
        watchBtn.setAttribute('aria-label', 'Player seats are full -- you are in the Crowd');
      } else {
        watchBtn.textContent = state.watching ? 'Stop watching' : 'Watch';
        watchBtn.setAttribute('aria-label', state.watching ? 'Stop watching and join as player' : 'Watch and vote in the Crowd');
        watchBtn.addEventListener('click', () => { toggleWatch(); });
      }

      head.append(titleWrap, watchBtn);
      return head;
    }

    function buildVotePanel(doc, state) {
      const panel = doc.createElement('div');
      panel.className = 'crowd-vote-panel';

      const roundId = Number(state.round_id || 0);
      const hasChoices = Array.isArray(state.choices) && state.choices.length === 2 && roundId > 0;

      const promptRow = doc.createElement('div');
      promptRow.className = 'crowd-prompt-row';
      promptRow.setAttribute('aria-live', 'polite');
      const secs = Math.max(0, Math.ceil(Number(state.seconds_left || 0)));
      promptRow.textContent = hasChoices
        ? `${state.prompt || 'Crowd vote'} -- ${secs}s`
        : 'Waiting for the next 10s crowd vote';
      panel.appendChild(promptRow);

      const votes = Array.isArray(state.votes) ? state.votes : [0, 0];
      const alreadyVoted = hasChoices && votedRoundId === roundId;
      const canShowButtons = Boolean(state.watching || state.overflowed_to_crowd);

      if (canShowButtons) {
        const btnRow = doc.createElement('div');
        btnRow.className = 'crowd-choices';
        const labels = hasChoices
          ? [state.choices[0].label || 'Option 1', state.choices[1].label || 'Option 2']
          : ['Choice 1', 'Choice 2'];

        [0, 1].forEach(idx => {
          const btn = doc.createElement('button');
          const picked = alreadyVoted && votedChoice === idx;
          btn.className = picked ? 'crowd-choice-btn lit' : 'crowd-choice-btn';
          btn.setAttribute('data-choice', String(idx));
          btn.setAttribute('data-min-hit', `${MIN_HIT_PX}x${MIN_HIT_PX}`);
          btn.setAttribute('aria-pressed', String(picked));
          btn.setAttribute('aria-label', `Vote for ${labels[idx]}`);
          btn.disabled = !hasChoices || alreadyVoted;
          const vCount = Number(votes[idx]) || 0;
          btn.textContent = hasChoices ? `${labels[idx]} (${vCount})` : labels[idx];
          btn.addEventListener('click', () => { vote(idx); });
          btnRow.appendChild(btn);
        });
        panel.appendChild(btnRow);
      }

      const share = Number.isFinite(Number(state.share_first)) ? Number(state.share_first) : 0.5;
      const pct = Math.max(0, Math.min(100, Math.round(share * 100)));
      const barWrap = doc.createElement('div');
      barWrap.className = 'crowd-bar-wrap';

      const progress = doc.createElement('progress');
      progress.className = 'crowd-progress';
      progress.max = 100;
      progress.value = pct;
      progress.setAttribute('role', 'progressbar');
      progress.setAttribute('aria-label', 'Crowd vote split');
      progress.setAttribute('aria-valuemin', '0');
      progress.setAttribute('aria-valuemax', '100');
      progress.setAttribute('aria-valuenow', String(pct));

      const splitLabel = doc.createElement('div');
      splitLabel.className = 'crowd-bar-label muted';
      splitLabel.textContent = formatSplitText(votes, pct);
      barWrap.append(progress, splitLabel);
      panel.appendChild(barWrap);

      if (canShowButtons) {
        const inCooldown = nowFn() - lastCheerAt < CHEER_COOLDOWN_MS;
        const cheerBtn = doc.createElement('button');
        cheerBtn.className = inCooldown ? 'crowd-heart-btn cooling' : 'crowd-heart-btn';
        cheerBtn.setAttribute('data-min-hit', `${MIN_HIT_PX}x${MIN_HIT_PX}`);
        cheerBtn.setAttribute('aria-label', 'Cheer for the players');
        cheerBtn.disabled = inCooldown;

        const heart = createHeartNode(doc);
        const label = doc.createElement('span');
        label.className = 'crowd-heart-label';
        label.textContent = 'Cheer';
        cheerBtn.append(heart, label);

        const cheerTotal = Number(state.cheers || 0);
        if (cheerTotal > 0) {
          const badge = doc.createElement('span');
          badge.className = 'crowd-cheer-count';
          badge.textContent = String(cheerTotal);
          cheerBtn.appendChild(badge);
        }
        cheerBtn.addEventListener('click', () => { cheer(); });
        panel.appendChild(cheerBtn);
      }

      return panel;
    }

    function render(container, crowdState, options = {}) {
      const doc = options.doc || globalScope.document;
      if (!container || !doc) return;
      lastContainer = container;
      lastOptions = options;
      const incoming = crowdState && typeof crowdState === 'object' ? crowdState : {};
      const nextWatching = (hasUserWatchChoice && !options.authoritativeWatch && incoming.watching === false)
        ? latestState.watching
        : (incoming.watching !== undefined ? incoming.watching : latestState.watching);
      latestState = { ...latestState, ...incoming, watching: nextWatching };
      if (Number(latestState.round_id || 0) !== votedRoundId && votedRoundId > 0) {
        votedChoice = -1;
      }

      const card = doc.createElement('div');
      card.className = 'crowd-pad';
      card.append(buildHeader(doc, latestState), buildVotePanel(doc, latestState));
      container.replaceChildren(card);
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
