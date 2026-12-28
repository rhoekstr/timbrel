// Runs on the browser's audio thread.
import { BLOCK_FRAMES, Engine } from "./engine.js";
import { PlayingSong } from "./song.js";

class TimbrelProcessor extends AudioWorkletProcessor {
  #engine;
  /** How many frames have been rendered. */
  #position = 0;
  /** Those that are playing. */
  #songs = [];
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
    if (command.do === "stop_songs") {
      const stops = this.#songs.flatMap((song) => song.stop());
      this.#songs = [];
      stops.forEach((stop) => this.#send(stop));
      return;
    }
    try {
      if (command.do === "play_song") {
        this.#songs.push(new PlayingSong(this.#engine, command.song, this.#position));
      } else {
        this.#engine.send(command);
      }
    } catch (error) {
      this.port.postMessage(error.message);
    }
  }

  process(_inputs, [[left, right]]) {
    // Browsers ask for 128 frames today, and may ask for a multiple of it one day.
    for (let start = 0; start < left.length; start += BLOCK_FRAMES) {
      for (const song of this.#songs) {
        for (const command of song.due(this.#engine, this.#position)) this.#send(command);
      }
      this.#songs = this.#songs.filter((song) => !song.isDone);
      this.#engine.render();
      this.#position += BLOCK_FRAMES;
      left.set(this.#engine.left, start);
      right.set(this.#engine.right, start);
    }
    this.#reportProblems();
    return true;
  }

  #reportProblems() {
    const { refusedStarts, brokenLayers } = this.#engine;
    if (refusedStarts !== this.#refusedStarts) {
      this.port.postMessage("a sound could not start, because its layer is busy with another. Stop that one first, or some loops if there are very many");
    }
    if (brokenLayers !== this.#brokenLayers) {
      this.port.postMessage("a sound made something that is not a number, so it was silenced");
    }
    this.#refusedStarts = refusedStarts;
    this.#brokenLayers = brokenLayers;
  }
}

registerProcessor("timbrel", TimbrelProcessor);
