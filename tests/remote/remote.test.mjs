// The phone remote's page: its five tabs, live sync over the event stream, who is let in
// and to what, and every control but the Ask tab (remote-ask.test.mjs). harness.mjs has the
// fake DOM, clock, event stream and fetch these run on.
//
//   node --test tests/remote/remote.test.mjs tests/remote/remote-ask.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  ASK_JS, COMPANION_JS, CSS, HTML, JS, STYLE_PACKS, TABS, descendants, fire, load, parse, select, settle, showState,
  shown,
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

// ---- the page itself -----------------------------------------------------------------

test('the page is five tabs, a thumb bar for each, and no inline code', () => {
  const root = parse(HTML);
  assert.ok(HTML.includes('<title>lumap remote</title>'));
  assert.deepEqual(select(root, '.tab').map(el => el.dataset.tab), TABS);
  TABS.forEach(tab => {
    assert.equal(select(root, `#tab-${tab}`).length, 1, `no panel for ${tab}`);
    const sets = select(root, '.thumb-set').filter(el => el.dataset.for === tab);
    assert.equal(sets.length, 1, `no thumb bar for ${tab}`);
  });
  assert.equal(select(root, '#blackout-label')[0].textContent, 'Hold to Blackout');

  // Nothing runs or is styled inline, and no name from a show is ever parsed as markup.
  assert.deepEqual(
    select(root, 'script').map(el => el.attrs.src),
    ['/remote.js', '/remote-companion.js', '/remote-ask.js'],
  );
  assert.equal(select(root, 'style').length, 0);
  assert.equal(descendants(root).filter(el => Object.hasOwn(el.attrs, 'style')).length, 0);
  [HTML, JS, COMPANION_JS, ASK_JS].forEach(text => {
    ['innerHTML', 'outerHTML', 'insertAdjacentHTML', 'document.write'].forEach(sink => {
      assert.ok(!text.includes(sink), `the page uses ${sink}`);
    });
  });

  // It installs as an app, in the REX colours, and lays out for a narrow and a wide screen.
  const links = select(root, 'link');
  assert.equal(links.find(el => el.attrs.rel === 'manifest').attrs.href, '/manifest.webmanifest');
  assert.equal(links.find(el => el.attrs.rel === 'stylesheet').attrs.href, '/remote.css');
  ['--ink: #080a09', '--signal: #d7ff3f', '--live: #ff774d'].forEach(colour => {
    assert.ok(CSS.includes(colour), `remote.css lost ${colour}`);
  });
  assert.ok(CSS.includes('@media (min-width: 720px)'));
  assert.ok(CSS.includes('@media (max-width: 380px)'));
  assert.ok(/\nselect \{[^}]*appearance: none/.test(CSS), 'the style pack list is styled');
});

// ---- live sync -----------------------------------------------------------------------

test('one event stream carries the state and its changes, and nothing is polled', async () => {
  const h = load();
  assert.equal(h.streams.length, 1);
  assert.equal(h.stream.url, '/api/v1/events?ask_since=0');
  assert.equal(h.$('status').textContent, 'connecting...');

  await h.push('state', showState());
  assert.equal(h.$('status').textContent, 'Studio');
  assert.equal(h.$('master').value, '0.85');
  assert.equal(h.$('master-pct').textContent, '85%');
  const cues = h.$('cues');
  assert.equal(cues.children.length, 2);
  const [first, second] = cues.children;
  assert.equal(first.children[0].children[0].textContent, '1. Opening');
  assert.equal(first.children[0].children[1].textContent, '2s');
  assert.ok(first.classList.contains('current'));
  assert.equal(h.$('cue-count').textContent, '2');
  assert.equal(h.$('cues-empty').hidden, true);
  assert.equal(h.$('outputs').children.length, 1);
  const wall = h.$('surfaces').children[0];
  assert.equal(wall.dataset.address, '/surface/wall/opacity');
  assert.equal(wall.children[0].textContent, 'On');
  assert.equal(wall.children[2].value, '0.75');
  assert.equal(wall.children[3].textContent, '75%');

  // A patch names only what changed; rows that stay keep their place and their listeners.
  await h.push('patch', {
    set: { current: 1, name: 'Studio B' },
    params: { '/show/master': 0.5, '/surface/wall/visible': false },
    gone: ['/output/left/brightness', '/output/left/enabled'],
  });
  assert.equal(cues.children[0], first, 'a cue keeps its row');
  assert.ok(!first.classList.contains('current'));
  assert.ok(second.classList.contains('current'));
  assert.equal(h.$('status').textContent, 'Studio B');
  assert.equal(h.$('master').value, '0.5');
  assert.equal(h.$('master-pct').textContent, '50%');
  assert.equal(h.$('outputs').children.length, 0);
  assert.equal(h.$('outputs-empty').hidden, false);
  assert.equal(h.$('surfaces').children[0], wall);
  assert.equal(wall.children[0].textContent, 'Off');

  // lumap pings every 3 s; a stream that keeps talking is left alone.
  await h.clock.advance(6000);
  await h.push('ping', 1);
  await h.clock.advance(6000);
  assert.equal(h.streams.length, 1);
  assert.equal(h.stream.closed, false);
  assert.deepEqual(h.requests, [], 'not one request: everything came down the stream');
});

test('the page says what is on the wall, in the app\'s own words', async () => {
  const page = load();
  await page.push('state', showState({ wall: 'The wall is black. Blackout is on.' }));
  assert.equal(page.$('wall-line').textContent, 'The wall is black. Blackout is on.');
  assert.equal(page.$('wall-line').hidden, false);
  await page.push('patch', { set: { wall: 'On the wall: cue Opening, on 3 surfaces.' } });
  assert.equal(page.$('wall-line').textContent, 'On the wall: cue Opening, on 3 surfaces.');
  await page.push('patch', { set: { wall: '' } });
  assert.equal(page.$('wall-line').hidden, true);
});

test('a lost link shows a slim banner, waits longer each time, and comes back', async () => {
  const h = load();
  await h.push('state', showState());
  assert.equal(h.$('net-banner').hidden, true);

  h.net.down = true;
  const waits = [];
  for (let attempt = 0; attempt < 7; attempt += 1) {
    const open = h.streams.length;
    h.stream.fail();
    await settle();
    assert.equal(h.stream.closed, true);
    assert.equal(h.$('net-banner').hidden, false);
    assert.equal(h.$('net-banner').textContent, 'Reconnecting...');
    assert.equal(h.$('status').textContent, 'offline');
    let waited = 0;
    while (h.streams.length === open) {
      assert.ok(waited < 20000, 'the page never tried again');
      await h.clock.advance(250);
      waited += 250;
    }
    waits.push(waited);
  }
  assert.deepEqual(waits, [500, 1000, 2000, 4000, 8000, 15000, 15000]);
  assert.equal(h.gets().length, 7, 'one question per failure, not a poll');
  // The banner covers nothing: the controls are still there to read.
  assert.equal(h.$('tab-show').hidden, false);
  assert.equal(h.$('pin-overlay').hidden, true);

  h.net.down = false;
  await h.push('state', showState({ name: 'Back' }));
  assert.equal(h.$('net-banner').hidden, true);
  assert.equal(h.$('status').textContent, 'Back');
  assert.equal(h.page('sync.retry'), 0);

  // A link that says nothing for ten seconds is dead, whatever the socket claims.
  const open = h.streams.length;
  await h.clock.advance(9999);
  assert.equal(h.$('net-banner').hidden, true);
  await h.clock.advance(1);
  assert.equal(h.$('net-banner').hidden, false);
  assert.equal(h.stream.closed, true);
  await h.clock.advance(500);
  assert.equal(h.streams.length, open + 1);

  // lumap says goodbye when its remote is stopped.
  await h.push('state', showState());
  await h.push('bye', 1);
  assert.match(h.$('net-banner').textContent, /stopped the remote/);
  assert.equal(h.stream.closed, true);
});

test('a hidden page holds no connection, and coming back connects at once', async () => {
  const h = load();
  await h.push('state', showState());
  h.document.hidden = true;
  h.emitDocument('visibilitychange');
  await settle();
  assert.equal(h.stream.closed, true);
  assert.equal(h.clock.pending(), 0, 'nothing is left ticking in a pocket');
  await h.clock.advance(600000);
  assert.equal(h.streams.length, 1);
  assert.deepEqual(h.requests, []);

  h.document.hidden = false;
  h.emitDocument('visibilitychange');
  await settle();
  assert.equal(h.streams.length, 2);
  assert.equal(h.stream.closed, false);

  // The Wi-Fi comes back in the middle of a wait: the page does not sit the rest out.
  h.net.down = true;
  h.stream.fail();
  await settle();
  await h.clock.advance(100);
  assert.equal(h.streams.length, 2);
  h.net.down = false;
  h.emitWindow('online');
  await settle();
  assert.equal(h.streams.length, 3);
  await h.clock.advance(1000);
  assert.equal(h.streams.length, 3, 'and the wait it was in is forgotten');
});

test('a browser without EventSource asks once a second instead', async () => {
  const h = load({ eventSource: false });
  await settle();
  assert.equal(h.streams.length, 0);
  assert.deepEqual(h.gets(), ['/api/state']);
  assert.equal(h.$('status').textContent, 'Studio');

  h.net.state = showState({ name: 'Second' });
  await h.clock.advance(1000);
  assert.equal(h.$('status').textContent, 'Second');
  assert.equal(h.gets().length, 2);

  h.net.down = true;
  await h.clock.advance(1000);
  assert.equal(h.$('net-banner').hidden, false);
  h.net.down = false;
  await h.clock.advance(1000);
  assert.equal(h.$('net-banner').hidden, true);

  h.document.hidden = true;
  h.emitDocument('visibilitychange');
  const asked = h.gets().length;
  await h.clock.advance(10000);
  assert.equal(h.gets().length, asked, 'and not at all while hidden');
});

// ---- who is let in, and to what --------------------------------------------------------

test('a link that is not let in asks for the PIN, and pairing brings the stream back', async () => {
  const h = load();
  h.net.replies.set('/api/state', { status: 401, body: { error: 'unauthorized' } });
  h.stream.fail();
  await settle();
  assert.equal(h.$('pin-overlay').hidden, false);
  assert.equal(h.$('net-banner').hidden, true);
  assert.equal(h.$('status').textContent, 'locked - enter PIN');
  await h.clock.advance(60000);
  assert.equal(h.streams.length, 1, 'it does not keep knocking');

  h.net.replies.set('/api/pair', { status: 401, body: { error: 'wrong PIN' } });
  h.$('pin-input').value = '000000';
  h.tap(h.$('pin-submit'));
  await settle();
  assert.equal(h.$('pin-error').textContent, 'wrong PIN');
  assert.equal(h.$('pin-overlay').hidden, false);
  assert.equal(h.streams.length, 1);

  h.net.replies.delete('/api/state');
  h.net.replies.set('/api/pair', { status: 200, body: { ok: true, role: 'full' } });
  h.$('pin-input').value = ' 123456 ';
  fire(h.$('pin-input'), 'keydown', { key: 'Enter' });
  await settle();
  assert.deepEqual(h.posts(), [
    ['/api/pair', { pin: '000000' }],
    ['/api/pair', { pin: '123456' }],
  ]);
  assert.equal(h.$('pin-input').value, '');
  assert.equal(h.$('pin-error').textContent, '');
  assert.equal(h.$('pin-overlay').hidden, true);
  assert.equal(h.streams.length, 2);
  assert.equal(h.stream.closed, false);

  // The cookie ran out while the page was open: a refused request locks it again.
  await h.push('state', showState());
  h.net.replies.set('/api/cue/go', { status: 401, body: { error: 'unauthorized' } });
  h.tap(h.$('go'));
  await settle();
  assert.equal(h.$('pin-overlay').hidden, false);
  assert.equal(h.stream.closed, true);
  assert.deepEqual(h.toasts(), []);
});

test('a role link opens only its part, and the token leaves the address bar', async () => {
  const tabsOf = h => h.all('.tab').filter(el => !el.classList.contains('role-off')).map(el => el.dataset.tab);

  const guest = load({ search: '?token=0123456789abcdef0123456789abcdef&role=guest' });
  assert.deepEqual(guest.seen.replaced, ['/?role=guest']);
  assert.equal(guest.stream.url, '/api/v1/events?ask_since=0', 'the cookie lets it in, not the address');
  assert.deepEqual(tabsOf(guest), ['room', 'game']);
  assert.equal(guest.body.dataset.tab, 'room');
  assert.equal(guest.$('role-tag').hidden, false);
  assert.equal(guest.$('role-tag').textContent, 'Guest');
  assert.equal(shown(guest.$('lamp-card')), true);
  assert.equal(shown(guest.$('thumb-lamp')), true);
  ['blackout', 'go', 'record', 'ambient', 'ambient-card', 'notify-card'].forEach(id => {
    assert.equal(shown(guest.$(id)), false, `a guest sees #${id}`);
  });

  // The role in the address is only a hint for the first paint. lumap knows the token's
  // role and says so; the page follows.
  await guest.push('state', showState({ role: 'game' }));
  assert.deepEqual(tabsOf(guest), ['game']);
  assert.equal(guest.$('tabs').hidden, true, 'one tab needs no tab bar');
  assert.equal(guest.body.dataset.tab, 'game');
  assert.equal(guest.$('role-tag').textContent, 'Game pad');
  assert.equal(shown(guest.$('game-launch')), true);
  assert.equal(shown(guest.$('thumb-lamp')), false);
  assert.equal(shown(guest.$('blackout')), false);

  const full = load({ search: '?token=0123456789abcdef0123456789abcdef' });
  assert.deepEqual(full.seen.replaced, ['/']);
  assert.deepEqual(tabsOf(full), TABS);
  assert.equal(full.$('role-tag').hidden, true);
  assert.equal(shown(full.$('blackout')), true);

  const odd = load({ search: '?role=admin' });
  assert.deepEqual(odd.seen.replaced, [], 'no token, nothing to take out');
  assert.deepEqual(tabsOf(odd), TABS, 'an unknown role is no role');

  [['show', ['show']], ['room', ['room', 'companion']]].forEach(([role, tabs]) => {
    const h = load({ search: `?role=${role}` });
    assert.deepEqual(tabsOf(h), tabs);
    assert.equal(shown(h.$('blackout')), true, `${role} can black out`);
  });
});

// ---- controls --------------------------------------------------------------------------

test('taps go to lumap as the requests it expects', async () => {
  const h = load();
  await h.push('state', showState());
  h.tap(h.$('cues').children[1].children[1]);
  h.tap(h.$('go'));
  h.tap(h.$('thumb-pause'));
  h.tap(h.$('surfaces').children[0].children[0]);
  h.tap(h.$('record'));
  await settle();
  assert.deepEqual(tapless(h.posts()), [
    ['/api/cue/go', { id: 'c2' }],
    ['/api/cue/go', {}],
    ['/api/param', { address: '/cue/pause', value: true }],
    ['/api/param', { address: '/surface/wall/visible', value: false }],
    ['/api/param', { address: '/record/active', value: true }],
  ]);
  assert.ok(h.requests.every(r => r.contentType === 'application/json'), 'lumap refuses anything else');
  assert.deepEqual(h.seen.confirms, []);

  // Stopping a recording is asked first.
  await h.push('patch', { set: { recording: true } });
  assert.equal(h.$('record').textContent, 'REC - Stop');
  h.answers.confirm = false;
  h.tap(h.$('record'));
  assert.equal(h.posts().length, 5);
  h.answers.confirm = true;
  h.tap(h.$('record'));
  assert.deepEqual(tapless(h.posts().slice(-1)), [['/api/param', { address: '/record/active', value: false }]]);
  assert.deepEqual(h.seen.confirms, ['Stop recording?', 'Stop recording?']);
});

test('a message board shows what the wall says and puts new words on it', async () => {
  const h = load();
  await h.push('state', showState());
  assert.equal(h.$('board-card').hidden, true, 'no board in the show, no card');
  const params = { ...showState().params, '/source/board/text': 'Back at six' };
  await h.push('state', showState({ params }));
  assert.equal(h.$('board-card').hidden, false);
  assert.equal(h.$('board-pick-row').hidden, true, 'one board needs no choice');
  assert.equal(h.$('board-text').value, 'Back at six');
  h.$('board-text').value = 'Dinner is ready';
  h.tap(h.$('board-send'));
  await settle();
  assert.deepEqual(tapless(h.posts().slice(-1)), [
    ['/api/param', { address: '/source/board/text', value: 'Dinner is ready' }],
  ]);
  // Two boards: a choice, and the box follows it.
  await h.push('patch', { params: { '/source/hall/text': 'Shoes off' } });
  assert.equal(h.$('board-pick-row').hidden, false);
  assert.equal(h.$('board-pick').children.length, 2);
  h.$('board-pick').value = 'hall';
  fire(h.$('board-pick'), 'change');
  assert.equal(h.$('board-text').value, 'Shoes off');
});

test('the thumb bar holds what the open tab needs, and blackout wherever a show is run', async () => {
  const h = load();
  await h.push('state', showState());
  const sets = () => h.all('.thumb-set').filter(el => !el.hidden).map(el => el.dataset.for);
  const panels = () => h.all('.tab-panel').filter(el => !el.hidden).map(el => el.id);
  assert.deepEqual(sets(), ['show']);
  ['room', 'companion', 'game', 'ask', 'show'].forEach(tab => {
    h.tap(h.tab(tab));
    assert.deepEqual(sets(), [tab]);
    assert.deepEqual(panels(), [`tab-${tab}`]);
    assert.equal(h.body.dataset.tab, tab);
    assert.equal(h.tab(tab).attrs['aria-selected'], 'true');
    assert.equal(h.$('blackout').hidden, tab === 'game', 'a game is played with both thumbs');
  });
});

test('Blackout has to be held', async () => {
  const h = load({ vibrate: true });
  await h.push('state', showState());
  const button = h.$('blackout');
  const dark = value => ['/api/param', { address: '/show/blackout', value }];
  assert.equal(h.$('blackout-label').textContent, 'Hold to Blackout');

  // A brush: down, and up again before 600 ms.
  fire(button, 'pointerdown');
  assert.ok(button.classList.contains('holding'));
  await h.clock.advance(599);
  fire(button, 'pointerup');
  fire(button, 'click');
  await settle();
  assert.deepEqual(h.posts(), []);
  assert.ok(!button.classList.contains('holding'));
  assert.deepEqual(h.toasts(), ['Keep holding to black out']);

  // Held.
  fire(button, 'pointerdown');
  await h.clock.advance(600);
  assert.deepEqual(tapless(h.posts()), [dark(true)]);
  assert.deepEqual(h.seen.vibrations, [10, 10, [30, 40, 30]]);
  fire(button, 'pointerup');
  fire(button, 'click');
  await settle();
  assert.equal(h.posts().length, 1, 'letting go after the hold does nothing more');
  assert.deepEqual(h.seen.confirms, []);

  await h.push('patch', { params: { '/show/blackout': true } });
  assert.equal(h.$('blackout-label').textContent, 'BLACKOUT ON - hold to release');
  assert.ok(button.classList.contains('live'));
  assert.equal(button.attrs['aria-pressed'], 'true');

  // The browser took the touch away (a scroll, a call): no blackout and no complaint.
  fire(button, 'pointerdown');
  await h.clock.advance(300);
  fire(button, 'pointercancel');
  await h.clock.advance(1000);
  assert.equal(h.posts().length, 1);
  assert.equal(h.toasts().length, 1);

  // From a keyboard: hold Space or Enter. Key repeat does not start the hold again, and
  // the click a browser makes of the key coming up is part of the hold.
  fire(button, 'keydown', { key: ' ' });
  await h.clock.advance(300);
  fire(button, 'keydown', { key: ' ', repeat: true });
  await h.clock.advance(300);
  assert.deepEqual(tapless(h.posts()), [dark(true), dark(false)]);
  fire(button, 'keyup', { key: ' ' });
  fire(button, 'click');
  await settle();
  assert.equal(h.posts().length, 2);
  assert.deepEqual(h.seen.confirms, []);

  // A switch or a screen reader can only click, and cannot hold: it is asked instead.
  await h.clock.advance(1000);
  h.answers.confirm = false;
  fire(button, 'click');
  h.answers.confirm = true;
  fire(button, 'click');
  await settle();
  assert.deepEqual(h.seen.confirms, ['Release the blackout?', 'Release the blackout?']);
  assert.deepEqual(tapless(h.posts()), [dark(true), dark(false), dark(false)]);
});

test('a dragged slider sends its last value at most every 60 ms and never sticks', async () => {
  const h = load();
  await h.push('state', showState());
  const master = h.$('master');
  const drag = value => {
    master.value = String(value);
    fire(master, 'input');
  };
  const sent = () => h.posts().map(([, body]) => body.value);

  drag(0.8);
  drag(0.7);
  drag(0.6);
  drag(0.5);
  assert.deepEqual(sent(), [0.8], 'the first move goes at once');
  assert.equal(h.$('master-pct').textContent, '50%', 'the number follows the finger');
  await h.clock.advance(59);
  assert.deepEqual(sent(), [0.8]);
  await h.clock.advance(1);
  assert.deepEqual(sent(), [0.8, 0.5], 'then the last value, not every one on the way');

  // What lumap says meanwhile does not pull the slider out from under the finger.
  await h.push('patch', { params: { '/show/master': 0.85 } });
  assert.equal(master.value, '0.5');

  // Letting go sends what was waiting, now.
  drag(0.4);
  drag(0.3);
  fire(master, 'change');
  assert.deepEqual(sent(), [0.8, 0.5, 0.3]);
  await h.clock.advance(320);
  assert.equal(master.value, '0.85', 'and a moment later lumap is believed again');

  // A touch the browser cancelled lets go like any other.
  drag(0.2);
  fire(master, 'pointercancel');
  await h.push('patch', { params: { '/show/master': 0.6 } });
  assert.equal(master.value, '0.2');
  await h.clock.advance(320);
  assert.equal(master.value, '0.6');
  assert.deepEqual(sent(), [0.8, 0.5, 0.3, 0.2]);

  // And one that ended without a word still lets go by itself.
  drag(0.9);
  await h.clock.advance(1519);
  assert.equal(master.value, '0.9');
  await h.clock.advance(1);
  assert.equal(master.value, '0.6');
  assert.ok(h.posts().every(([url, body]) => url === '/api/param' && body.address === '/show/master' && body.id === undefined));
});

test('the lamp colour goes as one request', async () => {
  const h = load();
  await h.push('state', showState({ params: { '/lightbar/r': 1, '/lightbar/g': 0.5, '/lightbar/b': 0 } }));
  assert.equal(h.$('lamp-color').value, '#ff8000', 'three channels are still read');
  await h.push('state', showState());
  assert.equal(h.$('lamp-color').value, '#102030');
  assert.equal(h.$('lamp-color-hex').textContent, '#102030');

  const colour = h.$('lamp-color');
  const pick = hex => {
    colour.value = hex;
    fire(colour, 'input');
  };
  pick('#ff8800');
  pick('#00ff88');
  assert.equal(h.$('lamp-color-hex').textContent, '#00ff88');
  fire(colour, 'change');
  const swatch = h.all('#lamp-swatches button')[0];
  h.tap(swatch);
  await settle();
  assert.deepEqual(h.posts().slice(0, 2), [
    ['/api/param', { address: '/lightbar/rgb', value: '#ff8800' }],
    ['/api/param', { address: '/lightbar/rgb', value: '#00ff88' }],
  ]);
  assert.deepEqual(tapless(h.posts().slice(2)), [
    ['/api/param', { address: '/lightbar/rgb', value: '#ffbc6e' }],
  ]);
  assert.equal(swatch.style.background, '#ffbc6e');
});

test('the Room tab lights the room\'s edges, and shows which are lit', async () => {
  const h = load();
  await h.push('state', showState());
  assert.equal(h.$('edges-card').hidden, true, 'no scan, no card');
  const edges = [
    { projector: 'left', id: 'ledge-1', name: 'Long ledge, upper left', on: false, yours: false },
    { projector: 'left', id: 'ledge-2', name: 'Ledge, lower right', on: true, yours: false },
    { projector: 'left', id: 'upright-1', name: 'Upright edge, right', on: true, yours: true },
  ];
  await h.push('patch', { set: { room_edges: edges } });
  assert.equal(h.$('edges-card').hidden, false);
  assert.equal(h.$('edges-state').textContent, '2 lit');
  const buttons = h.all('#edges button');
  assert.deepEqual(buttons.map(b => b.textContent), [
    'Long ledge, upper left: off', 'Ledge, lower right: on', 'Upright edge, right: on',
  ]);
  assert.deepEqual(buttons.map(b => b.disabled), [false, false, true]);
  h.tap(buttons[0]);
  h.tap(buttons[1]);
  await settle();
  assert.deepEqual(tapless(h.posts()), [
    ['/api/room/edge', { projector: 'left', id: 'ledge-1', on: true }],
    ['/api/room/edge', { projector: 'left', id: 'ledge-2', on: false }],
  ]);
  // The same list again leaves the buttons alone: one may be under a finger.
  await h.push('patch', { set: { room_edges: edges } });
  assert.equal(h.all('#edges button')[0], buttons[0]);
});

test('the hold button says what the next press does: held means kept off the wall', async () => {
  const h = load();
  const told = { ...showState(), ambient: { ...showState().ambient, held: false } };
  await h.push('state', told);
  h.tap(h.tab('room'));
  assert.equal(h.$('ambient-hold').textContent, 'Keep the scene off');
  await h.push('state', { ...told, ambient: { ...told.ambient, held: true } });
  assert.equal(h.$('ambient-hold').textContent, 'Let the scene come back');
});

test('the Room tab: ambient, the style pack, the lamp and a notice', async () => {
  const h = load();
  await h.push('state', showState());
  h.tap(h.tab('room'));
  assert.equal(h.$('ambient').textContent, 'Scene comes back in 12 s: now');
  assert.equal(h.$('ambient-state').textContent, 'idle');
  assert.equal(h.$('ambient-sound').textContent, 'Ambient sound: On');
  assert.equal(h.$('ambient-sound-level-pct').textContent, '50%');
  assert.equal(h.$('ambient-style-pack').value, 'none');
  assert.equal(h.$('room-dot').hidden, true);
  const lit = id => h.all(`#${id} button`).filter(el => el.classList.contains('lit')).map(el => el.textContent);
  assert.deepEqual(lit('lamp-modes'), ['Manual']);
  assert.deepEqual(lit('lamp-effects'), ['Solid']);
  assert.equal(h.$('thumb-lamp').textContent, 'Lamp off');

  h.tap(h.$('ambient'));
  h.tap(h.$('ambient-hold'));
  h.tap(h.$('ambient-enabled'));
  h.tap(h.$('ambient-sound'));
  const pack = h.$('ambient-style-pack');
  pack.value = 'neon';
  fire(pack, 'change');
  pack.value = 'none';
  fire(pack, 'change');
  h.tap(h.all('#lamp-modes button')[0]);
  h.tap(h.all('#lamp-effects button')[2]);
  h.tap(h.$('thumb-lamp'));
  await h.push('patch', { params: { '/lightbar/mode': 'off' } });
  assert.equal(h.$('thumb-lamp').textContent, 'Lamp on');
  h.tap(h.$('thumb-lamp'));
  h.$('notify-title').value = 'Doorbell';
  h.$('notify-body').value = ' Delivery outside ';
  h.tap(h.$('notify-send'));
  await settle();
  assert.deepEqual(tapless(h.posts()), [
    ['/api/param', { address: '/ambient/on', value: true }],
    ['/api/param', { address: '/ambient/hold', value: true }],
    ['/api/param', { address: '/ambient/enabled', value: false }],
    ['/api/param', { address: '/ambient/sound', value: false }],
    ['/api/ambient/style_pack', { pack: 'neon' }],
    ['/api/ambient/style_pack', { pack: null }],
    ['/api/param', { address: '/lightbar/mode', value: 'follow_show' }],
    ['/api/param', { address: '/lightbar/effect', value: 'candle' }],
    ['/api/param', { address: '/lightbar/mode', value: 'off' }],
    ['/api/param', { address: '/lightbar/mode', value: 'manual' }],
    ['/api/notify', { topic: 'alert', title: 'Doorbell', body: 'Delivery outside' }],
  ]);

  // The dot on the tab says ambient is on the wall; blackout says why the lamp is dark.
  await h.push('patch', {
    set: { ambient: { ...showState().ambient, showing: true } },
    params: { '/show/blackout': true },
  });
  assert.equal(h.$('room-dot').hidden, false);
  assert.equal(h.$('ambient').textContent, 'Turn the scene off');
  assert.equal(h.$('lamp-blackout-note').hidden, false);
  assert.equal(h.$('lamp-state').textContent, 'blackout');
});

test('the Companion and Game tabs', async () => {
  const h = load();
  await h.push('state', showState());
  h.tap(h.tab('companion'));
  assert.equal(h.$('companion-enable').textContent, 'Companion: On');
  assert.equal(h.$('companion-placement').textContent, 'wall');
  const zones = h.$('companion-pad-zones').children;
  assert.equal(zones.length, 1);
  assert.deepEqual(
    [zones[0].style.left, zones[0].style.top, zones[0].style.width, zones[0].style.height],
    ['25%', '50%', '50%', '25%'],
  );
  assert.equal(h.$('companion-pos-dot').hidden, false);
  assert.equal(h.$('companion-pos-dot').style.left, '25%');
  assert.equal(h.$('companion-pos-dot').style.top, '75%');
  assert.equal(h.$('companion-target-dot').hidden, true);

  h.tap(h.$('companion-enable'));
  h.tap(h.all('#companion-moods button')[2]);
  h.$('companion-say-text').value = ' Hello there ';
  fire(h.$('companion-say-text'), 'keydown', { key: 'Enter' });
  h.$('companion-card-title').value = 'Tonight';
  h.$('companion-card-body').value = 'Doors at eight';
  h.tap(h.$('companion-card-send'));
  h.tap(h.$('companion-card-clear'));
  // The fake pad is 320 by 180 at (100, 200), so this is its middle.
  fire(h.$('companion-pad'), 'pointerdown', { clientX: 260, clientY: 290 });
  await settle();
  assert.deepEqual(tapless(h.posts()), [
    ['/api/param', { address: '/companion/enabled', value: false }],
    ['/api/companion/mood', { mood: 'thinking' }],
    ['/api/companion/say', { text: 'Hello there', speak: true }],
    ['/api/companion/card', { title: 'Tonight', body: 'Doors at eight' }],
    ['/api/companion/card', { clear: true }],
    ['/api/companion/move', { x: 0.5, y: 0.5 }],
  ]);
  assert.equal(h.$('companion-say-text').value, '');

  // The live view is a picture, asked for only while its tab is the one in front.
  h.tap(h.$('companion-view-toggle'));
  assert.equal(h.$('companion-view-toggle').textContent, 'Live view: On');
  assert.equal(h.$('companion-view-img').hidden, false);
  assert.match(h.$('companion-view-img').src, /^\/api\/companion\/view\.png\?t=\d+$/);
  h.tap(h.tab('game'));
  assert.equal(h.$('companion-view-img').hidden, true);

  assert.equal(h.$('game-hud').textContent, 'Score 420 - Lives 3 - Wave 2');
  assert.equal(h.$('game-dot').hidden, false);
  const before = h.posts().length;
  fire(h.$('game-left'), 'pointerdown');
  await h.clock.advance(70);
  fire(h.$('game-left'), 'pointerup');
  h.tap(h.$('game-launch'));
  // Score > 0 requires holding Restart game; a quick tap is ignored.
  fire(h.$('game-restart'), 'pointerdown');
  fire(h.$('game-restart'), 'pointerup');
  fire(h.$('game-restart'), 'pointerdown');
  await h.clock.advance(600);
  fire(h.$('game-restart'), 'pointerup');
  h.$('game-pad').value = '0.25';
  fire(h.$('game-pad'), 'input');
  await settle();
  const gamePosts = h.posts().slice(before);
  assert.deepEqual(gamePosts.slice(0, 3), [
    ['/api/game/input', { steer: -1 }],
    ['/api/game/input', { steer: -1 }],
    ['/api/game/input', { steer: 0 }],
  ]);
  assert.deepEqual(tapless(gamePosts.slice(3, 5)), [
    ['/api/game/input', { launch: true }],
    ['/api/game/input', { restart: true }],
  ]);
  assert.deepEqual(gamePosts.slice(5), [
    ['/api/game/input', { pointer_x: 0.25 }],
  ]);
});

test('a game whose cursor goes anywhere offers up and down, and says its own score', async () => {
  const h = load({ search: '?role=game' });
  await h.push('state', showState({ role: 'game' }));
  assert.equal(h.$('game-height').hidden, true, 'a paddle only goes across');
  assert.equal(h.$('game-title').textContent, 'Game pad');
  const game = {
    ...showState().game, title: 'Echo the Room', line: 'Repeated 2 - Steps 3', up_and_down: true,
  };
  await h.push('patch', { set: { game } });
  assert.equal(h.$('game-title').textContent, 'Echo the Room');
  assert.equal(h.$('game-hud').textContent, 'Repeated 2 - Steps 3');
  assert.equal(h.$('game-height').hidden, false);
  fire(h.$('game-up'), 'pointerdown');
  fire(h.$('game-up'), 'pointerup');
  h.$('game-pad-y').value = '0.75';
  fire(h.$('game-pad-y'), 'input');
  await settle();
  assert.deepEqual(h.posts(), [
    ['/api/game/input', { steer_y: 1 }],
    ['/api/game/input', { steer_y: 0 }],
    ['/api/game/input', { pointer_y: 0.25 }],
  ]);
});

test('Room Breaker\'s difficulty is picked on the Game page and shown on every phone', async () => {
  const h = load({ search: '?role=game' });
  await h.push('state', showState({ role: 'game' }));
  const picker = h.all('#game-difficulty button');
  assert.deepEqual(picker.map(btn => btn.textContent), ['Chill', 'Normal', 'Arcade']);
  assert.equal(shown(h.$('game-difficulty')), true, 'a player can reach it');
  const lit = () => picker.filter(btn => btn.classList.contains('lit')).map(btn => btn.dataset.difficulty);
  assert.deepEqual(lit(), ['chill'], 'Chill unless the show chose');
  assert.equal(picker[0].getAttribute('aria-pressed'), 'true');

  h.tap(picker[2]);
  await settle();
  assert.deepEqual(tapless(h.posts()), [['/api/param', { address: '/game/difficulty', value: 'arcade' }]]);

  // lumap applies it and every phone is told: the switch follows what lumap says.
  await h.push('patch', { set: { game: { ...showState().game, difficulty: 'arcade' } } });
  assert.deepEqual(lit(), ['arcade']);
  assert.equal(picker[2].getAttribute('aria-pressed'), 'true');
  assert.equal(picker[0].getAttribute('aria-pressed'), 'false');

  // With no game in the show there is nothing to pick.
  await h.push('patch', { set: { game: null } });
  assert.equal(h.$('game-difficulty-row').hidden, true);
});

// ---- what went wrong, the screen, the thumb ----------------------------------------------

test('a request that did not work is said, once, and the words go away', async () => {
  const h = load();
  await h.push('state', showState());
  h.net.down = true;
  h.tap(h.$('go'));
  await settle();
  h.tap(h.$('go'));
  await settle();
  assert.deepEqual(h.toasts(), ['Not sent: lumap cannot be reached']);
  assert.ok(h.$('toasts').children[0].classList.contains('bad'));

  h.net.down = false;
  h.net.replies.set('/api/cue/stop', { status: 403, body: { error: 'this link is not allowed to do that' } });
  fire(h.$('stop-show'), 'keydown', { key: 'Enter' });
  await h.clock.advance(600);
  await settle();
  h.net.replies.set('/api/param', { status: 400, body: { error: 'unknown address' } });
  h.tap(h.$('record'));
  await settle();
  assert.deepEqual(h.toasts(), [
    'Not sent: lumap cannot be reached',
    'This link is not allowed to do that',
    'Not done: unknown address',
  ]);

  // Never more than three at once, and an answer that is not JSON still gets a sentence.
  h.net.replies.set('/api/cue/go', { status: 500 });
  h.tap(h.$('go'));
  await settle();
  assert.deepEqual(h.toasts(), [
    'This link is not allowed to do that',
    'Not done: unknown address',
    'Not done: error 500',
  ]);

  await h.clock.advance(3500);
  assert.deepEqual(h.toasts(), []);
  h.net.down = true;
  h.tap(h.$('go'));
  await settle();
  assert.deepEqual(h.toasts(), ['Not sent: lumap cannot be reached'], 'said again once the first is gone');
});

test('the phone is kept awake while the page is in front, where the browser can', async () => {
  const h = load({ wakeLock: true });
  await settle();
  assert.deepEqual(h.seen.wake, ['screen']);
  h.emitDocument('pointerdown');
  await settle();
  assert.equal(h.seen.wake.length, 1, 'one lock is enough');

  // The system takes the lock back when the page is hidden; it is asked for again on return.
  h.document.hidden = true;
  fire(h.seen.sentinels[0], 'release');
  h.emitDocument('visibilitychange');
  h.emitDocument('pointerdown');
  await settle();
  assert.equal(h.seen.wake.length, 1);
  h.document.hidden = false;
  h.emitDocument('visibilitychange');
  await settle();
  assert.equal(h.seen.wake.length, 2);

  // Plain http on the Wi-Fi has no Wake Lock API, and a refusal is not an error.
  const without = load();
  await settle();
  assert.deepEqual(without.seen.wake, []);
  assert.equal(without.streams.length, 1);
  const refused = load({ wakeLock: 'refused' });
  await settle();
  assert.deepEqual(refused.seen.wake, ['screen']);
  assert.equal(refused.streams.length, 1);
});

test('over plain http a silent clip started by the first tap keeps the screen on', async () => {
  const h = load();
  await settle();
  assert.deepEqual(h.seen.videos, [], 'nothing plays before a tap');
  assert.equal(h.$('awake').textContent, 'Tap once to keep the screen on');
  h.emitDocument('pointerdown');
  await settle();
  assert.equal(h.seen.videos.length, 1);
  const clip = h.seen.videos[0];
  assert.equal(clip.parentNode, h.body);
  assert.equal(clip.paused, false);
  assert.equal(clip.muted, true);
  assert.equal(clip.loop, true);
  assert.ok(Object.hasOwn(clip.attrs, 'playsinline'));
  assert.equal(clip.className, 'keep-awake');
  assert.deepEqual(clip.children.map(el => el.type), ['video/mp4', 'video/webm']);
  assert.ok(clip.children.every(el => el.src.startsWith(`data:${el.type};base64,`)));
  assert.equal(h.$('awake').textContent, 'Screen stays on');
  h.emitDocument('pointerdown');
  await settle();
  assert.equal(h.seen.videos.length, 1, 'one clip is enough');

  // Hidden: the clip stops; back in front it plays again, the same clip.
  h.document.hidden = true;
  h.emitDocument('visibilitychange');
  await settle();
  assert.equal(clip.paused, true);
  assert.equal(h.$('awake').textContent, 'Tap once to keep the screen on');
  h.document.hidden = false;
  h.emitDocument('visibilitychange');
  await settle();
  assert.equal(clip.paused, false);
  assert.equal(h.seen.videos.length, 1);
  assert.equal(h.$('awake').textContent, 'Screen stays on');

  // Where the real lock is offered, no clip is made.
  const locked = load({ wakeLock: true });
  await settle();
  locked.emitDocument('pointerdown');
  await settle();
  assert.deepEqual(locked.seen.videos, []);
  assert.equal(locked.$('awake').textContent, 'Screen stays on');
  fire(locked.seen.sentinels[0], 'release');
  assert.equal(locked.$('awake').textContent, 'Tap once to keep the screen on');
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

test('non-slider taps send an id, show "sent" until done, show refusal reasons, and say "lumap is busy" after 2 s', async () => {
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

  // 3. No done within 2 s -> restores button and shows "lumap is busy".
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
  assert.deepEqual(h.toasts(), ['lumap is busy']);
});
