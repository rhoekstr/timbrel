// The console's own page, on stand-ins for the few parts of a browser that it needs.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

/** An element that makes up its insides, one for each selector, as they are asked for. */
class Part extends EventTarget {
  children = [];
  attributes = {};
  style = { setProperty() {} };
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

const page = Object.assign(new Part(), { createElement: () => new Part(), body: new Part() });
Object.assign(globalThis, {
  document: page,
  location: { hash: "", href: "http://localhost/" },
  addEventListener() {},
  matchMedia: () => ({ matches: false }),
  requestAnimationFrame() {},
});
await import("../console.js");

const sticks = page.querySelector("#bank").children;
const modules = page.querySelector("#modules").children;
const python = () => page.querySelector("#python").children.map((line) => line.textContent).join("");

test("each sound has a stick on one side and named dials on the other", () => {
  const names = ["Rain", "Noise", "Tone"];
  assert.deepEqual(sticks.map((stick) => stick.querySelector(".name").textContent), names);
  assert.deepEqual(modules.map((module) => module.querySelector("h2").textContent), names);
  for (const module of modules) {
    assert.equal(module.attributes["aria-labelledby"], module.querySelector("h2").id);
  }
  assert.deepEqual(modules.map((module) => module.querySelector(".dials").children.length), [3, 1, 2]);
});

test("a stick lights its own dials and changes the Python", () => {
  const lit = () => modules.map((module) => module.classList.contains("on"));
  assert.deepEqual(lit(), [true, false, false]);
  assert.match(python(), /\nengine\.start_rain\(.*\n/);
  for (const [stick, checked] of [[sticks[0], false], [sticks[1], true]]) {
    const power = stick.querySelector("input");
    power.checked = checked;
    power.dispatchEvent(new Event("change"));
  }
  assert.deepEqual(lit(), [false, true, false]);
  assert.match(python(), /\nengine\.start_noise\(.*\n/);
});

test("the page has every part the console looks for", () => {
  const read = (name) => readFileSync(new URL(`../${name}`, import.meta.url), "utf8");
  const html = read("index.html");
  for (const [, id] of read("console.js").matchAll(/"#([a-z-]+)"/g)) {
    assert.ok(html.includes(`id="${id}"`), id);
  }
});
