// Plays Timbrel in a web page.
import { Engine, SAMPLE_RATE } from "./engine.js";

/**
 * Opens the speakers. Browsers only allow this from a tap or a key press.
 *
 * `scene` is a scene file, which docs/FORMAT.md describes. It brings its own seed, so `seed` is
 * ignored. If the file is wrong, this throws a `RangeError` that says why.
 *
 * `sounds` are sound files, which docs/SOUNDS.md describes, for sounds that do not come with
 * Timbrel. A wrong one throws too. Each file can be its text or its bytes.
 *
 * `commands` apply from the very first frame. `send` passes one more to the engine
 * later. See `Engine.send` for what a command can hold. Two more are for songs: `play_song`, with
 * the `commands` that `readSong` in notes.js gives, and `stop_songs`. The file of an `add_sound` can be its
 * text too. `resume` wakes the sound after a phone call or a locked screen, also from a tap.
 * `close` ends it at once, so send each layer a `stop` and let it fade first. `output` is the
 * audio node, for a meter.
 * `onProblem` hears what went wrong, and `onEnd` is called if the engine stopped for good.
 *
 * @param {{seed?: number, scene?: string | Uint8Array, sounds?: (string | Uint8Array)[],
 *   commands?: object[], onProblem?: (message: string) => void, onEnd?: () => void}} [options]
 */
export async function startTimbrel({
  seed = Date.now(),
  scene,
  sounds = [],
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
    const sceneFile = scene === undefined ? undefined : toBytes(scene);
    const soundFiles = sounds.map(toBytes);
    // Here an error reaches the caller. On the audio thread it would only end the sound.
    if (sceneFile) {
      Engine.fromScene(bytes, sceneFile, soundFiles);
    } else if (soundFiles.length > 0) {
      const engine = new Engine(bytes, 0);
      for (const file of soundFiles) engine.addSound(file);
    }
    const node = new AudioWorkletNode(context, "timbrel", {
      numberOfInputs: 0,
      outputChannelCount: [2],
      processorOptions: {
        bytes,
        seed,
        scene: sceneFile,
        sounds: soundFiles,
        commands: commands.map(readyToSend),
      },
    });
    node.port.onmessage = ({ data }) => onProblem(data);
    node.onprocessorerror = () => {
      onProblem("the sound engine stopped unexpectedly");
      onEnd();
    };
    node.connect(context.destination);
    return {
      send: (command) => node.port.postMessage(readyToSend(command)),
      resume: () => context.resume(),
      close: () => context.close(),
      output: node,
    };
  } catch (error) {
    await context.close();
    throw error;
  }
}

const toBytes = (file) => (typeof file === "string" ? new TextEncoder().encode(file) : file);

/** The audio thread cannot turn text into bytes by itself. */
const readyToSend = (command) =>
  command.file === undefined ? command : { ...command, file: toBytes(command.file) };

export async function fetchBytes(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`could not load ${url}: ${response.status}`);
  return response.arrayBuffer();
}
