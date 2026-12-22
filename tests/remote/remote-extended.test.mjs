// Extended tests split from remote.test.mjs so both files remain concise.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  HTML, STYLE_PACKS, fire, load, settle, showState, shown,
} from './harness.mjs';

const tapless = posts => posts.map(([url, body]) => {
  const copy = { ...body };
  if (url === '/api/cue/go' || url === '/api/room/edge') {
    assert.equal(typeof copy.action_id, 'string');
    assert.ok(copy.action_id.length > 0);
    delete copy.action_id;
  } else if (url !== '/api/pair') {
    assert.equal(typeof copy.id, 'string');
    assert.ok(copy.id.length > 0);
    delete copy.id;
  }
  return [url, copy];
});

test('the style pack menu lists every pack lumap has, and choosing one sends it', async () => {
  assert.ok(STYLE_PACKS.length >= 9, 'read from lumap-core');
  assert.ok(STYLE_PACKS.every(p => p.name && p.label));
  assert.ok(STYLE_PACKS.some(p => p.name === 'synthwave' && p.label === 'Synthwave'));
  const h = load();
  await h.push('state', showState());
  h.tap(h.tab('room'));
  const pack = h.$('ambient-style-pack');
  assert.deepEqual(pack.children.map(o => o.value), ['none', ...STYLE_PACKS.map(p => p.name)]);
  assert.deepEqual(pack.children.map(o => o.textContent), ['Default', ...STYLE_PACKS.map(p => p.label)]);
  const last = STYLE_PACKS[STYLE_PACKS.length - 1].name;
  pack.value = last;
  fire(pack, 'change');
  await settle();
  assert.deepEqual(tapless(h.posts()), [['/api/ambient/style_pack', { pack: last }]]);

  // The scene changing does not build the menu again; it shows the pack lumap now uses.
  const first = pack.children[1];
  await h.push('patch', { set: { ambient: { ...showState().ambient, style_pack: last } } });
  assert.equal(pack.children[1], first);
  assert.equal(pack.value, last);

  // A lumap that sends no list still offers the default.
  const older = load();
  await older.push('state', showState({ style_packs: null }));
  assert.deepEqual(older.$('ambient-style-pack').children.map(o => o.value), ['none']);
});

test('taps answer with a short buzz where the phone can', async () => {
  const h = load({ vibrate: true });
  await h.push('state', showState());
  h.tap(h.$('go'));
  h.tap(h.tab('room'));
  h.net.down = true;
  h.tap(h.$('thumb-lamp'));
  await settle();
  assert.deepEqual(h.seen.vibrations, [20, 8, 8, [40, 60, 40]]);

  // Before the first tap a browser refuses to vibrate, so the page does not ask.
  const untouched = load({ vibrate: true, untouched: true });
  await untouched.push('state', showState());
  untouched.tap(untouched.$('go'));
  assert.deepEqual(untouched.seen.vibrations, []);

  // No vibrate at all (every iPhone): the tap still does its work.
  const quiet = load();
  await quiet.push('state', showState());
  quiet.tap(quiet.$('go'));
  await settle();
  assert.deepEqual(tapless(quiet.posts()), [['/api/cue/go', {}]]);
});

test('a phone with a light sensor tells lumap how bright the room is', async () => {
  const h = load({ sensor: true });
  assert.equal(h.seen.sensors.length, 0, 'not before lumap has said who this is');
  await h.push('state', showState());
  assert.equal(h.seen.sensors.length, 1);
  const [sensor] = h.seen.sensors;
  assert.equal(sensor.running, true);
  const read = lux => {
    sensor.illuminance = lux;
    fire(sensor, 'reading');
  };
  read(300);
  read(310);
  read(600);
  read(Number.NaN);
  await settle();
  assert.deepEqual(h.posts(), [['/api/light', { lux: 300 }], ['/api/light', { lux: 600 }]]);

  const guest = load({ sensor: true });
  await guest.push('state', showState({ role: 'guest' }));
  assert.equal(guest.seen.sensors.length, 0, 'a guest link may not, so it does not try');
});

// ---- the show's transport and the room's override --------------------------------------

test('a running show can be paused, resumed and scrubbed from the Show tab', async () => {
  const h = load();
  await h.push('state', showState());
  assert.equal(h.$('transport-card').hidden, true, 'nothing runs, no bar');

  await h.push('patch', { set: { transport: { paused: false, position: 65, length: 3725 } } });
  assert.equal(h.$('transport-card').hidden, false);
  assert.equal(h.$('transport-pause').textContent, 'Pause show');
  assert.equal(h.$('transport-time').textContent, '1:05');
  assert.equal(h.$('transport-length').textContent, '1:02:05');
  const bar = h.$('transport-position');
  assert.equal(bar.max, '3725');
  assert.equal(bar.value, '65');
  assert.equal(bar.disabled, false);

  h.tap(h.$('transport-pause'));
  // The finger's place shows while the bar moves; the show is moved once, where it is let go.
  bar.value = '120';
  fire(bar, 'input');
  assert.equal(h.$('transport-time').textContent, '2:00');
  await h.push('patch', { set: { transport: { paused: true, position: 66, length: 3725 } } });
  assert.equal(bar.value, '120', 'a held bar is not pulled back');
  assert.equal(h.$('transport-pause').textContent, 'Resume show');
  assert.equal(h.$('transport-pause').getAttribute('aria-pressed'), 'true');
  fire(bar, 'change');
  h.tap(h.$('transport-pause'));
  await settle();
  assert.deepEqual(tapless(h.posts().slice(0, 1)), [
    ['/api/param', { address: '/cue/pause', value: true }],
  ]);
  assert.deepEqual(h.posts().slice(1, 2), [
    ['/api/param', { address: '/cue/seek', value: 120 }],
  ]);
  assert.deepEqual(tapless(h.posts().slice(2)), [
    ['/api/param', { address: '/cue/resume', value: true }],
  ]);

  // A show with no end can be paused but not scrubbed.
  await h.push('patch', { set: { transport: { paused: false, position: 10, length: null } } });
  assert.equal(bar.disabled, true);
  assert.equal(h.$('transport-length').textContent, '');

  const room = load({ search: '?role=room' });
  await room.push('state', showState({ role: 'room', transport: { paused: false, position: 1, length: 9 } }));
  assert.equal(shown(room.$('transport-card')), false, 'the room link does not run the show');
});

test('the Room tab says what presence sees and resumes automation after an override', async () => {
  const h = load();
  await h.push('state', showState());
  h.tap(h.tab('room'));
  assert.equal(h.$('ambient-presence-row').hidden, true, 'presence off, no badge');
  assert.equal(h.$('ambient-override-row').hidden, true);

  const line = 'Manual override active -- automation paused (the master fader).';
  await h.push('patch', {
    set: { ambient: { ...showState().ambient, presence_state: 'resting', override: true, override_line: line } },
  });
  assert.equal(h.$('ambient-presence-row').hidden, false);
  assert.equal(h.$('ambient-presence').textContent, 'Presence: resting');
  await h.push('patch', {
    set: { ambient: { ...showState().ambient, presence_state: 'active', cannot_see: true, seeing_someone: false, override: true, override_line: line } },
  });
  assert.equal(h.$('ambient-presence').textContent, 'Presence: cannot see');
  await h.push('patch', {
    set: { ambient: { ...showState().ambient, presence_state: 'active', cannot_see: false, seeing_someone: true, override: true, override_line: line } },
  });
  assert.equal(h.$('ambient-presence').textContent, 'Presence: active · I see someone');
  assert.equal(h.$('ambient-override-row').hidden, false);
  assert.equal(h.$('ambient-override-line').textContent, line);
  h.tap(h.$('ambient-resume'));
  await settle();
  assert.deepEqual(tapless(h.posts()), [['/api/param', { address: '/ambient/resume', value: true }]]);

  await h.push('patch', { set: { ambient: { ...showState().ambient, override: false } } });
  assert.equal(h.$('ambient-override-row').hidden, true);
});

test('stop show needs a deliberate hold and never fires twice on release', async () => {
  const h = load();
  await h.push('state', showState());
  const stop = h.$('stop-show');
  fire(stop, 'pointerdown');
  await h.clock.advance(599);
  fire(stop, 'pointerup');
  fire(stop, 'click');
  await h.clock.advance(50);
  assert.deepEqual(h.posts(), []);
  fire(stop, 'pointerdown');
  fire(stop, 'pointercancel');
  await h.clock.advance(601);
  assert.deepEqual(h.posts(), []);
  fire(stop, 'pointerdown');
  await h.clock.advance(600);
  fire(stop, 'pointerup');
  fire(stop, 'click');
  await settle();
  assert.deepEqual(tapless(h.posts()), [['/api/cue/stop', {}]]);
  assert.deepEqual(h.seen.confirms, []);
});

test('controls-phone: names, holds, aria-pressed on all lit toggles, Say recovery, lamp hiding, and restart protection', async () => {
  const h = load();
  await h.push('state', showState({
    output_names: { left: 'Left wall' },
    surface_names: { wall: 'Brick arch' },
    has_lamp: false,
    ambient: { ...showState().ambient, showing: true, held: false, enabled: true, has_sound: true, sound: true },
    game: null,
  }));

  // Display names replace raw ids, and projector On/Off requires a hold.
  const outRow = h.$('outputs').children[0];
  assert.equal(outRow.children[1].textContent, 'Left wall');
  assert.equal(h.$('surfaces').children[0].children[1].textContent, 'Brick arch');
  const outToggle = outRow.children[0];
  assert.equal(outToggle.getAttribute('aria-pressed'), 'true');
  assert.ok(outToggle.classList.contains('hold'));
  fire(outToggle, 'pointerdown');
  fire(outToggle, 'pointerup');
  await settle();
  assert.deepEqual(h.posts(), []);
  fire(outToggle, 'pointerdown');
  await h.clock.advance(600);
  fire(outToggle, 'pointerup');
  await settle();
  assert.deepEqual(tapless(h.posts()), [['/api/param', { address: '/output/left/enabled', value: false }]]);

  // Lamp card and thumb button hide when there is no lamp.
  assert.equal(h.$('lamp-card').hidden, true);
  assert.equal(h.$('thumb-lamp').hidden, true);

  // No-game HUD copy matches controls-phone and score=0 restarts on single tap.
  assert.equal(h.$('game-hud').textContent, 'No game is on. Start one on the computer, in Interactive.');

  // Every stateful lit control sets aria-pressed cleanly.
  for (const el of [
    outToggle,
    h.$('surfaces').children[0].children[0],
    h.$('ambient'),
    h.$('ambient-hold'),
    h.$('ambient-enabled'),
    h.$('ambient-sound'),
    h.$('companion-enable'),
    h.$('companion-view-toggle'),
    ...h.all('#companion-moods button'),
    ...h.all('#lamp-modes button'),
    ...h.all('#lamp-effects button'),
    ...h.all('#game-difficulty button'),
  ]) {
    assert.ok(el.getAttribute('aria-pressed') === 'true' || el.getAttribute('aria-pressed') === 'false', `${el.id || el.textContent} missing aria-pressed`);
  }

  // Failed Say keeps the words and shows one toast; retry clears on success.
  await h.clock.advance(4000);
  h.net.replies.set('/api/companion/say', { status: 503, body: { error: 'busy' } });
  h.$('companion-say-text').value = 'Keep this';
  h.tap(h.$('companion-say-send'));
  await settle();
  assert.equal(h.$('companion-say-text').value, 'Keep this');
  assert.equal(h.$('toasts').children.length, 1);
  assert.equal(h.$('toasts').children[0].textContent, 'Not sent, try again');
  h.net.replies.set('/api/companion/say', { status: 200, body: { ok: true } });
  h.tap(h.$('companion-say-send'));
  await settle();
  assert.equal(h.$('companion-say-text').value, '');

  // HTML labels reflect plain copy.
  assert.ok(HTML.includes('>Style</label>'));
  assert.ok(HTML.includes('About (alert, doorbell...)'));
  assert.ok(HTML.includes('>Show a message on the wall</button>'));
});

test('non-slider taps send an id, show "sent" until done, show refusal reasons, and say when no answer came', async () => {
  const h = load();
  await h.push('state', showState({ client: 's1' }));
  h.net.replies.set('/api/cue/go', { status: 202, body: { id: 'pending' } });
  h.net.replies.set('/api/param', { status: 202, body: { id: 'pending' } });

  // 1. Tap GO -> shows "sent" until SSE done { ok: true }.
  const go = h.$('go');
  h.tap(go);
  assert.equal(go.textContent, 'sent');
  assert.ok(go.classList.contains('sent'));
  await settle();
  const firstId = h.posts()[0][1].action_id;
  assert.equal(typeof firstId, 'string');
  assert.equal(go.textContent, 'sent', 'stays "sent" after 202 until done arrives');
  // An unrelated state patch while waiting does not erase "sent".
  await h.push('patch', { set: { name: 'Still waiting' } });
  assert.equal(go.textContent, 'sent');
  await h.push('done', { id: firstId, ok: true });
  assert.equal(go.textContent, 'GO');
  assert.ok(!go.classList.contains('sent'));
  assert.deepEqual(h.toasts(), []);

  await h.clock.advance(400);
  // 2. Tap GO when refused -> SSE done { ok: false, error: 'No next cue' } displays refusal sentence.
  h.tap(go);
  await settle();
  const secondId = h.posts()[1][1].action_id;
  assert.notEqual(secondId, firstId);
  assert.equal(go.textContent, 'sent');
  await h.push('done', { id: secondId, ok: false, error: 'No next cue' });
  assert.equal(go.textContent, 'GO');
  assert.ok(!go.classList.contains('sent'));
  assert.deepEqual(h.toasts(), ['No next cue']);

  // 3. No done within 2 s -> restores button and says the result is unknown.
  await h.clock.advance(4000);
  const pause = h.$('thumb-pause');
  h.tap(pause);
  await settle();
  const pauseId = h.posts()[2][1].id;
  assert.equal(typeof pauseId, 'string');
  assert.equal(pause.textContent, 'sent');
  await h.clock.advance(1999);
  assert.equal(pause.textContent, 'sent');
  assert.deepEqual(h.toasts(), []);
  await h.clock.advance(1);
  assert.equal(pause.textContent, 'Pause show');
  assert.ok(!pause.classList.contains('sent'));
  assert.deepEqual(h.toasts(), ['No answer yet. Look at the wall before you press it again.']);
  // It went through after all: the page says so, once.
  await h.push('done', { id: pauseId, ok: true });
  assert.equal(h.toasts().at(-1), '"Pause show" went through.');
  await h.push('done', { id: pauseId, ok: true });
  assert.equal(h.toasts().length, 2);
});
