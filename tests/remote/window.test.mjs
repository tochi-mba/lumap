// A web page on a surface, and a shared window worked from the phone (remote-window.js): asking,
// waiting for the computer's yes, the picture, tapping, scrolling and typing on it, and leaving.
//
//   node --test tests/remote/window.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import { fire, load, settle, showState, shown } from './harness.mjs';

const read = path => fs.readFileSync(fileURLToPath(new URL(`../../${path}`, import.meta.url)), 'utf8');
const PICTURE = '/api/window/picture?screen=screen';
const LINK = 'https://youtu.be/dQw4w9WgXcQ';
const PNG = 'data:image/png;base64,AAAA';
const SAID_NO = 'Somebody at the computer said no.';
const PAIR_FIRST = 'Pair this phone first.';

const FILM = {
  id: 'screen', name: 'youtube.com', surfaces: ['wall'], page: true,
  buttons: ['play', 'back', 'forward', 'next', 'full', 'quieter', 'louder', 'mute'], trouble: null, note: null,
};
// What the stream tells every phone, and what `/api/window` tells this one.
const wall = (over = {}) => ({ can_open: true, why_not: null, opening: null, screens: [], n: 0, ...over });
const mine = (over = {}) => ({ ...wall(), may_open: false, pair_first: null, asking: null, ...over });
const working = (over = {}) => mine({ screens: [{ ...FILM, may_work: true }], ...over });

const answer = (h, url, body, status = 200) => h.net.replies.set(url, { status, body });
const accept = (h, url) => answer(h, url, { id: 'x' }, 202);
const posts = (h, url) => h.requests.filter(r => r.method === 'POST' && r.url === url);
const done = (h, over = {}) => {
  const { action } = h.requests.filter(r => r.method === 'POST').at(-1);
  assert.equal(typeof action, 'string', 'every request names itself, so its outcome can come back');
  return h.push('done', { id: action, ok: true, ...over });
};
// Something changed at the computer: the stream says so, and this phone's own part is read.
async function now(h, stream, me) {
  answer(h, '/api/window', me);
  await h.push('patch', { set: { window: stream } });
}

async function room(stream = wall(), me = mine(), over = {}) {
  const h = load();
  answer(h, '/api/window', me);
  await h.push('state', showState({
    client: 's1', surface_names: { wall: 'Main wall', desk: 'Desk' }, window: stream, ...over,
  }));
  h.tap(h.tab('room'));
  await settle();
  return h;
}

// The controls of the film, open, with its first picture there.
async function film(over = {}, stream = {}) {
  const h = await room(wall({ screens: [FILM], ...stream }), working(over));
  answer(h, PICTURE, { n: 1, png: PNG, wide: 640, high: 360 });
  h.tap(h.$('window-list').children[0]);
  await settle();
  return h;
}

const finger = (h, type, clientX, clientY, over = {}) => fire(h.$('window-view'), type, {
  pointerId: 1, isPrimary: true, button: 0, clientX, clientY, ...over,
});
function tapAt(h, x, y) {
  finger(h, 'pointerdown', x, y);
  finger(h, 'pointerup', x, y);
}
function paste(h, text) {
  h.$('page-link').value = text;
  fire(h.$('page-link'), 'input');
}

// ---- finding it, and the link ------------------------------------------------------------

test('only a full link sees any of it, and nothing is asked before the Room tab is open', async () => {
  const h = load();
  await h.push('state', showState({ window: wall({ screens: [FILM] }) }));
  assert.deepEqual(h.requests, []);
  h.tap(h.tab('room'));
  await settle();
  assert.deepEqual(h.gets(), ['/api/window']);
  assert.ok(shown(h.$('window-card')));

  const guest = load({ search: '?role=guest' });
  await guest.push('state', showState({ role: 'guest', window: null }));
  assert.equal(shown(guest.$('window-card')), false);
  assert.deepEqual(guest.requests, []);
});

test('the link is found in what an app shares, and what is no link says so', async () => {
  const h = await room();
  const found = text => h.page(`linkIn(${JSON.stringify(text)})`);
  assert.equal(found(`Look at this!\n${LINK}?si=ab\nSent from my phone`), `${LINK}?si=ab`);
  assert.equal(found(`(${LINK}).`), LINK);
  assert.equal(found('"A film"https://a.example/x, great'), 'https://a.example/x');
  assert.equal(found('https://en.wikipedia.org/wiki/Mirror_(film)'), 'https://en.wikipedia.org/wiki/Mirror_(film)');
  assert.equal(found(' youtube.com/watch?v=1 '), 'https://youtube.com/watch?v=1');
  for (const none of ['', 'hello there', 'javascript:alert(1)', 'file:///C:/x', 'https://', 'the end.']) {
    assert.equal(found(none), '', none);
  }
  paste(h, `My film ${LINK}`);
  assert.equal(h.$('page-found').textContent, 'Opens youtu.be.');
  paste(h, 'My film');
  assert.equal(h.$('page-found').textContent, 'There is no web link in that text yet.');
  h.tap(h.$('page-open'));
  await settle();
  assert.deepEqual(h.posts(), [], 'nothing is sent');
  assert.match(h.$('page-says').textContent, /^Paste a web link first/);
  assert.equal(h.$('page-code').hidden, true, 'there is nothing to make a code of');
});

test('a link goes to the surface that was picked, waits for a yes, opens and is on the wall', async () => {
  const h = await room();
  paste(h, `Watch ${LINK}`);
  assert.equal(h.$('page-open').textContent, 'Put it on Main wall');
  h.$('page-surface').value = 'desk';
  fire(h.$('page-surface'), 'change');
  assert.equal(h.$('page-open').textContent, 'Put it on Desk');

  accept(h, '/api/page/open');
  h.tap(h.$('page-open'));
  await settle();
  assert.deepEqual(posts(h, '/api/page/open').map(r => r.body), [{ url: LINK, surface: 'desk' }]);
  assert.equal(h.$('page-busy-text').textContent, 'Asking the computer...');
  await done(h);
  await now(h, wall({ n: 1 }), mine({ asking: 'you', said: { n: 1, ok: true, text: 'Say yes on the computer.' } }));
  assert.match(h.$('page-busy-text').textContent, /Somebody has to say yes there/);
  assert.equal(h.$('page-says').hidden, true, 'one line says it, not two');
  h.tap(h.$('page-open'));
  await settle();
  assert.equal(posts(h, '/api/page/open').length, 1, 'a second press asks nothing');
  assert.match(h.toasts().join(), /already asked/);

  const before = { said: { n: 1, ok: true, text: 'Say yes on the computer.' } };
  await now(h, wall({ n: 1, opening: 'youtube.com', can_open: false, why_not: 'Another page is still opening.' }),
    mine({ opening: 'youtube.com', ...before }));
  assert.match(h.$('page-busy-text').textContent, /^Opening youtube\.com/);
  assert.equal(h.$('page-why').hidden, true);

  await now(h, wall({ n: 2, screens: [FILM] }),
    working({ said: { n: 2, ok: true, text: 'youtube.com is on the wall.' } }));
  assert.equal(h.$('page-says').textContent, 'youtube.com is on the wall.');
  assert.equal(h.$('page-busy').hidden, true);
  assert.equal(h.$('page-link').value, '', 'the link does not stay behind');
  const row = h.$('window-list').children[0];
  assert.equal(row.getAttribute('aria-label'), 'Use youtube.com on Main wall');
});

test('a no is told once, is waited out, and can be asked again', async () => {
  // The words are the computer's own.
  assert.ok(read('crates/lumap-session/src/state/window_remote/mod.rs').includes(`ERR_SAID_NO: &str = "${SAID_NO}"`));
  const h = await room();
  accept(h, '/api/page/open');
  paste(h, LINK);
  h.tap(h.$('page-open'));
  await settle();
  await done(h);
  await now(h, wall({ n: 1 }), mine({ asking: 'you', said: { n: 1, ok: true, text: 'Say yes on the computer.' } }));
  await now(h, wall({ n: 2 }), mine({ said: { n: 2, ok: false, text: SAID_NO } }));
  assert.equal(h.$('page-says').textContent, `${SAID_NO} You can ask again in half a minute.`);
  assert.equal(h.$('page-says').className, 'notice bad');
  assert.deepEqual(h.toasts(), []);
  assert.equal(h.$('page-link').value, LINK, 'the link is still there to try again');

  h.tap(h.$('page-open'));
  await settle();
  assert.equal(posts(h, '/api/page/open').length, 1);
  assert.match(h.toasts().join(), /Wait half a minute/);
  for (let i = 0; i < 11; i += 1) {
    await h.clock.advance(3000);
    await h.push('ping', 1);
  }
  h.tap(h.$('page-open'));
  await settle();
  assert.equal(posts(h, '/api/page/open').length, 2);
});

test('a page that cannot open says why and offers its link as a QR code', async () => {
  const h = await room();
  accept(h, '/api/page/open');
  paste(h, LINK);
  h.tap(h.$('page-open'));
  await settle();
  await done(h);
  await now(h, wall({ n: 1 }), mine({ said: { n: 1, ok: false, text: 'The page took too long to open.' } }));
  assert.equal(h.$('page-says').textContent, 'The page took too long to open.');
  assert.ok(shown(h.$('page-code')));
  h.tap(h.$('page-code'));
  await settle();
  assert.deepEqual(posts(h, '/api/cast').map(r => r.body), [{ kind: 'url', surface: 'wall', payload: LINK }]);
  assert.match(h.$('page-says').textContent, /on the wall as a QR code/);
  assert.equal(h.$('page-code').hidden, true);

  // With no browser on the computer the code is offered at once.
  await now(h, wall({ n: 1, can_open: false, why_not: 'lumap needs a browser.' }), mine({ can_open: false }));
  assert.equal(h.$('page-why').textContent, 'lumap needs a browser.');
  paste(h, LINK);
  assert.ok(shown(h.$('page-code')));
  h.tap(h.$('page-open'));
  await settle();
  assert.equal(posts(h, '/api/page/open').length, 1);
  assert.ok(h.toasts().includes('lumap needs a browser.'));
});

test('a refusal that comes at once is said once, not again as an outcome', async () => {
  const h = await room();
  accept(h, '/api/page/open');
  paste(h, LINK);
  h.tap(h.$('page-open'));
  await settle();
  const why = 'The computer is already asking about another phone. Try again in a moment.';
  await done(h, { ok: false, error: why });
  assert.equal(h.$('page-says').textContent, why);
  await now(h, wall({ n: 1 }), mine({ asking: 'another', said: { n: 1, ok: false, text: why } }));
  assert.equal(h.$('page-says').textContent, why);
  assert.equal(h.$('page-busy').hidden, true, 'the question is about another phone');
  assert.deepEqual(h.toasts(), []);
});

test('a phone that slept while the computer asked hears how it ended', async () => {
  const h = await room();
  accept(h, '/api/page/open');
  paste(h, LINK);
  h.tap(h.$('page-open'));
  await settle();
  await done(h);
  await now(h, wall({ n: 1 }), mine({ asking: 'you', said: { n: 1, ok: true, text: 'Say yes on the computer.' } }));
  h.document.hidden = true;
  h.emitDocument('visibilitychange');
  h.document.hidden = false;
  h.emitDocument('visibilitychange');
  answer(h, '/api/window', working({ said: { n: 2, ok: true, text: 'youtube.com is on the wall.' } }));
  await h.push('state', showState({ client: 's2', window: wall({ n: 2, screens: [FILM] }) }));
  assert.equal(h.$('page-says').textContent, 'youtube.com is on the wall.');
  assert.equal(h.$('page-busy').hidden, true);
});

test('a lumap that was started again is not waited for', async () => {
  const h = await room();
  accept(h, '/api/page/open');
  paste(h, LINK);
  h.tap(h.$('page-open'));
  await settle();
  await done(h);
  h.stream.fail();
  await settle();
  await h.clock.advance(1000);
  await h.push('state', showState({ client: 's2', window: wall({ n: null }) }));
  assert.equal(h.$('page-says').textContent, 'lumap knows nothing of that page any more. Put it on again.');
  assert.equal(h.$('page-busy').hidden, true);
});

// ---- who may -----------------------------------------------------------------------------

test('a phone that is not paired types the PIN here and gets the controls', async () => {
  const h = await room(wall({ screens: [FILM] }), mine({ pair_first: PAIR_FIRST, screens: [{ ...FILM, may_work: false }] }));
  h.tap(h.$('window-list').children[0]);
  await settle();
  assert.equal(h.$('window-pair-why').textContent, PAIR_FIRST);
  assert.equal(shown(h.$('window-pin')), true);
  assert.equal(shown(h.$('window-work')), false);
  assert.equal(h.$('window-ask').hidden, true, 'one thing to do, not two');
  assert.ok(!h.gets().includes(PICTURE), 'no picture is asked for');

  answer(h, '/api/pair', { error: 'invalid pin' }, 401);
  h.$('window-pin').value = '11111111';
  h.tap(h.$('window-pair-go'));
  await settle();
  assert.match(h.$('window-pin-says').textContent, /^That PIN is not right/);

  // The PIN every phone may use lets it in, and does not make lumap remember it.
  answer(h, '/api/pair', { ok: true, role: 'full' });
  h.$('window-pin').value = '2222 2222';
  h.tap(h.$('window-pair-go'));
  await settle();
  assert.match(h.$('window-pin-says').textContent, /does not pair it/);

  answer(h, '/api/pair', { ok: true, role: 'full', phone: { id: 'p1' } });
  answer(h, '/api/window', mine({ screens: [{ ...FILM, may_work: false }] }));
  const streams = h.streams.length;
  h.$('window-pin').value = '33333333';
  fire(h.$('window-pin'), 'keydown', { key: 'Enter' });
  await settle();
  assert.deepEqual(posts(h, '/api/pair').at(-1).body, { pin: '33333333' });
  assert.equal(h.$('window-pin').value, '');
  assert.equal(h.streams.length, streams + 1, 'the stream is opened again as the phone it is now');
  await h.push('state', showState({ client: 's2', window: wall({ screens: [FILM] }) }));
  assert.equal(h.$('window-pair').hidden, true);
  assert.equal(shown(h.$('window-ask-go')), true);
});

test('the computer is asked for one window, and its yes brings the picture and the buttons', async () => {
  const h = await room(wall({ screens: [FILM] }), mine({ screens: [{ ...FILM, may_work: false }] }));
  h.tap(h.$('window-list').children[0]);
  await settle();
  assert.equal(h.document.activeElement, h.$('window-title'));
  accept(h, '/api/window/ask');
  h.tap(h.$('window-ask-go'));
  await settle();
  assert.deepEqual(posts(h, '/api/window/ask').map(r => r.body), [{ screen: 'screen' }]);
  await done(h);
  await now(h, wall({ n: 1, screens: [FILM] }),
    mine({ asking: 'you', screens: [{ ...FILM, may_work: false }], said: { n: 1, ok: true, text: 'Say yes on the computer.' } }));
  assert.match(h.$('window-busy-text').textContent, /Somebody has to say yes there/);
  assert.equal(shown(h.$('window-ask-go')), false);

  answer(h, PICTURE, { n: 1, png: PNG, wide: 640, high: 360 });
  await now(h, wall({ n: 2, screens: [FILM] }), working({ said: { n: 2, ok: true, text: 'You can use youtube.com now.' } }));
  assert.equal(h.$('window-says').textContent, 'You can use youtube.com now.');
  assert.equal(shown(h.$('window-picture')), true);
  assert.equal(h.$('window-picture').src, PNG);
  assert.equal(h.$('window-picture').getAttribute('alt'), 'Picture of youtube.com');
  assert.deepEqual(h.$('window-buttons').children.map(b => b.textContent), [
    'Play or pause', 'Back 10 s', 'Forward 10 s', 'Next', 'Full screen', 'Quieter', 'Louder', 'Sound on or off',
  ]);

  // Stopped at the computer: the picture is gone at once, and the way back is there.
  answer(h, PICTURE, { hidden: 'The computer has not said yes to this phone for this window yet.' });
  await now(h, wall({ n: 3, screens: [FILM] }),
    mine({ screens: [{ ...FILM, may_work: false }], said: { n: 3, ok: false, text: 'Somebody at the computer stopped it.' } }));
  assert.equal(h.$('window-says').textContent, 'Somebody at the computer stopped it.');
  assert.equal(h.$('window-picture').hidden, true);
  assert.equal(shown(h.$('window-work')), false);
  assert.equal(shown(h.$('window-ask-go')), true);
});

// ---- the picture -------------------------------------------------------------------------

test('the picture is asked for only while somebody looks, one at a time', async () => {
  const h = await film();
  const asked = () => h.gets().filter(url => url === PICTURE).length;
  assert.equal(asked(), 1);
  await h.clock.advance(1000);
  assert.equal(asked(), 3);

  h.net.replies.set(PICTURE, { hangs: true });
  await h.clock.advance(5000);
  assert.equal(asked(), 4, 'a slow one is not asked for again on top');
  assert.match(h.$('window-wait').textContent, /^The picture is late/);
  h.document.hidden = true;
  h.emitDocument('visibilitychange');
  assert.equal(h.requests.filter(r => r.url === PICTURE).at(-1).dropped, true);
  await h.clock.advance(5000);
  assert.equal(asked(), 4, 'a phone in a pocket asks for none');

  h.document.hidden = false;
  answer(h, PICTURE, { n: 9, png: PNG, wide: 640, high: 360 });
  h.emitDocument('visibilitychange');
  await h.push('state', showState({ client: 's2', window: wall({ screens: [FILM] }) }));
  await h.clock.advance(600);
  assert.equal(h.$('window-wait').hidden, true, 'the first new picture takes the line away');
  h.tap(h.$('window-close'));
  const left = asked();
  await h.clock.advance(3000);
  assert.equal(asked(), left);
  assert.equal(h.$('window-sheet').hidden, true);
  assert.equal(h.$('window-picture').hidden, true);
});

test('a picture kept off phones can be turned on, and a covered one cannot', async () => {
  const h = await film();
  answer(h, PICTURE, { hidden: 'Shared screens are kept off phones. Turn their picture on first.' });
  await h.clock.advance(500);
  assert.equal(h.$('window-picture').hidden, true);
  assert.match(h.$('window-wait').textContent, /kept off phones/);
  h.tap(h.$('window-show'));
  await settle();
  assert.deepEqual(posts(h, '/api/screens/remote-preview').map(r => r.body), [{ enabled: true }]);

  h.page("state.screens = [{ id: 'screen', name: 'youtube.com', covered: true }]");
  answer(h, PICTURE, { hidden: 'This screen is covered.' });
  await h.clock.advance(500);
  assert.equal(h.$('window-wait').textContent, 'This screen is covered.');
  assert.equal(h.$('window-show').hidden, true);
});

test('only a picture is ever shown as one, and names stay text', async () => {
  const h = await film({}, { screens: [{ ...FILM, name: '<b>x</b>' }] });
  assert.equal(h.$('window-title').textContent, '<b>x</b>');
  assert.equal(h.$('window-title').children.length, 0);
  answer(h, PICTURE, { n: 2, png: 'https://elsewhere.example/a.png' });
  await h.clock.advance(500);
  assert.equal(h.$('window-picture').src, PNG);
});

// ---- hands on it -------------------------------------------------------------------------

test('a tap shows at once where the finger was and lands on that share of the picture', async () => {
  const h = await film();
  accept(h, '/api/window/tap');
  tapAt(h, 180, 290); // the picture lies at 100, 200 and is 320 by 180
  const [mark] = h.$('window-marks').children;
  assert.deepEqual([mark.style.left, mark.style.top], ['80px', '90px']);
  assert.equal(mark.className, 'window-mark', 'not known yet');
  await settle();
  assert.deepEqual(posts(h, '/api/window/tap').at(-1).body, {
    screen: 'screen', x: 0.25, y: 0.5, button: 'left', double: false,
  });
  await done(h);
  assert.ok(mark.classList.contains('landed'));
  await h.clock.advance(1000);
  assert.equal(h.$('window-marks').children.length, 0);

  h.tap(h.all('#window-press button').find(b => b.dataset.press === 'right'));
  assert.match(h.$('window-hint').textContent, /right button/);
  tapAt(h, 100, 200);
  await settle();
  assert.deepEqual(posts(h, '/api/window/tap').at(-1).body, {
    screen: 'screen', x: 0, y: 0, button: 'right', double: false,
  });
});

test('a tap that did not land says why: a black edge, another phone, a hand at the mouse', async () => {
  const h = await film();
  accept(h, '/api/window/tap');
  for (const error of [
    'That spot is not on the window any more, so nothing was pressed.',
    'Another phone is using this window. Try again in a moment.',
    "Somebody is using the computer's mouse or keyboard. Try again in a moment.",
    'lumap is in show mode. Leave it on the computer first.',
  ]) {
    tapAt(h, 101, 210);
    await settle();
    await done(h, { ok: false, error });
    assert.equal(h.$('window-says').textContent, error);
    assert.equal(h.$('window-says').className, 'notice bad');
    assert.ok(h.$('window-marks').children.at(-1).classList.contains('missed'));
  }
  tapAt(h, 180, 290);
  await settle();
  await done(h);
  assert.equal(h.$('window-says').hidden, true, 'a tap that lands takes the line away');

  const sent = posts(h, '/api/window/tap').length;
  tapAt(h, 40, 210);
  await settle();
  assert.equal(posts(h, '/api/window/tap').length, sent, 'beside the picture nothing is sent');
  assert.match(h.$('window-says').textContent, /beside the picture/);
});

test('nothing is pressed blind: before the first picture a tap waits', async () => {
  const h = await room(wall({ screens: [FILM] }), working());
  answer(h, PICTURE, { wait: true });
  h.tap(h.$('window-list').children[0]);
  await settle();
  assert.equal(h.$('window-wait').textContent, 'The picture is on its way...');
  tapAt(h, 180, 290);
  await settle();
  assert.deepEqual(h.posts(), []);
  assert.match(h.$('window-says').textContent, /^Wait for the picture/);
});

test('a drag scrolls and never presses, and waits for the answer before it scrolls on', async () => {
  const h = await film();
  accept(h, '/api/window/scroll');
  const scrolls = () => posts(h, '/api/window/scroll').map(r => r.body);
  finger(h, 'pointerdown', 260, 290);
  finger(h, 'pointermove', 262, 284); // still a tap's worth
  await settle();
  assert.deepEqual(scrolls(), []);
  finger(h, 'pointermove', 262, 250); // 40 px up, notches of 16.2 px
  await settle();
  assert.deepEqual(scrolls(), [{ screen: 'screen', x: 0.5, y: 0.5, dx: 0, dy: -2 }]);
  finger(h, 'pointermove', 262, 220);
  finger(h, 'pointermove', 262, 200);
  finger(h, 'pointerup', 262, 200);
  await settle();
  assert.equal(scrolls().length, 1, 'the rest waits');
  await done(h);
  assert.deepEqual(scrolls().slice(1), [{ screen: 'screen', x: 0.5, y: 0.5, dx: 0, dy: -3 }]);
  await done(h);
  assert.equal(scrolls().length, 2);
  assert.deepEqual(posts(h, '/api/window/tap'), []);

  // Two fingers zoom the page: that is the browser's.
  finger(h, 'pointerdown', 180, 290);
  finger(h, 'pointerdown', 220, 290, { pointerId: 2, isPrimary: false });
  finger(h, 'pointerup', 220, 290, { pointerId: 2, isPrimary: false });
  finger(h, 'pointerup', 180, 290);
  await settle();
  assert.deepEqual(posts(h, '/api/window/tap'), []);

  h.tap(h.$('window-page-down'));
  await settle();
  assert.equal(scrolls().at(-1).dy, -5, 'and there is a way without dragging');
});

test('the big buttons send their names, and a window without a film has only the sound', async () => {
  const h = await film();
  const button = name => h.$('window-buttons').children.find(b => b.textContent === name);
  h.tap(button('Play or pause'));
  h.tap(button('Back 10 s'));
  await settle();
  assert.deepEqual(posts(h, '/api/window/button').map(r => r.body.button), ['play', 'back']);
  await now(h, wall({ screens: [{ ...FILM, buttons: ['quieter', 'louder', 'mute', 'record'] }] }), working());
  assert.deepEqual(h.$('window-buttons').children.map(b => b.dataset.button), ['quieter', 'louder', 'mute']);
});

test('what is typed goes out in order and leaves the box at once', async () => {
  const h = await film();
  accept(h, '/api/window/type');
  const typed = () => posts(h, '/api/window/type').map(r => r.body.text ?? r.body.key);
  const box = h.$('window-text');
  box.value = 'cats';
  fire(box, 'keydown', { key: 'Enter' });
  assert.equal(box.value, '');
  await settle();
  assert.deepEqual(typed(), ['cats']);
  await done(h);
  assert.deepEqual(typed(), ['cats', 'enter']);
  await done(h);

  // Words that did not get there come back; hidden ones never do.
  box.value = 'dogs';
  h.tap(h.$('window-type'));
  await settle();
  await done(h, { ok: false, error: 'The computer is locked.' });
  assert.equal(box.value, 'dogs');
  h.tap(h.$('window-mask'));
  assert.ok(box.classList.contains('masked'));
  box.value = 'hunter2';
  h.tap(h.$('window-type'));
  await settle();
  await done(h, { ok: false, error: 'The computer is locked.' });
  assert.equal(box.value, '');
  assert.equal(h.$('window-says').textContent, 'The computer is locked. The box was emptied, so type it again.');
  assert.ok(!h.body.textContent.includes('hunter2'));
  assert.ok(!h.page('JSON.stringify([shared, state])').includes('hunter2'));

  box.value = 'half a pass';
  h.document.hidden = true;
  h.emitDocument('visibilitychange');
  assert.equal(box.value, '', 'nor when the phone is put away');
});

test('a long text goes in parts lumap takes, and no letter is cut in two', async () => {
  const h = await film();
  const parts = h.page("partsOf('a'.repeat(511) + 'é' + '\u{1F600}'.repeat(130))");
  assert.deepEqual([...parts].map(p => Buffer.byteLength(p)), [511, 510, 12]);
});

// ---- when things go away -------------------------------------------------------------------

test('without lumap nothing is pressed, the picture is said to be old, and it goes on by itself', async () => {
  const h = await film();
  h.net.down = true;
  h.stream.fail();
  await settle();
  await h.clock.advance(600);
  assert.match(h.$('window-wait').textContent, /^No word from lumap/);
  assert.ok(h.$('window-view').classList.contains('old'));
  tapAt(h, 180, 290);
  await settle();
  assert.deepEqual(posts(h, '/api/window/tap'), []);
  assert.equal(h.$('window-says').textContent, 'Not sent: waiting for lumap');

  h.net.down = false;
  h.net.state = showState({ window: wall({ screens: [FILM] }) });
  answer(h, PICTURE, { n: 5, png: PNG, wide: 640, high: 360 });
  await h.clock.advance(20000);
  await h.push('state', showState({ client: 's2', window: wall({ screens: [FILM] }) }));
  await h.clock.advance(600);
  assert.equal(h.$('window-wait').hidden, true);
  assert.deepEqual(posts(h, '/api/window/tap'), [], 'the old tap never lands late');
});

test('a window that is gone closes its controls and says so; one this phone took off does not', async () => {
  const h = await film();
  await now(h, wall(), mine());
  assert.equal(h.$('window-sheet').hidden, true);
  assert.deepEqual(h.toasts(), ['youtube.com is not on the wall any more']);

  const mineOff = await film();
  accept(mineOff, '/api/page/close');
  mineOff.answers.confirm = false;
  mineOff.tap(mineOff.$('window-off'));
  await settle();
  assert.deepEqual(mineOff.posts(), [], 'a slip takes nothing off');
  mineOff.answers.confirm = true;
  mineOff.tap(mineOff.$('window-off'));
  await settle();
  assert.deepEqual(posts(mineOff, '/api/page/close').map(r => r.body), [{ screen: 'screen' }]);
  await done(mineOff);
  assert.equal(mineOff.$('window-sheet').hidden, true);
  await now(mineOff, wall({ n: 1 }), mine({ said: { n: 1, ok: true, text: 'The page is off the wall.' } }));
  assert.deepEqual(mineOff.toasts(), ['The page is off the wall.']);
});

test('trouble is told beside the controls, and Blackout stays in reach', async () => {
  const h = await film();
  await now(h, wall({ screens: [{ ...FILM, trouble: 'The show is running.', note: 'Films here come out black.' }] }), working());
  assert.equal(h.$('window-trouble').textContent, 'The show is running.');
  assert.equal(h.$('window-note').textContent, 'Films here come out black.');
  assert.equal(shown(h.$('blackout')), true);
  assert.ok(!h.$('blackout').inert);
  h.emitDocument('keydown', { key: 'Escape' });
  assert.equal(h.$('window-sheet').hidden, true);
});

test('a locked phone keeps no window, link or typed word', async () => {
  const h = await film();
  h.$('window-text').value = 'secret words';
  h.$('page-link').value = LINK;
  await h.push('bye', { reason: 'revoked' });
  assert.equal(h.document.getElementById('window-sheet'), null);
  assert.equal(h.page("$('window-text').value"), '');
  assert.equal(h.page("$('page-link').value"), '');
  assert.equal(h.page("$('window-title').textContent"), '');
  assert.equal(h.page('shared.me'), null);
  await h.clock.advance(5000);
  assert.equal(h.gets().filter(url => url === PICTURE).length, 1);
});
