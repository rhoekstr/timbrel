// Hands the engine a song, a block at a time. Runs on the audio thread.
import { BLOCK_FRAMES } from "./engine.js";

/** How many commands go to the engine before one block. The rest wait for the next. */
const MOST_IN_A_BLOCK = 64;

/** A song that is playing. The engine has no room for all of its commands at once. */
export class PlayingSong {
  #commands;
  #start;
  #sent = 0;

  /**
   * Starts every part of a song from `readSong`, or none: it throws a `RangeError` if a sound, a
   * setting or a level is wrong, or a layer is not silent. The notes count from frame `now`.
   */
  constructor(engine, { parts, commands }, now) {
    for (const [index, part] of parts.entries()) {
      try {
        engine.checkInstrument(part);
      } catch ({ message }) {
        throw new RangeError(`part ${index + 1}: ${message}`);
      }
    }
    this.#commands = commands;
    this.#start = now;
    try {
      for (const { layer, sound, level, settings } of parts) {
        engine.send({ do: "start", layer, sound, level });
        for (const [setting, value] of Object.entries(settings)) engine.send({ do: "set", layer, setting, value });
      }
    } catch (error) {
      // Only a lack of room for that many different sounds is left to refuse.
      for (const stop of this.stop()) engine.send(stop);
      throw error;
    }
  }

  /** Those for the block that starts at frame `now`. What there is no room for comes with the next. */
  *due(engine, now) {
    for (let count = 0; count < MOST_IN_A_BLOCK && !this.isDone; count++) {
      const command = this.#commands[this.#sent];
      const at = this.#start + command.at;
      // One for now needs no room, because it does not wait.
      if (at >= now + BLOCK_FRAMES || (at > now && engine.room === 0)) return;
      this.#sent += 1;
      yield { ...command, at };
    }
  }

  /** Ends it early: what stops its layers, now. */
  stop() {
    const stops = this.#commands.slice(this.#sent).filter((command) => command.do === "stop");
    this.#sent = this.#commands.length;
    return stops.map((command) => ({ ...command, at: 0 }));
  }

  get isDone() {
    return this.#sent === this.#commands.length;
  }
}
