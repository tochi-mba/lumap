// lumap one-tap link: the page a shortcut's link or NFC tag opens (/go/<id>?k=...). Opening it
// does nothing: a reload, or a tab the browser brought back, must never toggle a blackout a
// second time. The one button asks lumap (a POST), and the page says done only once lumap has
// answered that it took it.
'use strict';

(() => {
  const button = document.getElementById('go-do');
  const said = document.getElementById('go-said');
  if (!button || !said) return;
  const label = button.dataset.label || button.textContent || 'the shortcut';
  let busy = false;

  const say = (text, bad) => {
    said.textContent = text;
    said.className = bad ? 'empty go-bad' : 'empty';
  };

  // What went wrong, in words a person can act on.
  const why = async res => {
    if (!res) return 'lumap cannot be reached';
    if (res.status === 403) return 'this shortcut was turned off, or its code was made new';
    if (res.status === 404) return 'this shortcut is no longer there';
    let told = '';
    try { told = (await res.json()).error || ''; } catch (e) { /* not lumap */ }
    return told || `lumap answered ${res.status}`;
  };

  button.addEventListener('click', async () => {
    if (busy) return;
    busy = true;
    button.disabled = true;
    say('Asking lumap...');
    let res = null;
    try {
      res = await fetch(button.dataset.post, {
        method: 'POST',
        cache: 'no-store',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ k: button.dataset.key }),
      });
    } catch (e) { /* out of reach */ }
    let ok = false;
    if (res && res.ok) {
      try { ok = (await res.json()).ok === true; } catch (e) { /* not lumap */ }
    }
    if (ok) say(`Done: lumap got "${label}". Tap again to do it once more.`);
    else say(`That did not work: ${res && res.ok ? 'the answer was not lumap\'s' : await why(res)}. Try again.`, true);
    button.disabled = false;
    busy = false;
  });
})();
