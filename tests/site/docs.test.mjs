// Tests for site/docs.js against a minimal stand-in document. Run with: node --test tests/site/
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { currentHeading, start, wireContents, wireFold } from '../../site/docs.js';
import { FakeDocument, FakeElement } from './fake-dom.mjs';

test('a fold opens on its button and closes from a link or Escape', async () => {
  const doc = new FakeDocument();
  wireFold(doc, '.toggle', 'list'); // Nothing to wire: no button, no list.
  const button = new FakeElement({ 'aria-expanded': 'false' });
  doc.bySelector['.toggle'] = [button];
  wireFold(doc, '.toggle', 'list'); // A button with no list.
  assert.equal(button.listeners.click, undefined);

  const link = new FakeElement({ href: '#x' });
  const list = new FakeElement();
  list.children = [link];
  doc.byId.list = list;
  wireFold(doc, '.toggle', 'list');
  await button.fire('click');
  assert.equal(button.getAttribute('aria-expanded'), 'true');
  assert.ok(list.classes.has('open'));
  await link.fire('click');
  assert.ok(!list.classes.has('open'));
  assert.equal(button.focused, false);
  await doc.fire('keydown', { key: 'Escape' }); // Closed already: the focus stays where it is.
  assert.equal(button.focused, false);
  await button.fire('click');
  await doc.fire('keydown', { key: 'a' });
  assert.ok(list.classes.has('open'));
  await doc.fire('keydown', { key: 'Escape' });
  assert.ok(!list.classes.has('open'));
  assert.equal(button.focused, true);
  await button.fire('click');
  await button.fire('click');
  assert.equal(button.getAttribute('aria-expanded'), 'false');
});

test('the heading being read is the last one past the line', () => {
  const tops = [['a', -300], ['b', 90], ['c', 600]];
  assert.equal(currentHeading(tops, 140), 'b');
  assert.equal(currentHeading([['a', 400], ['b', 900]], 140), 'a');
  assert.equal(currentHeading(tops, 2000), 'c');
  assert.equal(currentHeading([], 140), null);
});

/** A page with two headings and a contents list that also links to one that is gone. */
function contentsPage() {
  const doc = new FakeDocument();
  const heading = (id, top) => {
    const h = new FakeElement({ id });
    h.top = top;
    h.getBoundingClientRect = () => ({ top: h.top });
    doc.byId[id] = h;
    return h;
  };
  const headings = [heading('one', 10), heading('two', 700)];
  const links = ['#one', '#two', '#gone'].map(href => new FakeElement({ href }));
  doc.bySelector['.page-toc a'] = links;
  return { doc, headings, links };
}

test('the contents mark the heading in view as the page scrolls', () => {
  const { doc, headings, links } = contentsPage();
  let changed;
  const seen = [];
  class Observer {
    constructor(callback) { changed = callback; }

    observe(element) { seen.push(element.id); }
  }
  wireContents(doc, Observer);
  assert.deepEqual(seen, ['one', 'two']);
  assert.equal(links[0].getAttribute('aria-current'), 'location');
  headings[0].top = -600;
  headings[1].top = 100;
  changed();
  assert.equal(links[0].getAttribute('aria-current'), null);
  assert.equal(links[1].getAttribute('aria-current'), 'location');
});

test('a page without contents, or a browser without observers, is left alone', () => {
  wireContents(new FakeDocument(), class {});
  const { doc, links } = contentsPage();
  wireContents(doc, undefined);
  assert.equal(links[0].getAttribute('aria-current'), null);
});

test('start wires a page and does nothing without one', () => {
  assert.equal(start(undefined), undefined);
  const { doc, links } = contentsPage();
  start(doc, { IntersectionObserver: class { observe() {} } });
  assert.equal(links[0].getAttribute('aria-current'), 'location');
});
