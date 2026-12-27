// Two checks for the console: is the sound identical here, and is it fast enough?
import { BLOCK_FRAMES, Engine, MAX_LAYERS, SAMPLE_RATE } from "./engine.js";

/** Plays the golden commands. Yields each block as bytes, stored the way Python stores them. */
export function* renderGolden(bytes, golden, blocks) {
  const engine = new Engine(bytes, golden.seed);
  for (const command of golden.commands) engine.send(command);
  for (let block = 0; block < blocks; block++) {
    engine.render();
    const samples = new Float32Array(BLOCK_FRAMES * 2);
    for (let frame = 0; frame < BLOCK_FRAMES; frame++) {
      samples[frame * 2] = engine.left[frame];
      samples[frame * 2 + 1] = engine.right[frame];
    }
    yield new Uint8Array(samples.buffer);
  }
}

/** Whether this browser gives the golden fingerprint, using the shortest one on file. */
export async function matchesGolden(bytes, golden) {
  const [blocks, expected] = Object.entries(golden.blocks_to_sha256)[0];
  const samples = new Blob([...renderGolden(bytes, golden, Number(blocks))]);
  const digest = await crypto.subtle.digest("SHA-256", await samples.arrayBuffer());
  const actual = Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0"));
  return actual.join("") === expected;
}

/**
 * Times every block of a minute of eight downpours, the heaviest sound so far, in milliseconds. A block has 2.67.
 *
 * Browsers blur their clocks, some to a whole millisecond, so the slowest block
 * is given as the time it stayed under. This runs on the page's own thread, all
 * at once, so it cannot show that the audio thread never drops out over a night.
 */
export function measureSpeed(bytes) {
  const engine = new Engine(bytes, 7);
  for (let layer = 0; layer < MAX_LAYERS; layer++) {
    engine.send({ do: "start_rain", layer, intensity: 1, distance: 0, level: 0.1 });
  }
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
  return { average: total / blocks, slowestUnder: slowest + measureClockStep() };
}

function measureClockStep() {
  const start = performance.now();
  let now = start;
  while (now === start) now = performance.now();
  return now - start;
}
