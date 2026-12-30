// The Game tab as a player meets it: no seat until Play is pressed, which player this phone is,
// the drag pad, and silence when the round is over or the page is out of sight (remote-play.js).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fire, load, settle, showState } from './harness.mjs';

const seat = (n, hex) => ({ seat: n, label: `Player ${n}`, hex_color: hex, is_host: n === 1, role: 'player' });
const orange = seat(1, '#e86f2c');
const blue = seat(2, '#38bdf8');
const game = (over = {}) => ({
  ...showState().game, title: 'Light Chase', pad_kind: 'paddle', seats: [orange], ...over,
});

function open(over = {}) {
  const h = load({ search: '?role=game', panels: ['remote-pocket.js', 'remote-crowd.js'] });
  const state = showState({ role: 'game', client: 'g1', game: game(over) });
  h.net.replies.set('/api/game/join', {
    status: 200, body: { ok: true, seat: 2, overflowed_to_crowd: false, hex_color: '#e86f2c' },
  });
  const sent = pick => h.posts().filter(([url, body]) => url === '/api/game/input' && (!pick || pick(body)));
  const joins = () => h.posts().filter(([url]) => url === '/api/game/join').length;
  return { h, state, sent, joins };
}

// Presses Play and lets lumap say that this phone is Player `n`.
async function sit(at, n = 2) {
  const { h, state } = at;
  h.net.state = { ...state, game: { ...state.game, self_seat: n } };
  h.tap(h.$('game-play'));
  await settle();
  await h.push('patch', { set: { game: game({ seats: [orange, blue] }) } });
  await h.clock.advance(400);
  await settle();
}

test('opening the page with a game on takes no seat and sends nothing', async () => {
  const at = open();
  const { h } = at;
  await h.push('state', at.state);
  await h.clock.advance(3000);
  assert.deepEqual(h.posts(), []);
  assert.equal(h.$('game-play').hidden, false);
  assert.equal(h.$('game-launch').hidden, true, 'a press there would take a seat');
  assert.equal(h.$('game-band').hidden, true);
  assert.equal(h.$('game-note').textContent, 'Press Play to take a seat, or Watch to vote and cheer.');
});

test('Play takes one seat and says which player this is, in words and in its colour', async () => {
  const at = open();
  const { h } = at;
  await h.push('state', at.state);
  h.tap(h.$('game-play'));
  await sit(at);
  assert.equal(at.joins(), 1, 'a second tap asks for nothing');
  assert.equal(h.$('game-seat').textContent, 'You are Player 2');
  assert.equal(h.$('game-seat').style.color, '#38bdf8');
  assert.equal(h.$('game-seat-more').textContent, 'Your colour is blue.');
  assert.equal(h.$('game-play').hidden, true);
  assert.equal(h.$('game-drag').hidden, false);
  assert.equal(h.$('game-crowd-pad').hidden, true);
  await h.clock.advance(1000);
  assert.ok(at.sent(b => b.heartbeat).length >= 2, 'lumap hears that the phone is there');
});

test('two phones told the same seat learn from lumap which one they have', async () => {
  const at = open();
  await at.h.push('state', at.state);
  await sit(at, 3);
  assert.equal(at.h.$('game-seat').textContent, 'You are Player 3');
});

test('the drag pad steers while the finger is down, and every packet is numbered', async () => {
  const at = open();
  const { h } = at;
  await h.push('state', at.state);
  await sit(at);
  const pad = h.$('game-drag');
  fire(pad, 'pointerdown', { pointerId: 1, clientX: 260, clientY: 290 });
  fire(pad, 'pointermove', { pointerId: 1, clientX: 340, clientY: 290 });
  await h.clock.advance(350);
  const moves = at.sent(b => b.pointer_x !== undefined).map(([, b]) => b);
  assert.equal(moves.at(-1).pointer_x, 0.75);
  assert.ok(moves.length >= 3, 'a finger held still keeps pushing');
  fire(pad, 'pointerup', { pointerId: 1 });
  await h.clock.advance(100);
  const stopped = at.sent(b => b.steer === 0).length;
  assert.ok(stopped >= 1, 'letting go lets go');
  // lumap drops a packet with no number once it has seen one with.
  h.tap(h.$('game-launch'));
  await settle();
  const seqs = at.sent(b => b.seq !== undefined).map(([, b]) => b.seq);
  assert.equal(at.sent(b => b.launch)[0][1].seq, Math.max(...seqs));
  assert.equal(new Set(seqs).size, seqs.length);
});

test('nothing is sent once the round is over, and the next round plays on with the same seat', async () => {
  const at = open();
  const { h } = at;
  await h.push('state', at.state);
  await sit(at);
  await h.push('patch', { set: { game: game({ seats: [orange, blue], game_over: true }) } });
  const quiet = h.posts().length;
  await h.clock.advance(5000);
  assert.equal(h.posts().length, quiet);
  assert.equal(h.$('game-seat-more').textContent, 'The round is over. You keep your seat for the next one.');
  await h.push('patch', { set: { game: game({ seats: [orange, blue] }) } });
  await h.clock.advance(1000);
  assert.ok(h.posts().length > quiet);
  assert.equal(at.joins(), 1);
});

test('out of sight the phone is quiet; back in time it plays on, too late it is told', async () => {
  const at = open();
  const { h } = at;
  await h.push('state', at.state);
  await sit(at);
  const hide = async hidden => {
    h.page(`document.hidden = ${hidden}`);
    h.emitDocument('visibilitychange');
    await settle();
  };
  await hide(true);
  const quiet = h.posts().length;
  await h.clock.advance(5000);
  assert.equal(h.posts().length, quiet);

  await hide(false);
  await h.push('state', h.net.state);
  assert.equal(h.$('game-seat').textContent, 'You are Player 2');
  await h.clock.advance(1000);
  assert.ok(h.posts().length > quiet, 'it plays on');

  await hide(true);
  await h.clock.advance(30000);
  await hide(false);
  await h.push('state', at.state);
  assert.equal(h.$('game-band').hidden, true);
  assert.match(h.$('game-note').textContent, /away too long.*Press Play/);
  const away = at.sent().length;
  await h.clock.advance(2000);
  assert.equal(at.sent().length, away, 'and it takes no seat by itself');
  assert.equal(at.joins(), 1);
});

test('Leave game gives the seat back and stays out', async () => {
  const at = open();
  const { h } = at;
  await h.push('state', at.state);
  await sit(at);
  h.tap(h.$('game-leave'));
  await settle();
  const watch = h.posts().filter(([url]) => url === '/api/game/crowd/watch');
  assert.deepEqual(watch.map(([, b]) => b.watch), [true]);
  // Numbered after all it sent, so lumap can tell that late input is from before.
  assert.ok(at.sent().every(([, b]) => b.seq < watch[0][1].seq));
  const left = at.sent().length;
  await h.push('patch', { set: { game: game({ line: 'on' }) } });
  await h.clock.advance(3000);
  assert.equal(at.sent().length, left);
  assert.equal(h.$('game-play').hidden, false);
  assert.equal(h.$('game-crowd-pad').hidden, false);
});

test('with no game on, Play says so and asks for nothing', async () => {
  const at = open();
  const { h } = at;
  await h.push('state', { ...at.state, game: null });
  h.tap(h.$('game-play'));
  assert.deepEqual(h.toasts(), ['No game is on. Start one on the computer, in Interactive.']);
  assert.deepEqual(h.posts(), []);
});

test('a phone taken off by the owner stops playing', async () => {
  const at = open();
  const { h } = at;
  await h.push('state', at.state);
  await sit(at);
  await h.push('bye', { reason: 'revoked' });
  const last = h.posts().length;
  await h.clock.advance(3000);
  assert.equal(h.posts().length, last);
});

test('a vote lumap refuses after taking the request is taken back with its reason', async () => {
  const crowd = {
    round_id: 5, prompt: 'Next surge', choices: [{ id: 'a', label: 'Fast' }, { id: 'b', label: 'Slow' }],
    votes: [0, 0], share_first: 0.5, seconds_left: 9, cheers: 0, crowd_count: 1, watching: true,
  };
  const at = open({ crowd });
  const { h } = at;
  h.net.replies.set('/api/game/crowd/vote', { status: 202, body: { id: 'x' } });
  await h.push('state', at.state);
  const buttons = () => h.$('game-crowd-pad').querySelectorAll('.crowd-choice-btn');
  h.tap(buttons()[0]);
  await settle();
  assert.equal(buttons()[0].getAttribute('aria-pressed'), 'true');
  const asked = h.requests.find(r => r.url === '/api/game/crowd/vote');
  assert.deepEqual(asked.body, { round_id: 5, choice: 0 });
  const id = h.page('[...pendingTaps.keys()][0]');
  await h.push('done', { id, ok: false, error: 'That voting round already ended.' });
  await settle();
  assert.equal(buttons()[0].getAttribute('aria-pressed'), 'false');
  assert.match(h.$('game-crowd-pad').textContent, /did not count\. That voting round already ended\./);
  assert.deepEqual(h.toasts(), [], 'said in the card, once');
});

test('Restart game is always a hold, even with score 0', async () => {
  const at = open({ score: 0 });
  const { h } = at;
  await h.push('state', { ...at.state, role: 'full' });
  const btn = h.$('game-restart');
  assert.equal(btn.classList.contains('hold'), true);
  assert.equal(btn.textContent, 'Hold to restart game');

  // Single tap does not restart.
  fire(btn, 'pointerdown');
  fire(btn, 'pointerup');
  await settle();
  assert.equal(at.sent(b => b.restart).length, 0);

  // Holding restarts.
  fire(btn, 'pointerdown');
  await h.clock.advance(600);
  fire(btn, 'pointerup');
  await settle();
  assert.equal(at.sent(b => b.restart).length, 1);
});

test('every seated player sees Pause/Resume and paused-by note; Blackout blocks Resume until lifted', async () => {
  const at = open({ paused: false, paused_by: null });
  const { h } = at;
  await h.push('state', at.state);
  // Unseated guest cannot see Pause game.
  assert.equal(h.$('game-pause').hidden, true);
  assert.equal(h.$('game-paused-note').hidden, true);

  // Non-host seated Player 2 sees Pause game.
  await sit(at, 2);
  assert.equal(h.$('game-pause').hidden, false);
  assert.equal(h.$('game-pause').textContent, 'Pause game');
  h.tap(h.$('game-pause'));
  await settle();
  const [pUrl, pBody] = h.posts().filter(([url]) => url === '/api/param').at(-1);
  assert.equal(pUrl, '/api/param');
  assert.equal(pBody.address, '/game/pause');
  assert.equal(pBody.value, true);

  // Paused by Sam's phone: note names Sam's phone, button offers Resume game.
  await h.push('patch', { set: { game: game({ seats: [orange, blue], paused: true, paused_by: "Sam's phone" }) } });
  assert.equal(h.$('game-paused-note').hidden, false);
  assert.equal(h.$('game-paused-note').textContent, "Paused by Sam's phone.");
  assert.equal(h.$('game-pause').textContent, 'Resume game');

  // During Blackout, Resume is dimmed/blocked with a plain reason.
  await h.push('patch', { params: { '/show/blackout': true } });
  assert.match(h.$('game-paused-note').textContent, /Blackout/);
  assert.ok(h.$('game-pause').dataset.off);
  const before = h.posts().length;
  h.tap(h.$('game-pause'));
  await settle();
  assert.equal(h.posts().length, before, 'never posts resume during blackout');

  // After Blackout lifts, round stays paused and seated phone can resume.
  await h.push('patch', { params: { '/show/blackout': false } });
  assert.equal(h.$('game-pause').dataset.off, undefined);
  h.tap(h.$('game-pause'));
  await settle();
  const [rUrl, rBody] = h.posts().filter(([url]) => url === '/api/param').at(-1);
  assert.equal(rUrl, '/api/param');
  assert.equal(rBody.address, '/game/resume');
  assert.equal(rBody.value, true);
});
