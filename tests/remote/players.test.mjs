import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';
import { load, settle, showState } from './harness.mjs';

const POCKET_JS = fs.readFileSync(
  fileURLToPath(new URL('../../crates/lumap-control/assets/remote-pocket.js', import.meta.url)),
  'utf8',
);

function createPlayerHarness(options = {}) {
  let now = 1_700_000_000_000;
  let nextId = 1;
  const timers = new Map();
  const requests = [];
  const vibrations = [];

  const setTimeoutFn = (fn, ms) => {
    const id = nextId++;
    timers.set(id, { at: now + Math.max(0, Number(ms) || 0), fn, every: 0 });
    return id;
  };
  const setIntervalFn = (fn, ms) => {
    const id = nextId++;
    const every = Math.max(1, Number(ms) || 1);
    timers.set(id, { at: now + every, fn, every });
    return id;
  };
  const clearTimerFn = id => { timers.delete(id); };

  const advance = async ms => {
    const end = now + ms;
    for (;;) {
      let dueId = null;
      timers.forEach((t, id) => {
        if (t.at <= end && (dueId === null || t.at < timers.get(dueId).at)) dueId = id;
      });
      if (dueId === null) break;
      const t = timers.get(dueId);
      now = Math.max(now, t.at);
      if (t.every > 0) t.at += t.every;
      else timers.delete(dueId);
      t.fn();
      await settle();
    }
    now = end;
    await settle();
  };

  const fetch = async (url, init = {}) => {
    const body = init.body ? JSON.parse(init.body) : {};
    requests.push({ url, body, at: now });
    if (url === '/api/game/join') {
      return {
        ok: true,
        status: 200,
        json: async () => options.joinReply || {
          seat: 2,
          role: 'player',
          rgb: [56, 189, 248],
          hex_color: '#38bdf8',
          pad_kind: 'stick',
          is_host: false,
          overflowed_to_crowd: false,
        },
      };
    }
    return { ok: true, status: 200, json: async () => ({ ok: true }) };
  };

  const navigator = {
    userActivation: { hasBeenActive: options.activated !== false },
    vibrate: options.vibrate === false ? undefined : pattern => {
      vibrations.push(pattern);
      return true;
    },
  };

  const sandbox = {
    console,
    Date: { now: () => now },
    setTimeout: setTimeoutFn,
    clearTimeout: clearTimerFn,
    setInterval: setIntervalFn,
    clearInterval: clearTimerFn,
    fetch,
    navigator,
  };
  sandbox.window = sandbox;
  vm.createContext(sandbox);
  vm.runInContext(POCKET_JS, sandbox, { filename: 'remote-pocket.js' });

  const pad = sandbox.LumapPocket.createPlayerPad({
    fetch,
    navigator,
    setTimeout: setTimeoutFn,
    clearTimeout: clearTimerFn,
    setInterval: setIntervalFn,
    clearInterval: clearTimerFn,
    now: () => now,
    party: options.party,
  });

  return {
    LumapPocket: sandbox.LumapPocket,
    pad,
    requests,
    vibrations,
    advance,
    now: () => now,
  };
}

test('30 Hz coalesced drag sends monotonic seq packets and trailing final point', async () => {
  const h = createPlayerHarness();
  const rect = { left: 0, top: 0, width: 200, height: 200 };
  h.pad.pointerDown(100, 100, rect);
  await settle();
  assert.equal(h.requests.length, 1);
  const first = h.requests[0].body.seq;
  assert.ok(first >= h.now(), 'numbered by the clock');

  // Rapid 5 ms pointer moves within a single 33 ms frame coalesce into one trailing packet.
  for (let i = 1; i <= 5; i += 1) {
    await h.advance(5);
    h.pad.pointerMove(100 + i * 10, 100 - i * 5, rect, 'stick');
  }
  assert.equal(h.requests.length, 1, 'no extra packet sent before 33 ms window expires');

  await h.advance(15);
  assert.equal(h.requests.length, 2, 'coalesced trailing move fires at 33 ms');
  assert.ok(h.requests[1].body.seq > first);
  assert.equal(h.requests[1].body.pointer_x, 0.75);
  assert.ok(h.requests[1].body.steer > 0);
  assert.ok(h.requests[1].body.steer_y > 0);

  // Paddle pad omits steer_y while stick includes both axes.
  await h.advance(40);
  h.pad.pointerMove(120, 120, rect, 'paddle');
  await settle();
  const last = h.requests[h.requests.length - 1].body;
  assert.ok(last.seq > h.requests[1].body.seq);
  assert.equal(last.steer_y, undefined);

  h.pad.pointerUp();
  await settle();
  const zeroed = h.requests[h.requests.length - 1].body;
  assert.ok(zeroed.seq > last.seq);
  assert.equal(zeroed.steer, 0);
  assert.equal(zeroed.steer_y, 0);
});

test('two tabs of one phone both steer: each counts on from the clock', async () => {
  const h = createPlayerHarness();
  const tab = () => h.LumapPocket.createPlayerPad({ now: h.now, fetch: async () => ({ ok: true }) });
  const first = tab();
  await h.advance(1000);
  const second = tab();
  // lumap drops a number at or under the last one it took, whichever tab sent it.
  let last = 0;
  for (const pad of [first, second, first, second]) {
    await h.advance(20);
    const seq = pad.nextSeq();
    assert.ok(seq > last, `${seq} after ${last}`);
    last = seq;
  }
  assert.ok(first.nextSeq() < first.nextSeq(), 'and within one millisecond');
});

test('2 Hz heartbeat keeps seat alive while playing and stops cleanly', async () => {
  const h = createPlayerHarness();
  const joined = await h.pad.join();
  assert.equal(joined.seat, 2);
  assert.equal(joined.hex_color, '#38bdf8');
  assert.equal(h.pad.getSeat(), 2);

  await h.advance(1600);
  const hbs = h.requests.filter(r => r.url === '/api/game/input' && r.body.heartbeat === true);
  assert.equal(hbs.length, 3, '500 ms interval sends 3 heartbeats in 1600 ms');

  h.pad.stopHeartbeat();
  await h.advance(1500);
  const hbsAfter = h.requests.filter(r => r.url === '/api/game/input' && r.body.heartbeat === true);
  assert.equal(hbsAfter.length, 3);
});

test('navigator.vibrate fires on touch and action when activated and skips before activation', async () => {
  const active = createPlayerHarness({ activated: true });
  active.pad.pointerDown(50, 50, { left: 0, top: 0, width: 100, height: 100 });
  await active.pad.pressAction();
  assert.deepEqual(active.vibrations, [8, 18]);
  assert.equal(active.requests[active.requests.length - 1].body.launch, true);

  const untouched = createPlayerHarness({ activated: false });
  assert.equal(untouched.pad.vibrate(12), false);
  assert.deepEqual(untouched.vibrations, []);
});

test('guest and game links hide Restart and difficulty while a round runs', async () => {
  const h = createPlayerHarness();
  const restartBtn = { hidden: false };
  const difficultyRow = { hidden: false };
  const nextGameBtn = { hidden: false };
  const els = { restartBtn, difficultyRow, nextGameBtn };

  const running = { active: true, builtin: true, game_over: false };
  // Guest / Game phone link while round runs: NEVER exposes Restart or difficulty.
  h.LumapPocket.applyGuestRoundControls(els, 'game', running, { seat: 1, is_host: true });
  assert.equal(restartBtn.hidden, true);
  assert.equal(difficultyRow.hidden, true);
  assert.equal(nextGameBtn.hidden, false);

  h.LumapPocket.applyGuestRoundControls(els, 'guest', running, { seat: 2, is_host: false });
  assert.equal(restartBtn.hidden, true);
  assert.equal(difficultyRow.hidden, true);
  assert.equal(nextGameBtn.hidden, true);

  // Between rounds (game_over): host seat can restart/advance; non-host guest still cannot.
  const over = { active: true, builtin: true, game_over: true };
  h.LumapPocket.applyGuestRoundControls(els, 'game', over, { seat: 1, is_host: true });
  assert.equal(restartBtn.hidden, false);
  assert.equal(difficultyRow.hidden, false);
  assert.equal(nextGameBtn.hidden, false);

  h.LumapPocket.applyGuestRoundControls(els, 'game', over, { seat: 2, is_host: false });
  assert.equal(restartBtn.hidden, true);
  assert.equal(difficultyRow.hidden, true);
  assert.equal(nextGameBtn.hidden, true);

  // Full controller always sees round controls.
  h.LumapPocket.applyGuestRoundControls(els, 'full', running, { seat: 1, is_host: true });
  assert.equal(restartBtn.hidden, false);
  assert.equal(difficultyRow.hidden, false);

  // Existing page harness sanity check: game role hides Show/Room controls.
  const page = load({ search: '?role=game' });
  await page.push('state', showState({ role: 'game' }));
  assert.equal(page.$('tabs').hidden, true);
});

test('remote-pocket.js has no unsafe HTML sinks and uses ASCII dashes only', () => {
  for (const forbidden of ['innerHTML', 'outerHTML', 'insertAdjacentHTML', 'document.write']) {
    assert.equal(POCKET_JS.includes(forbidden), false, `must not use ${forbidden}`);
  }
  assert.equal(/[\u2013\u2014]/.test(POCKET_JS), false, 'must use ASCII hyphens only');
});

test('the player pad sends the Party\'s over count it was given with its join, packets and heartbeats', async () => {
  // The page hands the pad the count its event stream gave it; lumap drops a join or input
  // from a party that has ended, so one queued just before Party's over seats nobody.
  let party = 2;
  const h = createPlayerHarness({ party: () => party });
  await h.pad.join();
  h.pad.pointerDown(50, 50, { left: 0, top: 0, width: 100, height: 100 });
  await h.pad.pressAction();
  await h.advance(600);
  const join = h.requests.find(r => r.url === '/api/game/join');
  assert.deepEqual(join.body, { party: 2 });
  const inputs = h.requests.filter(r => r.url === '/api/game/input');
  assert.ok(inputs.some(r => r.body.launch === true));
  assert.ok(inputs.some(r => r.body.heartbeat === true));
  assert.ok(inputs.every(r => r.body.party === 2), JSON.stringify(inputs));

  // A page that was given no count sends none, and lumap goes by the link it came in with.
  party = null;
  h.pad.pointerUp();
  await settle();
  assert.equal('party' in h.requests[h.requests.length - 1].body, false);
});
