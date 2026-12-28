// Runs the built WebAssembly. Build it first with scripts/build-web.sh.
import assert from "node:assert/strict";
import { once } from "node:events";
import { readFileSync, readdirSync } from "node:fs";
import { availableParallelism } from "node:os";
import { test } from "node:test";
import { Worker } from "node:worker_threads";
import { gzipSync } from "node:zlib";

import { GOLDENS, matchesGolden } from "../checks.js";
import { Engine, MAX_FILE_BYTES } from "../engine.js";
import { FIRST_SOUND } from "../own.js";

const bytes = readFileSync(new URL("../dist/timbrel.wasm", import.meta.url));
const folder = new URL("../../tests/golden/", import.meta.url);
const goldens = readdirSync(folder).map((name) => {
  return { name, ...JSON.parse(readFileSync(new URL(name, folder), "utf8")) };
});

test("each golden piece has its fingerprint", { concurrency: availableParallelism() }, async (t) => {
  const pieces = goldens.flatMap((golden) =>
    Object.entries(golden.blocks_to_sha256).map(([blocks, expected]) =>
      t.test(`${blocks} blocks of ${golden.name}`, async () => {
        const workerData = { golden, blocks: Number(blocks) };
        const [actual] = await once(new Worker(new URL("fingerprint.js", import.meta.url), { workerData }), "message");
        assert.equal(actual, expected);
      }),
    ),
  );
  await Promise.all(pieces);
});

test("the check on the console agrees", async () => {
  assert.deepEqual(GOLDENS.map((name) => `${name}.json`), readdirSync(folder).sort());
  for (const golden of goldens) {
    assert.equal(await matchesGolden(bytes, golden), true);
    assert.equal(await matchesGolden(bytes, { ...golden, seed: 8 }), false);
  }
});

test("bad commands say why", () => {
  const engine = new Engine(bytes, 7);
  const start = { do: "start", layer: 0, sound: "tone", hertz: 220, level: 0.5 };
  for (const layer of [undefined, null, NaN, "x", 0.9, -1, 16, 2 ** 32]) {
    assert.throws(() => engine.send({ ...start, layer }), /layer must be/, `layer ${layer}`);
  }
  for (const at of [NaN, "soon", -5, 0.5, Infinity]) {
    assert.throws(() => engine.send({ ...start, at }), /at must be/, `at ${at}`);
  }
  assert.throws(() => engine.send({ ...start, level: 2 }), /level must be/);
  assert.throws(() => engine.send({ ...start, level: undefined }), /level must be/);
  const set = { do: "set", layer: 0, setting: "intensity", value: 0.5 };
  // The next test covers the rest.
  for (const setting of ["pan", "echo", "loop"]) {
    const reason = new RegExp(`^RangeError: ${setting} must be`);
    assert.throws(() => engine.send({ ...set, setting, value: -2 }), reason);
  }
  assert.throws(() => engine.send({ do: "set_volume", volume: 2 }), /volume must be/);
  assert.throws(() => engine.send({ do: "set_space" }), /space must be/);
  assert.throws(() => engine.send({ do: "set_key", key: 12 }), /key must be from 0 to 11/);
  assert.throws(() => engine.send({ do: "set_scale", scale: 4 }), /scale must be from 0 to 3/);
  engine.send(start);
  assert.throws(() => engine.send({ ...set, setting: "color" }), /^RangeError: tone has no color$/);
  assert.throws(() => engine.send({ ...start, do: "explode" }), /no command called explode/);
  assert.throws(() => {
    for (let count = 0; count < 100; count++) engine.send({ ...start, at: 1_000 });
  }, /no more than 64 commands/);
});

test("each setting of each sound reaches the engine under its own name", () => {
  const sounds = new URL("../dist/sounds/", import.meta.url);
  for (const file of readdirSync(sounds)) {
    const { name: sound, settings } = JSON.parse(readFileSync(new URL(file, sounds), "utf8"));
    const engine = new Engine(bytes, 7);
    // One of them does not come with the engine.
    engine.addSound(readFileSync(new URL(file, sounds)));
    const start = { do: "start", layer: 0, sound, level: 0.5 };
    engine.send(start);
    for (const [name, { from, to, usual }] of Object.entries(settings ?? {})) {
      for (const right of [from, usual, to]) engine.send({ do: "set", layer: 0, setting: name, value: right });
      for (const wrong of [from - 1, to + 1, undefined]) {
        const reason = new RegExp(`^RangeError: ${name} must be from ${from} to ${to}$`);
        assert.throws(() => engine.send({ ...start, [name]: wrong }), reason);
        assert.throws(() => engine.send({ do: "set", layer: 0, setting: name, value: wrong }), reason);
      }
    }
  }
});

test("a sound of your own plays by its name, and a wrong file says why", () => {
  const engine = new Engine(bytes, 7);
  const file = new TextEncoder().encode(FIRST_SOUND);
  const start = { do: "start", layer: 0, sound: "old_fridge", level: 0.5 };
  assert.throws(() => engine.send(start), /^RangeError: there is no sound called "old_fridge"$/);
  engine.send({ do: "add_sound", file });
  engine.send({ ...start, hum: 80 });
  for (let block = 0; block < 100; block++) engine.render();
  assert.ok(engine.left.some((sample) => sample !== 0));
  const wrong = new TextEncoder().encode(FIRST_SOUND.replace("between(0.5, 0.8)", "beetween(0.5, 0.8)"));
  assert.throws(() => engine.addSound(wrong), /^RangeError: line \d+: nothing here is called "beetween"$/);
  assert.throws(() => engine.addSound(new Uint8Array(2 * MAX_FILE_BYTES)), /at most 65536 bytes/);
});

test("a sound that takes notes plays them, and says what is wrong with others", () => {
  const engine = new Engine(bytes, 7);
  engine.addSound(readFileSync(new URL("../dist/sounds/small_organ.json", import.meta.url)));
  const note = { do: "play_note", layer: 0, hertz: 440, force: 0.7, seconds: 1 };
  engine.send(note);
  engine.send({ do: "start", layer: 0, sound: "small_organ", level: 0.5 });
  const plays = () => {
    for (let block = 0; block < 100; block++) engine.render();
    return engine.left.some((sample) => sample !== 0);
  };
  assert.equal(plays(), false, "a note before the start does nothing");
  engine.send(note);
  assert.equal(plays(), true);
  for (const [wrong, reason] of [
    [{ hertz: undefined }, /^RangeError: hertz must be from 8 to 20000$/],
    [{ force: 2 }, /^RangeError: force must be from 0 to 1$/],
    [{ seconds: -1 }, /^RangeError: seconds must be from 0 to 600$/],
    [{ layer: 16 }, /^RangeError: layer must be from 0 to 15$/],
  ]) {
    assert.throws(() => engine.send({ ...note, ...wrong }), reason);
  }
  engine.send({ do: "start", layer: 1, sound: "rain", level: 0.5 });
  assert.throws(() => engine.send({ ...note, layer: 1 }), /^RangeError: rain takes no notes$/);
});

test("bad seeds are refused", () => {
  for (const seed of [-1, 0.5, NaN, 2 ** 53]) {
    assert.throws(() => new Engine(bytes, seed), /seed must be/);
  }
});

test("the engine stays under 150 KB compressed", () => {
  assert.ok(gzipSync(bytes).length < 150_000);
});
