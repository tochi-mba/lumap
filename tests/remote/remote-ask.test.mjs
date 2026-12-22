// The phone remote's Ask tab (the Claude room assistant), on the harness of harness.mjs:
// what it says when it cannot be used, asking, approvals, the feed and hold to talk.
//
//   node --test tests/remote/remote.test.mjs tests/remote/remote-ask.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { assistant, fire, load, settle, showState, shown } from './harness.mjs';

test('the Ask tab says why it cannot be used, and what has been spent', async () => {
  const h = load();
  const now = over => h.push('patch', { set: { assistant: assistant(over) } });
  await h.push('state', showState({ assistant: null }));
  assert.equal(h.$('ask-off').hidden, false);
  assert.equal(h.$('ask-input').disabled, true);
  assert.equal(h.$('ask-send').disabled, true);
  assert.equal(h.$('ask-budget').hidden, true);

  await now({ enabled: false });
  assert.equal(h.$('ask-off').hidden, false);
  assert.equal(h.$('ask-send').disabled, true);

  await now({});
  assert.equal(h.$('ask-off').hidden, true);
  assert.equal(h.$('ask-readonly').hidden, true);
  assert.equal(h.$('ask-input').disabled, false);
  assert.equal(h.$('ask-send').disabled, false);
  assert.equal(h.$('ask-cost').textContent, '$0.25 of $1.00');
  assert.equal(h.$('ask-budget').hidden, false);
  assert.equal(h.$('ask-budget').className, 'meter');
  assert.equal(h.$('ask-budget').attrs['aria-valuenow'], '25');
  assert.equal(h.$('ask-budget-fill').style.width, '25%');

  await now({ read_only: true });
  assert.equal(h.$('ask-readonly').hidden, false);

  await now({ cost_usd: 0.85 });
  assert.equal(h.$('ask-budget').className, 'meter warn');
  await now({ cost_usd: 1.2 });
  assert.equal(h.$('ask-budget').className, 'meter over');
  assert.equal(h.$('ask-cost').textContent, '$1.20 of $1.00');
  assert.equal(h.$('ask-budget-fill').style.width, '100%');
  await now({ max_budget_usd: 0 });
  assert.equal(h.$('ask-budget').hidden, true);
  assert.equal(h.$('ask-cost').textContent, '$0.25');

  assert.equal(h.$('ask-error').hidden, true);
  await now({ last_error: 'The budget is spent.' });
  assert.equal(h.$('ask-error').hidden, false);
  assert.equal(h.$('ask-error').textContent, 'The budget is spent.');
});

test('asking: Enter or a chip sends, the spinner shows at once, and Stop and Undo are there', async () => {
  const h = load();
  await h.push('state', showState());
  h.tap(h.tab('ask'));
  const input = h.$('ask-input');
  const enter = () => fire(input, 'keydown', { key: 'Enter' });
  assert.equal(h.$('ask-busy').hidden, true);
  assert.equal(h.$('ask-stop').disabled, true);
  assert.equal(h.$('ask-undo').disabled, true);

  input.value = '  Is the door lined up?  ';
  fire(input, 'keydown', { key: 'a' });
  assert.deepEqual(h.posts(), []);
  enter();
  assert.equal(h.$('ask-busy').hidden, false, 'before lumap has answered');
  assert.equal(h.$('ask-send').disabled, true);
  await settle();
  assert.deepEqual(h.posts(), [['/remote/ask', { prompt: 'Is the door lined up?' }]]);
  assert.equal(input.value, '');

  // One question at a time.
  input.value = 'And the window?';
  enter();
  await settle();
  assert.equal(h.posts().length, 1);
  assert.deepEqual(h.toasts(), ['Claude is still working. Stop it first, or wait.']);
  assert.equal(input.value, 'And the window?');

  await h.push('patch', { set: { assistant: assistant({ running: true }) } });
  assert.equal(h.$('ask-busy').hidden, false);
  assert.equal(h.$('ask-busy-text').textContent, 'Claude is working...');
  assert.equal(h.$('ask-stop').disabled, false);
  assert.equal(h.$('ask-undo').disabled, true);
  h.tap(h.$('ask-stop'));
  await settle();
  assert.deepEqual(h.posts().at(-1), ['/remote/assistant/stop', {}]);

  // The steps come down the stream, newest on top.
  const feed = h.$('ask-feed');
  await h.push('ask', {
    latest_seq: 2,
    reset: false,
    events: [
      { seq: 1, kind: 'prompt', title: 'Asked', detail: 'Is the door lined up?' },
      { seq: 2, kind: 'step', title: 'Looking at the wall', detail: '' },
    ],
  });
  assert.deepEqual(feed.children.map(row => row.children[0].textContent), ['Looking at the wall', 'Asked']);
  assert.equal(feed.children[0].className, 'ask-step step');
  assert.equal(feed.children[0].children.length, 1, 'no empty line under a step without detail');
  assert.equal(feed.children[1].className, 'ask-step prompt');
  assert.equal(feed.children[1].children[1].textContent, 'Is the door lined up?');
  assert.equal(h.$('ask-feed-empty').hidden, true);
  assert.equal(h.page('sync.askSince'), 2);

  await h.push('ask', { latest_seq: 3, reset: false, events: [{ seq: 3, kind: 'done', title: 'Done', detail: 'It is lined up.' }] });
  await h.push('patch', { set: { assistant: assistant({ can_undo: true, latest_seq: 3 }) } });
  assert.equal(h.$('ask-busy').hidden, true);
  assert.equal(h.$('ask-stop').disabled, true);
  assert.equal(h.$('ask-undo').disabled, false);
  h.tap(h.$('ask-undo'));
  await settle();
  assert.deepEqual(h.posts().at(-1), ['/remote/assistant/undo', {}]);
  assert.equal(h.toasts().at(-1), "Undoing Claude's last changes");

  // A chip asks its whole question. If lumap never says it started, the spinner stops.
  h.tap(h.all('#ask-chips button')[0]);
  await settle();
  assert.deepEqual(h.posts().at(-1), ['/remote/ask', { prompt: 'What do you see on the wall right now?' }]);
  assert.equal(h.$('ask-busy').hidden, false);
  await h.clock.advance(6000);
  assert.equal(h.$('ask-busy').hidden, true);

  // A question that could not be sent stays in the box.
  h.net.down = true;
  input.value = 'Hello?';
  enter();
  await settle();
  assert.equal(h.$('ask-busy').hidden, true);
  assert.equal(input.value, 'Hello?');
  assert.equal(h.toasts().at(-1), 'Not sent: lumap cannot be reached');
});

test('an approval says what Claude wants, warns about a photo, and is answered', async () => {
  const h = load({ vibrate: true });
  const pending = {
    id: 'req-1', action: 'look at the room', summary: 'Take a photo and check the door.', uses_photo: true,
  };
  const waiting = over => assistant({ running: true, pending_approval: pending, ...over });
  await h.push('state', showState({ assistant: waiting({ allow_photos: true }) }));
  assert.equal(h.$('ask-approval').hidden, false);
  assert.equal(h.$('ask-approval-title').textContent, 'Claude wants to: look at the room');
  assert.equal(h.$('ask-approval-body').textContent, 'Take a photo and check the door.');
  assert.equal(h.$('ask-approval-photo').hidden, false);
  assert.match(h.$('ask-approval-photo').textContent, /sends a camera photo of your room/);
  assert.equal(h.$('ask-approve').disabled, false);
  assert.equal(h.$('ask-busy-text').textContent, 'Claude is waiting for your answer');
  assert.equal(h.$('ask-dot').hidden, false, 'the tab says so from wherever you are');
  assert.ok(h.$('ask-dot').classList.contains('alert'));
  assert.deepEqual(h.seen.vibrations, [[20, 40, 20]]);

  h.tap(h.tab('ask'));
  assert.equal(h.$('ask-dot').hidden, true);
  h.tap(h.$('ask-approve'));
  h.tap(h.$('ask-skip'));
  await settle();
  assert.deepEqual(h.posts(), [
    ['/remote/assistant/approve', { id: 'req-1', allow: true }],
    ['/remote/assistant/approve', { id: 'req-1', allow: false }],
  ]);

  // Photos are off in lumap: Approve would be refused there, so it is not offered here.
  await h.push('patch', { set: { assistant: waiting({ allow_photos: false }) } });
  assert.match(h.$('ask-approval-photo').textContent, /photos are turned off/);
  assert.equal(h.$('ask-approve').disabled, true);
  h.tap(h.$('ask-approve'));
  await settle();
  assert.equal(h.posts().length, 2);
  assert.equal(h.seen.vibrations.filter(Array.isArray).length, 1, 'one buzz for one request');

  // No photo, no warning. No request, no card.
  const nudge = { id: 'req-2', action: 'move a surface', summary: 'Nudge the door.', uses_photo: false };
  await h.push('patch', { set: { assistant: waiting({ pending_approval: nudge }) } });
  assert.equal(h.$('ask-approval-title').textContent, 'Claude wants to: move a surface');
  assert.equal(h.$('ask-approval-photo').hidden, true);
  assert.equal(h.$('ask-approve').disabled, false);
  await h.push('patch', { set: { assistant: waiting({ pending_approval: null }) } });
  assert.equal(h.$('ask-approval').hidden, true);
});

test('a feed that started again is shown again, and the stream resumes where the feed is', async () => {
  const h = load();
  await h.push('state', showState());
  const feed = h.$('ask-feed');
  const titles = () => feed.children.map(row => row.children[0].textContent);
  const done = { seq: 41, kind: 'done', title: 'Done' };
  await h.push('ask', { latest_seq: 41, reset: false, events: [{ seq: 40, kind: 'step', title: 'Old step' }, done] });
  assert.deepEqual(titles(), ['Done', 'Old step']);
  assert.equal(h.$('ask-dot').hidden, false, 'news on a tab that is not open');
  assert.ok(!h.$('ask-dot').classList.contains('alert'));
  await h.push('ask', { latest_seq: 41, reset: false, events: [done] });
  assert.equal(feed.children.length, 2, 'a step is never shown twice');

  // A new connection asks only for what the feed does not have.
  h.stream.fail();
  await settle();
  await h.clock.advance(500);
  assert.equal(h.streams.length, 2);
  assert.equal(h.stream.url, '/api/v1/events?ask_since=41');

  // lumap was started again: its numbering is back at 1. Waiting for step 42 would wait for ever.
  await h.push('state', showState());
  await h.push('ask', {
    latest_seq: 1,
    reset: true,
    events: [{ seq: 1, kind: 'prompt', title: 'Asked', detail: 'Fresh start' }],
  });
  assert.deepEqual(titles(), ['Asked']);
  assert.equal(h.page('sync.askSince'), 1);
  await h.push('ask', { latest_seq: 0, reset: true, events: [] });
  assert.deepEqual(titles(), []);
  assert.equal(h.page('sync.askSince'), 0);
  assert.equal(h.$('ask-feed-empty').hidden, false);

  // A long run keeps the newest eighty steps.
  const many = Array.from({ length: 100 }, (_, i) => ({ seq: i + 1, kind: 'step', title: `Step ${i + 1}` }));
  await h.push('ask', { latest_seq: 100, reset: false, events: many });
  assert.equal(feed.children.length, 80);
  assert.equal(titles()[0], 'Step 100');
  assert.equal(titles()[79], 'Step 21');

  h.tap(h.tab('ask'));
  assert.equal(h.$('ask-dot').hidden, true);
  h.tap(h.tab('show'));
  assert.equal(h.$('ask-dot').hidden, true, 'seen is seen');
});

test('hold to talk fills the box and never sends by itself', async () => {
  const none = load();
  assert.equal(none.$('ask-voice').hidden, true, 'no speech recognition, no button');

  const h = load({ speech: true });
  await h.push('state', showState());
  const voice = h.$('ask-voice');
  assert.equal(voice.hidden, false);
  // First press asks in the page, and nothing listens yet.
  assert.equal(h.$('ask-voice-question').hidden, true);
  h.tap(h.tab('ask'));
  fire(voice, 'pointerdown');
  assert.equal(shown(h.$('ask-voice-question')), true);
  assert.match(h.$('ask-voice-question-text').textContent, /may send what you say to its maker.*lumap never gets the sound/);
  assert.equal(h.seen.recognitions.filter(r => r.started).length, 0);
  h.tap(h.$('ask-voice-yes'));
  assert.equal(h.$('ask-voice-question').hidden, true);
  assert.equal(h.seen.recognitions.filter(r => r.started).length, 0, 'the yes itself does not listen');
  assert.deepEqual(h.seen.confirms, [], "never the browser's own box");

  // Second live hold starts recognition while the finger is down.
  fire(voice, 'pointerdown');
  const [first] = h.seen.recognitions.filter(r => r.started);
  assert.ok(first);
  assert.equal(first.started, true);
  assert.equal(voice.textContent, 'Listening...');
  first.onresult({ results: [[{ transcript: 'is the door ' }], [{ transcript: 'lined up' }]] });
  assert.equal(h.$('ask-input').value, 'is the door lined up');
  fire(voice, 'pointerup');
  assert.equal(first.stopped, true);
  assert.equal(voice.textContent, 'Hold to talk');
  assert.deepEqual(h.posts(), [], 'a misheard sentence must not spend money');

  fire(voice, 'pointerdown');
  const active = h.seen.recognitions.filter(r => r.started);
  assert.equal(active.length, 2);
  active[1].onerror({ error: 'not-allowed' });
  fire(voice, 'pointercancel');
  assert.equal(voice.textContent, 'Hold to talk');
  assert.equal(h.toasts().at(-1), 'The microphone is not allowed on this page. Type instead.');
});

test('over plain http Hold to talk is not offered, and the secure page is, where lumap serves one', async () => {
  // Chrome has speech recognition on plain http too, and it fails at the first word.
  const plain = load({ speech: true, secure: false, hostname: '192.168.1.20' });
  await plain.push('state', showState());
  plain.tap(plain.tab('ask'));
  assert.equal(plain.$('ask-voice').hidden, true, 'no button that cannot work');
  assert.equal(plain.$('ask-secure').hidden, true, 'no secure page to offer yet');

  await plain.push('patch', { set: { secure_port: 8443 } });
  assert.equal(shown(plain.$('ask-secure')), true);
  assert.equal(plain.$('ask-secure-link').getAttribute('href'), 'https://192.168.1.20:8443/');
  assert.ok(!plain.$('ask-secure-link').getAttribute('href').includes('token'), 'no token in a link');

  // On the secure page itself the button is there and nothing is offered.
  const secure = load({ speech: true, secure: true });
  await secure.push('state', showState({ secure_port: 8443 }));
  assert.equal(secure.$('ask-voice').hidden, false);
  assert.equal(secure.$('ask-secure').hidden, true);

  // If a browser still says isSecureContext is false on https, do not link back to itself.
  const untrusted = load({ speech: true, secure: false, hostname: '192.168.1.20' });
  untrusted.page("location.protocol = 'https:'");
  await untrusted.push('state', showState({ secure_port: 8443 }));
  untrusted.tap(untrusted.tab('ask'));
  assert.equal(untrusted.$('ask-voice').hidden, true);
  assert.equal(untrusted.$('ask-secure').hidden, true);
});

test('I will type puts the question and the button away for this visit, and nothing ever listens', async () => {
  const h = load({ speech: true, secure: true });
  await h.push('state', showState());
  h.tap(h.tab('ask'));
  const voice = h.$('ask-voice');
  fire(voice, 'pointerdown');
  h.tap(h.$('ask-voice-no'));
  assert.equal(h.$('ask-voice-question').hidden, true);
  assert.equal(voice.hidden, true);
  assert.equal(h.document.activeElement, h.$('ask-input'), 'the box is ready');
  assert.equal(h.seen.recognitions.filter(r => r.started).length, 0);
  assert.deepEqual(h.seen.confirms, []);
});

test('a browser that can keeps the voice on the phone, says so and has nothing to ask', () => {
  const h = load({ speech: 'local', secure: true });
  h.tap(h.tab('ask'));
  assert.equal(shown(h.$('ask-voice-local')), true);
  assert.equal(h.$('ask-voice-local').textContent, 'Your voice stays on this phone.');
  fire(h.$('ask-voice'), 'pointerdown');
  const rec = h.seen.recognitions.find(r => r.started);
  assert.equal(rec.processLocally, true);
  assert.equal(h.$('ask-voice-question').hidden, true);

  // The phone has not got this language: the page asks before it goes the other way.
  rec.onerror({ error: 'language-not-supported' });
  rec.onend();
  assert.equal(h.$('ask-voice-local').hidden, true, 'no promise that no longer holds');
  assert.equal(shown(h.$('ask-voice-question')), true);
  fire(h.$('ask-voice'), 'pointerdown');
  assert.equal(h.seen.recognitions.filter(r => r.started).length, 1, 'not before the yes');

  // Where the browser cannot promise it, the line is not there.
  const other = load({ speech: true, secure: true });
  assert.equal(other.$('ask-voice-local').hidden, true);
});

test('voice shows a toast when setting processLocally fails', () => {
  const h = load({ speech: 'local-throws', secure: true });
  fire(h.$('ask-voice'), 'pointerdown');
  assert.equal(h.$('ask-voice').textContent, 'Hold to talk');
  assert.match(h.toasts().at(-1) || '', /not available locally/i);
});

test('voice explains network, audio-capture, and language errors clearly', async () => {
  const h = load({ speech: true, secure: true });
  await h.push('state', showState());
  const voice = h.$('ask-voice');
  fire(voice, 'pointerdown');
  h.tap(h.$('ask-voice-yes'));
  fire(voice, 'pointerdown');
  const rec = h.seen.recognitions.find(r => r.started);
  assert.ok(rec);
  rec.onerror({ error: 'network' });
  assert.equal(h.toasts().at(-1), 'Speech recognition could not reach its service. Type instead.');
  rec.onerror({ error: 'audio-capture' });
  assert.equal(h.toasts().at(-1), 'No microphone was found on this device. Type instead.');
  rec.onerror({ error: 'language-not-supported' });
  assert.equal(h.toasts().at(-1), 'Voice recognition is not available for this language. Type instead.');
  h.document.hidden = true;
  h.emitDocument('visibilitychange');
  assert.equal(rec.stopped, true);
});
