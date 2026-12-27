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
  "volume must be from 0 to 1",
  "space must be from 0 to 1",
  "hertz must be from 20 to 20000",
  "intensity must be from 0 to 1",
  "distance must be from 0 to 1",
  "count must be from 1 to 24",
  "temperature must be from 10 to 35",
  "brightness must be from 0 to 1",
  "swell must be from 0 to 1",
  "strength must be from 0 to 1",
  "gustiness must be from 0 to 1",
  "size must be from 0 to 1",
  "flow must be from 0 to 1",
  "crackle must be from 0 to 1",
  "pan must be from -1 to 1",
  "echo must be from 0 to 1",
];

/** Settings that `set` can change, in the order the engine lists them. */
const SETTINGS = ["hertz", "intensity", "distance", "count", "temperature", "brightness", "swell",
  "strength", "gustiness", "size", "flow", "crackle", "pan", "echo"];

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
   *   "start_brown_noise" | "start_wind" | "start_surf" | "start_stream" |
   *   "start_fire" | "set" | "set_level" | "stop" | "set_volume" | "set_space",
   *   layer?: number, at?: number, volume?: number, space?: number,
   *   level?: number, hertz?: number, intensity?: number, distance?: number, count?: number,
   *   temperature?: number, brightness?: number, swell?: number, strength?: number,
   *   gustiness?: number, size?: number, flow?: number, crackle?: number, setting?: string, value?: number}} command `setting` is one of `SETTINGS`.
   */
  send({ do: action, layer, at = 0, ...settings }) {
    const isForAll = action === "set_volume" || action === "set_space";
    // WebAssembly would quietly turn a missing or fractional number into a wrong one.
    if (!isForAll && (!Number.isInteger(layer) || layer < 0 || layer >= MAX_LAYERS)) {
      throw new RangeError(REFUSALS[1]);
    }
    if (!Number.isSafeInteger(at) || at < 0) {
      throw new RangeError("at must be a whole number, zero or more");
    }
    const refusal = this.#run(action, layer, at, settings);
    if (refusal !== 0) throw new RangeError(REFUSALS[refusal]);
  }

  #run(action, layer, at, { level, setting, value, volume, space, ...sound }) {
    switch (action) {
      case "start_tone":
        return this.#wasm.start_tone(at, layer, sound.hertz, level);
      case "start_noise":
        return this.#wasm.start_noise(at, layer, level);
      case "start_rain":
        return this.#wasm.start_rain(at, layer, sound.intensity, sound.distance, level);
      case "start_crickets":
        return this.#wasm.start_crickets(at, layer, sound.count, sound.temperature, level);
      case "start_brown_noise":
        return this.#wasm.start_brown_noise(at, layer, sound.brightness, sound.swell, level);
      case "start_wind":
        return this.#wasm.start_wind(at, layer, sound.strength, sound.gustiness, level);
      case "start_surf":
        return this.#wasm.start_surf(at, layer, sound.size, level);
      case "start_stream":
        return this.#wasm.start_stream(at, layer, sound.flow, level);
      case "start_fire":
        return this.#wasm.start_fire(at, layer, sound.size, sound.crackle, level);
      case "set":
        if (!SETTINGS.includes(setting)) {
          throw new RangeError(`there is no setting called ${setting}`);
        }
        return this.#wasm.set(at, layer, SETTINGS.indexOf(setting), value);
      case "set_level":
        return this.#wasm.set_level(at, layer, level);
      case "set_volume":
        return this.#wasm.set_volume(at, volume);
      case "set_space":
        return this.#wasm.set_space(at, space);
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

  /** How many layers were silenced for making something that is not a number: a bug, if any. */
  get brokenLayers() {
    return this.#wasm.broken_layers();
  }

  /** How many starts were ignored because their layer was busy with another sound. */
  get refusedStarts() {
    return this.#wasm.refused_starts();
  }
}
