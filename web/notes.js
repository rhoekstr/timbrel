// Reads song files in a web page. A page without songs needs neither this nor notes.wasm.
import { fetchBytes } from "./timbrel.js";

/** Loads what reads songs, once. */
let loading;

/**
 * The commands that play a song file, which docs/SONGS.md describes. Send them all at once, as
 * `{ do: "play_song", commands }`, and the song starts. Its first part plays on `layer`, and each
 * other on the next. Those layers have to be silent. Throws a `RangeError` that says where if
 * anything in the file is wrong.
 * @param {string} file
 * @param {{layer?: number}} [options]
 */
export async function readSong(file, { layer = 0 } = {}) {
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
  const isSong = read_song(layer);
  const answer = new TextDecoder().decode(new Uint8Array(memory.buffer, text(), length()));
  if (!isSong) throw new RangeError(answer);
  return JSON.parse(answer);
}
