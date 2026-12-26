// Plays Timbrel in a web page.
import { SAMPLE_RATE } from "./engine.js";

export class Timbrel {
  #context;
  #node;

  /**
   * Opens the speakers. Browsers only allow this from a tap or a key press.
   * @param {{seed?: number, onProblem?: (message: string) => void}} [options]
   */
  static async start({ seed = Date.now(), onProblem = console.error } = {}) {
    const context = new AudioContext({ sampleRate: SAMPLE_RATE, latencyHint: "playback" });
    try {
      // Safari only counts the tap if this comes before anything is awaited.
      const resumed = context.resume();
      const [bytes] = await Promise.all([
        fetchBytes(new URL("timbrel.wasm", import.meta.url)),
        context.audioWorklet.addModule(new URL("worklet.js", import.meta.url)),
        resumed,
      ]);
      const node = new AudioWorkletNode(context, "timbrel", {
        numberOfInputs: 0,
        outputChannelCount: [2],
        processorOptions: { bytes, seed },
      });
      node.port.onmessage = ({ data }) => onProblem(data);
      node.onprocessorerror = () => onProblem("the sound engine stopped unexpectedly");
      node.connect(context.destination);
      return new Timbrel(context, node);
    } catch (error) {
      await context.close();
      throw error;
    }
  }

  /** Use `Timbrel.start()` instead. */
  constructor(context, node) {
    this.#context = context;
    this.#node = node;
  }

  /** Sends a command to the engine. See `Engine.send` for what it can hold. */
  send(command) {
    this.#node.port.postMessage(command);
  }

  /** Closes the speakers for good. */
  async close() {
    this.#node.disconnect();
    await this.#context.close();
  }
}

export async function fetchBytes(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`could not load ${url}: ${response.status}`);
  return response.arrayBuffer();
}
