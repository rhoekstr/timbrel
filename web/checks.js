// Two checks for the console: is the sound identical here, and is it fast enough?
import { BLOCK_FRAMES, Engine, SAMPLE_RATE } from "./engine.js";

/** Plays the golden commands. Yields each block as bytes, stored the way Python stores them. */
export function* renderGolden(bytes, golden, blocks) {
  const engine = new Engine(bytes, golden.seed);
  for (const sound of golden.sounds ?? []) engine.addSound(new TextEncoder().encode(JSON.stringify(sound)));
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

/** The test pieces in tests/golden, which the build puts beside the page. */
export const GOLDENS = ["camp", "dawn", "mix", "night", "notes", "plumbing", "porch", "rain", "shore", "tunes"];

/** Whether this browser gives the golden fingerprint, using the shortest one on file. */
export async function matchesGolden(bytes, golden) {
  const [blocks, expected] = Object.entries(golden.blocks_to_sha256)[0];
  const samples = new Blob([...renderGolden(bytes, golden, Number(blocks))]);
  const digest = await crypto.subtle.digest("SHA-256", await samples.arrayBuffer());
  const actual = Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0"));
  return actual.join("") === expected;
}

/** Blocks timed before the page gets a turn. */
const BLOCKS_BETWEEN_PAUSES = 500;

/**
 * Times every block of a minute of 32 sets of strings, the heaviest sound so far, in
 * milliseconds. A block has 2.67. They loop, so half the time each one plays two rounds.
 *
 * Browsers blur their clocks, some to a whole millisecond, so the slowest block
 * is given as the time it stayed under. This runs on the page's own thread, a second
 * or so of sound at a time, so that Stop still works. It cannot show that the audio
 * thread never drops out over a night.
 */
export async function measureSpeed(bytes) {
  const engine = new Engine(bytes, 7);
  for (let layer = 0; layer < engine.layers; layer++) {
    const settings = { tune: 1, tempo: 200, melody: 1, touch: 1, timing: 1 };
    engine.send({ do: "start", layer, sound: "strings", ...settings, level: 0.1 });
    engine.send({ do: "set", layer, setting: "loop", value: 4 });
  }
  const blocks = (60 * SAMPLE_RATE) / BLOCK_FRAMES;
  let [total, slowest] = [0, 0];
  for (let block = 0; block < blocks; ) {
    // Lets the page answer a tap.
    await new Promise((resolve) => setTimeout(resolve));
    const began = performance.now();
    let before = began;
    for (const pause = Math.min(block + BLOCKS_BETWEEN_PAUSES, blocks); block < pause; block++) {
      engine.render();
      const now = performance.now();
      slowest = Math.max(slowest, now - before);
      before = now;
    }
    total += before - began;
  }
  return { average: total / blocks, slowestUnder: slowest + measureClockStep() };
}

function measureClockStep() {
  const start = performance.now();
  let now = start;
  while (now === start) now = performance.now();
  return now - start;
}
