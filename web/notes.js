// Reads song files in a web page. A page without songs needs neither this nor notes.wasm.
import { exchange } from "./exchange.js";

/**
 * Reads a song file, which docs/SONGS.md describes. Send the engine what this returns, as
 * `{ do: "play_song", song }`, and the song starts. Its first part plays on `layer`, and each
 * other on the next. Throws a `RangeError` that says where if the file or its notes are wrong.
 * `expression` is how much the player adds that is not written, from 0 for none to 2.
 * Only the engine knows its sounds, so it is the one to say if a sound, a setting or a level is.
 * @param {string} file
 * @param {{layer?: number, expression?: number}} [options]
 */
export async function readSong(file, { layer = 0, expression = 1 } = {}) {
  // WebAssembly would quietly turn it into another number.
  if (!Number.isInteger(layer) || layer < 0) throw new RangeError("layer must be a whole number, zero or more");
  const read = await exchange("notes.wasm", file, ({ read_song }) => read_song(layer, expression));
  return { expression, ...read };
}
