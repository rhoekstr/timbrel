// Hands the engine a song, a block at a time. Runs on the audio thread.
import { BLOCK_FRAMES } from "./engine.js";

/** The commands of one song that is playing. The engine has no room for all of them at once. */
export class PlayingSong {
  #commands;
  #start;
  #sent = 0;

  /** `commands` come from `readSong`. The song starts at frame `start`. */
  constructor(commands, start) {
    this.#commands = commands;
    this.#start = start;
  }

  /** Those of the block that starts at frame `now`. What there is no room for comes with the next. */
  *due(engine, now) {
    while (!this.isDone && engine.room > 0) {
      const command = this.#commands[this.#sent];
      const at = this.#start + command.at;
      if (at >= now + BLOCK_FRAMES) return;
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
