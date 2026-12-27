// Stand-ins for the parts of a browser that both pages need. A test adds what only its page asks for.

/** An element that makes up its insides, one for each selector, as they are asked for. */
export class Part extends EventTarget {
  children = [];
  attributes = {};
  style = { setProperty() {} };
  clientWidth = 1;
  clientHeight = 1;
  #parts = new Map();
  #classes = new Set();
  classList = {
    add: (name) => this.#classes.add(name),
    contains: (name) => this.#classes.has(name),
    toggle: (name, on) => (on ? this.#classes.add(name) : this.#classes.delete(name)),
  };
  get content() {
    return { cloneNode: () => Object.assign(new Part(), { firstElementChild: new Part() }) };
  }
  querySelector(selector) {
    if (!this.#parts.has(selector)) this.#parts.set(selector, new Part());
    return this.#parts.get(selector);
  }
  append(...parts) {
    this.children.push(...parts);
  }
  replaceChildren(...parts) {
    this.children = parts;
  }
  setAttribute(name, value) {
    this.attributes[name] = value;
  }
}

export const page = Object.assign(new Part(), { createElement: () => new Part(), body: new Part() });

/** The last engine a page started: its audio node, and every command so far, with "close" at the end. */
export const engine = { node: undefined, told: [] };

export class FakeNode {
  constructor(context) {
    this.context = context;
  }
  goesTo = [];
  connect(to) {
    this.goesTo.push(to);
    return to;
  }
  disconnect() {
    this.goesTo = [];
  }
}

Object.assign(globalThis, {
  document: page,
  addEventListener() {},
  fetch: async () => ({ ok: true, arrayBuffer() {} }),
  AudioContext: class extends EventTarget {
    state = "running";
    currentTime = 0;
    audioWorklet = { addModule() {} };
    async resume() {
      this.turn("running");
    }
    /** What a phone call does, or the end of one. */
    turn(state) {
      this.state = state;
      this.dispatchEvent(new Event("statechange"));
    }
    async close() {
      engine.told.push("close");
    }
  },
  AudioWorkletNode: class extends FakeNode {
    // Like the real one, an engine that has been replaced talks to nobody here.
    port = { postMessage: (command) => engine.node === this && engine.told.push(command) };
    constructor(context, _name, { processorOptions }) {
      super(context);
      engine.node = this;
      engine.seed = processorOptions.seed;
      engine.told = [...processorOptions.commands];
    }
  },
});
