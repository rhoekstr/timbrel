// Runs on the browser's audio thread.
import { BLOCK_FRAMES, Engine } from "./engine.js";

class TimbrelProcessor extends AudioWorkletProcessor {
  #engine;
  #refusedStarts = 0;
  #brokenLayers = 0;

  constructor({ processorOptions: { bytes, seed, scene, sounds = [], commands } }) {
    super();
    this.#engine = scene ? Engine.fromScene(bytes, scene, sounds) : new Engine(bytes, seed);
    if (!scene) for (const sound of sounds) this.#engine.addSound(sound);
    for (const command of commands) this.#send(command);
    this.port.onmessage = ({ data }) => this.#send(data);
  }

  #send(command) {
    try {
      this.#engine.send(command);
    } catch (error) {
      this.port.postMessage(error.message);
    }
  }

  process(_inputs, [[left, right]]) {
    // Browsers ask for 128 frames today, and may ask for a multiple of it one day.
    for (let start = 0; start < left.length; start += BLOCK_FRAMES) {
      this.#engine.render();
      left.set(this.#engine.left, start);
      right.set(this.#engine.right, start);
    }
    this.#reportProblems();
    return true;
  }

  #reportProblems() {
    const { refusedStarts, brokenLayers } = this.#engine;
    if (refusedStarts !== this.#refusedStarts) {
      this.port.postMessage("that layer is busy with another sound, so stop it first");
    }
    if (brokenLayers !== this.#brokenLayers) {
      this.port.postMessage("a sound made something that is not a number, so it was silenced");
    }
    this.#refusedStarts = refusedStarts;
    this.#brokenLayers = brokenLayers;
  }
}

registerProcessor("timbrel", TimbrelProcessor);
