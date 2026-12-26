// Runs on the browser's audio thread.
import { BLOCK_FRAMES, Engine } from "./engine.js";

class TimbrelProcessor extends AudioWorkletProcessor {
  #engine;

  constructor({ processorOptions: { bytes, seed } }) {
    super();
    this.#engine = new Engine(bytes, seed);
    this.port.onmessage = ({ data }) => {
      try {
        this.#engine.send(data);
      } catch (error) {
        this.port.postMessage(error.message);
      }
    };
  }

  process(_inputs, [[left, right]]) {
    // Browsers ask for 128 frames today, and may ask for a multiple of it one day.
    for (let start = 0; start < left.length; start += BLOCK_FRAMES) {
      this.#engine.render();
      left.set(this.#engine.left, start);
      right.set(this.#engine.right, start);
    }
    return true;
  }
}

registerProcessor("timbrel", TimbrelProcessor);
