// The box that plays a song: its switch, the text of its file, and a few songs to start from.
import { readScore, writeScore } from "./musicxml.js";
import { readSong } from "./notes.js";
import { EXPRESSION, SHEET_FILE, SONG_FILE } from "./sounds.js";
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
  /** Says what is wrong, or, with no words, that nothing is. Either way the list goes. */
  const problem = (words) => {
    find("#song-problem").textContent = words;
    find("#song-left-out").hidden = true;
  };
  const showLeftOut = (lines) => {
    const list = find("#song-left-out");
    list.hidden = lines.length === 0;
    list.open = false;
    list.querySelector("summary").textContent = `Left out: ${lines.length}`;
    list.querySelector("ul").replaceChildren(
      ...lines.map((line) => Object.assign(document.createElement("li"), { textContent: line })),
    );
  };
  const showState = () => {
    const isUsed = song.on && text.value === song.text && dial.expression === song.read.expression;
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
      Object.assign(song, { on: isOn, text: file, read });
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
  let lastLoaded = "";
  /** Asks first if that would lose something that was typed. */
  const load = (contents, leftOut = []) => {
    if (text.value !== lastLoaded && !confirm("This replaces the song in the box. Go on?")) return;
    lastLoaded = text.value = contents;
    problem("");
    showLeftOut(leftOut);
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
  find("#song-sheet").addEventListener("click", async () => {
    try {
      const { file, left_out } = await writeScore(text.value);
      save(file, SHEET_FILE);
      problem("");
      showLeftOut(left_out);
    } catch ({ message }) {
      problem(message);
    }
  });
  find("#song-open").addEventListener("click", () => find("#song-file").click());
  find("#song-file").addEventListener("change", async ({ target }) => {
    const [file] = target.files;
    // So that choosing the same file again counts as a change.
    target.value = "";
    if (!file) return;
    try {
      const contents = await file.text();
      // A song file starts with a brace. "PK" is how a compressed sheet starts.
      if (!/^\s*<|^PK/.test(contents)) return load(contents);
      const { file: song, left_out } = await readScore(contents);
      load(song, left_out);
    } catch ({ message }) {
      problem(message);
    }
  });
  text.value = "";
  loadOurs("frere_jacques");
  showSwitch();
}
