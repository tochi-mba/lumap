// Phone remote tests for the active test-card / Set up tool banner and Take it off button.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load, settle, showState, shown } from './harness.mjs';

const tapless = posts => posts.map(([url, body]) => {
  const copy = { ...body };
  delete copy.id;
  return [url, copy];
});

test('full, show, and room phones show active tool line and take it off', async () => {
  const line = 'On the wall: Grid, on projector left.';
  for (const role of ['full', 'show', 'room']) {
    const h = load({ search: role === 'full' ? '' : `?role=${role}` });
    await h.push('state', { ...showState({ role }), tool_on_wall: line });
    const bar = h.$('tool-bar');
    const btn = h.$('tool-take-off');
    assert.equal(bar.getAttribute('role'), 'status');
    assert.equal(shown(bar), true, `${role} sees tool bar`);
    assert.equal(h.$('tool-line').textContent, line);
    assert.equal(btn.getAttribute('aria-label'), 'Take it off');
    assert.equal(shown(btn), true, `${role} sees Take it off button`);
    h.tap(btn);
    await settle();
    assert.deepEqual(tapless(h.posts()), [['/api/tool/take-off', {}]]);
    await h.push('patch', { set: { tool_on_wall: null } });
    assert.equal(shown(bar), true, `${role} shows Taken off. feedback`);
    assert.equal(h.$('tool-line').textContent, 'Taken off.');
    assert.equal(shown(btn), false, `${role} hides button after taking off`);
    await h.push('patch', { set: { tool_on_wall: line } });
    assert.equal(shown(bar), true, `${role} re-shows tool bar if same tool returns`);
    assert.equal(h.$('tool-line').textContent, line);
    assert.equal(shown(btn), true, `${role} re-shows Take it off button`);
  }
});

test('guest and game phones never show the tool bar or Take it off button', async () => {
  const line = 'On the wall: Grid, on projector left.';
  for (const role of ['guest', 'game']) {
    const h = load({ search: `?role=${role}` });
    await h.push('state', { ...showState({ role }), tool_on_wall: line });
    assert.equal(shown(h.$('tool-bar')), false, `${role} must not see tool bar`);
  }
});
