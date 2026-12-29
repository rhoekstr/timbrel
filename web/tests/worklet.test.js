// Runs the worklet outside a browser, with stand-ins for the parts a browser provides.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { Engine } from "../engine.js";
import { readScore, writeScore } from "../musicxml.js";
import { readSong } from "../notes.js";
import { FIRST_SOUND } from "../own.js";
import { startTimbrel } from "../timbrel.js";

const bytes = readFileSync(new URL("../dist/timbrel.wasm", import.meta.url));
const noise = { do: "start", layer: 0, sound: "noise", level: 0.5 };

let Processor;
globalThis.AudioWorkletProcessor = class {
  problems = [];
  port = { postMessage: (message) => this.problems.push(message) };
};
globalThis.registerProcessor = (_name, processor) => {
  Processor = processor;
};
await import("../worklet.js");

/** Until the test ends, what the page would download comes from web/dist. */
function fetchFromDisk(t) {
  const { fetch } = globalThis;
  t.after(() => Object.assign(globalThis, { fetch }));
  globalThis.fetch = async (url) => ({ ok: true, arrayBuffer: async () => readFileSync(new URL(`../dist/${String(url).split("/").at(-1)}`, import.meta.url)) });
}

function play(processor, frames) {
  const speakers = [new Float32Array(frames), new Float32Array(frames)];
  assert.equal(processor.process([], [speakers]), true);
  return speakers;
}

test("each speaker gets its own channel, whatever size the browser asks for", () => {
  const processor = new Processor({ processorOptions: { bytes, seed: 7, commands: [] } });
  processor.port.onmessage({ data: noise });
  const [left, right] = play(processor, 256);
  assert.notEqual(left[0], 0, "a command without a frame applies at once");

  const engine = new Engine(bytes, 7);
  engine.send(noise);
  for (const start of [0, 128]) {
    engine.render();
    assert.deepEqual(left.slice(start, start + 128), engine.left);
    assert.deepEqual(right.slice(start, start + 128), engine.right);
  }
});

test("problems reach the page, once each", () => {
  const processor = new Processor({ processorOptions: { bytes, seed: 7, commands: [] } });
  processor.port.onmessage({ data: { do: "stop", layer: 99 } });
  processor.port.onmessage({ data: noise });
  processor.port.onmessage({ data: { do: "start", layer: 0, sound: "tone", hertz: 220, level: 0.5 } });
  play(processor, 128);
  play(processor, 128);
  assert.deepEqual(processor.problems, [
    "layer must be from 0 to 63",
    "a sound could not start, because its layer is busy with another. Stop that one first, or some loops if there are very many",
  ]);
});

test("the first commands sound from the first frame", () => {
  const processor = new Processor({ processorOptions: { bytes, seed: 7, commands: [noise] } });
  const engine = new Engine(bytes, 7);
  engine.send(noise);
  engine.render();
  assert.deepEqual(play(processor, 128)[0], engine.left);
});

test("a scene plays on the audio thread, and a wrong one is refused before it gets there", async () => {
  const scene = readFileSync(new URL("../../scenes/night.json", import.meta.url), "utf8");
  let context;
  Object.assign(globalThis, {
    fetch: async () => ({ ok: true, arrayBuffer: async () => bytes }),
    AudioContext: class {
      audioWorklet = { addModule() {} };
      constructor() {
        context = this;
      }
      async resume() {}
      async close() {
        this.isClosed = true;
      }
    },
    AudioWorkletNode: class {
      port = {};
      constructor(_context, _name, options) {
        this.processor = new Processor(options);
      }
      connect() {}
    },
  });
  const { output } = await startTimbrel({ scene });
  const engine = Engine.fromScene(bytes, new TextEncoder().encode(scene));
  engine.render();
  assert.deepEqual(play(output.processor, 128)[0], engine.left);
  assert.ok(engine.left.some((sample) => sample !== 0));

  await assert.rejects(startTimbrel({ scene: scene.replace("rain", "rian") }), /^RangeError: line 6: /);
  assert.ok(context.isClosed);

  const commands = [{ do: "add_sound", file: FIRST_SOUND }, { ...noise, sound: "old_fridge" }];
  const asBytes = new TextEncoder().encode(FIRST_SOUND);
  for (const options of [
    { commands },
    { commands: [{ do: "add_sound", file: asBytes }, commands[1]] },
    { sounds: [FIRST_SOUND], commands: commands.slice(1) },
    { sounds: [asBytes], commands: commands.slice(1) },
  ]) {
    const { output } = await startTimbrel({ seed: 7, ...options });
    assert.deepEqual(output.processor.problems, []);
    assert.ok(play(output.processor, 1_280)[0].some((sample) => sample !== 0), "a sound of your own");
  }
  await assert.rejects(startTimbrel({ sounds: ["{}"] }), /^RangeError: line 1: /);
});

test("a song gives the same samples as in Python, and can be stopped", async (t) => {
  fetchFromDisk(t);
  const file = readFileSync(new URL("../dist/songs/frere_jacques.json", import.meta.url), "utf8");
  await assert.rejects(readSong(file.replace("C4", "H4")), /note 1 of part 1/);
  const song = await readSong(file);
  await assert.rejects(readSong(file, { layer: -1 }), /layer must be/);

  const processor = new Processor({ processorOptions: { bytes, seed: 7, commands: [{ do: "play_song", song }] } });
  // Until its last layer has faded, a second and a half after it is stopped.
  const blocks = Math.ceil((song.commands.at(-1).at + 72_000) / 128);
  const hash = createHash("sha256");
  for (let block = 0; block < blocks; block++) {
    const [left, right] = play(processor, 128);
    hash.update(Float32Array.from({ length: 256 }, (_, index) => (index % 2 ? right : left)[index >> 1]));
  }
  const expected = readFileSync(new URL("../../tests/frere_jacques.sha256", import.meta.url), "utf8").trim();
  assert.equal(hash.digest("hex"), expected);

  processor.port.onmessage({ data: { do: "play_song", song } });
  play(processor, 48_000);
  processor.port.onmessage({ data: { do: "stop_songs" } });
  play(processor, 128 * 600);
  assert.deepEqual(new Set(play(processor, 48_000).flatMap((speaker) => [...speaker].map(Math.abs))), new Set([0]));
  assert.deepEqual(processor.problems, []);

  // One wrong part, and none of them starts, not even with no room for more commands.
  const send = (command) => processor.port.onmessage({ data: command });
  for (let count = 0; count < 64; count++) send({ do: "set_level", layer: 63, level: 0.5, at: 1e9 });
  const wrong = structuredClone(song);
  wrong.parts[2].settings.pan = 5;
  send({ do: "play_song", song: wrong });
  assert.deepEqual(processor.problems, ["part 3: pan must be from -1 to 1"]);
  send({ do: "play_song", song });
  assert.ok(play(processor, 48_000)[0].some((sample) => Math.abs(sample) > 0.01));
  assert.equal(processor.problems.length, 1);
});

test("a song plays the same after it was sheet music", async (t) => {
  fetchFromDisk(t);
  const song = readFileSync(new URL("../dist/songs/ode_to_joy.json", import.meta.url), "utf8");
  const sheet = await writeScore(song);
  const { file } = await readScore(sheet.file);
  const written = { expression: 0 };
  const [before, after] = [await readSong(song, written), await readSong(file, written)];
  assert.deepEqual(after.commands, before.commands);
  await assert.rejects(readScore("<html></html>"), /not a score in MusicXML/);
  await assert.rejects(writeScore(song.replace("C4", "H4")), /H4/);
});
