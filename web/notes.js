// Reads song files in a web page. A page without songs needs neither this nor notes.wasm.
import { fetchBytes } from "./timbrel.js";

/** Loads what reads songs, once. */
let loading;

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
  loading ??= fetchBytes(new URL("notes.wasm", import.meta.url)).then((bytes) => WebAssembly.instantiate(bytes));
  const { instance } = await loading.catch((error) => {
    // So that the next try loads it again.
    loading = undefined;
    throw error;
  });
  const { memory, room_for, read_song, text, length } = instance.exports;
  const bytes = new TextEncoder().encode(file);
  const start = room_for(bytes.length);
  // Only now, because making room can move the memory.
  new Uint8Array(memory.buffer, start, bytes.length).set(bytes);
  const isSong = read_song(layer, expression);
  const answer = new TextDecoder().decode(new Uint8Array(memory.buffer, text(), length()));
  if (!isSong) throw new RangeError(answer);
  return { expression, ...JSON.parse(answer) };
}
