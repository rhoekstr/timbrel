// A thin wrapper around the WebAssembly engine. It holds no sound logic.
// The worklet, the console and the tests all use it.

export const SAMPLE_RATE = 48_000;
export const BLOCK_FRAMES = 128;
export const MAX_LAYERS = 16;
/** The most bytes a scene file can have. */
export const MAX_SCENE_BYTES = 65_536;

/** What `set` can change, in the order the engine lists them, and the range of each. */
const SETTINGS = {
  hertz: "20 to 20000",
  intensity: "0 to 1",
  distance: "0 to 1",
  count: "1 to 24",
  temperature: "10 to 35",
  brightness: "0 to 1",
  swell: "0 to 1",
  strength: "0 to 1",
  gustiness: "0 to 1",
  size: "0 to 1",
  flow: "0 to 1",
  crackle: "0 to 1",
  speed: "0 to 1",
  warmth: "0 to 1",
  movement: "0 to 1",
  pace: "0 to 1",
  tune: "0 to 3",
  tempo: "40 to 200",
  melody: "0 to 1",
  touch: "0 to 1",
  timing: "0 to 1",
  pan: "-1 to 1",
  echo: "0 to 1",
  loop: "0 to 600",
};

/** What each refusal code from crates/timbrel-wasm means. 0 is accepted. */
const REFUSALS = [
  null,
  `layer must be from 0 to ${MAX_LAYERS - 1}`,
  "level must be from 0 to 1",
  "no more than 64 commands can wait at once",
  "volume must be from 0 to 1",
  "space must be from 0 to 1",
  "key must be from 0 to 11",
  "scale must be from 0 to 3",
  ...Object.entries(SETTINGS).map(([setting, range]) => `${setting} must be from ${range}`),
];

/** Every command, and what it takes after its frame, in the order the engine expects. */
export const COMMANDS = {
  start_tone: ["layer", "hertz", "level"],
  start_noise: ["layer", "level"],
  start_rain: ["layer", "intensity", "distance", "level"],
  start_crickets: ["layer", "count", "temperature", "level"],
  start_brown_noise: ["layer", "brightness", "swell", "level"],
  start_wind: ["layer", "strength", "gustiness", "level"],
  start_surf: ["layer", "size", "level"],
  start_stream: ["layer", "flow", "level"],
  start_fire: ["layer", "size", "crackle", "level"],
  start_fan: ["layer", "speed", "level"],
  start_drone: ["layer", "warmth", "movement", "level"],
  start_chimes: ["layer", "pace", "size", "level"],
  start_strings: ["layer", "tune", "tempo", "melody", "touch", "timing", "level"],
  set: ["layer", "setting", "value"],
  set_level: ["layer", "level"],
  stop: ["layer"],
  set_volume: ["volume"],
  set_space: ["space"],
  set_key: ["key"],
  set_scale: ["scale"],
};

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
   * An engine that plays a scene file from the start. Throws a `RangeError` that names the line
   * if anything in the file is wrong. See docs/FORMAT.md.
   * @param {BufferSource} bytes The contents of timbrel.wasm.
   * @param {Uint8Array} file The contents of the scene file.
   */
  static fromScene(bytes, file) {
    const engine = new Engine(bytes, 0);
    const wasm = engine.#wasm;
    // One byte too many is enough for the engine to see that a file is too big.
    const letters = new Uint8Array(wasm.memory.buffer, wasm.letters(), MAX_SCENE_BYTES + 1);
    letters.set(file.subarray(0, letters.length));
    const answer = letters.subarray(0, wasm.open_scene(Math.min(file.length, letters.length)));
    // The audio thread has no TextDecoder. The answer is plain ASCII.
    if (answer.length > 0) throw new RangeError(String.fromCharCode(...answer));
    return engine;
  }

  /**
   * Queues a command for the frame `at`. Leave `at` out to mean the next block.
   * @param {{do: string, at?: number}} command `do` is one of `COMMANDS`, and the words listed
   *   there go beside it. `setting` is one of `SETTINGS`.
   */
  send({ do: action, at = 0, ...words }) {
    if (!Object.hasOwn(COMMANDS, action)) {
      throw new RangeError(`there is no command called ${action}`);
    }
    const names = COMMANDS[action];
    const { layer, setting } = words;
    // WebAssembly would quietly turn a missing or fractional number into a wrong one.
    if (names.includes("layer") && (!Number.isInteger(layer) || layer < 0 || layer >= MAX_LAYERS)) {
      throw new RangeError(REFUSALS[1]);
    }
    if (!Number.isSafeInteger(at) || at < 0) {
      throw new RangeError("at must be a whole number, zero or more");
    }
    if (action === "set") {
      words.setting = Object.keys(SETTINGS).indexOf(setting);
      if (words.setting < 0) throw new RangeError(`there is no setting called ${setting}`);
    }
    const refusal = this.#wasm[action](at, ...names.map((name) => words[name]));
    if (refusal !== 0) throw new RangeError(REFUSALS[refusal]);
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
