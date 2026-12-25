// How a live update meets a person's hands: what is typed, picked, dragged or focused stays, and
// lists change in place (remote-live.js, and every part of the page that uses it).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fire, load, settle, showState } from './harness.mjs';

const board = text => showState({ params: { ...showState().params, '/source/board/text': text } });

test('words being typed outlive every update, and a change made elsewhere is said beside them', async () => {
  const h = load();
  await h.push('state', board('Back at six'));
  const box = h.$('board-text');
  const card = h.$('board-card');
  const notes = () => card.children.filter(el => el.classList.contains('field-note'));
  box.focus();
  box.value = 'Dinner is re';
  fire(box, 'input');
  await h.push('patch', { params: { '/show/master': 0.4 } });
  assert.equal(box.value, 'Dinner is re');
  box.blur();
  await h.push('state', board('Back at six'));
  assert.equal(box.value, 'Dinner is re', 'leaving the box does not lose them either');
  assert.equal(notes().length, 0, 'nothing changed elsewhere, so nothing is said');

  await h.push('patch', { params: { '/source/board/text': 'Back at seven' } });
  assert.equal(box.value, 'Dinner is re');
  assert.equal(notes().length, 1);
  assert.match(notes()[0].textContent, /This board was changed somewhere else and now says "Back at seven"/);
  await h.push('patch', { params: { '/source/board/text': 'Back at eight' } });
  assert.equal(notes().length, 1, 'one note, kept current');
  assert.match(notes()[0].textContent, /Back at eight/);
  h.tap(notes()[0].children[1]);
  assert.equal(box.value, 'Back at eight');
  assert.equal(notes().length, 0);
  box.blur();
  await h.push('patch', { params: { '/source/board/text': 'Back at nine' } });
  assert.equal(box.value, 'Back at nine', 'a box nobody is using follows lumap');
});

test('words this phone sent are not reported to it as another change', async () => {
  const h = load();
  await h.push('state', board('Back at six'));
  const box = h.$('board-text');
  box.value = 'Dinner is ready  ';
  fire(box, 'input');
  h.tap(h.$('board-send'));
  await settle();
  await h.push('patch', { params: { '/source/board/text': 'Dinner is ready' } });
  assert.equal(box.value, 'Dinner is ready');
  assert.equal(h.$('board-card').children.filter(el => el.classList.contains('field-note')).length, 0);
});

test('an open picker is left alone, and follows lumap once it is shut', async () => {
  const h = load();
  await h.push('state', showState());
  h.tap(h.tab('room'));
  const pack = h.$('ambient-style-pack');
  pack.focus();
  const first = pack.children[1];
  await h.push('patch', { set: { ambient: { ...showState().ambient, style_pack: 'neon' }, style_packs: [] } });
  assert.equal(pack.value, 'none');
  assert.equal(pack.children[1], first, 'its choices are not built again under the finger');
  pack.blur();
  assert.equal(pack.children.length, 1);
});

test('lists change in place: a focused button stays, and a removed one hands focus on', async () => {
  const h = load();
  const edge = on => [{ projector: 'p', id: 'e1', name: 'Shelf', on }, { projector: 'p', id: 'e2', name: 'Door', on: false }];
  const pin = id => ({ pin: { id, surface_id: 'door', text: `Note ${id}`, dismissed: false }, remaining_secs: null, due: false });
  await h.push('state', showState({ room_edges: edge(false), memory_pins: { surfaces: ['door'], pins: [pin('a'), pin('b')] } }));
  h.tap(h.tab('room'));
  const button = h.$('edges').children[0];
  button.focus();
  await h.push('patch', { set: { room_edges: edge(true) } });
  assert.equal(h.$('edges').children[0], button);
  assert.equal(h.document.activeElement, button);
  assert.equal(button.textContent, 'Shelf: on');
  h.tap(button);
  await settle();
  assert.equal(h.posts().at(-1)[1].on, false, 'the button acts on what is true now');

  const list = h.$('pins-list');
  const kept = list.children[1];
  list.children[0].children[1].focus();
  await h.push('patch', { set: { memory_pins: { surfaces: ['door'], pins: [pin('b')] } } });
  assert.equal(list.children[0], kept);
  assert.equal(h.document.activeElement, kept.children[1]);
});

test('the talk with the companion is never read out again', async () => {
  const h = load();
  const turns = [{ speaker: 'you', text: 'hello' }, { speaker: 'ai', text: 'Hi there.', can_undo: true }];
  const said = list => ({ set: { companion: { ...showState().companion, turns: list } } });
  await h.push('state', showState(said(turns).set));
  const host = h.$('companion-tell-turns');
  const before = [...host.children];
  await h.push('patch', { params: { '/show/master': 0.3 } });
  await h.push('patch', said([...turns, { speaker: 'you', text: 'thanks' }]));
  assert.deepEqual([...host.children].slice(0, 2), before, 'the old turns are the same elements');
  assert.equal(host.children.length, 3);
});
