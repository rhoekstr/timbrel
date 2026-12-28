// The box that plays a song: its switch, the text of its file, and a few songs to start from.
import { readSong } from "./notes.js";
import { fetchBytes } from "./timbrel.js";

const find = (selector) => document.querySelector(selector);

/** The first layer for a song. Those before it belong to the boxes. */
export const SONG_LAYER = 32;
/** How many layers the engine has. */
const LAYERS = 40;

/** What the page calls the file of a song when it saves one. */
export const SONG_FILE = "song.json";

/** The commands that play the text of a song file. Throws if it is wrong, or if it has too many parts. */
async function commandsFor(text) {
  const commands = await readSong(text, { layer: SONG_LAYER });
  if (commands.some(({ layer }) => layer >= LAYERS)) {
    throw new RangeError(`this page has room for ${LAYERS - SONG_LAYER} parts`);
  }
  return commands;
}

/**
 * Brings the box to life and puts it last. `song` is its part of the state, `onSwitch` is called
 * once that has changed, and `save` saves a text under a name.
 */
export function addSongBox(song, { onSwitch, save }) {
  const [box, power, text] = [find("#song"), find("#song-on"), find("#song-text")];
  find("#modules").append(box);
  const problem = (words) => (find("#song-problem").textContent = words);
  const showState = () => {
    const isUsed = song.on && text.value === song.text;
    find("#song-state").classList.toggle("lit", isUsed);
    find("#song-state").textContent = isUsed ? "In use" : song.on ? "Changed. Switch it off and on" : "Off";
  };
  const showSwitch = () => {
    power.checked = song.on;
    box.classList.toggle("on", song.on);
    showState();
  };

  power.addEventListener("change", async () => {
    problem("");
    const wanted = power.checked;
    try {
      const file = text.value;
      const commands = wanted ? await commandsFor(file) : [];
      // Someone may have switched it off while it was read.
      if (power.checked !== wanted) return;
      Object.assign(song, { on: wanted, text: file, commands });
    } catch ({ message }) {
      problem(message);
      // On a phone, only a box that is on shows its text, and that is where the mistake is.
      song.on = false;
      showSwitch();
      return;
    }
    showSwitch();
    onSwitch();
  });
  text.addEventListener("input", showState);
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
  start.addEventListener("change", () => loadOurs(start.value));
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
