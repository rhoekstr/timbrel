// Turns sheet music in MusicXML into song files and back. A page without it needs neither this
// nor musicxml.wasm.
import { exchange } from "./exchange.js";

/**
 * Reads sheet music. `file` is a song file, for `readSong` in notes.js, and `left_out` lists what
 * the sheet says that a song cannot. Throws a `RangeError` if it cannot be read.
 * @param {string} xml
 * @returns {Promise<{file: string, left_out: string[]}>}
 */
export const readScore = (xml) => exchange("musicxml.wasm", xml, ({ read_score }) => read_score());

/**
 * Writes a song file as sheet music. `file` is the MusicXML, and `left_out` lists what the song
 * says that the sheet does not. Throws a `RangeError` if something in the song is wrong.
 * @param {string} song
 * @returns {Promise<{file: string, left_out: string[]}>}
 */
export const writeScore = (song) => exchange("musicxml.wasm", song, ({ write_score }) => write_score());
