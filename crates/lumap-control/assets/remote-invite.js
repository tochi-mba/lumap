// lumap phone remote: the invitation this phone was opened with (`/?invite=...`, made under Known
// phones in lumap). It loads after remote-link.js, whose card it speaks on. The code is taken out
// of the address bar before anything else, is handed to lumap once, and is kept nowhere.
'use strict';

const INVITE_POLL_MS = 2000; // how often a phone that waits for Allow asks
const INVITE_NO_LUMAP = 'lumap cannot be reached. Is this phone on the same Wi-Fi?';
const INVITE_NOT_ALLOWED = 'The computer did not let this phone in, or nobody pressed Allow within 10 minutes. '
  + 'Ask the owner for a new link.';
const invite = { code: '', asking: false }; // the code, until lumap has answered it

Object.assign(LOCKS, {
  joining: { title: 'Joining...', why: 'Asking lumap to let this phone in.', waits: true },
  allow: {
    title: 'Waiting for Allow',
    why: 'The computer shows this phone under Waiting to join. When its code is the same as this one, press Allow there. Keep this page open.',
    waits: true,
  },
  invite: { title: 'This phone is not in', why: '' },
});

// Takes the invitation out of the address bar, the history and any screenshot of them. True when
// there was one.
function takeInvite() {
  const query = new URLSearchParams(location.search);
  if (!query.has('invite')) return false;
  if (typeof history.replaceState === 'function') history.replaceState(null, '', '/');
  invite.code = (query.get('invite') || '').trim();
  return invite.code !== '';
}

function inviteCard(reason, why, title) {
  lock(reason);
  if (title) setText($('lock-title'), title);
  if (why) setText($('lock-why'), why);
  focusOn($('lock-title')); // so a screen reader hears what changed
}

// What lumap answered, `{status, said}`, or null when it did not.
async function askInvite(url, body) {
  try {
    const res = await fetch(url, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      cache: 'no-store',
      body: JSON.stringify(body),
    });
    const said = await res.json().catch(() => ({}));
    return res.status >= 500 ? null : { status: res.status, said: said || {} };
  } catch (e) {
    return null;
  }
}

function enterAs(role) {
  unlock(); // the page is back first: the role decides what of it shows
  applyRole(role);
  if (typeof history.replaceState === 'function') {
    history.replaceState(null, '', state.role === 'full' ? '/' : `/?role=${state.role}`);
  }
  letIn();
}

async function joinByInvite() {
  if (invite.asking || !invite.code) return;
  invite.asking = true;
  lock('joining');
  const got = await askInvite('/api/phones/invite/redeem', { invite: invite.code });
  invite.asking = false;
  if (!got) { // not answered, so not used: Try again asks once more
    inviteCard('invite', INVITE_NO_LUMAP);
    return;
  }
  invite.code = '';
  if (got.said.status === 'pending_approval') {
    waitForAllow(got.said);
  } else if (got.status === 200) {
    enterAs(got.said.role);
    if (got.said.status === 'already') {
      toast(`This phone was already in as ${ROLE_NAMES[state.role] || 'Full'}, so the invitation was not used.`);
    }
  } else {
    await notByInvite(got.said.error || 'lumap did not take this invitation. Ask the owner for a new link.');
  }
}

// The invitation did not work. A phone lumap already lets in is not shut out for that.
async function notByInvite(why) {
  let inside = null;
  try {
    const res = await fetch('/api/state', { cache: 'no-store' });
    if (res.ok) inside = await res.json();
  } catch (e) { /* gone, and the card says what to do */ }
  if (!inside) {
    inviteCard('invite', why);
    return;
  }
  enterAs(inside.role);
  toast(`${why} This phone was already let in.`, 'bad');
}

// A Full or Show invitation: the same two digits here and on the computer, until somebody there
// presses Allow or Deny.
function waitForAllow(pending) {
  inviteCard('allow', '', `Your code is ${pending.code}`);
  const ask = async () => {
    const got = await askInvite('/api/phones/pending', {
      pending_id: pending.pending_id, claim_secret: pending.claim_secret,
    });
    if (got && got.said.status === 'approved') {
      enterAs(got.said.role);
      return;
    }
    if (got && got.status === 403) {
      inviteCard('invite', INVITE_NOT_ALLOWED);
      return;
    }
    setText($('pin-error'), got ? '' : 'lumap cannot be reached. Still trying.');
    setTimeout(ask, INVITE_POLL_MS);
  };
  setTimeout(ask, INVITE_POLL_MS);
}
