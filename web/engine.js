// A thin wrapper around the WebAssembly engine. It holds no sound logic.
// The worklet, the console and the tests all use it.

export const SAMPLE_RATE = 48_000;
export const BLOCK_FRAMES = 128;
/** The most bytes that a scene file or a sound file can have. */
export const MAX_FILE_BYTES = 65_536;

/** Every command but `add_sound`, and its numbers. `start` and `set` have more, as `send` says. */
const COMMANDS = {
  start: ["layer"],
  set: ["layer"],
  set_level: ["layer", "level"],
  play_note: ["layer", "hertz", "force", "seconds"],
  stop: ["layer"],
  set_fade: ["seconds"],
  set_volume: ["volume"],
  set_space: ["space"],
  set_key: ["key"],
  set_scale: ["scale"],
};

export class Engine {
  #wasm;
  #letters;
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
    // One byte too many is enough for the engine to see that a file is too big.
    this.#letters = new Uint8Array(buffer, this.#wasm.letters(), MAX_FILE_BYTES + 1);
    this.left = new Float32Array(buffer, this.#wasm.left(), BLOCK_FRAMES);
    this.right = new Float32Array(buffer, this.#wasm.right(), BLOCK_FRAMES);
  }

  /**
   * An engine that plays a scene file from the start. Throws a `RangeError` that names the line
   * if anything in the file is wrong. See docs/FORMAT.md.
   * @param {BufferSource} bytes The contents of timbrel.wasm.
   * @param {Uint8Array} file The contents of the scene file.
   * @param {Uint8Array[]} sounds The contents of the sound files that it needs, if any.
   */
  static fromScene(bytes, file, sounds = []) {
    const engine = new Engine(bytes, 0);
    if (!engine.#wasm.open_scene) throw new Error("this engine was built without scenes");
    for (const sound of sounds) engine.addSound(sound);
    engine.#check(engine.#wasm.open_scene(engine.#put(file)));
    return engine;
  }

  /**
   * Reads a sound file, so that `start` can play the sound by its name. Throws a `RangeError`
   * that names the line if anything in the file is wrong. See docs/SOUNDS.md.
   * @param {Uint8Array} file The contents of the sound file.
   */
  addSound(file) {
    this.#check(this.#wasm.add_sound(this.#put(file)));
  }

  /**
   * Queues a command for the frame `at`. Leave `at` out to mean the next block.
   *
   * `start` takes a `layer`, the name of a `sound`, a `level`, and any settings of that sound by
   * name. `set` takes a `layer`, the name of a `setting` and its `value`. `add_sound` takes the
   * bytes of a `file`, and always means now. `COMMANDS` lists what the others take.
   * @param {{do: string, at?: number}} command
   */
  send({ do: action, at = 0, ...words }) {
    if (action === "add_sound") return this.addSound(words.file);
    if (!Object.hasOwn(COMMANDS, action)) throw new RangeError(`there is no command called ${action}`);
    const { layer } = words;
    const names = COMMANDS[action];
    // WebAssembly would quietly turn a missing or fractional number into a wrong one.
    if (names.includes("layer") && (!Number.isInteger(layer) || layer < 0 || layer >= this.layers)) {
      throw new RangeError(`layer must be from 0 to ${this.layers - 1}`);
    }
    if (!Number.isSafeInteger(at) || at < 0) {
      throw new RangeError("at must be a whole number, zero or more");
    }
    this.#check(this.#pass(action, at, names, words));
  }

  /**
   * Makes sure that an instrument could start on a layer now, and starts nothing. Throws a
   * `RangeError` that says why if not. `settings` can have those that `set` changes on any sound.
   * @param {{layer: number, sound: string, level: number, settings: Object<string, number>}} part
   */
  checkInstrument({ layer, sound, level, settings }) {
    this.#check(this.#wasm.check_instrument(layer, level, this.#putSound(sound, settings)));
  }

  #pass(action, at, names, words) {
    if (action === "start") {
      const { layer, sound, level, ...settings } = words;
      return this.#wasm.start(at, layer, level, this.#putSound(sound, settings));
    }
    if (action === "set") {
      return this.#wasm.set(at, words.layer, words.value, this.#putText(String(words.setting)));
    }
    return this.#wasm[action](at, ...names.map((name) => words[name]));
  }

  /** Puts a file where the engine reads it, and returns its length. */
  #put(file) {
    this.#letters.set(file.subarray(0, this.#letters.length));
    return Math.min(file.length, this.#letters.length);
  }

  /** The same for a sound and its settings, each on a line. */
  #putSound(sound, settings) {
    const lines = Object.entries(settings).map(([name, value]) => `${name} ${value}`);
    return this.#putText([sound, ...lines].join("\n"));
  }

  /** The same for names. The audio thread has no TextEncoder, and the engine only knows ASCII. */
  #putText(text) {
    return this.#put(Uint8Array.from(text, (letter) => (letter < "\x80" ? letter.charCodeAt(0) : 63)));
  }

  /** Throws the answer that the engine left, if it has any letters. It is plain ASCII. */
  #check(length) {
    if (length > 0) throw new RangeError(String.fromCharCode(...this.#letters.subarray(0, length)));
  }

  /** How many layers it has: 64, unless it was built with another number. */
  get layers() {
    return this.#wasm.layers();
  }

  /** How many more commands can wait for a later frame. */
  get room() {
    return this.#wasm.room();
  }

  /** Renders the next block into `left` and `right`. */
  render() {
    this.#wasm.render();
  }

  /**
   * How many layers were silenced for making something that is not a number. Unless a sound file
   * is written badly, that is a bug.
   */
  get brokenLayers() {
    return this.#wasm.broken_layers();
  }

  /** How many starts were ignored because their layer was busy with another sound, or there was no room. */
  get refusedStarts() {
    return this.#wasm.refused_starts();
  }
}
