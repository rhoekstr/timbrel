// The console's own page, on stand-ins for the few parts of a browser that it needs.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { SOUNDS, placeSettings } from "../sounds.js";
import { FakeNode, Part, engine, page } from "./part.js";

/** Takes every stroke and draws nothing. */
const pen = new Proxy({}, { get: (_, name) => PEN[name] ?? (() => {}) });
const pixels = (width, height) => ({ data: new Uint8ClampedArray(width * height * 4) });
/** How wide each area was that a pen wiped clean. */
const wiped = [];
const PEN = {
  clearRect: (x, y, width) => wiped.push(width),
  createImageData: pixels,
  getImageData: (x, y, width, height) => pixels(width, height),
  createLinearGradient: () => ({ addColorStop() {} }),
};

/** The peak in each ear, and how to draw the screens' next frame. */
let peaks = [0, 0];
let drawFrame;

Part.prototype.getContext = () => pen;
Object.assign(globalThis, {
  location: { hash: "", href: "http://localhost/" },
  matchMedia: () => ({ matches: false }),
  requestAnimationFrame: (draw) => (drawFrame = draw),
  getComputedStyle: () => ({ getPropertyValue: () => "" }),
  devicePixelRatio: 1,
  ChannelSplitterNode: class {
    connect(analyser, ear) {
      analyser.hears = () => peaks[ear];
    }
  },
  AnalyserNode: class extends FakeNode {
    hears = () => (peaks[0] + peaks[1]) / 2;
    getFloatTimeDomainData = (wave) => wave.fill(-this.hears());
    getFloatFrequencyData = (slices) => slices.fill(-Infinity);
  },
});
await import("../console.js");

const modules = page.querySelector("#modules").children;
const switches = modules.map((module) => module.querySelector("input"));
const python = () => page.querySelector("#python").children.map((line) => line.textContent).join("");
const isLit = (selector) => page.querySelector(selector).classList.contains("lit");

async function press(selector) {
  page.querySelector(selector).dispatchEvent(new Event("click"));
  await new Promise(setImmediate);
}

function flip(layer, checked) {
  Object.assign(switches[layer], { checked }).dispatchEvent(new Event("change"));
}

function moveDial(layer, valueAsNumber) {
  const input = modules[layer].querySelector(".dials").children[0].querySelector("input");
  Object.assign(input, { valueAsNumber }).dispatchEvent(new Event("input"));
}

test("each sound has a box with its name, its own switch and its dials", () => {
  const names = SOUNDS.map(({ label }) => label);
  assert.deepEqual(modules.map((module) => module.querySelector("h2").textContent), names);
  assert.deepEqual(switches.map((power) => power.attributes["aria-label"]), names);
  const styles = SOUNDS.map(({ switchStyle }) => switchStyle);
  assert.equal(new Set(styles).size, styles.length);
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  assert.deepEqual(styles.filter((style) => !css.includes(`\n.${style} {`)), [], "each has a look");
  assert.ok(styles.every((style, layer) => switches[layer].classList.contains(style)));
  for (const module of modules) {
    assert.equal(module.attributes["aria-labelledby"], module.querySelector("h2").id);
  }
  for (const [layer, module] of modules.entries()) {
    const names = (dials) => module.querySelector(dials).children.map((dial) => dial.querySelector(".name").textContent);
    const labels = (settings) => settings.map(({ label }) => label);
    const [big, small] = [true, false].map((hasEnds) =>
      labels(SOUNDS[layer].settings.filter(({ ends }) => Boolean(ends) === hasEnds)),
    );
    assert.deepEqual(names(".dials"), big);
    assert.deepEqual(names(".mix"), [...labels(placeSettings(layer)), ...small]);
  }
  assert.equal(page.querySelector("#master").children.length, 2);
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
  const lit = () =>
    modules
      .filter((module) => module.classList.contains("on"))
      .map((module) => module.querySelector("h2").textContent);
  assert.deepEqual(lit(), ["Rain"]);
  assert.match(python(), /\nengine\.start_rain\(.*\n/);
  flip(0, false);
  flip(1, true);
  assert.deepEqual(lit(), ["White noise"]);
  assert.match(python(), /\nengine\.start_noise\(.*\n/);
  assert.match(page.querySelector("#mixer").href, /^mixer\/#v=1&.*noise/);
});

test("a lamp says whether the Python still makes the sound that is playing", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const says = () => [page.querySelector("#match").textContent, isLit("#match"), isLit("#power")];
  flip(1, true);
  flip(2, false);
  assert.deepEqual(says(), ["Ready to play", false, false]);
  await press("#play");
  assert.deepEqual(says(), ["Unchanged since you pressed Play", true, true]);
  moveDial(2, 0.9);
  assert.deepEqual(says(), ["Unchanged since you pressed Play", true, true], "a sound that is off");
  moveDial(1, 0.9);
  assert.deepEqual(says(), ["Changed since you pressed Play", false, true]);
  await press("#play");
  assert.deepEqual(says(), ["Changed since you pressed Play", false, true], "Play does not start again");
  await press("#stop");
  assert.deepEqual(says(), ["Ready to play", false, false]);
  await press("#play");
  assert.deepEqual(says(), ["Unchanged since you pressed Play", true, true]);
  engine.node.onprocessorerror();
  assert.deepEqual(says(), ["Ready to play", false, false], "the engine stopped by itself");
});

test("if the speakers do not open it says why, and Play can try again", async (t) => {
  const { fetch } = globalThis;
  t.after(() => Object.assign(globalThis, { fetch }));
  globalThis.fetch = async () => ({ ok: false, status: 503 });
  await press("#play");
  assert.equal(isLit("#power"), false);
  assert.match(page.querySelector("#problem").textContent, /^Could not start the sound: .*503$/);
  globalThis.fetch = fetch;
  await press("#play");
  assert.deepEqual([isLit("#power"), page.querySelector("#problem").textContent], [true, ""]);
  await press("#stop");
});

test("the dials for a sound's place and the whole mix reach the engine", async () => {
  const turn = async (dial, valueAsNumber) => {
    Object.assign(dial.querySelector("input"), { valueAsNumber }).dispatchEvent(new Event("input"));
    await new Promise(setImmediate);
  };
  flip(1, true);
  await press("#play");
  engine.told = [];
  await turn(page.querySelector("#master").children[1], 0.75);
  await turn(modules[1].querySelector(".mix").children[0], 1);
  assert.deepEqual(engine.told, [
    { do: "set_space", space: 0.75 },
    { do: "set", layer: 1, setting: "pan", value: 1 },
  ]);
  await press("#stop");
});

test("Signal and Hot light with either ear, and go out soon after it", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const start = performance.now();
  const lampsAt = (time, left, right) => {
    peaks = [left, right];
    drawFrame(start + time);
    return [isLit("#signal"), isLit("#hot")];
  };
  await press("#play");
  assert.deepEqual(lampsAt(0, 0.0005, 0.0005), [false, false]);
  assert.deepEqual(lampsAt(100, 0.0015, 0), [true, false]);
  assert.deepEqual(lampsAt(200, 0.88, 0.88), [true, false]);
  assert.deepEqual(lampsAt(300, 0.9, 0), [true, true], "the left ear alone");
  assert.deepEqual(lampsAt(900, 0, 0.8), [true, true], "long enough to notice");
  assert.deepEqual(lampsAt(1_100, 0, 0.8), [true, false]);
  assert.deepEqual(lampsAt(1_200, 0, 0.9), [true, true], "the right ear alone");
  engine.node.context.state = "suspended";
  assert.deepEqual(lampsAt(2_000, 0, 0.9), [false, false], "a phone call pauses the sound");
  engine.node.context.state = "running";
  assert.deepEqual(lampsAt(2_100, 0, 0.9), [true, true]);
  await press("#stop");
  t.mock.timers.tick(2_000);
  assert.deepEqual(lampsAt(2_200, 0, 0), [true, true]);
  assert.deepEqual(lampsAt(3_000, 0, 0), [false, false], "not left lit once the screens rest");
});

test("the screens stay with a new sound while the one before it closes", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  await press("#play");
  await press("#stop");
  await press("#play");
  t.mock.timers.tick(1_500);
  t.mock.timers.tick(150);
  peaks = [0.5, 0.5];
  drawFrame(performance.now() + 10_000);
  assert.ok(isLit("#signal"));
  await press("#stop");
  t.mock.timers.tick(1_500);
  t.mock.timers.tick(150);
  drawFrame(performance.now() + 20_000);
  assert.equal(isLit("#signal"), false);
});

test("the history starts afresh when its switch moves, even while nothing plays", () => {
  const later = performance.now() + 100_000;
  engine.node.context.state = "suspended";
  drawFrame(later);
  drawFrame(later + 1_000);
  wiped.length = 0;
  drawFrame(later + 2_000);
  assert.deepEqual(wiped, [], "at rest");
  page.querySelector("#minute").checked = true;
  drawFrame(later + 3_000);
  assert.ok(wiped.includes(320), "the whole history");
  engine.node.context.state = "running";
});

test("the page has every part the console looks for", () => {
  const read = (name) => readFileSync(new URL(`../${name}`, import.meta.url), "utf8");
  const html = read("index.html");
  for (const [, id] of read("console.js").matchAll(/"#([a-z-]+)"/g)) {
    assert.ok(html.includes(`id="${id}"`), id);
  }
});

test("Stop fades every sound, then the echo, and only then closes the speakers", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  await press("#play");
  engine.told = [];
  await press("#stop");
  assert.deepEqual(engine.told, [...SOUNDS.keys()].map((layer) => ({ do: "stop", layer })));
  engine.told = [];
  t.mock.timers.tick(1_499);
  assert.deepEqual(engine.told, []);
  t.mock.timers.tick(100);
  assert.deepEqual(engine.told, [{ do: "set_volume", volume: 0 }]);
  t.mock.timers.tick(200);
  assert.equal(engine.told.at(-1), "close");
});
