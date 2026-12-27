// Runs the built WebAssembly. Build it first with scripts/build-web.sh.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { gzipSync } from "node:zlib";

import { GOLDENS, matchesGolden, renderGolden } from "../checks.js";
import { COMMANDS, Engine, MAX_LAYERS } from "../engine.js";

const bytes = readFileSync(new URL("../dist/timbrel.wasm", import.meta.url));
const folder = new URL("../../tests/golden/", import.meta.url);
const goldens = readdirSync(folder).map((name) => {
  return { name, ...JSON.parse(readFileSync(new URL(name, folder), "utf8")) };
});

for (const golden of goldens) {
  for (const [blocks, expected] of Object.entries(golden.blocks_to_sha256)) {
    test(`${blocks} blocks of ${golden.name} match the golden fingerprint`, () => {
      const hash = createHash("sha256");
      for (const block of renderGolden(bytes, golden, Number(blocks))) hash.update(block);
      assert.equal(hash.digest("hex"), expected);
    });
  }
}

test("the check on the console agrees", async () => {
  assert.deepEqual(GOLDENS.map((name) => `${name}.json`), readdirSync(folder).sort());
  for (const golden of goldens) {
    assert.equal(await matchesGolden(bytes, golden), true);
    assert.equal(await matchesGolden(bytes, { ...golden, seed: 8 }), false);
  }
});

test("bad commands say why", () => {
  const engine = new Engine(bytes, 7);
  const start = { do: "start_tone", layer: 0, hertz: 220, level: 0.5 };
  for (const layer of [undefined, null, NaN, "x", 0.9, -1, MAX_LAYERS, 2 ** 32]) {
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
  assert.throws(() => engine.send({ ...set, setting: "color" }), /no setting called color/);
  assert.throws(() => engine.send({ ...start, do: "explode" }), /no command called explode/);
  assert.throws(() => {
    for (let count = 0; count < 100; count++) engine.send({ ...start, at: 1_000 });
  }, /no more than 64 commands/);
});

test("each setting of each sound reaches the engine under its own name", () => {
  const engine = new Engine(bytes, 7);
  const usual = { layer: 0, level: 0.5, hertz: 220, count: 12, temperature: 20, tempo: 90 };
  const starts = Object.entries(COMMANDS).filter(([action]) => action.startsWith("start_"));
  for (const [action, [, ...names]] of starts) {
    const start = { do: action, ...Object.fromEntries(names.map((name) => [name, usual[name] ?? 0.5])) };
    for (const name of names) {
      // The engine answers with the number of the setting that it refused.
      for (const wrong of [-2, undefined]) {
        const reason = new RegExp(`^RangeError: ${name} must be`);
        assert.throws(() => engine.send({ ...start, layer: 0, [name]: wrong }), reason);
      }
      if (name === "level") continue;
      const set = { do: "set", layer: 0, setting: name, value: -2 };
      assert.throws(() => engine.send(set), new RegExp(`^RangeError: ${name} must be`));
    }
  }
});

test("bad seeds are refused", () => {
  for (const seed of [-1, 0.5, NaN, 2 ** 53]) {
    assert.throws(() => new Engine(bytes, seed), /seed must be/);
  }
});

test("the engine stays under 100 KB compressed", () => {
  assert.ok(gzipSync(bytes).length < 100_000);
});
