// Scene files, from the built engine to the console.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import { COMMANDS, Engine } from "../engine.js";
import { MASTER, SOUNDS, firstState, linkForScene, placeSettings, sceneFor, startCommands, stateFromLink } from "../sounds.js";

const bytes = readFileSync(new URL("../dist/timbrel.wasm", import.meta.url));
const folder = new URL("../../scenes/", import.meta.url);
const encode = (text) => new TextEncoder().encode(text);
const open = (text) => Engine.fromScene(bytes, encode(text));
const listen = (engine) => Buffer.concat(
  Array.from({ length: 1_000 }, () => (engine.render(), [engine.left, engine.right].map((ear) => Buffer.from(ear.slice().buffer)))).flat(),
);

/** Every sound on the console, with every dial moved. */
function everything() {
  const state = firstState();
  const move = (settings, values) => {
    for (const { name, toValue = (dial) => dial } of settings) values[name] = toValue(0.27);
  };
  state.seed = Number.MAX_SAFE_INTEGER;
  move(MASTER, state.master);
  for (const [layer, sound] of state.sounds.entries()) {
    sound.on = true;
    move(SOUNDS[layer].settings, sound.settings);
    move(placeSettings(layer), sound.place);
  }
  return state;
}

test("a scene saved from the console sounds the same and opens the same", () => {
  for (const state of [firstState(), everything()]) {
    const text = sceneFor(state);
    const engine = new Engine(bytes, state.seed);
    for (const command of startCommands(state)) engine.send(command);
    const heard = listen(open(text));
    assert.ok(heard.some((byte) => byte !== 0));
    // Comparing them with `deepEqual` would take minutes to say how they differ.
    assert.ok(heard.equals(listen(engine)));
    const { link, isExact } = linkForScene(text);
    assert.deepEqual([stateFromLink(link), isExact], [state, true]);
  }
});

test("the console opens each example, and says that its layers are its own", () => {
  for (const name of readdirSync(folder)) {
    const text = readFileSync(new URL(name, folder), "utf8");
    open(text);
    const { link, isExact } = linkForScene(text);
    const playing = stateFromLink(link).sounds.filter(({ on }) => on).map(({ name }) => name);
    assert.deepEqual(playing.sort(), JSON.parse(text).sounds.map(({ sound }) => sound).sort(), name);
    assert.equal(isExact, false, name);
  }
});

test("the console says when it cannot show a scene as it is", () => {
  const state = firstState();
  const scene = JSON.parse(sceneFor(state));
  const [rain] = scene.sounds;
  const exact = (changes) => {
    const text = JSON.stringify({ ...scene, ...changes });
    open(text);
    return linkForScene(text).isExact;
  };
  assert.equal(exact({}), true);
  assert.equal(exact({ mix: { volume: 0.123 } }), true, "a link holds more than a dial shows");
  assert.equal(exact({ mix: { key: 1.5 } }), false);
  assert.equal(exact({ sounds: [{ ...rain, layer: 1 }] }), false);
  assert.equal(exact({ sounds: [{ ...rain, loop: 61 }] }), false, "past the end of the dial");
  assert.equal(exact({ sounds: [{ ...rain, loop: 0.9 }] }), true, "under a second is never");
  assert.throws(() => exact({ sounds: [rain, { ...rain, layer: 1 }] }), /the same sound twice/);
});

test("a wrong scene says where, and nothing of it plays", () => {
  const text = sceneFor(firstState());
  assert.throws(() => open(text.replace("0.45", "45")), /^RangeError: line \d+: intensity must be from 0 to 1$/);
  assert.throws(() => open(text.replace("rain", "whale".repeat(9_000))), /no sound called "(whale){6}wh"$/);
  assert.throws(() => Engine.fromScene(bytes, new Uint8Array(2 ** 24)), /at most 65536 bytes/);
});

test("the reader and the browser agree on what JSON is", () => {
  const text = `{"format":"timbrel-scene\\/0.1","seed":1e0,"mix":{},"sounds":[{"sound":"no\\u0069se","level":0.5}]}`;
  open(text);
  // Compiling the engine again for each of these would take minutes.
  const { memory, letters, open_scene } = new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports;
  const refusalOf = (file) => {
    const { read, written } = new TextEncoder().encodeInto(file, new Uint8Array(memory.buffer, letters()));
    assert.equal(read, file.length);
    return new TextDecoder().decode(new Uint8Array(memory.buffer, letters(), open_scene(written)));
  };
  let state = 7;
  const draw = (below) => (state = (state * 48_271) % 2_147_483_647) % below;
  const scraps = [...`{}[]",:\\ue0.-+1\n /`, "null", "true", "é", '"a":', "1e5", "\\u00", "\u00a0", "\t"];
  let [good, bad] = [0, 0];
  for (let round = 0; round < 20_000; round++) {
    const at = draw(text.length + 1);
    const changed = text.slice(0, at) + scraps[draw(scraps.length)] + text.slice(at + draw(3));
    let isJson = true;
    try {
      JSON.parse(changed);
    } catch {
      isJson = false;
    }
    const refusal = refusalOf(changed);
    assert.equal(!refusal.includes(": expected "), isJson, `${refusal} ${changed}`);
    if (isJson) good++;
    else bad++;
  }
  assert.ok(good > 1_000 && bad > 1_000, `${good} ${bad}`);
});

test("docs/FORMAT.md has every sound with its settings, and its example opens", () => {
  const page = readFileSync(new URL("../../docs/FORMAT.md", import.meta.url), "utf8");
  const [, example] = page.match(/```json\n(.*?)```/s);
  open(example);
  const wrong = example.replace("0.45", "4.5");
  assert.throws(() => open(wrong), ({ message }) => page.includes(`\`${message}\``));
  for (const [action, [, ...names]] of Object.entries(COMMANDS)) {
    if (!action.startsWith("start_")) continue;
    const sound = action.slice("start_".length);
    const [, cell] = page.match(new RegExp(`^\\| \`${sound}\` \\| (.*) \\|$`, "m")) ?? [];
    const listed = [...(cell ?? "").matchAll(/`(\w+)`/g)].map(([, name]) => name);
    assert.deepEqual([...listed, "level"], names, sound);
  }
});
