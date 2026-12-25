// Running a show from the phone: what GO will do, going back, one press for one cue, the running
// cue in view, and buttons that say why they do nothing (remote-show.js).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fire, load, settle, showState } from './harness.mjs';

const cues = [['c1', 'Doors'], ['hit', 'Flash'], ['c3', 'Chorus']].map(([id, name]) => ({ id, name, fade: 1 }));
const running = (over = {}) => showState({
  client: 's1', cues, current: 0, go: { next: 2, back: null, running: true },
  transport: { paused: false, position: 5, length: 60 }, ...over,
});

test('GO and Back name the cue lumap says they fade to', async () => {
  const h = load();
  await h.push('state', running());
  // Not the next in the list: that one is a hit, which GO passes over.
  assert.equal(h.$('go-next').textContent, 'Chorus');
  assert.equal(h.$('go').getAttribute('aria-label'), 'GO Chorus');
  assert.equal(h.$('transport-now').textContent, 'Now: 1. Doors');
  assert.equal(h.$('cue-back').getAttribute('aria-disabled'), 'true');
  h.tap(h.$('cue-back'));
  assert.deepEqual(h.toasts(), ['There is no cue before this one.']);
  assert.deepEqual(h.posts(), []);

  await h.push('patch', { set: { current: 2, go: { next: null, back: 0, running: true } } });
  assert.equal(h.$('back-to').textContent, 'Doors');
  h.tap(h.$('go'));
  assert.equal(h.toasts().at(-1), 'That was the last cue.');
  h.tap(h.$('cue-back'));
  await settle();
  const [[url, body]] = h.posts();
  assert.deepEqual([url, body.expect], ['/api/cue/back', 'c1'], 'Back says which cue it means');
});

test('a second GO while one is on its way is ignored, and Blackout never waits for it', async () => {
  const h = load();
  await h.push('state', running());
  h.net.replies.set('/api/cue/go', { status: 202, body: { id: 'x' } });
  h.net.replies.set('/api/param', { status: 202, body: { id: 'x' } });
  const gos = () => h.posts().filter(([url]) => url === '/api/cue/go');
  h.tap(h.$('go'));
  h.tap(h.$('go'));
  await settle();
  await h.clock.advance(900);
  h.tap(h.$('go'));
  h.tap(h.$('cues').children[2].children[1]);
  await settle();
  assert.equal(gos().length, 1);
  assert.equal(h.$('go-next').textContent, 'Chorus', 'the name stays while the word says "sent"');

  fire(h.$('blackout'), 'pointerdown');
  await h.clock.advance(600);
  assert.equal(h.posts().at(-1)[1].address, '/show/blackout');

  await h.push('done', { id: gos()[0][1].action_id, ok: true });
  h.tap(h.$('go'));
  await settle();
  assert.equal(gos().length, 2, 'answered, GO works again');
});

test('two quick taps are one GO even when lumap answers between them', async () => {
  const h = load();
  await h.push('state', running());
  h.tap(h.$('go'));
  await settle();
  await h.clock.advance(150);
  h.tap(h.$('go'));
  await settle();
  assert.equal(h.posts().length, 1);
  await h.clock.advance(300);
  h.tap(h.$('go'));
  await settle();
  assert.equal(h.posts().length, 2);
});

test('with nothing running, Pause and Stop say so instead of asking lumap', async () => {
  const h = load();
  await h.push('state', running({ current: null, transport: null, go: { next: 0, back: null, running: false } }));
  assert.equal(h.$('transport-now').textContent, 'Nothing is running.');
  assert.equal(h.$('transport-row').hidden, true);
  h.tap(h.$('thumb-pause'));
  fire(h.$('stop-show'), 'pointerdown');
  await h.clock.advance(700);
  assert.deepEqual(h.toasts(), ['Nothing is running to pause.', 'Nothing is running to stop.']);
  assert.deepEqual(h.posts(), []);
  await h.push('patch', { set: { go: { next: 0, back: null, running: true } } });
  fire(h.$('stop-show'), 'pointerdown');
  await h.clock.advance(700);
  assert.equal(h.posts().at(-1)[0], '/api/cue/stop', 'a fade can be stopped, clock or none');
});

test('during the countdown GO names the cue it waits for and says that it skips the rest', async () => {
  const h = load();
  const go = (next, countdown) => ({ next, back: null, running: true, countdown });
  await h.push('state', running({ current: null, transport: null, go: go(0, 5) }));
  assert.equal(h.$('go').children[0].textContent, 'GO NOW');
  assert.equal(h.$('go-next').textContent, 'skips 5 s: Doors');
  assert.equal(h.$('go').getAttribute('aria-label'), 'GO now: skip the countdown to Doors');
  assert.equal(h.$('transport-now').textContent, 'Countdown: Doors in 5 s.');
  await h.push('patch', { set: { go: go(0, 4) } });
  h.tap(h.$('go'));
  await settle();
  const [[url, body]] = h.posts();
  assert.deepEqual([url, body.expect, body.skips, body.id], ['/api/cue/go', 'c1', true, undefined]);
  await h.push('patch', { set: { current: 0, go: go(2, null) } });
  assert.equal(h.$('go-next').textContent, 'Chorus');
});

test('GO sends the cue it names, and a refusal says which one is next now', async () => {
  const h = load();
  await h.push('state', running());
  h.net.replies.set('/api/cue/go', { status: 202, body: { id: 'x' } });
  h.tap(h.$('go'));
  await settle();
  const [[, body]] = h.posts();
  assert.deepEqual([body.expect, body.skips], ['c3', false]);
  const error = 'GO did nothing: it would now run Finale. Press GO again if you want that.';
  await h.push('done', { id: body.action_id, ok: false, error });
  assert.deepEqual(h.toasts(), [error]);
  await h.clock.advance(5000);
  assert.equal(h.posts().length, 1, 'the page never presses again by itself');
});

test('a press on a name that has just changed under the thumb runs nothing', async () => {
  const h = load();
  await h.push('state', running());
  // Another phone was faster: the cue after is on the button as this thumb comes down.
  await h.push('patch', { set: { current: 2, go: { next: 0, back: null, running: true } } });
  await h.clock.advance(100);
  h.tap(h.$('go'));
  await settle();
  assert.deepEqual(h.posts(), []);
  assert.deepEqual(h.toasts(), ['This button has just changed. Read it, and press again if you want it.']);
  await h.clock.advance(400);
  h.tap(h.$('go'));
  await settle();
  assert.equal(h.posts()[0][1].expect, 'c1');
});

test('GO still works when the clock of the phone is put back', async () => {
  const h = load();
  await h.push('state', running());
  h.tap(h.$('go'));
  await settle();
  h.clock.setClock(-3600000);
  await h.clock.advance(1000);
  h.tap(h.$('go'));
  await settle();
  assert.equal(h.posts().length, 2);
});

test('a finger that scrolls from Stop or a projector switch does nothing', async () => {
  const h = load();
  await h.push('state', running());
  for (const button of [h.$('stop-show'), h.all('#outputs button')[0]]) {
    fire(button, 'pointerdown', { clientX: 50, clientY: 300, pointerId: 1 });
    await h.clock.advance(200);
    fire(button, 'pointermove', { clientX: 51, clientY: 288, pointerId: 1 });
    assert.ok(!button.classList.contains('holding'));
    await h.clock.advance(1000);
    fire(button, 'pointerup', { pointerId: 1 });
    assert.deepEqual(h.posts(), []);
  }
  assert.deepEqual(h.toasts(), [], 'and nobody is told off for it');
  // A finger that rests is never quite still.
  fire(h.$('stop-show'), 'pointerdown', { clientX: 50, clientY: 300, pointerId: 1 });
  fire(h.$('stop-show'), 'pointermove', { clientX: 55, clientY: 306, pointerId: 1 });
  await h.clock.advance(600);
  assert.equal(h.posts().at(-1)[0], '/api/cue/stop');
});

test('a shaky thumb still blacks out, and one that slides away does not', async () => {
  const h = load();
  await h.push('state', running());
  const button = h.$('blackout');
  const slide = async y => {
    fire(button, 'pointerdown', { clientX: 50, clientY: 700, pointerId: 1 });
    await h.clock.advance(300);
    fire(button, 'pointermove', { clientX: 50, clientY: y, pointerId: 1 });
    await h.clock.advance(300);
    fire(button, 'pointerup', { pointerId: 1 });
  };
  await slide(655);
  assert.deepEqual(h.posts(), []);
  assert.deepEqual(h.toasts(), ['Keep holding to black out']);
  await slide(670);
  assert.equal(h.posts().at(-1)[1].value, true);
});

test('Stop is not in the bar beside Blackout', () => {
  const h = load();
  assert.ok(!h.$('thumbbar').contains(h.$('stop-show')));
  assert.ok(h.$('transport-card').contains(h.$('stop-show')));
});

test('the running cue stays in view, unless a person is looking through the list', async () => {
  const h = load();
  const many = Array.from({ length: 30 }, (_, i) => ({ id: `q${i}`, name: `Cue ${i}`, fade: 1 }));
  const list = h.$('cues');
  list.clientHeight = 100;
  const lay = () => list.children.forEach((row, i) => Object.assign(row, { offsetTop: i * 50, offsetHeight: 50 }));
  await h.push('state', running({ cues: many, current: null }));
  lay();
  await h.push('patch', { set: { current: 20 } });
  assert.equal(list.scrollTop, 975, 'the middle of the window');
  await h.clock.advance(1000);

  list.scrollTop = 0;
  fire(list, 'touchmove');
  await h.push('patch', { set: { current: 21 } });
  assert.equal(list.scrollTop, 0, 'a person is reading');
  await h.clock.advance(6100);
  assert.equal(list.scrollTop, 1025, 'and then it follows again');
});

test('a plain tap on Master or the show-position bar sends nothing, while a drag does', async () => {
  const h = load();
  await h.push('state', running({ cues: [{ id: 'q1', name: 'One', fade: 1 }], current: 0, transport: { paused: false, position: 2, length: 20 } }));
  const before = h.posts().length;
  const bar = h.$('transport-position');
  fire(bar, 'pointerdown', { clientX: 50 });
  bar.value = '15';
  fire(bar, 'input');
  fire(bar, 'change');
  fire(bar, 'pointerup', { clientX: 52 });
  assert.equal(h.posts().length, before, 'plain tap must not seek');

  fire(bar, 'pointerdown', { clientX: 50 });
  fire(bar, 'pointermove', { clientX: 80 });
  bar.value = '12';
  fire(bar, 'input');
  fire(bar, 'change');
  fire(bar, 'pointerup', { clientX: 80 });
  assert.ok(h.posts().some(([url, body]) => url === '/api/param' && body.address === '/cue/seek'), 'drag must seek');

  const masterBefore = h.posts().length;
  const master = h.$('master');
  fire(master, 'pointerdown', { clientX: 10 });
  master.value = '0.2';
  fire(master, 'input');
  fire(master, 'pointerup', { clientX: 12 });
  assert.equal(h.posts().length, masterBefore, 'plain tap on master must not send');
  fire(master, 'pointerdown', { clientX: 10 });
  fire(master, 'pointermove', { clientX: 40 });
  master.value = '0.4';
  fire(master, 'input');
  fire(master, 'pointerup', { clientX: 40 });
  assert.ok(h.posts().some(([url, body]) => url === '/api/param' && body.address === '/show/master'), 'drag on master must send');
});

test('after Stop all, Full and Show see the stopped clock and Take it back button', async () => {
  const h = load();
  await h.push('state', running({
    current: null,
    transport: null,
    go: { next: 0, back: null, running: false },
    params: {
      ...showState().params,
      '/cue/stopped_at': 102,
      '/cue/take_back_remaining': 9,
    },
  }));
  const btn = h.$('take-back');
  assert.ok(btn, 'Take it back button is created');
  assert.equal(btn.hidden, false);
  assert.equal(btn.textContent, 'Take it back');
  assert.equal(h.$('transport-card').hidden, false);
  assert.equal(h.$('transport-time').textContent, '1:42');
  assert.equal(h.$('transport-now').textContent, 'Stopped at 1:42. Take it back?');

  h.tap(btn);
  await settle();
  const last = h.posts().at(-1);
  assert.equal(last[0], '/api/param');
  assert.equal(last[1].address, '/cue/take_back');
  assert.equal(last[1].value, true);

  // When the 10 s window ends, Take it back hides while the stopped clock stays visible.
  await h.push('patch', { gone: ['/cue/take_back_remaining'] });
  assert.equal(btn.hidden, true);
  assert.equal(h.$('transport-now').textContent, 'Stopped at 1:42.');
  assert.equal(h.$('transport-time').textContent, '1:42');

  // Guest and Game roles never see Take it back even if params were somehow present.
  for (const role of ['room', 'guest', 'game']) {
    const other = load({ search: `?role=${role}` });
    await other.push('state', showState({
      role,
      transport: null,
      go: { next: 0, back: null, running: false },
      params: { '/cue/stopped_at': 102, '/cue/take_back_remaining': 9 },
    }));
    const otherBtn = other.$('take-back');
    assert.ok(!otherBtn || otherBtn.hidden || otherBtn.classList.contains('role-off'), role);
  }
});
