// The smallest document the site's scripts need, shared by the tests in this folder.

export class FakeElement {
  constructor(attributes = {}) {
    this.attributes = { ...attributes };
    this.id = attributes.id ?? '';
    this.listeners = {};
    this.textContent = attributes.text ?? '';
    this.value = attributes.value ?? '';
    this.hidden = Boolean(attributes.hidden);
    this.dataset = attributes.dataset ?? {};
    this.classes = new Set();
    this.children = [];
    this.focused = false;
    this.scrolled = 0;
    this.classList = {
      toggle: (name, on) => (on ? this.classes.add(name) : this.classes.delete(name)),
      add: name => this.classes.add(name),
    };
  }

  getAttribute(name) { return this.attributes[name] ?? null; }

  setAttribute(name, value) { this.attributes[name] = value; }

  removeAttribute(name) { delete this.attributes[name]; }

  addEventListener(type, handler) { (this.listeners[type] ??= []).push(handler); }

  async fire(type, event = {}) { for (const handler of this.listeners[type] ?? []) await handler(event); }

  focus() { this.focused = true; }

  scrollIntoView() { this.scrolled += 1; }

  append(...children) { this.children.push(...children); }

  replaceChildren(...children) { this.children = children; }

  querySelectorAll() { return this.children; }

  /** The element itself when `selector` is one of its classes: no test needs a parent. */
  closest(selector) { return this.matches(selector) ? this : null; }

  matches(selector) { return (this.attributes.class ?? '').split(' ').includes(selector.slice(1)); }

  /** All the text in it, as a reader sees it. */
  get words() { return this.textContent + this.children.map(child => child.words).join(''); }
}

export class FakeDocument extends FakeElement {
  constructor() {
    super();
    this.byId = {};
    this.bySelector = {};
  }

  getElementById(id) { return this.byId[id] ?? null; }

  querySelector(selector) { return (this.bySelector[selector] ?? [])[0] ?? null; }

  querySelectorAll(selector) { return this.bySelector[selector] ?? []; }

  createElement(tagName) { return Object.assign(new FakeElement(), { tagName }); }
}
