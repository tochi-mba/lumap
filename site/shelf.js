// The Shelf's behaviour: the chips, the search, the order, and a card's short film. The page is made
// by `cargo xtask shelf` with every card in it, so without this script it is a plain list of links.
// Pure functions are exported for the tests in tests/site; start() does nothing without a document.

/** Whether a card's facts fit what the visitor asked for. Every typed word has to be in it somewhere. */
export function fits(facts, wanted) {
  const typed = wanted.query.toLowerCase().split(/\s+/).filter(Boolean);
  return (!wanted.kind || facts.kind === wanted.kind)
    && !facts.needs.some(need => wanted.without.has(need))
    && typed.every(word => facts.words.includes(word));
}

/** What a card says about itself, read from the page. */
export function factsOf(card) {
  const { kind = '', needs = '', words = '', picked } = card.dataset;
  return { kind, needs: needs.split(' ').filter(Boolean), words, picked: Boolean(picked) };
}

/** The cards in the order asked for. The page has them newest first; the picked go before the rest. */
export function inOrder(cards, order) {
  if (order !== 'picked') return [...cards];
  const picked = card => factsOf(card).picked;
  return [...cards.filter(picked), ...cards.filter(card => !picked(card))];
}

export function countWords(shown, all) {
  const things = all === 1 ? '1 thing' : `${all} things`;
  return shown === all ? things : `${shown} of ${things}`;
}

/** What to say, and to try, when nothing fits. */
export function nothingWords(query) {
  const typed = query.trim();
  return typed
    ? `Nothing here called "${typed}". Try fewer words, or another word for it.`
    : 'Nothing here fits all of that. Turn one of the buttons off.';
}

/** Plays one film at a time over its card's still, always without sound. */
export function makePlayer(doc) {
  let current = null;
  const label = (button, word) => {
    const [, ...name] = button.getAttribute('aria-label').split(' ');
    button.setAttribute('aria-label', [word, ...name].join(' '));
    button.textContent = word;
  };
  const stop = () => {
    if (!current) return;
    current.video.remove();
    label(current.button, 'Play');
    current = null;
  };
  const play = button => {
    stop();
    const video = doc.createElement('video');
    Object.assign(video, { muted: true, loop: true, playsInline: true, src: button.dataset.clip });
    video.setAttribute('aria-hidden', 'true');
    button.before(video);
    current = { button, video };
    label(button, 'Stop');
    // A film that cannot be played leaves the still picture, not a black box.
    return video.play().catch(() => { if (current?.video === video) stop(); });
  };
  return { play, stop, isPlaying: button => current?.button === button };
}

/**
 * The button plays and stops the film. A mouse over the card does too, unless the visitor asked for
 * less motion or the thing flashes: those only ever play when the button is pressed.
 */
export function wireFilm(card, player, lessMotion) {
  const button = card.querySelector('.shelf-play');
  if (!button) return; // A thing that does not move has a still and no film.
  button.hidden = false;
  button.addEventListener('click', () => (player.isPlaying(button) ? player.stop() : player.play(button)));
  if (card.dataset.flashes) return;
  // A finger also "enters" a card on its way to the button, which would play and stop at once.
  card.addEventListener('pointerenter', event => {
    if (event.pointerType === 'mouse' && !lessMotion() && !player.isPlaying(button)) player.play(button);
  });
  card.addEventListener('pointerleave', event => {
    if (event.pointerType === 'mouse' && !lessMotion() && player.isPlaying(button)) player.stop();
  });
}

/** The search, the chips and the order. */
export function wireTools(doc, cards, player) {
  const [tools, search, order, list, status, none, noneWords, clear] = [
    'shelf-tools', 'shelf-search', 'shelf-sort', 'shelf-things', 'shelf-status', 'shelf-none', 'shelf-none-words', 'shelf-clear',
  ].map(id => doc.getElementById(id));
  const kinds = [...doc.querySelectorAll('[data-kind].shelf-chip')];
  const withouts = [...doc.querySelectorAll('[data-without].shelf-chip')];
  const isOn = chip => chip.getAttribute('aria-pressed') === 'true';
  const set = (chip, on) => chip.setAttribute('aria-pressed', String(on));
  const show = () => {
    const wanted = {
      query: search.value,
      kind: kinds.find(isOn).dataset.kind,
      without: new Set(withouts.filter(isOn).map(chip => chip.dataset.without)),
    };
    let shown = 0;
    for (const card of cards) {
      card.hidden = !fits(factsOf(card), wanted);
      if (!card.hidden) shown += 1;
    }
    player.stop();
    status.textContent = countWords(shown, cards.length);
    none.hidden = shown > 0;
    noneWords.textContent = nothingWords(search.value);
  };
  const pickKind = chosen => kinds.forEach(chip => set(chip, chip === chosen));
  kinds.forEach(chip => chip.addEventListener('click', () => { pickKind(chip); show(); }));
  withouts.forEach(chip => chip.addEventListener('click', () => { set(chip, !isOn(chip)); show(); }));
  search.addEventListener('input', show);
  const sort = () => list.append(...inOrder(cards, order.value));
  order.addEventListener('change', sort);
  clear.addEventListener('click', () => {
    search.value = '';
    pickKind(kinds[0]);
    withouts.forEach(chip => set(chip, false));
    show();
    search.focus(); // The button that had the focus is gone.
  });
  tools.hidden = false;
  // A browser that comes back to the page has kept what was typed and chosen.
  sort();
  show();
}

export function start(doc = globalThis.document, win = globalThis) {
  const cards = doc ? [...doc.querySelectorAll('.shelf-card')] : [];
  if (cards.length === 0) return; // An empty Shelf has nothing to look through.
  const player = makePlayer(doc);
  const lessMotion = () => Boolean(win.matchMedia?.('(prefers-reduced-motion: reduce)').matches);
  cards.forEach(card => wireFilm(card, player, lessMotion));
  wireTools(doc, cards, player);
}

start();
