// The mixer's own page, on stand-ins for the few parts of a browser that it needs.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { appendFileSync, copyFileSync, cpSync, existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";
import { SOUNDS } from "../sounds.js";
import { FakeNode, Part, engine, page } from "./part.js";

/** Every change to the timer's volume since it was last set, and every alarm. */
let volumeChanges;
const alarms = [];
/** What the page does every few seconds. */
let refresh;
const kept = new Map([["timbrel-mixer", '{"mix":"#v=1&fire.level=0.5&noise.level=0.3","minutes":15}']]);

const param = {
  value: 1,
  cancelScheduledValues: () => (volumeChanges = []),
  setValueAtTime: (value, time) => volumeChanges.push(["set", value, time]),
  linearRampToValueAtTime: (value, time) => volumeChanges.push(["line", value, time]),
  exponentialRampToValueAtTime: (value, time) => volumeChanges.push(["curve", value, time]),
};
Object.assign(globalThis, {
  location: { hash: "", pathname: "/mixer/" },
  history: { replaceState: () => (location.hash = "") },
  setInterval: (run) => (refresh = run),
  localStorage: {
    getItem: (key) => kept.get(key) ?? null,
    setItem: (key, value) => kept.set(key, value),
    removeItem: (key) => kept.delete(key),
  },
  GainNode: class extends FakeNode {
    gain = param;
  },
  ConstantSourceNode: class extends FakeNode {
    constructor(context) {
      super(context);
      alarms.push(this);
    }
    start() {}
    stop(time) {
      this.stopsAt = time;
    }
  },
});
await import("../mixer/mixer.js");

const tiles = page.querySelector("#tiles").children;
const names = tiles.map((tile) => tile.querySelector("span").textContent);
const isOn = (name) => tiles[names.indexOf(name)].querySelector("button").attributes["aria-pressed"] === "true";
const says = (selector) => page.querySelector(selector).textContent;
const playWord = () => page.querySelector("#play").querySelector("b").textContent;
const savedNow = () => JSON.parse(kept.get("timbrel-mixer"));

async function click(part) {
  part.dispatchEvent(new Event("click"));
  await new Promise(setImmediate);
}
const tap = (name) => click(tiles[names.indexOf(name)].querySelector("button"));
const pressPlay = () => click(page.querySelector("#play"));
const choose = (choice) =>
  page.querySelector("#timer").children[choice].querySelector("input").dispatchEvent(new Event("click"));
async function slide(input, valueAsNumber) {
  Object.assign(input, { valueAsNumber }).dispatchEvent(new Event("input"));
  await new Promise(setImmediate);
}

test("it opens with the last mix, in silence, and leaves out what has no tile", () => {
  assert.equal(tiles.length, 10);
  assert.deepEqual(names.filter(isOn), ["Fire"]);
  assert.equal(tiles[names.indexOf("Fire")].querySelector("input").value, 0.5);
  assert.deepEqual([engine.told, playWord()], [[], "Play"]);
  const choices = page.querySelector("#timer").children.map((label) => label.querySelector("input"));
  assert.deepEqual(choices.map(({ checked }) => checked), [false, true, false, false, false]);
  assert.equal(page.querySelector("#desk").href, "../#v=1&seed=7&fire.size=0.5&fire.crackle=0.5&fire.level=0.5");
});

test("Play starts the mix, a tap adds to it, and Pause keeps it for later", async () => {
  await pressPlay();
  assert.deepEqual(engine.told.map(({ do: action, level }) => [action, level]), [["start_fire", 0.5]]);
  assert.equal(playWord(), "Pause");
  await tap("Rain");
  assert.equal(engine.told[1].do, "start_rain");
  await pressPlay();
  assert.equal(playWord(), "Play");
  assert.deepEqual(names.filter(isOn), ["Rain", "Fire"]);
  assert.match(savedNow().mix, /rain.*fire/);
  await pressPlay();
  assert.deepEqual(engine.told.map(({ do: action }) => action), ["start_rain", "start_fire"]);
  assert.ok(engine.seed > 1e12, "seeds come from the clock, so no two nights are the same");
});

test("each volume goes to its own sound, and turning one off leaves the rest", async () => {
  engine.told = [];
  await slide(tiles[names.indexOf("Fire")].querySelector("input"), 0.25);
  await slide(page.querySelector("#volume"), 0.6);
  assert.match(savedNow().mix, /&volume=0.6&.*fire.level=0.25/);
  await tap("Fire");
  const layer = SOUNDS.findIndex(({ label }) => label === "Fire");
  assert.deepEqual(engine.told, [
    { do: "set_level", layer, level: 0.25 },
    { do: "set_volume", volume: 0.6 },
    { do: "stop", layer },
  ]);
  assert.equal(playWord(), "Pause");
  await tap("Fire");
});

test("the sleep timer fades over its last minute on the audio clock, and then stops", async () => {
  assert.equal(engine.node.goesTo.length, 1);
  assert.ok(engine.node.goesTo[0] instanceof GainNode, "nothing gets past the timer's volume");
  engine.node.context.currentTime = 100;
  choose(2);
  const end = 100 + 30 * 60;
  assert.deepEqual(volumeChanges, [
    ["set", 1, 100],
    ["line", 1, 102],
    ["set", 1, end - 60],
    ["curve", 1e-4, end],
    ["set", 0, end],
  ]);
  assert.equal(says("#left"), "Silent in 30 minutes");
  assert.equal(savedNow().minutes, 30);
  const [before, now] = alarms.slice(-2);
  before.onended();
  assert.equal(playWord(), "Pause", "the timer that was replaced no longer counts");
  assert.equal(now.stopsAt, end);
  engine.node.context.currentTime = end - 59;
  refresh();
  assert.equal(says("#left"), "Fading out");
  now.onended();
  assert.deepEqual([playWord(), says("#left")], ["Play", ""]);
});

test("Off ends the timer, and a timer from before a pause no longer counts", async () => {
  await pressPlay();
  const before = alarms.at(-1);
  choose(0);
  assert.deepEqual([says("#left"), volumeChanges.length], ["", 2]);
  choose(1);
  const last = alarms.at(-1);
  await pressPlay();
  await pressPlay();
  before.onended();
  last.onended();
  assert.equal(playWord(), "Pause");
  await pressPlay();
});

test("Pause before the speakers are open leaves nothing running", async () => {
  page.querySelector("#play").dispatchEvent(new Event("click"));
  assert.equal(playWord(), "Pause");
  await pressPlay();
  assert.deepEqual([playWord(), says("#left")], ["Play", ""]);
});

test("a tap on a sound starts it from silence, and turning the last one off stops", async () => {
  await tap("Rain");
  assert.equal(playWord(), "Play", "turning a sound off never starts the rest");
  await tap("Surf");
  assert.equal(playWord(), "Pause");
  await tap("Surf");
  await tap("Fire");
  assert.deepEqual([playWord(), page.querySelector("#play").disabled], ["Play", true]);
});

test("after a phone call it offers to resume", async () => {
  await tap("Wind");
  const now = (engine.node.context.currentTime = 50);
  engine.node.context.turn("interrupted");
  assert.equal(playWord(), "Resume");
  assert.deepEqual(volumeChanges, [["set", 0, now], ["line", 1, now + 2]], "it will come back gently");
  await pressPlay();
  assert.equal(playWord(), "Pause");
  engine.node.context.turn("interrupted");
  page.hidden = false;
  page.dispatchEvent(new Event("visibilitychange"));
  await new Promise(setImmediate);
  assert.equal(engine.node.context.state, "running", "coming back to the page is enough where the browser allows it");
  await pressPlay();
});

test("a page seen again after a phone call stays quiet if the timer has run out by then", async (t) => {
  t.mock.timers.enable({ apis: ["Date"], now: Date.now() });
  choose(1);
  await pressPlay();
  t.mock.timers.tick(15 * 60_000 + 1);
  engine.node.context.turn("interrupted");
  page.dispatchEvent(new Event("visibilitychange"));
  await new Promise(setImmediate);
  assert.deepEqual([engine.node.context.state, playWord()], ["interrupted", "Play"]);
});

test("a link opens its own mix, and what was kept stays until the link is used", async () => {
  for (const broken of [kept.get("timbrel-mixer"), "{", "null"]) {
    kept.set("timbrel-mixer", broken);
    location.hash = "#v=1&surf.level=0.4";
    const other = Object.assign(new Part(), { createElement: () => new Part(), body: new Part() });
    globalThis.document = other;
    await import(`../mixer/mixer.js?${encodeURIComponent(broken)}`);
    const on = other.querySelector("#tiles").children.filter((tile) => tile.classList.contains("on"));
    assert.deepEqual(on.map((tile) => tile.querySelector("span").textContent), ["Surf"]);
    assert.equal(kept.get("timbrel-mixer"), broken);
    await click(other.querySelector("#play"));
    assert.match(savedNow().mix, /surf.level=0.4$/);
    assert.equal(location.hash, "", "so that a reload opens what was kept last");
    await click(other.querySelector("#play"));
  }
  globalThis.document = page;
});

test("Forget leaves nothing behind", async () => {
  await click(page.querySelector("#forget"));
  assert.deepEqual([kept.size, says("#forget")], [0, "Forgotten"]);
});

test("the page has every part, picture and color the mixer looks for", () => {
  const read = (name) => readFileSync(new URL(`../mixer/${name}`, import.meta.url), "utf8");
  const [html, icons, css] = ["index.html", "icons.svg", "mixer.css"].map(read);
  for (const [, id] of read("mixer.js").matchAll(/"#([a-z-]+)"/g)) assert.ok(html.includes(`id="${id}"`), id);
  for (const label of names) {
    const { name } = SOUNDS.find((sound) => sound.label === label);
    assert.ok(icons.includes(`<symbol id="${name}"`), name);
    assert.ok(css.includes(`\n  --${name.replace("_", "-")}: #`), name);
  }
});

/** Runs the built service worker on stand-ins, and hands it events. */
function startWorker(names) {
  const source = readFileSync(new URL("../dist/mixer/offline.js", import.meta.url), "utf8");
  const listeners = {};
  const stores = new Map(names.map((name) => [name, []]));
  const open = async (name) => {
    if (!stores.has(name)) stores.set(name, []);
    const files = stores.get(name);
    return {
      addAll: async (requests) => files.push(...requests.map(({ url }) => url)),
      match: async (url) => (files.includes(url) ? `kept ${url}` : undefined),
    };
  };
  runInNewContext(source, {
    self: { addEventListener: (type, listen) => (listeners[type] = listen), clients: { claim() {} } },
    caches: { open, keys: async () => [...stores.keys()], delete: async (name) => stores.delete(name) },
    Request: class {
      constructor(url) {
        this.url = url;
      }
    },
    fetch: async ({ url }) => `fetched ${url}`,
  });
  const send = async (type, request) => {
    let result;
    const wait = (promise) => (result = promise);
    listeners[type]({ request, waitUntil: wait, respondWith: wait });
    return result;
  };
  return { stores, send };
}

test("offline, a new version drops the old one's files and serves its own", async () => {
  const { stores, send } = startWorker(["timbrel-mixer-old", "somebody-else"]);
  await send("install");
  assert.ok(stores.has("timbrel-mixer-old"), "open pages still use the old one");
  await send("activate");
  assert.equal(stores.size, 2);
  assert.ok(stores.has("somebody-else") && !stores.has("timbrel-mixer-old"));
  stores.get([...stores.keys()].find((name) => name !== "somebody-else")).push("https://a.test/mixer/");
  assert.equal(await send("fetch", { url: "mixer.js" }), "kept mixer.js");
  assert.equal(await send("fetch", { url: "new.js" }), "fetched new.js");
  assert.equal(await send("fetch", { url: "https://a.test/mixer/index.html" }), "kept https://a.test/mixer/");
});

test("the page still opens online when the browser has lost what it kept", async () => {
  const { stores, send } = startWorker([]);
  stores.has = () => {
    throw new Error("disk");
  };
  assert.equal(await send("fetch", { url: "mixer.js" }), "fetched mixer.js");
});

test("a change to any file makes a new version, or nobody would ever get it", (t) => {
  const site = mkdtempSync(join(tmpdir(), "timbrel-"));
  t.after(() => rmSync(site, { recursive: true }));
  cpSync(new URL("../dist/", import.meta.url), site, { recursive: true });
  const version = () => {
    copyFileSync(new URL("../mixer/offline.js", import.meta.url), join(site, "mixer/offline.js"));
    const script = fileURLToPath(new URL("../../scripts/list-offline.mjs", import.meta.url));
    execFileSync(process.execPath, [script, join(site, "mixer")]);
    return readFileSync(join(site, "mixer/offline.js"), "utf8").match(/VERSION = "(.*)"/)[1];
  };
  const first = version();
  assert.equal(version(), first);
  appendFileSync(join(site, "player.js"), " ");
  assert.notEqual(version(), first);
});

test("every file the page needs is kept for offline use", () => {
  const folder = new URL("../dist/mixer/", import.meta.url);
  const worker = readFileSync(new URL("offline.js", folder), "utf8");
  const files = JSON.parse(worker.match(/FILES = (.*);/)[1]).map(([file]) => file);
  assert.match(worker, /VERSION = "[0-9a-f]{16}"/);
  const wanted = new Set(["index.html"]);
  for (const file of wanted) {
    const url = new URL(file, folder);
    assert.ok(existsSync(url), `${file} exists`);
    assert.ok(files.includes(file === "index.html" ? "./" : file), `${file} is kept`);
    if (!/\.(html|js|css|json)$/.test(file)) continue;
    const words = readFileSync(url, "utf8").matchAll(/(?:from |href=|src=|src": |url\(|URL\()"([^":#$]+\.\w+)/g);
    for (const [, found] of words) {
      // Names are relative to the file they are in.
      const path = new URL(found, url).pathname;
      wanted.add(path.startsWith(folder.pathname) ? path.slice(folder.pathname.length) : `../${path.split("/").at(-1)}`);
    }
  }
  assert.ok(wanted.has("../timbrel.wasm") && wanted.has("../worklet.js") && wanted.has("scratches.svg"));
});
