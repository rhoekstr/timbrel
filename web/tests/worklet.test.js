// Runs the worklet outside a browser, with stand-ins for the parts a browser provides.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { Engine } from "../engine.js";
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
    "layer must be from 0 to 31",
    "that layer is busy with another sound, so stop it first",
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
