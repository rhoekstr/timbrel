// A thin wrapper around the WebAssembly engine. It holds no sound logic.
// The worklet, the test page and the tests all use it.

export const SAMPLE_RATE = 48_000;
export const BLOCK_FRAMES = 128;
export const MAX_LAYERS = 8;

/** What each refusal code from crates/timbrel-wasm means. 0 is accepted. */
const REFUSALS = [
  null,
  `layer must be from 0 to ${MAX_LAYERS - 1}`,
  "level must be from 0 to 1",
  "pitch must be from 20 to 20,000 Hz",
  "no more than 64 commands can wait at once",
];

export class Engine {
  #wasm;
  /** The last rendered block. The next render overwrites both. */
  left;
  right;

  /**
   * @param {BufferSource} bytes The contents of timbrel.wasm.
   * @param {number} seed A whole number. The same seed gives the same sound.
   */
  constructor(bytes, seed) {
    if (!Number.isSafeInteger(seed) || seed < 0) {
      throw new RangeError("seed must be a whole number, zero or more");
    }
    this.#wasm = new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports;
    this.#wasm.reset(seed);
    const { buffer } = this.#wasm.memory;
    this.left = new Float32Array(buffer, this.#wasm.left(), BLOCK_FRAMES);
    this.right = new Float32Array(buffer, this.#wasm.right(), BLOCK_FRAMES);
  }

  /**
   * Queues a command for the frame `at`. Leave `at` out to mean the next block.
   * @param {{do: "start_tone" | "start_noise" | "set_level" | "stop",
   *   layer: number, at?: number, hertz?: number, level?: number}} command
   */
  send({ do: action, layer, at = 0, hertz, level }) {
    // WebAssembly would quietly turn a missing or fractional number into a wrong one.
    if (!Number.isInteger(layer) || layer < 0 || layer >= MAX_LAYERS) {
      throw new RangeError(REFUSALS[1]);
    }
    if (!Number.isSafeInteger(at) || at < 0) {
      throw new RangeError("at must be a whole number, zero or more");
    }
    const refusal = this.#run(action, layer, at, hertz, level);
    if (refusal !== 0) throw new RangeError(REFUSALS[refusal]);
  }

  #run(action, layer, at, hertz, level) {
    switch (action) {
      case "start_tone":
        return this.#wasm.start_tone(at, layer, hertz, level);
      case "start_noise":
        return this.#wasm.start_noise(at, layer, level);
      case "set_level":
        return this.#wasm.set_level(at, layer, level);
      case "stop":
        return this.#wasm.stop(at, layer);
      default:
        throw new RangeError(`there is no command called ${action}`);
    }
  }

  /** Renders the next block into `left` and `right`. */
  render() {
    this.#wasm.render();
  }

  /** How many starts were ignored because their layer was busy with another sound. */
  get refusedStarts() {
    return this.#wasm.refused_starts();
  }
}
