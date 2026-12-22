// lumap phone remote: the Ask tab (the Claude room assistant). Loads after remote.js, whose
// state, sync, post, toast and render it uses, and starts the page on its last line.
'use strict';

const ASK_KINDS = ['prompt', 'step', 'approval', 'done', 'error'];
const ASK_FEED_MAX = 80;
const ASK_SENDING_MS = 6000; // "sent" may stand in for "running" this long before lumap says so

const ask = { pendingId: null, unseen: false, sending: false, sendingTimer: null };

function askSendingDone() {
  if (ask.sendingTimer !== null) clearTimeout(ask.sendingTimer);
  ask.sendingTimer = null;
  ask.sending = false;
}

function askBusy() {
  return ask.sending || !!(state.assistant && state.assistant.running);
}

function askOff() {
  return !state.assistant || state.assistant.enabled === false;
}

// The assistant's new steps, newest on top. `reset` means lumap started counting again (a
// new session), so what is shown belongs to a run that no longer exists.
function applyAsk(batch) {
  const feed = $('ask-feed');
  if (batch.reset) {
    feed.replaceChildren();
    sync.askSince = 0;
  }
  let added = 0;
  (batch.events || []).forEach(step => {
    if (typeof step.seq !== 'number' || step.seq <= sync.askSince) return;
    sync.askSince = step.seq;
    const kind = ASK_KINDS.includes(step.kind) ? step.kind : 'step';
    const row = document.createElement('div');
    row.className = `ask-step ${kind}`;
    const title = document.createElement('strong');
    title.textContent = step.title || kind;
    row.appendChild(title);
    if (step.detail) {
      const detail = document.createElement('span');
      detail.textContent = step.detail;
      row.appendChild(detail);
    }
    feed.insertBefore(row, feed.children[0] || null);
    if (kind === 'done' || kind === 'error') askSendingDone();
    added += 1;
  });
  while (feed.children.length > ASK_FEED_MAX) feed.children[feed.children.length - 1].remove();
  if (typeof batch.latest_seq === 'number' && batch.latest_seq > sync.askSince) sync.askSince = batch.latest_seq;
  if (added > 0 && activeTab !== 'ask') ask.unseen = true;
  renderAsk();
}

function renderAskBudget(a) {
  const cost = Number(a && a.cost_usd) || 0;
  const cap = Number(a && a.max_budget_usd) || 0;
  const used = cap > 0 ? Math.min(1, cost / cap) : 0;
  const percent = Math.round(used * 100);
  $('ask-cost').textContent = cap > 0 ? `$${cost.toFixed(2)} of $${cap.toFixed(2)}` : `$${cost.toFixed(2)}`;
  const meter = $('ask-budget');
  meter.hidden = cap <= 0;
  meter.classList.toggle('warn', used >= 0.8 && used < 1);
  meter.classList.toggle('over', used >= 1);
  meter.setAttribute('aria-valuenow', String(percent));
  $('ask-budget-fill').style.width = `${percent}%`;
}

function renderAskApproval(a) {
  const pending = (a && a.pending_approval) || null;
  $('ask-approval').hidden = !pending;
  if (pending && pending.id !== ask.pendingId) buzz([20, 40, 20]);
  ask.pendingId = pending ? pending.id : null;
  if (!pending) return;
  $('ask-approval-title').textContent = `Claude wants to: ${pending.action || 'make a change'}`;
  $('ask-approval-body').textContent = pending.summary || '';
  const photo = !!pending.uses_photo;
  // lumap refuses a photo it was told not to send; say so here instead of letting Approve fail.
  const blocked = photo && a.allow_photos === false;
  const note = $('ask-approval-photo');
  note.hidden = !photo;
  note.textContent = blocked
    ? 'This step would send a camera photo of your room to Claude, and photos are turned off in lumap. It can only be skipped.'
    : 'This step sends a camera photo of your room to Claude.';
  $('ask-approve').disabled = blocked;
}

function renderAsk() {
  const a = state.assistant;
  if (a && a.running) askSendingDone();
  const off = askOff();
  const busy = askBusy();
  const waiting = !!(a && a.pending_approval);
  $('ask-off').hidden = !off || !sync.online;
  $('ask-readonly').hidden = off || !a.read_only;
  $('ask-input').disabled = off;
  $('ask-voice').disabled = off;
  renderSecureOffer();
  $('ask-send').disabled = off || busy;
  document.querySelectorAll('#ask-chips button').forEach(btn => {
    btn.disabled = off || busy;
  });
  $('ask-busy').hidden = !busy;
  const queued = (a && Number(a.queued_count)) || 0;
  const qSuffix = queued > 0 ? ` (${queued} queued)` : '';
  $('ask-busy-text').textContent = (waiting ? 'Claude is waiting for your answer' : 'Claude is working...') + qSuffix;
  $('ask-stop').disabled = !(a && a.running);
  $('ask-undo').disabled = busy || !(a && a.can_undo);
  renderAskBudget(a);
  renderAskApproval(a);
  const error = $('ask-error');
  error.hidden = !(a && a.last_error);
  error.textContent = a && a.last_error ? String(a.last_error) : '';
  $('ask-feed-empty').hidden = $('ask-feed').children.length > 0;
  if (activeTab === 'ask') ask.unseen = false;
  const dot = $('ask-dot');
  dot.hidden = activeTab === 'ask' || !(waiting || (a && a.running) || ask.unseen);
  dot.classList.toggle('alert', waiting);
}

async function askSend(prompt) {
  const text = String(prompt || '').trim();
  if (!text) return;
  if (askOff()) {
    toast('The assistant is turned off in lumap');
    return;
  }
  if (askBusy()) {
    toast('Claude is still working. Stop it first, or wait.');
    return;
  }
  // Show the spinner now; lumap's own "running" takes over as soon as it arrives.
  ask.sending = true;
  ask.sendingTimer = setTimeout(() => {
    askSendingDone();
    renderAsk();
  }, ASK_SENDING_MS);
  renderAsk();
  const sent = await post('/remote/ask', { prompt: text });
  const input = $('ask-input');
  if (sent && input.value.trim() === text) input.value = '';
  if (!sent) {
    askSendingDone();
    renderAsk();
  }
}

function askDecide(allow) {
  if (ask.pendingId) post('/remote/assistant/approve', { id: ask.pendingId, allow });
}

// Speech recognition works on a secure page only (https, or localhost). Chrome still has it on
// plain http, where it fails at the first word, so the page asks the browser rather than the API.
function voiceAllowed() {
  return window.isSecureContext !== false;
}

// Over plain http, where lumap also serves the page over https, the Ask tab offers that page
// instead of a Hold to talk that cannot work. The session cookie goes with it (same address).
function renderSecureOffer() {
  const port = Number(state.secure_port) || 0;
  const offer = !voiceAllowed() && port > 0 && port < 65536 && location.protocol !== 'https:';
  $('ask-secure').hidden = !offer;
  if (offer) $('ask-secure-link').setAttribute('href', `https://${location.hostname}:${port}/`);
}

// Hold to talk: speech becomes text in the box, and the person still presses Ask, because a
// misheard sentence should not spend money. Where the browser has no speech recognition, or
// the page is not secure, the button stays hidden.
//
// Where the browser can keep the sound on the phone (`processLocally`), the page asks for that and
// says so. Where it cannot, nothing listens until the person has read where the voice may go and
// said yes. The answer lasts for this visit: a no takes the button away and is not asked again.
function bindVoice() {
  const Recognition = window.SpeechRecognition || window.webkitSpeechRecognition;
  if (typeof Recognition !== 'function' || !voiceAllowed()) return;
  const btn = $('ask-voice');
  btn.hidden = false;
  let listening = null;
  let voiceConsent = false;
  let local = 'processLocally' in Recognition.prototype;
  $('ask-voice-local').hidden = !local;
  const askFirst = () => {
    $('ask-voice-local').hidden = true;
    $('ask-voice-question').hidden = false;
  };
  const idle = () => {
    listening = null;
    setLit(btn, false);
    btn.textContent = 'Hold to talk';
  };
  const stopListening = () => {
    if (!listening) return;
    try { listening.stop(); } catch (_err) { idle(); }
  };
  btn.addEventListener('pointerdown', event => {
    event.preventDefault();
    if (listening) return;
    try {
      const rec = new Recognition();
      if (local) {
        try {
          rec.processLocally = true;
          if (!rec.processLocally) throw new Error('Local speech unavailable');
        } catch (_err) {
          toast('Voice is not available locally on this browser. Type instead.', 'bad');
          $('ask-voice-local').hidden = true;
          idle();
          return;
        }
      } else if (!voiceConsent) {
        askFirst();
        return;
      }
      rec.lang = navigator.language || 'en-US';
      rec.interimResults = true;
      rec.continuous = true;
      rec.onresult = heard => {
        let text = '';
        for (let i = 0; i < heard.results.length; i += 1) text += heard.results[i][0].transcript;
        $('ask-input').value = text.trim();
      };
      rec.onerror = failure => {
        if (failure.error === 'not-allowed' || failure.error === 'service-not-allowed') {
          toast('The microphone is not allowed on this page. Type instead.', 'bad');
        } else if (failure.error === 'audio-capture') {
          toast('No microphone was found on this device. Type instead.', 'bad');
        } else if (failure.error === 'network') {
          toast('Speech recognition could not reach its service. Type instead.', 'bad');
        } else if (failure.error === 'language-not-supported' && local) {
          // The phone cannot turn this language into words by itself; the browser's maker may.
          local = false;
          askFirst();
        } else if (failure.error === 'language-not-supported') {
          toast('Voice recognition is not available for this language. Type instead.', 'bad');
        } else if (failure.error !== 'no-speech' && failure.error !== 'aborted') {
          toast('Did not catch that. Type instead.', 'bad');
        }
      };
      rec.onend = idle;
      rec.start();
      listening = rec;
      setLit(btn, true);
      btn.textContent = 'Listening...';
      buzz(10);
    } catch (e) {
      toast('Voice could not start on this page. Type instead.', 'bad');
      idle();
    }
  });
  onTap($('ask-voice-yes'), () => {
    voiceConsent = true;
    $('ask-voice-question').hidden = true;
    btn.focus();
    toast('Now hold the button and talk');
  });
  onTap($('ask-voice-no'), () => {
    $('ask-voice-question').hidden = true;
    btn.hidden = true;
    $('ask-input').focus();
  });
  ['pointerup', 'pointercancel', 'pointerleave', 'blur'].forEach(name => {
    btn.addEventListener(name, stopListening);
  });
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) stopListening();
  });
  btn.addEventListener('contextmenu', event => event.preventDefault());
}

function bindAsk() {
  onTap($('ask-send'), () => askSend($('ask-input').value));
  $('ask-input').addEventListener('keydown', event => {
    if (event.key === 'Enter') askSend($('ask-input').value);
  });
  document.querySelectorAll('#ask-chips button').forEach(btn => {
    onTap(btn, () => askSend(btn.dataset.prompt));
  });
  onTap($('ask-approve'), () => askDecide(true), 20);
  onTap($('ask-skip'), () => askDecide(false));
  onTap($('ask-stop'), () => post('/remote/assistant/stop', {}), 20);
  onTap($('ask-undo'), async () => {
    if (await post('/remote/assistant/undo', {})) toast("Undoing Claude's last changes");
  });
  bindVoice();
}

bindAsk();
boot();
