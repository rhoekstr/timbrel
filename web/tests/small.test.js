// The engine that scripts/build-small.sh makes: four layers, the sounds of weather and
// water with room for six at a time, no echo and no scenes.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { gzipSync } from "node:zlib";
import { Engine } from "../engine.js";

const [small, full] = ["../../target/timbrel-small.wasm", "../dist/timbrel.wasm"].map((path) =>
  readFileSync(new URL(path, import.meta.url)),
);
const WEATHER = [
  ...["rain", "thunder", "wind", "surf", "stream", "fire"],
  ...["waterfall", "tin_roof", "geyser", "mud_pots", "drips", "leaves"],
];

test("it plays the very same samples as the full engine", () => {
  const engines = [new Engine(small, 7), new Engine(full, 7)];
  const send = (command) => engines.forEach((engine) => engine.send(command));
  let loudest = 0;
  // Every sound gets a turn on each of the four layers, with the others around it.
  for (let turn = 0; turn < WEATHER.length; turn++) {
    const at = turn * 192_000;
    for (let layer = 0; layer < 4; layer++) {
      send({ at, do: "start", layer, sound: WEATHER[(turn + layer) % WEATHER.length], level: 0.4 });
      send({ at: at + 9, do: "set", layer, setting: "pan", value: layer / 2 - 0.75 });
      send({ at: at + 1_000, do: "set_level", layer, level: 0.6 });
      send({ at: at + 100_000, do: "stop", layer });
    }
    for (let block = 0; block < 1_500; block++) {
      engines.forEach((engine) => engine.render());
      const [ours, theirs] = engines.map(({ left, right }) => [left, right]);
      assert.deepEqual(ours, theirs, `turn ${turn}, block ${block}`);
      loudest = Math.max(loudest, ...ours[0]);
    }
  }
  assert.ok(loudest > 0.1);
  assert.deepEqual(engines.map(({ refusedStarts, brokenLayers }) => [refusedStarts, brokenLayers]), [[0, 0], [0, 0]]);
});

test("what it was built without is missing, and says so", () => {
  const engine = new Engine(small, 7);
  assert.equal(engine.layers, 4);
  assert.throws(() => engine.send({ do: "stop", layer: 4 }), /^RangeError: layer must be from 0 to 3$/);
  assert.throws(
    () => engine.send({ do: "start", layer: 0, sound: "drone", level: 1 }),
    /^RangeError: there is no sound called "drone"$/,
  );
  assert.throws(() => Engine.fromScene(small, new Uint8Array()), /^Error: this engine was built without scenes$/);
});

test("without an echo, asking for one is fine and nothing echoes", () => {
  const [plain, asking] = [new Engine(small, 7), new Engine(small, 7)];
  for (const engine of [plain, asking]) engine.send({ do: "start", layer: 0, sound: "rain", level: 1 });
  asking.send({ do: "set", layer: 0, setting: "echo", value: 1 });
  asking.send({ do: "set_space", space: 1 });
  for (let block = 0; block < 1_000; block++) {
    [plain, asking].forEach((engine) => engine.render());
    // Sending something to the echo rounds a little differently, even if nobody is there.
    assert.ok(asking.left.every((sample, i) => Math.abs(sample - plain.left[i]) < 1e-6), `block ${block}`);
  }
});

test("its smaller stack is enough to learn any sound", () => {
  const engine = new Engine(small, 7);
  for (const sound of ["strings", "drone"]) {
    engine.addSound(readFileSync(new URL(`../dist/sounds/${sound}.json`, import.meta.url)));
    engine.send({ do: "start", layer: 0, sound, level: 1 });
    for (let block = 0; block < 1_200; block++) engine.render();
    assert.ok(engine.left.some((sample) => sample !== 0));
    engine.send({ do: "stop", layer: 0 });
    for (let block = 0; block < 600; block++) engine.render();
  }
  // As many formulas inside each other as a file can have.
  const [open, close] = ["max(1, if(1, ".repeat(5), ", 2))".repeat(5)];
  const deep = (formula) =>
    new TextEncoder().encode(
      JSON.stringify({ format: "timbrel-sound/0.1", name: "deep", start: ["x = 1"], update: [`x = ${formula}`], play: ["out = 0 * tone(100)"] }),
    );
  engine.addSound(deep(`${open}x${close}`));
  assert.throws(() => engine.addSound(deep(`${"(".repeat(9_000)}x`)), /^RangeError: line 1: expected fewer brackets/);
  assert.throws(() => engine.addSound(new TextEncoder().encode("[".repeat(60_000))), /^RangeError: line 1: /);
});

test("it stays small", () => {
  const { memory } = new WebAssembly.Instance(new WebAssembly.Module(small)).exports;
  const [download, needed] = [gzipSync(small, { level: 9 }).length, memory.buffer.byteLength];
  assert.ok(download < 100_000, `${download} bytes compressed`);
  assert.ok(needed <= 320 * 1024, `${needed} bytes of memory`);
});
