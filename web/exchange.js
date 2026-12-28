// Hands a text to a WebAssembly module and takes its answer. notes.js and musicxml.js use it.
import { fetchBytes } from "./timbrel.js";

/** What has been loaded so far, by name. */
const loading = new Map();

/**
 * Loads the module `name` the first time, puts `contents` where it reads them, and calls `run`
 * with what the module exports. Returns the answer, or throws a `RangeError` with what is wrong.
 * @param {string} name
 * @param {string} contents
 * @param {(exports: WebAssembly.Exports) => number} run
 */
export async function exchange(name, contents, run) {
  if (!loading.has(name)) {
    const bytes = fetchBytes(new URL(name, import.meta.url));
    loading.set(name, bytes.then((bytes) => WebAssembly.instantiate(bytes)));
  }
  const { instance } = await loading.get(name).catch((error) => {
    // So that the next try loads it again.
    loading.delete(name);
    throw error;
  });
  const { memory, room_for, text, length } = instance.exports;
  const bytes = new TextEncoder().encode(contents);
  const start = room_for(bytes.length);
  // Only now, because making room can move the memory.
  new Uint8Array(memory.buffer, start, bytes.length).set(bytes);
  const isRight = run(instance.exports);
  const answer = new TextDecoder().decode(new Uint8Array(memory.buffer, text(), length()));
  if (!isRight) throw new RangeError(answer);
  return JSON.parse(answer);
}
