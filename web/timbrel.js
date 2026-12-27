// Plays Timbrel in a web page.
import { SAMPLE_RATE } from "./engine.js";

/**
 * Opens the speakers. Browsers only allow this from a tap or a key press.
 *
 * `commands` apply from the very first frame. `send` passes one more to the engine
 * later. See `Engine.send` for what a command can hold. `resume` wakes the sound after
 * a phone call or a locked screen, also from a tap. `close` ends it at once, so send
 * each layer a `stop` and let it fade first. `output` is the audio node, for a meter.
 * `onProblem` hears what went wrong, and `onEnd` is called if the engine stopped for good.
 *
 * @param {{seed?: number, commands?: object[], onProblem?: (message: string) => void,
 *   onEnd?: () => void}} [options]
 */
export async function startTimbrel({
  seed = Date.now(),
  commands = [],
  onProblem = console.error,
  onEnd = () => {},
} = {}) {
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
      processorOptions: { bytes, seed, commands },
    });
    node.port.onmessage = ({ data }) => onProblem(data);
    node.onprocessorerror = () => {
      onProblem("the sound engine stopped unexpectedly");
      onEnd();
    };
    node.connect(context.destination);
    return {
      send: (command) => node.port.postMessage(command),
      resume: () => context.resume(),
      close: () => context.close(),
      output: node,
    };
  } catch (error) {
    await context.close();
    throw error;
  }
}

export async function fetchBytes(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`could not load ${url}: ${response.status}`);
  return response.arrayBuffer();
}
