// Two checks for the test page: is the sound identical here, and is it fast enough?
import { BLOCK_FRAMES, Engine, SAMPLE_RATE } from "./engine.js";

const LAYERS = 8;

/** Plays the golden commands and returns the samples as Python and Rust would store them. */
export function renderGolden(bytes, golden, blocks) {
  const engine = new Engine(bytes, golden.seed);
  for (const command of golden.commands) engine.send(command);
  const samples = new Float32Array(blocks * BLOCK_FRAMES * 2);
  for (let block = 0, next = 0; block < blocks; block++) {
    engine.render();
    for (let frame = 0; frame < BLOCK_FRAMES; frame++) {
      samples[next++] = engine.left[frame];
      samples[next++] = engine.right[frame];
    }
  }
  return samples;
}

/** Whether this browser gives the golden fingerprint, using the shortest one on file. */
export async function matchesGolden(bytes, golden) {
  const [blocks, expected] = Object.entries(golden.blocks_to_sha256)[0];
  const digest = await crypto.subtle.digest("SHA-256", renderGolden(bytes, golden, Number(blocks)));
  const actual = Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0"));
  return actual.join("") === expected;
}

/**
 * Times every block of a minute of eight layers. A block has 2.67 ms to finish.
 * Browsers blur their clocks, so `clockStep` says how far to trust `slowest`.
 */
export function measureSpeed(bytes) {
  const engine = new Engine(bytes, 7);
  for (let layer = 0; layer < LAYERS; layer++) engine.send({ do: "start_noise", layer, level: 0.1 });
  const blocks = (60 * SAMPLE_RATE) / BLOCK_FRAMES;
  let slowest = 0;
  const began = performance.now();
  for (let block = 0, before = began; block < blocks; block++) {
    engine.render();
    const now = performance.now();
    slowest = Math.max(slowest, now - before);
    before = now;
  }
  const total = performance.now() - began;
  return { average: total / blocks, slowest, clockStep: measureClockStep() };
}

function measureClockStep() {
  const start = performance.now();
  let now = start;
  while (now === start) now = performance.now();
  return now - start;
}
