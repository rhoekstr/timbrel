// A thin wrapper around the WebAssembly engine. It holds no sound logic.
// The worklet, the console and the tests all use it.

export const SAMPLE_RATE = 48_000;
export const BLOCK_FRAMES = 128;
export const MAX_LAYERS = 16;

/** What each refusal code from crates/timbrel-wasm means. 0 is accepted. */
const REFUSALS = [
  null,
  `layer must be from 0 to ${MAX_LAYERS - 1}`,
  "level must be from 0 to 1",
  "no more than 64 commands can wait at once",
  "hertz must be from 20 to 20000",
  "intensity must be from 0 to 1",
  "distance must be from 0 to 1",
  "count must be from 1 to 24",
  "temperature must be from 10 to 35",
  "brightness must be from 0 to 1",
  "swell must be from 0 to 1",
];

/** Settings that `set` can change, in the order the engine lists them. */
const SETTINGS = ["hertz", "intensity", "distance", "count", "temperature", "brightness", "swell"];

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
   * @param {{do: "start_tone" | "start_noise" | "start_rain" | "start_crickets" |
   *   "start_brown_noise" | "set" | "set_level" | "stop", layer: number, at?: number,
   *   level?: number, hertz?: number, intensity?: number, distance?: number, count?: number,
   *   temperature?: number, brightness?: number, swell?: number, setting?: string, value?: number}} command
   */
  send({ do: action, layer, at = 0, ...settings }) {
    // WebAssembly would quietly turn a missing or fractional number into a wrong one.
    if (!Number.isInteger(layer) || layer < 0 || layer >= MAX_LAYERS) {
      throw new RangeError(REFUSALS[1]);
    }
    if (!Number.isSafeInteger(at) || at < 0) {
      throw new RangeError("at must be a whole number, zero or more");
    }
    const refusal = this.#run(action, layer, at, settings);
    if (refusal !== 0) throw new RangeError(REFUSALS[refusal]);
  }

  #run(action, layer, at, { level, setting, value, ...sound }) {
    const { hertz, intensity, distance, count, temperature, brightness, swell } = sound;
    switch (action) {
      case "start_tone":
        return this.#wasm.start_tone(at, layer, hertz, level);
      case "start_noise":
        return this.#wasm.start_noise(at, layer, level);
      case "start_rain":
        return this.#wasm.start_rain(at, layer, intensity, distance, level);
      case "start_crickets":
        return this.#wasm.start_crickets(at, layer, count, temperature, level);
      case "start_brown_noise":
        return this.#wasm.start_brown_noise(at, layer, brightness, swell, level);
      case "set":
        if (!SETTINGS.includes(setting)) {
          throw new RangeError(`there is no setting called ${setting}`);
        }
        return this.#wasm.set(at, layer, SETTINGS.indexOf(setting), value);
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
