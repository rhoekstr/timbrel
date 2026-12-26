// Runs the built WebAssembly. Build it first with scripts/build-web.sh.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { gzipSync } from "node:zlib";

import { matchesGolden } from "../checks.js";
import { BLOCK_FRAMES, Engine } from "../engine.js";

const bytes = readFileSync(new URL("../dist/timbrel.wasm", import.meta.url));
const golden = JSON.parse(
  readFileSync(new URL("../../tests/golden/plumbing.json", import.meta.url), "utf8"),
);

/** Hashes as it goes, because half an hour of sound is too big to hold at once. */
function fingerprint(blocks) {
  const engine = new Engine(bytes, golden.seed);
  for (const command of golden.commands) engine.send(command);
  const hash = createHash("sha256");
  const blocksAtOnce = 1_000;
  const samples = new Float32Array(blocksAtOnce * BLOCK_FRAMES * 2);
  let next = 0;
  for (let block = 0; block < blocks; block++) {
    engine.render();
    for (let frame = 0; frame < BLOCK_FRAMES; frame++) {
      samples[next++] = engine.left[frame];
      samples[next++] = engine.right[frame];
    }
    if (next === samples.length || block === blocks - 1) {
      hash.update(new Uint8Array(samples.buffer, 0, next * 4));
      next = 0;
    }
  }
  return hash.digest("hex");
}

for (const [blocks, expected] of Object.entries(golden.blocks_to_sha256)) {
  test(`${blocks} blocks match the golden fingerprint`, () => {
    assert.equal(fingerprint(Number(blocks)), expected);
  });
}

test("the check on the test page agrees", async () => {
  assert.equal(await matchesGolden(bytes, golden), true);
  assert.equal(await matchesGolden(bytes, { ...golden, seed: 8 }), false);
});

test("bad commands say why", () => {
  const engine = new Engine(bytes, 7);
  const start = { do: "start_tone", layer: 0, hertz: 220, level: 0.5 };
  assert.throws(() => engine.send({ ...start, layer: 8 }), /layer must be/);
  assert.throws(() => engine.send({ ...start, layer: -1 }), /layer must be/);
  assert.throws(() => engine.send({ ...start, level: 2 }), /level must be/);
  assert.throws(() => engine.send({ ...start, level: undefined }), /level must be/);
  assert.throws(() => engine.send({ ...start, hertz: NaN }), /pitch must be/);
  assert.throws(() => engine.send({ ...start, do: "explode" }), /no command called explode/);
  assert.throws(() => {
    for (let count = 0; count < 100; count++) engine.send(start);
  }, /too many commands/);
});

test("bad seeds are refused", () => {
  for (const seed of [-1, 0.5, NaN, 2 ** 53]) {
    assert.throws(() => new Engine(bytes, seed), /seed must be/);
  }
});

test("the engine stays under 100 KB compressed", () => {
  assert.ok(gzipSync(bytes).length < 100_000);
});
