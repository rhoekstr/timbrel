// The box that plays a song: its switch, the text of its file, and a few songs to start from.
import { readScore, writeScore } from "./musicxml.js";
import { readSong } from "./notes.js";
import { OWN_LAYER } from "./own.js";
import { EXPRESSION, SHEET_FILE, SONG_FILE } from "./sounds.js";
import { fetchBytes } from "./timbrel.js";

const find = (selector) => document.querySelector(selector);

/** The first layer for a song. Those before it belong to the boxes. */
const FIRST_LAYER = OWN_LAYER + 1;

/** How many layers an engine has */
const LAYERS = 64;

/**
 * Reads a song for the layers after the boxes. One with more parts than that begins earlier, and
 * plays as long as the boxes on those layers are off.
 */
async function readAfterBoxes(file, dial) {
  const read = await readSong(file, { layer: FIRST_LAYER, ...dial });
  const layer = Math.max(0, LAYERS - read.parts.length);
  return layer < FIRST_LAYER ? readSong(file, { layer, ...dial }) : read;
}

/**
 * Brings the box to life and puts it last. `song` is its part of the state. `buildDial` makes the
 * dial for expression from what holds its value and what hears it turn. `check` throws if the
 * engine cannot play a song, `onSwitch` is called once the state has changed, and `save` saves a
 * text under a name.
 */
export function addSongBox(song, { buildDial, check, onSwitch, save }) {
  const [box, power, text] = [find("#song"), find("#song-on"), find("#song-text")];
  // The last row of stickers, below those of your own sound.
  box.style.setProperty("--row", 3 + FIRST_LAYER);
  find("#modules").append(box);
  const dial = { expression: EXPRESSION.value };
  const problem = (words) => (find("#song-problem").textContent = words);
  /** Lists what sheet music and a song do not have in common. */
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
  /** Does what the switch says, with the song that is on the sheet. */
  const use = async () => {
    problem("");
    turns += 1;
    const [turn, isOn, file] = [turns, power.checked, text.value];
    try {
      const read = isOn ? await readAfterBoxes(file, dial) : undefined;
      if (read) await check(read);
      // Someone may have moved the switch again meanwhile.
      if (turn !== turns) return;
      Object.assign(song, { on: isOn, text: file, read });
    } catch ({ message }) {
      if (turn !== turns) return;
      problem(message);
      // Whatever plays goes on.
      showSwitch();
      return;
    }
    showSwitch();
    onSwitch();
  };
  power.addEventListener("change", use);
  const start = find("#song-start");
  let lastLoaded = "";
  /** Which of our songs that was, or nothing if it came from a file. */
  let lastName = "";
  /** Names the song on the sheet, until it changes. Then any can be picked, also the same again. */
  const showStart = () => (start.value = text.value === lastLoaded ? lastName : "");
  text.addEventListener("input", () => {
    showState();
    showStart();
  });
  find("#song-dial").append(buildDial(dial, showState));
  /**
   * Puts a song on the sheet, and plays it if the switch is on. Asks first if that would lose
   * something that was typed.
   */
  const load = (contents, { name = "", leftOut = [] } = {}) => {
    if (text.value === lastLoaded || confirm("This replaces the song in the box. Go on?")) {
      lastLoaded = text.value = contents;
      lastName = name;
      problem("");
      showLeftOut(leftOut);
      showState();
      if (power.checked) use();
    }
    showStart();
  };
  const loadOurs = async (name) => {
    try {
      const contents = new TextDecoder().decode(await fetchBytes(`songs/${name}.json`));
      // Someone may have picked another meanwhile.
      if (start.value === name) load(contents, { name });
    } catch ({ message }) {
      problem(message);
      showStart();
    }
  };
  start.addEventListener("change", () => loadOurs(start.value));
  find("#song-save").addEventListener("click", () => save(text.value, SONG_FILE));
  find("#song-sheet").addEventListener("click", async () => {
    try {
      const { file, left_out } = await writeScore(text.value);
      save(file, SHEET_FILE, "application/vnd.recordare.musicxml+xml");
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
      load(song, { leftOut: left_out });
    } catch ({ message }) {
      problem(message);
    }
  });
  text.value = "";
  start.value = "frere_jacques";
  loadOurs(start.value);
  showSwitch();
}
