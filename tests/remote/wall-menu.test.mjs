// Phone Remote "On the Wall" spatial map, grouped inventory, contextual bottom sheet,
// atmosphere save, Undo toasts, SSE live reconciliation, and guest/offline guards.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import { descendants, fire, load, parse, select, settle, showState, shown } from './harness.mjs';

const asset = name => fs.readFileSync(
  fileURLToPath(new URL(`../../crates/lumap-control/assets/${name}`, import.meta.url)),
  'utf8',
);
const HTML = asset('remote.html');
const POINTER_JS = asset('remote-pointer.js');
const WALL_JS = asset('remote-wall.js');

function loadWall(options = {}) {
  const h = load(options);
  h.page(`
    window.__docListeners = {};
    const origDocAdd = document.addEventListener.bind(document);
    document.addEventListener = (type, fn) => {
      if (!window.__docListeners[type]) window.__docListeners[type] = [];
      window.__docListeners[type].push(fn);
      origDocAdd(type, fn);
    };
    window.__fireDoc = (type, ev) => {
      (window.__docListeners[type] || []).forEach(fn => fn({ type, preventDefault() {}, ...ev }));
    };
  `);
  h.page(POINTER_JS);
  h.page(WALL_JS);
  h.page('bindPointer(); bindWallInventory(); render();');
  return h;
}

function sampleRoomState(over = {}) {
  return showState({
    room_surfaces: [
      { id: 'wall', name: 'Main Wall', rect: [0.05, 0.1, 0.42, 0.8] },
      { id: 'desk', name: 'Desk', rect: [0.53, 0.1, 0.42, 0.8] },
    ],
    wall_items: [
      {
        id: 'clock',
        kind: 'piece',
        label: 'Clock',
        surface_id: 'wall',
        surface_name: 'Main Wall',
        visible: true,
        pinned: false,
        locked: false,
        anchor: [0.5, 0.5],
        status_pills: ['Chime: Every hour'],
        audio_preset: 'grandfather',
        audio_muted: false,
        audio_volume: 0.7,
        chime_label: 'Every hour',
        is_clock: true,
        widget_kind: 'clock',
      },
      {
        id: 'primary',
        kind: 'follower',
        label: 'Main screen',
        surface_id: 'desk',
        surface_name: 'Desk',
        visible: true,
        pinned: true,
        locked: true,
        status_pills: ['Follower', 'Pinned'],
        widget_kind: 'follower',
      },
      {
        id: 'pin-keys',
        kind: 'pin',
        label: 'Grab keys',
        surface_id: 'wall',
        surface_name: 'Main Wall',
        visible: true,
        pinned: true,
        anchor: [0.3, 0.4],
        status_pills: ['Note', '12m left'],
        pin_text: 'Grab keys',
        pin_zone: 'door',
        pin_timer_secs: 720,
      },
    ],
    ...over,
  });
}

test('strict web hygiene: no inline JS/CSS, no HTML sinks, no en/em dashes', () => {
  const root = parse(HTML);
  assert.deepEqual(
    select(root, 'script').map(el => el.attrs.src),
    [
      '/remote.js',
      '/remote-live.js',
      '/remote-link.js',
      '/remote-invite.js',
      '/remote-show.js',
      '/remote-companion.js',
      '/remote-play.js',
      '/remote-window.js',
      '/remote-photo.js',
      '/remote-home.js',
      '/remote-pointer.js',
      '/remote-wall.js',
      '/remote-cast.js',
      '/remote-palette.js',
      '/remote-pocket.js',
      '/remote-sketchpad.js',
      '/remote-soundboard.js',
      '/remote-shortcuts.js',
      '/remote-trackpad.js',
      '/remote-room-walk.js',
      '/remote-crowd.js',
      '/remote-terms.js',
      '/remote-ask.js',
    ],
  );
  assert.equal(select(root, 'style').length, 0);
  assert.equal(descendants(root).filter(el => Object.hasOwn(el.attrs, 'style')).length, 0);
  const readAsset = name => fs.readFileSync(
    fileURLToPath(new URL(`../../crates/lumap-control/assets/${name}`, import.meta.url)),
    'utf8',
  );
  [
    HTML,
    POINTER_JS,
    WALL_JS,
    readAsset('remote-dock.js'),
    readAsset('remote-palette.js'),
    readAsset('remote-pocket.js'),
    readAsset('remote-sketchpad.js'),
    readAsset('remote-soundboard.js'),
    readAsset('remote-shortcuts.js'),
  ].forEach(src => {
    ['innerHTML', 'outerHTML', 'insertAdjacentHTML', 'document.write'].forEach(sink => {
      assert.ok(!src.includes(sink), `unexpected HTML sink ${sink}`);
    });
    assert.ok(!/[\u2013\u2014]/.test(src), 'found forbidden en-dash or em-dash');
  });
});

test('On the Wall map filters by surface, hides search under 9 items, and offers empty wall quick actions', async () => {
  const h = loadWall();
  await h.push('state', sampleRoomState({
    room_surfaces: [
      { id: 'wall', name: 'Main Wall', rect: [0.05, 0.1, 0.3, 0.8] },
      { id: 'desk', name: 'Desk', rect: [0.38, 0.1, 0.3, 0.8] },
      { id: 'shelf', name: 'Shelf', rect: [0.7, 0.1, 0.25, 0.8] },
    ],
  }));

  const mapTiles = h.$('wall-map').children;
  assert.equal(mapTiles.length, 3);
  assert.equal(h.$('wall-search-row').hidden, true, 'search hidden when <= 8 items');

  // Tap Shelf (empty) -> filters to Shelf and offers + Quick Pin & + Move something here
  h.tap(mapTiles[2]);
  await settle();
  assert.equal(h.$('wall-map').children[2].getAttribute('aria-pressed'), 'true');
  const shelfGroup = h.$('wall-items-list').children[0];
  const emptyBtns = [...shelfGroup.children[1].children].map(b => b.textContent);
  assert.deepEqual(emptyBtns, ['+ Quick Pin', '+ Move something here']);

  h.tap(shelfGroup.children[1].children[0]);
  await settle();
  assert.equal(h.posts()[0][0], '/api/pins');
  assert.equal(h.posts()[0][1].surface, 'shelf');

  // All walls restores all 3 groups
  h.tap(h.$('wall-filter-all'));
  await settle();
  assert.equal(h.$('wall-items-list').children.length, 3);

  // > 8 items reveals inline search box and filters live
  const many = Array.from({ length: 9 }, (_, i) => ({
    id: `item-${i}`,
    kind: 'piece',
    label: i === 4 ? 'Moonlight Clock' : `Piece ${i}`,
    surface_id: 'wall',
    surface_name: 'Main Wall',
    visible: true,
    status_pills: [],
  }));
  await h.push('patch', { set: { wall_items: many } });
  assert.equal(h.$('wall-search-row').hidden, false);
  h.$('wall-search').value = 'Moonlight';
  fire(h.$('wall-search'), 'input');
  await settle();
  assert.equal(h.$('wall-items-list').children[0].children.length, 2); // title + 1 matching item
});

test('bottom sheet opens for pieces, moves wall, adjusts size/audio, and supports WidgetControlDeck', async () => {
  const h = loadWall();
  let deckRendered = false;
  h.page(`
    window.lumapWallMenu.registerWidgetDeck('clock', (slot, item) => {
      const b = document.createElement('button');
      b.className = 'chip';
      b.textContent = 'Custom Deck: ' + item.id;
      slot.replaceChildren(b);
    });
  `);
  await h.push('state', sampleRoomState());

  // Open Clock from first group
  const clockRow = h.$('wall-items-list').children[0].children[1];
  h.tap(clockRow);
  await settle();

  assert.equal(h.$('item-sheet').hidden, false);
  assert.equal(h.$('item-sheet').getAttribute('role'), 'dialog');
  assert.equal(h.$('item-sheet').getAttribute('aria-modal'), 'true');
  assert.equal(h.$('item-sheet-title').textContent, 'Clock');
  assert.equal(h.$('sheet-widget-slot').getAttribute('data-widget-kind'), 'clock');
  deckRendered = h.$('sheet-widget-slot').textContent.includes('Custom Deck: clock');
  assert.equal(deckRendered, true);

  // Move to Desk
  const deskChip = h.$('sheet-move-chips').children[1];
  assert.equal(deskChip.textContent, 'Desk');
  h.tap(deskChip);
  // Test chime on wall
  h.tap(h.$('sheet-test-chime'));
  // Resize Large
  h.tap(h.all('#sheet-size-chips button')[2]);
  await settle();

  assert.deepEqual(h.posts().map(([u, b]) => [u, b.action, b.surface || b.size || null]), [
    ['/api/wall/item/action', 'move_wall', 'desk'],
    ['/api/wall/item/action', 'test_chime', null],
    ['/api/wall/item/action', 'resize', 'large'],
  ]);

  // Escape closes bottom sheet
  h.page(`window.__fireDoc('keydown', { key: 'Escape' })`);
  await settle();
  assert.equal(h.$('item-sheet').hidden, true);
});

test('memory pin dismiss and last follower hide show 5s Undo toast, and SSE reconciles open sheet', async () => {
  const h = loadWall();
  await h.push('state', sampleRoomState());

  // Open Memory Pin -> Snooze, edit text, dismiss -> Undo toast -> tap Undo
  const pinRow = h.$('wall-items-list').children[0].children[2];
  h.tap(pinRow);
  await settle();
  assert.equal(h.$('sheet-pin-section').hidden, false);
  h.tap(h.$('sheet-pin-snooze'));
  h.$('sheet-pin-text').value = 'Keys & Wallet';
  h.tap(h.$('sheet-pin-save'));
  h.tap(h.$('sheet-pin-dismiss'));
  await settle();

  assert.equal(h.$('item-sheet').hidden, true);
  assert.equal(h.toasts().length, 1);
  assert.match(h.toasts()[0], /Dismissed "Grab keys"/);
  const undoBtn = h.$('toasts').children[0].children[1];
  h.tap(undoBtn);
  await settle();

  const actions = h.posts().map(([, b]) => b.action);
  assert.deepEqual(actions, ['snooze', 'edit_text', 'dismiss', 'undo_dismiss']);

  // Hiding the last visible follower also offers Undo
  const followerRow = h.$('wall-items-list').children[1].children[1];
  h.tap(followerRow);
  await settle();
  const hideBtn = h.$('sheet-toggles').children[1];
  h.tap(hideBtn);
  await settle();
  assert.match(h.toasts()[h.toasts().length - 1], /Hid Main screen/);

  // SSE live reconciliation: remote removal closes open sheet with calm toast
  await h.push('patch', {
    set: {
      wall_items: sampleRoomState().wall_items.filter(i => i.id !== 'primary'),
    },
  });
  assert.equal(h.$('item-sheet').hidden, true);
  assert.ok(h.toasts().some(t => t.includes('Main screen was removed')));
});

test('save room atmosphere inline control and guest / offline guards', async () => {
  const h = loadWall();
  await h.push('state', sampleRoomState());

  h.tap(h.$('ambient-save-atmo-btn'));
  await settle();
  assert.equal(h.$('ambient-save-atmo-name').hidden, false);
  h.$('ambient-save-atmo-name').value = 'Cozy study';
  h.tap(h.$('ambient-save-atmo-submit'));
  await settle();
  assert.equal(h.posts()[0][0], '/api/ambient/atmospheres/save');
  assert.equal(h.posts()[0][1].name, 'Cozy study');

  // Guest guard
  const guest = loadWall({ search: '?role=guest' });
  await guest.push('state', sampleRoomState({ role: 'guest' }));
  assert.equal(shown(guest.$('wall-inventory-card')), false, 'a guest is not shown what a guest cannot use');

  // Offline guard dims inventory
  h.stream.fail();
  await settle();
  assert.equal(h.$('wall-offline-note').hidden, false);
  assert.ok(h.$('wall-inventory-card').classList.contains('dimmed'));
});

test('widget_deck inside bottom sheet sends widget_action slug and preset/volume cleanly', async () => {
  const h = load();
  h.page(asset('remote-cast.js'));
  h.page(POINTER_JS);
  h.page(WALL_JS);
  h.page('bindPointer(); bindWallInventory(); render();');
  const st = sampleRoomState();
  st.wall_items[0].widget_deck = {
    item_id: 'clock',
    title: 'Clock',
    kind: 'clock',
    kind_label: 'Clock',
    state: { volume_pct: 50 },
    supports_volume_slider: false,
    preset_chips: ['Grandfather'],
    primary_actions: [{ id: 'toggle_24h', label: '24-hour time', active: true }],
    arrange_actions: [],
  };
  await h.push('state', st);
  const clockRow = h.$('wall-items-list').children[0].children[1];
  h.tap(clockRow);
  await settle();
  const deckHost = h.$('sheet-widget-slot');
  const heroBtn = deckHost.children[1].children[0];
  h.tap(heroBtn);
  await settle();
  assert.deepEqual(h.posts()[0], [
    '/api/wall/item/action',
    { kind: 'piece', id: 'clock', action: 'widget_action', widget_action: 'toggle_24h' },
  ]);
});

const wallItems = change => sampleRoomState().wall_items.map(i => (i.id === 'pin-keys' ? { ...i, ...change } : i));

test('an open note keeps the words being typed when lumap says something else, and when the note is gone', async () => {
  const h = loadWall();
  await h.push('state', sampleRoomState());
  h.page("window.lumapWallMenu.openById('pin-keys')");
  const box = h.$('sheet-pin-text');
  box.value = 'Grab keys and br';
  fire(box, 'input');
  await h.push('patch', { params: { '/show/master': 0.2 } });
  assert.equal(box.value, 'Grab keys and br');
  await h.push('patch', { set: { wall_items: wallItems({ pin_text: 'Grab the bag', label: 'Grab the bag' }) } });
  assert.equal(box.value, 'Grab keys and br');
  assert.match(h.$('sheet-pin-section').textContent, /changed somewhere else and now says "Grab the bag"/);

  await h.push('patch', { set: { wall_items: wallItems({}).filter(i => i.id !== 'pin-keys') } });
  assert.equal(h.$('item-sheet').hidden, false, 'the sheet does not shut on what was typed');
  assert.equal(box.value, 'Grab keys and br');
  assert.match(h.$('sheet-gone').textContent, /"Grab the bag" was removed somewhere else/);
  h.tap(h.$('sheet-pin-save'));
  await settle();
  assert.equal(h.posts().at(-1)[0], '/api/pins');
  assert.equal(h.posts().at(-1)[1].text, 'Grab keys and br');
  assert.equal(h.posts().at(-1)[1].surface, 'wall');
  assert.equal(h.$('item-sheet').hidden, true);

  // Another note starts clean, with none of the first one's words.
  await h.push('state', sampleRoomState());
  h.page("window.lumapWallMenu.openById('pin-keys')");
  assert.equal(box.value, 'Grab keys');
  assert.equal(h.$('sheet-gone').hidden, true);
});

test('the volume in the sheet stays under the finger', async () => {
  const h = loadWall();
  await h.push('state', sampleRoomState());
  h.page("window.lumapWallMenu.openById('clock')");
  const vol = h.$('sheet-audio-vol');
  vol.value = '0.2';
  fire(vol, 'input');
  await h.push('patch', { params: { '/show/master': 0.2 } });
  assert.equal(vol.value, '0.2');
  fire(vol, 'change');
  await h.clock.advance(400);
  assert.equal(vol.value, '0.7', 'let go, it shows what lumap says');
});

test('focus goes into the sheet, stays in it with Tab, and returns to the row', async () => {
  const h = loadWall();
  await h.push('state', sampleRoomState());
  h.tap(h.tab('room'));
  const row = h.$('wall-items-list').children[0].children[1];
  row.focus();
  await h.push('patch', { params: { '/show/master': 0.2 } });
  assert.equal(h.document.activeElement, row, 'an update does not take the row away');
  h.tap(row);
  assert.equal(h.document.activeElement, h.$('item-sheet-title'));
  assert.equal(h.all('main')[0].inert, true, 'the page behind is out of reach');
  for (let i = 0; i < 40; i += 1) {
    h.emitDocument('keydown', { key: 'Tab', shiftKey: i > 20 });
    const at = h.document.activeElement;
    assert.ok(h.$('item-sheet').contains(at) || at === h.$('blackout'), `Tab reached ${at.tagName}#${at.id}`);
  }
  const chip = h.$('sheet-move-chips').children[1];
  chip.focus();
  await h.push('patch', { params: { '/show/master': 0.3 } });
  assert.equal(h.document.activeElement, chip);
  h.tap(h.$('item-sheet-close'));
  assert.equal(h.document.activeElement, row);
  assert.equal(h.all('main')[0].inert, false);
});

test('a shared window is a row of its surface, and an empty surface takes a web page', async () => {
  const h = loadWall();
  const screen = {
    id: 'screen', name: 'youtube.com', surfaces: ['desk'], page: true, buttons: ['play'], trouble: null, note: null,
  };
  const state = sampleRoomState({ window: { can_open: true, opening: null, screens: [screen], n: 0 } });
  state.wall_items = state.wall_items.filter(it => it.surface_id === 'wall');
  await h.push('state', state);
  h.tap(h.tab('room'));
  await settle();
  const desk = () => h.$('wall-items-list').children[1];
  assert.equal(desk().children.length, 2, 'its name and the window');
  assert.equal(desk().children[1].getAttribute('aria-label'), 'Use youtube.com on Desk');
  h.tap(desk().children[1]);
  assert.equal(h.$('window-sheet').hidden, false);
  assert.equal(h.$('window-title').textContent, 'youtube.com');
  h.tap(h.$('window-close'));

  await h.push('patch', { set: { window: { can_open: true, opening: null, screens: [], n: 0 } } });
  const web = desk().children[1].children.find(b => b.textContent === '+ Web page');
  h.tap(web);
  assert.equal(h.$('page-surface').value, 'desk');
  assert.equal(h.document.activeElement, h.$('page-link'));
});
