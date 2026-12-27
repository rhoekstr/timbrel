// Runs the worklet outside a browser, with stand-ins for the parts a browser provides.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { Engine } from "../engine.js";

const bytes = readFileSync(new URL("../dist/timbrel.wasm", import.meta.url));
const noise = { do: "start_noise", layer: 0, level: 0.5 };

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
  processor.port.onmessage({ data: { do: "start_tone", layer: 0, hertz: 220, level: 0.5 } });
  play(processor, 128);
  play(processor, 128);
  assert.deepEqual(processor.problems, [
    "layer must be from 0 to 15",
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
