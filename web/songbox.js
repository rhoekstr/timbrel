// The box that plays a song: its switch, the text of its file, and a few songs to start from.
import { readSong } from "./notes.js";
import { EXPRESSION, SONG_FILE } from "./sounds.js";
import { fetchBytes } from "./timbrel.js";

const find = (selector) => document.querySelector(selector);

/** The first layer for a song. Those before it belong to the boxes. */
const FIRST_LAYER = 32;

/**
 * Brings the box to life and puts it last. `song` is its part of the state. `buildDial` makes the
 * dial for expression from what holds its value and what hears it turn. `check` throws if the
 * engine cannot play a song, `onSwitch` is called once the state has changed, and `save` saves a
 * text under a name.
 */
export function addSongBox(song, { buildDial, check, onSwitch, save }) {
  const [box, power, text] = [find("#song"), find("#song-on"), find("#song-text")];
  find("#modules").append(box);
  const dial = { expression: EXPRESSION.value };
  const problem = (words) => (find("#song-problem").textContent = words);
  const showState = () => {
    const isUsed = song.on && text.value === song.text && dial.expression === song.song.expression;
    find("#song-state").classList.toggle("lit", isUsed);
    find("#song-state").textContent = isUsed ? "In use" : song.on ? "Changed. Switch it off and on" : "Off";
  };
  const showSwitch = () => {
    power.checked = song.on;
    box.classList.toggle("on", song.on);
    showState();
  };

  let turns = 0;
  power.addEventListener("change", async () => {
    problem("");
    turns += 1;
    const [turn, isOn, file] = [turns, power.checked, text.value];
    try {
      const read = isOn ? await readSong(file, { layer: FIRST_LAYER, ...dial }) : undefined;
      if (read) await check(read);
      // Someone may have moved the switch again meanwhile.
      if (turn !== turns) return;
      Object.assign(song, { on: isOn, text: file, song: read });
    } catch ({ message }) {
      if (turn !== turns) return;
      problem(message);
      song.on = false;
      showSwitch();
      return;
    }
    showSwitch();
    onSwitch();
  });
  text.addEventListener("input", showState);
  find("#song-dial").append(buildDial(dial, showState));
  /** Asks first if that would lose something that was typed. */
  let lastLoaded = "";
  const load = (contents) => {
    if (text.value !== lastLoaded && !confirm("This replaces the song in the box. Go on?")) return;
    lastLoaded = text.value = contents;
    problem("");
    showState();
  };
  const loadOurs = async (name) => {
    try {
      load(new TextDecoder().decode(await fetchBytes(`songs/${name}.json`)));
    } catch ({ message }) {
      problem(message);
    }
  };
  const start = find("#song-start");
  start.addEventListener("change", () => {
    const name = start.value;
    // It offers a song to start from. It does not say which one is on the sheet.
    start.value = "";
    loadOurs(name);
  });
  find("#song-save").addEventListener("click", () => save(text.value, SONG_FILE));
  find("#song-open").addEventListener("click", () => find("#song-file").click());
  find("#song-file").addEventListener("change", async ({ target }) => {
    const [file] = target.files;
    // So that choosing the same file again counts as a change.
    target.value = "";
    if (file) load(await file.text());
  });
  text.value = "";
  loadOurs("frere_jacques");
  showSwitch();
}
