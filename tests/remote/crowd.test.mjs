import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const CROWD_JS = fs.readFileSync(
  fileURLToPath(new URL('../../crates/lumap-control/assets/remote-crowd.js', import.meta.url)),
  'utf8',
);

class FakeNode {
  constructor(tag) {
    this.tagName = tag.toUpperCase();
    this.className = '';
    this.attrs = {};
    this.children = [];
    this.listeners = new Map();
    this.disabled = false;
    this.value = 0;
    this.max = 0;
    this.text = '';
  }

  set textContent(v) {
    this.children = [];
    this.text = String(v ?? '');
  }

  get textContent() {
    return this.text + this.children.map(c => c.textContent).join('');
  }

  setAttribute(k, v) {
    this.attrs[k] = String(v);
  }

  getAttribute(k) {
    return Object.hasOwn(this.attrs, k) ? this.attrs[k] : null;
  }

  addEventListener(type, fn) {
    if (!this.listeners.has(type)) this.listeners.set(type, []);
    this.listeners.get(type).push(fn);
  }

  click() {
    if (this.disabled) return;
    (this.listeners.get('click') || []).forEach(fn => fn({ type: 'click', target: this }));
  }

  append(...nodes) {
    this.children.push(...nodes);
  }

  appendChild(node) {
    this.children.push(node);
    return node;
  }

  replaceChildren(...nodes) {
    this.children = [...nodes];
  }
}

function walk(node, out = []) {
  out.push(node);
  (node.children || []).forEach(c => walk(c, out));
  return out;
}

function createCrowdHarness(options = {}) {
  let now = 1_700_000_000_000;
  let nextId = 1;
  const timers = new Map();
  const requests = [];
  const vibrations = [];

  const setTimeoutFn = (fn, ms) => {
    const id = nextId++;
    timers.set(id, { at: now + Math.max(0, Number(ms) || 0), fn });
    return id;
  };
  const clearTimeoutFn = id => { timers.delete(id); };

  const advance = ms => {
    now += ms;
    timers.forEach((t, id) => {
      if (t.at <= now) {
        timers.delete(id);
        t.fn();
      }
    });
  };

  const fetch = async (url, init = {}) => {
    const body = init.body ? JSON.parse(init.body) : {};
    requests.push({ url, body, at: now });
    return { ok: true, status: 200, json: async () => ({ ok: true }) };
  };

  const document = {
    createElement: tag => new FakeNode(tag),
    createElementNS: (_ns, tag) => new FakeNode(tag),
  };

  const navigator = {
    userActivation: { hasBeenActive: options.activated !== false },
    vibrate: pattern => {
      vibrations.push(pattern);
      return true;
    },
  };

  const sandbox = {
    console,
    Date: { now: () => now },
    setTimeout: setTimeoutFn,
    clearTimeout: clearTimeoutFn,
    fetch,
    document,
    navigator,
  };
  sandbox.window = sandbox;
  vm.createContext(sandbox);
  vm.runInContext(CROWD_JS, sandbox, { filename: 'remote-crowd.js' });

  const container = new FakeNode('div');
  const pad = sandbox.LumapCrowdPad.createCrowdPad({
    fetch,
    navigator,
    setTimeout: setTimeoutFn,
    clearTimeout: clearTimeoutFn,
    now: () => now,
    party: options.party,
  });

  return {
    LumapCrowdPad: sandbox.LumapCrowdPad,
    pad,
    container,
    document,
    requests,
    vibrations,
    advance,
  };
}

test('crowd pad renders two >= 44x44 choice buttons, live progress bar, and enforces 1 vote per round', async () => {
  const h = createCrowdHarness();
  h.pad.render(h.container, {
    round_id: 1,
    prompt: 'Next surge',
    choices: [
      { id: 'heat:0', label: 'Heat 1' },
      { id: 'heat:1', label: 'Heat 2' },
    ],
    votes: [3, 1],
    share_first: 0.75,
    seconds_left: 8,
    cheers: 4,
    crowd_count: 14,
    watching: true,
    overflowed_to_crowd: false,
  }, { doc: h.document });

  const nodes = walk(h.container);
  const choices = nodes.filter(n => n.className.includes('crowd-choice-btn'));
  assert.equal(choices.length, 2);
  choices.forEach(btn => {
    assert.equal(btn.getAttribute('data-min-hit'), '44x44');
    assert.equal(btn.disabled, false);
  });

  const bar = nodes.find(n => n.className.includes('crowd-progress'));
  assert.ok(bar);
  assert.equal(bar.value, 75);
  assert.equal(bar.getAttribute('aria-valuenow'), '75');

  // Vote once on choice 0 -> accepted and disables further voting in round 1.
  choices[0].click();
  await new Promise(r => setImmediate(r));
  const voteReqs = h.requests.filter(r => r.url === '/api/game/crowd/vote');
  assert.equal(voteReqs.length, 1);
  assert.deepEqual(voteReqs[0].body, { round_id: 1, choice: 0 });

  const afterVoteChoices = walk(h.container).filter(n => n.className.includes('crowd-choice-btn'));
  assert.equal(afterVoteChoices[0].disabled, true);
  assert.equal(afterVoteChoices[1].disabled, true);
  assert.equal(afterVoteChoices[0].getAttribute('aria-pressed'), 'true');

  // Direct second vote call in same round is blocked.
  const secondAttempt = await h.pad.vote(1);
  assert.equal(secondAttempt.ok, false);
  assert.equal(secondAttempt.reason, 'already_voted');

  // New round re-enables choice buttons.
  h.pad.render(h.container, {
    round_id: 2,
    votes: [0, 0],
    share_first: 0.5,
    seconds_left: 10,
  }, { doc: h.document });
  const round2Choices = walk(h.container).filter(n => n.className.includes('crowd-choice-btn'));
  assert.equal(round2Choices[0].disabled, false);
  assert.equal(round2Choices[1].disabled, false);
});

test('giant heart cheer button enforces 1 cheer per second and Watch toggle posts state', async () => {
  const h = createCrowdHarness();
  h.pad.render(h.container, {
    round_id: 1,
    choices: [{ id: 'a', label: 'Fast' }, { id: 'b', label: 'Slow' }],
    votes: [0, 0],
    share_first: 0.5,
    seconds_left: 9,
    cheers: 0,
    crowd_count: 1,
    watching: false,
    overflowed_to_crowd: false,
  }, { doc: h.document });

  // Not watching yet -> Watch button is shown and toggles Watch mode.
  const watchBtn = walk(h.container).find(n => n.className.includes('crowd-watch-btn'));
  assert.ok(watchBtn);
  assert.equal(watchBtn.textContent, 'Watch');
  watchBtn.click();
  await new Promise(r => setImmediate(r));
  assert.deepEqual(
    h.requests.find(r => r.url === '/api/game/crowd/watch').body,
    { watch: true },
  );

  // Now watching -> Cheer heart button is visible and rate-limited to 1/sec.
  const heartBtn = walk(h.container).find(n => n.className.includes('crowd-heart-btn'));
  assert.ok(heartBtn);
  assert.equal(heartBtn.getAttribute('data-min-hit'), '44x44');

  const c1 = await h.pad.cheer();
  assert.equal(c1.ok, true);
  assert.equal(h.vibrations.length, 1);

  const c2 = await h.pad.cheer();
  assert.equal(c2.ok, false);
  assert.equal(c2.rateLimited, true);
  assert.equal(h.requests.filter(r => r.url === '/api/game/crowd/cheer').length, 1);

  h.advance(1000);
  const c3 = await h.pad.cheer();
  assert.equal(c3.ok, true);
  assert.equal(h.requests.filter(r => r.url === '/api/game/crowd/cheer').length, 2);
});

test('overflowed phone shows seats full crowd state and tie/0-vote text is clear', () => {
  const h = createCrowdHarness();
  h.pad.render(h.container, {
    round_id: 4,
    choices: [{ id: 'a', label: 'Left' }, { id: 'b', label: 'Right' }],
    votes: [5, 5],
    share_first: 0.5,
    seconds_left: 4,
    cheers: 2,
    crowd_count: 12,
    watching: true,
    overflowed_to_crowd: true,
  }, { doc: h.document });

  const nodes = walk(h.container);
  const watchBtn = nodes.find(n => n.className.includes('crowd-watch-btn'));
  assert.equal(watchBtn.disabled, true);
  assert.equal(watchBtn.textContent, 'Crowd (seats full)');
  const label = nodes.find(n => n.className.includes('crowd-bar-label'));
  assert.ok(label.textContent.includes('Tied 5 -- 5'));
});

test('the crowd pad sends the Party\'s over count it was given with its vote, cheer and Watch', async () => {
  // lumap drops a vote or cheer from a party that has ended, so one queued just before
  // Party's over counts nothing.
  let party = 3;
  const h = createCrowdHarness({ party: () => party });
  h.pad.render(h.container, {
    round_id: 7,
    choices: [{ id: 'a', label: 'Fast' }, { id: 'b', label: 'Slow' }],
    votes: [0, 0],
    share_first: 0.5,
    seconds_left: 9,
    watching: false,
    overflowed_to_crowd: false,
  }, { doc: h.document });
  await h.pad.vote(1);
  await h.pad.setWatch(true);
  await h.pad.cheer();
  const sent = url => h.requests.find(r => r.url === url).body;
  assert.deepEqual(sent('/api/game/crowd/vote'), { round_id: 7, choice: 1, party: 3 });
  assert.deepEqual(sent('/api/game/crowd/watch'), { watch: true, party: 3 });
  assert.deepEqual(sent('/api/game/crowd/cheer'), { party: 3 });

  // A page given no count (the owner's) sends none.
  party = null;
  h.advance(1000);
  await h.pad.cheer();
  const cheers = h.requests.filter(r => r.url === '/api/game/crowd/cheer');
  assert.deepEqual(cheers[cheers.length - 1].body, {});
});

test('remote-crowd.js has zero inline scripts/styles/style=/innerHTML and uses ASCII dashes only', () => {
  for (const forbidden of [
    'innerHTML',
    'outerHTML',
    'insertAdjacentHTML',
    'document.write',
    '<script',
    '<style',
    'style=',
    '.style.',
  ]) {
    assert.equal(CROWD_JS.includes(forbidden), false, `must not contain ${forbidden}`);
  }
  assert.equal(/[\u2013\u2014]/.test(CROWD_JS), false, 'must use ASCII dashes only');
});
