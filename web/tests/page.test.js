// The console's own page, on stand-ins for the few parts of a browser that it needs.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { SOUNDS } from "../sounds.js";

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

const modules = page.querySelector("#modules").children;
const switches = modules.map((module) => module.querySelector("input"));
const python = () => page.querySelector("#python").children.map((line) => line.textContent).join("");

test("each sound has a box with its name, its own switch and its dials", () => {
  const names = ["Rain", "White noise", "Tone", "Crickets", "Brown noise"];
  assert.deepEqual(modules.map((module) => module.querySelector("h2").textContent), names);
  assert.deepEqual(switches.map((power) => power.attributes["aria-label"]), names);
  const styles = ["lever", "rocker", "latch", "chain", "breaker"];
  assert.ok(styles.every((style, layer) => switches[layer].classList.contains(style)));
  for (const module of modules) {
    assert.equal(module.attributes["aria-labelledby"], module.querySelector("h2").id);
  }
  assert.deepEqual(modules.map((module) => module.querySelector(".dials").children.length), [3, 1, 2, 3, 2]);
});

test("no sticker is ever used twice, and each sound has six of its own", () => {
  const sheet = readFileSync(new URL("../stickers.svg", import.meta.url), "utf8");
  const rows = sheet.split(/<g id="(\w+)"/).slice(1);
  const names = rows.filter((_, index) => index % 2 === 0);
  assert.deepEqual(names, ["header", "python", "footer", ...SOUNDS.map(({ name }) => name)]);
  const drawings = rows.map((row) => row.match(/^      <g.*<\/g>$/gm) ?? []);
  SOUNDS.forEach((_, layer) => assert.equal(drawings[2 * (3 + layer) + 1].length, 6));
  const all = drawings.flat().map((drawing) => drawing.replace(/^ *<g[^>]*>/, ""));
  assert.equal(new Set(all).size, all.length);
});

test("a switch lights its own box and changes the Python", () => {
  const lit = () => modules.map((module) => module.classList.contains("on"));
  assert.deepEqual(lit(), [true, false, false, false, false]);
  assert.match(python(), /\nengine\.start_rain\(.*\n/);
  for (const [power, checked] of [[switches[0], false], [switches[1], true]]) {
    power.checked = checked;
    power.dispatchEvent(new Event("change"));
  }
  assert.deepEqual(lit(), [false, true, false, false, false]);
  assert.match(python(), /\nengine\.start_noise\(.*\n/);
});

test("the page has every part the console looks for", () => {
  const read = (name) => readFileSync(new URL(`../${name}`, import.meta.url), "utf8");
  const html = read("index.html");
  for (const [, id] of read("console.js").matchAll(/"#([a-z-]+)"/g)) {
    assert.ok(html.includes(`id="${id}"`), id);
  }
});
