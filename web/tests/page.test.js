// The console's own page, on stand-ins for the few parts of a browser that it needs.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { FIRST_SOUND, OWN_LAYER, ownSound } from "../own.js";
import { MASTER, SOUNDS, firstState, placeSettings, sceneFor } from "../sounds.js";

/** An element that makes up its insides, one for each selector, as they are asked for. */
class Part extends EventTarget {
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
  getContext() {
    return pen;
  }
  click() {
    this.dispatchEvent(new Event("click"));
  }
  focus() {
    focused = this;
  }
  scrollIntoView() {}
}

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

/** The boxes on the page: one for each sound, and the last for your own. */
const KINDS = [...SOUNDS, ownSound(FIRST_SOUND)];

/** The part that has the keyboard. */
let focused;
/** The peak in each ear, how to draw the screens' next frame, and the engine's audio node. */
let peaks = [0, 0];
let drawFrame;
let engineNode;
/** What the page does when someone changes its address. */
let changeAddress;
/** What the page told the engine since it was opened, and at last that it closed it. */
let told;

globalThis.OffscreenCanvas = Part;
const page = Object.assign(new Part(), { createElement: () => new Part(), body: new Part() });
Object.assign(globalThis, {
  document: page,
  location: { hash: "", href: "http://localhost/" },
  addEventListener: (_, run) => (changeAddress = run),
  history: { state: { note: "Opened night.json" } },
  matchMedia: () => ({ matches: false }),
  requestAnimationFrame: (draw) => (drawFrame = draw),
  getComputedStyle: () => ({ getPropertyValue: () => "" }),
  devicePixelRatio: 1,
  fetch: async () => ({ ok: true, arrayBuffer() {} }),
  AudioContext: class {
    state = "running";
    audioWorklet = { addModule() {} };
    async resume() {}
    async close() {
      told.push("close");
    }
  },
  AudioWorkletNode: class {
    port = { postMessage: (command) => told.push(command) };
    constructor(context) {
      told = [];
      this.context = context;
      engineNode = this;
    }
    connect() {}
  },
  ChannelSplitterNode: class {
    connect(analyser, ear) {
      analyser.hears = () => peaks[ear];
    }
  },
  AnalyserNode: class {
    constructor(context) {
      this.context = context;
    }
    hears = () => (peaks[0] + peaks[1]) / 2;
    getFloatTimeDomainData = (wave) => wave.fill(-this.hears());
    getFloatFrequencyData = (slices) => slices.fill(-Infinity);
  },
});
await import("../console.js");

/** All but the last, which is for songs. */
const modules = page.querySelector("#modules").children.slice(0, -1);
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

/** Lets time pass on the stand-in clock, and lets the page act on it as it goes. */
async function pass(t, milliseconds) {
  await new Promise(setImmediate);
  for (let left = milliseconds; left > 0; left -= 50) {
    t.mock.timers.tick(Math.min(left, 50));
    await new Promise(setImmediate);
  }
}

/** What the page sends when a switch moves: a quick fade, for these commands alone. */
const quickly = (...commands) => [
  { do: "set_fade", seconds: 0.1 },
  ...commands,
  { do: "set_fade", seconds: 1.5 },
];

test("the page says what it opened, and goes back to the button that did it", () => {
  assert.equal(page.querySelector("#copied").textContent, "Opened night.json");
  assert.equal(focused, page.querySelector("#open-scene"));
});

test("each sound has a box with its name, its own switch and its dials", () => {
  const names = KINDS.map(({ label }) => label);
  assert.deepEqual(modules.map((module) => module.querySelector("h2").textContent), names);
  assert.deepEqual(switches.map((power) => power.attributes["aria-label"]), names);
  const styles = KINDS.map(({ switchStyle }) => switchStyle);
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
      labels(KINDS[layer].settings.filter(({ ends }) => Boolean(ends) === hasEnds)),
    );
    assert.deepEqual(names(".dials"), big);
    assert.deepEqual(names(".mix"), [...labels(placeSettings(KINDS[layer])), ...small]);
  }
  assert.equal(page.querySelector("#master").children.length, MASTER.length);
});

test("no sticker is ever used twice, and each sound has six of its own", () => {
  const sheet = readFileSync(new URL("../stickers.svg", import.meta.url), "utf8");
  const rows = sheet.split(/<g id="(\w+)"/).slice(1);
  const names = rows.filter((_, index) => index % 2 === 0);
  assert.deepEqual(names, ["header", "python", "footer", ...SOUNDS.map(({ name }) => name), "own", "song"]);
  const drawings = rows.map((row) => row.match(/^      <g.*<\/g>$/gm) ?? []);
  KINDS.forEach((_, layer) => assert.equal(drawings[2 * (3 + layer) + 1].length, 6));
  const all = drawings.flat().map((drawing) => drawing.replace(/^ *<g[^>]*>/, ""));
  assert.equal(new Set(all).size, all.length);
});

test("a switch lights its own box and changes the Python", () => {
  const lit = () =>
    modules
      .filter((module) => module.classList.contains("on"))
      .map((module) => module.querySelector("h2").textContent);
  assert.deepEqual(lit(), ["Rain"]);
  assert.match(python(), /\nengine\.start\(0, "rain", .*\n/);
  flip(0, false);
  flip(1, true);
  assert.deepEqual(lit(), ["White noise"]);
  assert.match(python(), /\nengine\.start\(1, "noise", .*\n/);
});

test("an instrument starts with a note, and its keys play more", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const hasKeys = modules.map((module) => !module.querySelector(".keys").hidden);
  assert.deepEqual(hasKeys, KINDS.map(({ takesNotes = false }) => takesNotes));
  assert.doesNotMatch(python(), /play_note/);
  const layer = SOUNDS.findIndex(({ name }) => name === "piano");
  flip(layer, true);
  assert.ok(python().includes(`\nengine.play_note(${layer}, hertz=261.63, force=0.7, seconds=0.5)\n`));
  await press("#play");
  told = [];
  const [octave] = modules[layer].querySelector(".touch").children.map((dial) => dial.querySelector("input"));
  Object.assign(octave, { valueAsNumber: 1 / 3 }).dispatchEvent(new Event("input"));
  const keys = modules[layer].querySelector(".keyboard").children;
  keys[9].dispatchEvent(Object.assign(new Event("pointerdown"), { button: 0 }));
  await new Promise(setImmediate);
  assert.deepEqual(told, [{ do: "play_note", layer, hertz: 220, force: 0.7, seconds: 0.5 }]);
  flip(layer, false);
  await press("#stop");
  await pass(t, 1_650);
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
  engineNode.onprocessorerror();
  assert.deepEqual(says(), ["Ready to play", false, false], "the engine stopped by itself");
  await pass(t, 1_650);
});

test("if the speakers do not open it says why, and Play can try again", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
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
  await pass(t, 1_650);
});

test("the mixer's dials reach the engine", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const turn = async (dial, valueAsNumber) => {
    Object.assign(dial.querySelector("input"), { valueAsNumber }).dispatchEvent(new Event("input"));
    await new Promise(setImmediate);
  };
  flip(1, true);
  await press("#play");
  told = [];
  await turn(page.querySelector("#master").children[1], 0.75);
  await turn(modules[1].querySelector(".mix").children[0], 1);
  assert.deepEqual(told, [
    { do: "set_space", space: 0.75 },
    { do: "set", layer: 1, setting: "pan", value: 1 },
  ]);
  await press("#stop");
  await pass(t, 1_650);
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
  engineNode.context.state = "suspended";
  assert.deepEqual(lampsAt(2_000, 0, 0.9), [false, false], "a phone call pauses the sound");
  engineNode.context.state = "running";
  assert.deepEqual(lampsAt(2_100, 0, 0.9), [true, true]);
  await press("#stop");
  await pass(t, 2_000);
  assert.deepEqual(lampsAt(2_200, 0, 0), [true, true]);
  assert.deepEqual(lampsAt(3_000, 0, 0), [false, false], "not left lit once the screens rest");
});

test("the screens stay with a new sound while the one before it closes", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  await press("#play");
  await press("#stop");
  await press("#play");
  await pass(t, 1_650);
  peaks = [0.5, 0.5];
  drawFrame(performance.now() + 10_000);
  assert.ok(isLit("#signal"));
  await press("#stop");
  await pass(t, 1_650);
  drawFrame(performance.now() + 20_000);
  assert.equal(isLit("#signal"), false);
});

test("the history starts afresh when its switch moves, even while nothing plays", () => {
  const later = performance.now() + 100_000;
  engineNode.context.state = "suspended";
  drawFrame(later);
  drawFrame(later + 1_000);
  wiped.length = 0;
  drawFrame(later + 2_000);
  assert.deepEqual(wiped, [], "at rest");
  page.querySelector("#minute").checked = true;
  drawFrame(later + 3_000);
  assert.ok(wiped.includes(320), "the whole history");
  engineNode.context.state = "running";
});

test("a scene file sets the controls once the sound has faded, and a wrong one changes nothing", async (t) => {
  const { fetch } = globalThis;
  t.after(() => Object.assign(globalThis, { fetch }));
  const wasm = readFileSync(new URL("../dist/timbrel.wasm", import.meta.url));
  globalThis.fetch = async () => ({ ok: true, arrayBuffer: async () => wasm });
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let steps = [];
  history.pushState = (state, _, link) => steps.push(state.note, link);
  location.reload = () => steps.push("reload");
  const input = page.querySelector("#scene-file");
  const open = async (text, name) => {
    Object.assign(input, { files: [new File([text], name)], value: name });
    input.dispatchEvent(new Event("change"));
    for (let turn = 0; turn < 20; turn++) await new Promise(setImmediate);
    assert.equal(input.value, "", "or the same file could not be opened twice");
  };

  await press("#play");
  const scene = sceneFor(firstState());
  await open(scene.replace("0.45", "45"), "loud.json");
  const problem = page.querySelector("#problem");
  assert.match(problem.textContent, /^Could not open loud\.json: line \d+: intensity must be/);
  assert.deepEqual([steps, isLit("#power")], [[], true]);

  await open(scene, "usual.json");
  assert.deepEqual([steps, isLit("#power")], [[], false], "still fading");
  await pass(t, 1_600);
  assert.deepEqual(steps, [], "the echo is still fading");
  await pass(t, 50);
  assert.equal(steps[0], "Opened usual.json");
  assert.match(steps[1], /^#seed=7&.*&rain\.intensity=0\.45&/);
  assert.equal(steps[2], "reload");

  steps = [];
  await open(scene.replace('"layer": 0', '"layer": 5'), "moved.json");
  assert.match(steps[0], /will sound a little different here/);
  await open("{", `\u202ex\n${"y".repeat(90)}`);
  assert.match(problem.textContent, /^Could not open xy{59}…: line 1: /, "a hostile name");

  steps = [];
  await press("#play");
  await open(scene, "first.json");
  await pass(t, 1_000);
  await open(scene, "second.json");
  await pass(t, 600);
  assert.deepEqual(steps, [], "the fade goes on");
  await pass(t, 50);
  assert.deepEqual([steps[0], steps.length], ["Opened second.json", 3], "only the last one chosen");

  steps = [];
  await press("#play");
  await press("#stop");
  await pass(t, 100);
  await open(scene, "after-stop.json");
  await pass(t, 500);
  await press("#play");
  await pass(t, 1_050);
  assert.deepEqual(steps, [], "Play was pressed while it waited, and that has to fade too");
  await pass(t, 1_650);
  assert.deepEqual([steps[0], steps.length], ["Opened after-stop.json", 3]);

  steps = [];
  await press("#play");
  changeAddress();
  await pass(t, 1_600);
  assert.deepEqual(steps, [], "a link pasted over the page lets the sound fade");
  await pass(t, 50);
  assert.deepEqual(steps, ["reload"]);

  // Someone may close the window that asks for a file.
  steps = [];
  input.files = [];
  input.dispatchEvent(new Event("change"));
  await new Promise(setImmediate);
  assert.deepEqual(steps, []);
});

test("Save scene and Open scene reach the files", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let saved;
  URL.createObjectURL = (file) => ((saved = file), "blob:");
  URL.revokeObjectURL = () => {};
  await press("#save-scene");
  const { seed, sounds } = JSON.parse(await saved.text());
  assert.deepEqual([seed, sounds.map(({ sound }) => sound)], [7, ["noise"]]);

  let hasAsked = false;
  page.querySelector("#scene-file").addEventListener("click", () => (hasAsked = true));
  await press("#open-scene");
  assert.ok(hasAsked);
});

test("other sites find a name, an icon, and a picture of the size it says", () => {
  const html = readFileSync(new URL("../dist/index.html", import.meta.url), "utf8");
  const tag = (name) => html.match(new RegExp(`<meta property="og:${name}" content="([^"]+)"`))[1];
  assert.ok(tag("image").startsWith(tag("url")));
  const picture = readFileSync(new URL(`../dist/${tag("image").slice(tag("url").length)}`, import.meta.url));
  // Where a JPEG keeps its height and width: after the mark that starts its frame.
  const frame = picture.indexOf(Buffer.from([0xff, 0xc0]));
  assert.deepEqual([picture.readUInt16BE(frame + 7), picture.readUInt16BE(frame + 5)], [1200, 630]);
  assert.deepEqual([tag("image:width"), tag("image:height")], ["1200", "630"]);
  for (const [, icon] of html.matchAll(/rel="[a-z-]*icon" href="([^"]+)"/g)) {
    readFileSync(new URL(`../dist/${icon}`, import.meta.url));
  }
  const [, facts] = html.match(/<script type="application\/ld\+json">(.*?)<\/script>/s);
  assert.equal(JSON.parse(facts).url, tag("url"));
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
  await press("#stop");
  assert.deepEqual(told, [...[...SOUNDS.keys(), OWN_LAYER].map((layer) => ({ do: "stop", layer })), { do: "stop_songs" }]);
  told = [];
  await pass(t, 1_499);
  assert.deepEqual(told, []);
  await pass(t, 100);
  assert.deepEqual(told, [{ do: "set_volume", volume: 0 }]);
  await pass(t, 200);
  assert.equal(told.at(-1), "close");
});

test("a song plays from its box, and waits until the one before has faded", async (t) => {
  const { fetch } = globalThis;
  t.after(() => Object.assign(globalThis, { fetch }));
  globalThis.fetch = async (url) => {
    const name = String(url).replace(/^.*\/(?=\w+\.wasm)/, "");
    return { ok: true, arrayBuffer: async () => readFileSync(new URL(`../dist/${name}`, import.meta.url)) };
  };
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const [power, text] = [page.querySelector("#song-on"), page.querySelector("#song-text")];
  // Until everything that was fetched has been read, which takes longer on some machines.
  let busy = 0;
  const { instantiate } = WebAssembly;
  t.after(() => Object.assign(WebAssembly, { instantiate }));
  WebAssembly.instantiate = (...given) => {
    busy += 1;
    return instantiate(...given).finally(() => (busy -= 1));
  };
  const settle = async () => {
    for (let turn = 0; turn < 50 || busy > 0; turn++) await new Promise(setImmediate);
    for (let turn = 0; turn < 50; turn++) await new Promise(setImmediate);
  };
  const change = async (part, values) => {
    Object.assign(part, values).dispatchEvent(new Event("change"));
    await settle();
  };
  globalThis.confirm = () => true;
  await change(page.querySelector("#song-start"), { value: "ode_to_joy" });
  assert.match(text.value, /Ode to Joy/);
  const start = page.querySelector("#song-start");
  assert.equal(start.value, "ode_to_joy", "the menu keeps what was picked");
  assert.doesNotMatch(python(), /play_song/);

  const joy = text.value;
  for (const [wrong, expected] of [
    [joy.replace("E4", "H4"), /note 1 of part 1/],
    [joy.replace('"parts": [', `"parts": [${'{ "sound": "piano", "notes": [] },'.repeat(63)}`), /^part 65: layer must be from 0 to 63$/],
    [joy.replace('"violin"', '"rain"'), /^part 1: rain takes no notes$/],
    [joy.replace('"pan": -0.4', '"pan": -4'), /^part 2: pan must be from -1 to 1$/],
  ]) {
    text.value = wrong;
    await change(power, { checked: true });
    assert.match(page.querySelector("#song-problem").textContent, expected);
    assert.equal(power.checked, false);
  }

  text.value = joy;
  await press("#play");
  await settle();
  told = [];
  await change(power, { checked: true });
  assert.match(python(), new RegExp(`\nengine\\.play_song\\(Path\\("song\\.json"\\)\\.read_text\\(encoding="utf-8"\\), layer=${OWN_LAYER + 1}, expression=1\\)\n`));
  assert.deepEqual(told.map((command) => command.do), ["play_song"]);
  assert.deepEqual(told[0].song.parts[1], { layer: OWN_LAYER + 2, sound: "guitar", level: 0.7, settings: { echo: 0.2, pan: -0.4 } });
  assert.ok(isLit("#song-state"));
  const dial = page.querySelector("#song-dial").children[0].querySelector("input");
  Object.assign(dial, { valueAsNumber: 0 }).dispatchEvent(new Event("input"));
  assert.ok(!isLit("#song-state"), "it still plays with expression");
  told = [];
  await change(power, { checked: false });
  await change(power, { checked: true });
  assert.deepEqual(told, quickly({ do: "stop_songs" }));
  await pass(t, 300);
  assert.equal(told.at(-1).do, "play_song");
  assert.match(python(), /expression=0\)/);

  told = [];
  await change(start, { value: "the_saints" });
  assert.deepEqual(told, quickly({ do: "stop_songs" }), "another song makes the first one fade");
  await pass(t, 300);
  assert.equal(told.at(-1).do, "play_song");
  assert.ok(isLit("#song-state") && power.checked);

  told = [];
  const saints = text.value;
  Object.assign(text, { value: "{" }).dispatchEvent(new Event("input"));
  assert.equal(start.value, "", "so that the same song can be picked again");
  globalThis.confirm = () => false;
  await change(start, { value: "the_saints" });
  assert.deepEqual([text.value, start.value], ["{", ""], "what was typed stays");
  await change(power, { checked: true });
  assert.ok(power.checked && told.length === 0, "a wrong song does not stop the one that plays");
  globalThis.confirm = () => true;
  await change(start, { value: "the_saints" });
  assert.deepEqual([text.value, start.value], [saints, "the_saints"]);
  await pass(t, 300);
  await change(power, { checked: false });
  await press("#stop");
  await pass(t, 2_000);

  // Too many for the layers after the boxes, so it takes some of theirs.
  text.value = joy.replace('"parts": [', `"parts": [${'{ "sound": "piano", "notes": [] },'.repeat(28)}`);
  await change(power, { checked: true });
  assert.equal(power.checked, true, page.querySelector("#song-problem").textContent);
  assert.match(python(), /layer=32, /);
  await change(power, { checked: false });
});

test("a sound of your own is used once it is right, and the old one fades first", async (t) => {
  const { fetch } = globalThis;
  t.after(() => Object.assign(globalThis, { fetch }));
  const wasm = readFileSync(new URL("../dist/timbrel.wasm", import.meta.url));
  globalThis.fetch = async (url) => ({
    ok: true,
    arrayBuffer: async () => (String(url).startsWith("sounds/") ? readFileSync(new URL(`../dist/${url}`, import.meta.url)) : wasm),
  });
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const text = page.querySelector("#own-text");
  const problem = page.querySelector("#own-problem");
  const last = KINDS.length - 1;
  const [mine, title] = [modules[last], () => modules[last].querySelector(".dials").children.map((dial) => dial.querySelector(".name").textContent)];
  let selected;
  text.setSelectionRange = (from, to) => (selected = text.value.slice(from, to));
  const type = (value) => Object.assign(text, { value }).dispatchEvent(new Event("input"));
  const use = async () => {
    await press("#own-use");
    for (let turn = 0; turn < 20; turn++) await new Promise(setImmediate);
  };
  assert.deepEqual([text.value, isLit("#own-state"), title()], [FIRST_SOUND, true, ["Hum", "Rattle", "Volume"]]);

  flip(1, false);
  flip(last, true);
  await press("#play");
  assert.ok(mine.classList.contains("on"));
  assert.match(python(), /\nengine\.add_sound\(Path\("old_fridge\.json"\)\.read_bytes\(\)\)\n/);
  told = [];
  type(FIRST_SOUND.replace("noise(air)", "noise(airs)"));
  assert.equal(isLit("#own-state"), false);
  await use();
  assert.match(problem.textContent, /^line 24: airs is not a stream$/);
  assert.match(selected, /noise\(airs\)/);
  assert.equal(focused, text);
  assert.deepEqual([told, isLit("#own-state")], [[], false], "the old one plays on");

  type(FIRST_SOUND.replace('"old_fridge"', '"rain"'));
  await use();
  assert.match(problem.textContent, /^there is a box for rain already/);

  const buzz = FIRST_SOUND.replaceAll(/\bhum\b/g, "buzz");
  type(buzz);
  await use();
  assert.deepEqual([problem.textContent, isLit("#own-state"), title()], ["", true, ["Buzz", "Rattle", "Volume"]]);
  assert.match(python(), /buzz=60, rattle=0\.4, level=0\.5\)/);
  assert.deepEqual(told, [...quickly({ do: "stop", layer: OWN_LAYER }), { do: "add_sound", file: new TextEncoder().encode(buzz) }]);
  told = [];
  // Its switch waits for the fade too.
  flip(last, false);
  flip(last, true);
  // The engine starts to count later than the page, so it needs more than a tenth of a second.
  await pass(t, 200);
  assert.deepEqual(told, quickly({ do: "stop", layer: OWN_LAYER }));
  await pass(t, 100);
  assert.deepEqual(told.find((command) => command.do === "start"), { do: "start", layer: OWN_LAYER, sound: "old_fridge", buzz: 60, rattle: 0.4, level: 0.5 });

  // Someone who has typed something is asked first.
  const answers = [false, true];
  globalThis.confirm = () => answers.shift();
  type(`${buzz} `);
  const pick = page.querySelector("#own-start");
  assert.equal(pick.value, "", "nothing was picked yet");
  for (const [expected, shown] of [[/buzz/, ""], [/"name": "my_surf"/, "surf"]]) {
    pick.value = "surf";
    pick.dispatchEvent(new Event("change"));
    for (let turn = 0; turn < 20; turn++) await new Promise(setImmediate);
    assert.match(text.value, expected);
    assert.equal(pick.value, shown);
  }
  await use();
  assert.deepEqual(title(), ["Size", "Volume"], "a copy of a built-in sound");

  const [keys, keyboard] = [".keys", ".keyboard"].map((part) => mine.querySelector(part));
  assert.ok(keys.hidden, "a surf takes no notes");
  type(`${text.value} `);
  assert.equal(pick.value, "", "it is no longer ours");
  type(readFileSync(new URL("../../docs/sounds/small_organ.json", import.meta.url), "utf8"));
  await use();
  await pass(t, 100);
  told = [];
  keyboard.children[4].dispatchEvent(Object.assign(new Event("click"), { detail: 0 }));
  assert.match(python(), /hertz=329\.63/);
  await pass(t, 1_600);
  const notes = told.filter((command) => command.do === "play_note").map(({ hertz }) => hertz);
  assert.deepEqual(notes, [329.63], "only the one that it starts with");
  told = [];
  assert.equal(keys.hidden, false);
  const [low, high] = [0, 9].map((index) => keyboard.children[index]);
  for (const button of [2, 0]) high.dispatchEvent(Object.assign(new Event("pointerdown"), { button }));
  // This one comes with the end of the same press.
  high.dispatchEvent(Object.assign(new Event("click"), { detail: 1 }));
  low.dispatchEvent(Object.assign(new Event("click"), { detail: 0 }));
  await new Promise(setImmediate);
  const note = { do: "play_note", layer: OWN_LAYER, force: 0.7, seconds: 0.5 };
  assert.deepEqual(told, [{ ...note, hertz: 440 }, { ...note, hertz: 261.63 }]);
  await press("#play");
  assert.equal(page.querySelector("#match").textContent, "Changed since you pressed Play");
  assert.match(python(), new RegExp(`\nengine\\.play_note\\(${OWN_LAYER}, hertz=261\\.63, force=0\\.7, seconds=0\\.5\\)\n`));
  type(buzz.replace("old_fridge", "my_surf"));
  await use();
  assert.ok(keys.hidden);
  assert.doesNotMatch(python(), /play_note/);

  let saved;
  URL.createObjectURL = (file) => ((saved = file), "blob:");
  await press("#own-save");
  assert.equal(JSON.parse(await saved.text()).name, "my_surf");
  await press("#stop");
  await pass(t, 1_650);
});
