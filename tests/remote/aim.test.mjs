import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load } from './harness.mjs';

test('camera aiming overlay draws dots, rings, arrow, capped words, signal border, and clears', () => {
  const h = load();
  const host = h.document.createElement('div');
  host.id = 'aim-host';
  h.document.body.appendChild(host);

  assert.equal(h.page('typeof renderAimOverlay'), 'function');

  const shown = h.page(`renderAimOverlay(document.getElementById('aim-host'), {
    squares: ['seen', 'out_of_view', 'seen', 'dark'],
    arrow: 'left',
    words: 'Turn it left now please',
    border_signal: false,
  })`);
  assert.equal(shown, true);
  assert.equal(host.hidden, false);

  const box = host.querySelector('.aim-overlay');
  assert.ok(box);
  assert.equal(box.className, 'aim-overlay');
  assert.equal(box.querySelectorAll('.aim-dot').length, 2);
  assert.equal(box.querySelectorAll('.aim-ring').length, 2);
  assert.equal(box.querySelector('.aim-arrow').textContent, '←');
  const words = box.querySelector('.aim-words');
  assert.equal(words.getAttribute('role'), 'status');
  assert.equal(words.getAttribute('aria-live'), 'polite');
  assert.equal(words.textContent, 'Turn it left now');

  // Re-rendering reuses the same status element so screen readers hear each change once.
  h.page(`renderAimOverlay(document.getElementById('aim-host'), {
    squares: ['seen', 'seen', 'seen', 'seen'],
    arrow: 'none',
    words: 'Got it',
    border_signal: true,
  })`);
  assert.equal(host.querySelector('.aim-words'), words);
  assert.equal(words.textContent, 'Got it');
  assert.equal(box.querySelector('.aim-arrow').textContent, '');
  assert.equal(box.className, 'aim-overlay aim-got-it');
  assert.equal(box.querySelectorAll('.aim-dot').length, 4);
  assert.equal(box.querySelectorAll('.aim-ring').length, 0);

  // Clearing hides and empties the host.
  assert.equal(h.page(`renderAimOverlay(document.getElementById('aim-host'), null)`), false);
  assert.equal(host.hidden, true);
  assert.equal(host.children.length, 0);
});
