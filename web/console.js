// The console: switches and dials in, sound, pictures and Python out.
import { GOLDENS, measureSpeed, matchesGolden } from "./checks.js";
import { addEditor, storedSound } from "./editor.js";
import { Engine, MAX_FILE_BYTES } from "./engine.js";
import { makeKnob } from "./knob.js";
import { createAnalysers, runMeters } from "./meters.js";
import { ownSound } from "./own.js";
import {
  EXPRESSION,
  MASTER,
  NOTE_NAMES,
  SOUNDS,
  TOUCH,
  changeCommand,
  firstValues,
  linkFor,
  linkForScene,
  masterCommand,
  noteCommand,
  placeSettings,
  pythonFor,
  sceneFor,
  songCommand,
  soundCommands,
  startCommands,
  stateFromLink,
} from "./sounds.js";
import { PlayingSong } from "./song.js";
import { addSongBox } from "./songbox.js";
import { fetchBytes, startTimbrel } from "./timbrel.js";

/** How long the engine takes to fade out its sounds, in milliseconds. */
const FADE_TIME = 1_500;
/** The same for what a switch turns on or off while the rest plays, so that it acts at once. */
const QUICK_FADE_TIME = 100;
/** Long enough after that to turn down an echo that is still going, in milliseconds. */
const ECHO_FADE_TIME = 150;
/** How long the speakers may take to open before the page says so, in milliseconds. */
const SLOW_START = 5_000;

const find = (selector) => document.querySelector(selector);
const [playButton, stopButton, seedInput] = [find("#play"), find("#stop"), find("#seed")];

const state = stateFromLink(location.hash, storedSound());
/** The sound whose file is on the page. Its box is the last one. */
const own = state.sounds.at(-1);
/** Settles once a song that was switched off, or made way for another, has faded out. */
let songEnding = Promise.resolve();
/** Whether the song was on when the switch last moved. */
let hadSong = state.song.on;
/** Settles once every older version of it has faded out. There is none if nothing has to. */
let ownEnding;
// It tells a search engine that this is one page. But when Safari on an iPhone shares a page, it
// takes this address in place of the real one, and the mix would be lost: webkit.org/b/250317.
if (location.hash) find("link[rel=canonical]").remove();
/** What is playing now, as a promise, because the speakers take a moment to open. */
let playing;
/** What the screens show. It outlasts `playing`, so they follow the fade. */
let analysers;
/** The Python on the page. */
let python;
/** Settles once everything that was stopped has faded out. */
let ending = Promise.resolve();
/** The scene file that was chosen last. */
let chosenFile;

function showProblem(message) {
  find("#problem").textContent = message;
}

/** Runs something that needs the speakers, if they are on. */
async function whilePlaying(use) {
  // If the speakers did not open, `play` has already said why.
  const timbrel = await playing?.catch(() => undefined);
  if (timbrel) await use(timbrel);
}

/** Sends commands that start or stop something, with a quick fade for these alone. */
function sendQuickly({ send }, commands) {
  const fade = (milliseconds) => ({ do: "set_fade", seconds: milliseconds / 1_000 });
  [fade(QUICK_FADE_TIME), ...commands, fade(FADE_TIME)].forEach((command) => send(command));
}

async function openSpeakers(onEnd) {
  const timbrel = await startTimbrel({
    seed: state.seed,
    // Always there, so that its switch works while the rest plays.
    commands: [{ do: "add_sound", file: own.kind.file }, ...startCommands(state)],
    onProblem: showProblem,
    onEnd,
  });
  return { ...timbrel, analysers: createAnalysers(timbrel.output) };
}

async function play() {
  showProblem("");
  if (playing) return whilePlaying((timbrel) => timbrel.resume().catch(sayWhy));
  const opening = openSpeakers(() => playing === opening && stop());
  playing = opening;
  showPlaying();
  const slow = setTimeout(() => {
    if (playing === opening) showProblem("Still opening the speakers. Press Stop, then Play, to try again.");
  }, SLOW_START);
  try {
    const timbrel = await opening;
    // Someone may have pressed Stop in the meantime.
    if (playing !== opening) return;
    analysers = timbrel.analysers;
    showProblem("");
  } catch (error) {
    if (playing !== opening) return;
    playing = undefined;
    showPlaying();
    sayWhy(error);
  } finally {
    clearTimeout(slow);
  }
}

function sayWhy(error) {
  showProblem(`Could not start the sound: ${error.message}`);
}

const wait = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

function stop() {
  // Off at once, even if the speakers are still opening, so Play can always start afresh.
  if (playing) ending = Promise.all([ending, fadeOut(playing)]);
  playing = undefined;
  showPlaying();
}

async function fadeOut(opening) {
  const timbrel = await opening.catch(() => undefined);
  if (!timbrel) return;
  for (const { layer } of state.sounds) timbrel.send({ do: "stop", layer });
  timbrel.send({ do: "stop_songs" });
  await wait(FADE_TIME);
  timbrel.send(masterCommand("volume", 0));
  // Counted from here. If a busy page runs late, the echo still gets its whole fade.
  await wait(ECHO_FADE_TIME);
  timbrel.close();
  if (analysers === timbrel.analysers) analysers = undefined;
}

/** Stops the sound and lets it fade, because leaving the page would cut it off. */
async function fallSilent() {
  do {
    stop();
    // Speakers that never open would never end either.
    await Promise.race([ending, wait(SLOW_START + FADE_TIME + ECHO_FADE_TIME)]);
  } while (playing);
}

function showPlaying() {
  playButton.setAttribute("aria-pressed", String(Boolean(playing)));
  stopButton.setAttribute("aria-pressed", String(!playing));
  document.body.classList.toggle("playing", Boolean(playing));
  find("#power").classList.toggle("lit", Boolean(playing));
  // Play starts from exactly what the Python says.
  if (playing) showMatch("Unchanged since you pressed Play", true);
  else showMatch("Ready to play");
}

const CHANGED = "Changed since you pressed Play";

/** Says whether the Python still makes the sound that Play started. If so, the lamp is lit. */
function showMatch(words, isLit = false) {
  const match = find("#match");
  match.classList.toggle("lit", isLit);
  // The same words written again could be read aloud again.
  if (match.textContent !== words) match.textContent = words;
}

function showPython() {
  const before = python;
  python = pythonFor(state);
  // The dials of a sound that is off are not in the Python, so moving them changes nothing.
  if (python === before) return;
  // Turning a dial back does not restore the match: the sound has already moved.
  if (playing) showMatch(CHANGED);
  // A line too long for the page wraps with an indent, so each line is its own block.
  const lines = python.split("\n").map((line) => {
    const block = document.createElement("span");
    block.textContent = `${line}\n`;
    return block;
  });
  find("#python").replaceChildren(...lines);
}

/** Dials that change one sound, whenever it is playing. */
function buildSoundDials(sound, settings, values) {
  return settings.map((setting) =>
    buildDial(setting, values, (value) => {
      if (!sound.on) return;
      whilePlaying(({ send }) => send(changeCommand(sound.layer, setting.name, value)));
    }),
  );
}

function showDials(module, sound) {
  const { settings } = sound.kind;
  const [dials, smallKnobs] = [true, false].map((hasEnds) =>
    buildSoundDials(sound, settings.filter(({ ends }) => Boolean(ends) === hasEnds), sound.settings),
  );
  module.querySelector(".dials").replaceChildren(...dials);
  const places = buildSoundDials(sound, placeSettings(sound.kind), sound.place);
  module.querySelector(".mix").replaceChildren(...places, ...smallKnobs);
  module.querySelector(".keys").hidden = !sound.kind.takesNotes;
}

/** Adds the keys that play an instrument, and the dials that say how. */
function addKeys(module, sound) {
  const { drums, ringsOn } = sound.kind;
  const keys = NOTE_NAMES.map((name, key) =>
    buildKey(name, drums?.[key], () => {
      sound.note.key = key;
      showPython();
      // While an older version fades out, there is nothing to play it. Kept for later, all of
      // them would come at once.
      if (!sound.on || (sound === own && ownEnding)) return;
      // Before the next key can change it.
      const command = noteCommand(sound);
      whilePlaying(({ send }) => {
        send(command);
        // The same key twice leaves the Python as it was.
        showMatch(CHANGED);
      });
    }),
  );
  module.querySelector(".keyboard").append(...keys);
  // They only change the next note, so there is nothing to send.
  const touch = TOUCH.filter(
    // Another octave of a kit would be other drums than the keys say.
    ({ name }) => !(ringsOn && name === "seconds") && !(drums && name === "octave"),
  );
  module.querySelector(".touch").append(...touch.map((setting) => buildDial(setting, sound.note, () => {})));
}

/** A key called after its pitch, or after the drum that it plays. */
function buildKey(name, drum, onPress) {
  const key = document.createElement("button");
  key.type = "button";
  key.className = name.endsWith("sharp") ? "key sharp" : "key";
  key.setAttribute("aria-label", drum ? `${drum}, ${name}` : name);
  if (drum) key.append(Object.assign(document.createElement("span"), { textContent: drum }));
  // A click would only come once it is let go, which is late for a note.
  key.addEventListener("pointerdown", ({ button }) => button === 0 && onPress());
  // A keyboard or a screen reader sends no more than the click, and counts no presses in it.
  key.addEventListener("click", ({ detail }) => detail === 0 && onPress());
  return key;
}

/** Adds a box with a sound's switch and its dials, and returns it. */
function addBox(sound, index) {
  const { label, switchStyle } = sound.kind;
  const module = find("#module").content.cloneNode(true).firstElementChild;
  const title = module.querySelector("h2");
  title.textContent = label;
  title.id = `sound-${index}`;
  // The first three rows of stickers belong to the header, the Python and the footer.
  module.style.setProperty("--row", 3 + index);
  module.setAttribute("aria-labelledby", title.id);
  showDials(module, sound);
  // Yours can become an instrument later.
  if (sound.kind.takesNotes || sound === own) addKeys(module, sound);

  // More small knobs than two rows hold beside that many faders.
  const [faders, knobs] = [".dials", ".mix"].map((dials) => module.querySelector(dials).children.length);
  module.classList.toggle("tall", faders > 2 && knobs > 4);
  const power = module.querySelector("input");
  power.setAttribute("aria-label", label);
  power.classList.add(switchStyle);
  power.checked = sound.on;
  module.classList.toggle("on", power.checked);
  power.addEventListener("change", () => {
    sound.on = power.checked;
    module.classList.toggle("on", power.checked);
    showPython();
    if (sound.on) startSound(sound);
    else whilePlaying((timbrel) => sendQuickly(timbrel, [{ do: "stop", layer: sound.layer }]));
  });
  find("#modules").append(module);
  return module;
}

/** Starts a sound that has just been switched on, if the rest is playing. */
async function startSound(sound) {
  // A layer that still fades out an older version of a sound would refuse the new one.
  if (sound === own) {
    await ownEnding;
    // A newer version came while this one waited, and starts by itself.
    if (ownEnding) return;
  }
  if (sound.on) await whilePlaying((timbrel) => sendQuickly(timbrel, soundCommands(sound)));
}

/** An engine to try things on, with a sound of your own. Throws if anything in its file is wrong. */
async function engineWith(text) {
  const engine = new Engine(await fetchBytes("timbrel.wasm"), 0);
  engine.addSound(new TextEncoder().encode(text));
  return engine;
}

/** Tries a song on another engine, which throws if it is wrong. */
async function checkSong(song) {
  new PlayingSong(await engineWith(own.kind.file), song, 0);
}

/** Starts or ends the song, or moves on to another, if the rest is playing. */
async function switchSong() {
  showPython();
  const { song } = state;
  const [here, wanted] = [playing, song.read];
  if (hadSong) {
    whilePlaying((timbrel) => sendQuickly(timbrel, [{ do: "stop_songs" }]));
    songEnding = wait(QUICK_FADE_TIME + ECHO_FADE_TIME);
  }
  hadSong = song.on;
  if (!song.on) return;
  // The engine refuses a song whose layers still fade.
  await songEnding;
  // By now, Play may have started it, or someone may have switched it off or to another.
  if (playing !== here || !song.on || song.read !== wanted) return;
  whilePlaying(({ send }) => send(songCommand(song)));
}

/** A dial that keeps `values` up to date, and calls `onTurn` with each new value. */
function buildDial({ name, label, ends, show, isTuned, step = 0.01, toValue, toDial }, values, onTurn) {
  const dial = find("#dial").content.cloneNode(true);
  const input = dial.querySelector("input");
  const output = dial.querySelector(".value");
  const showValue = () => {
    output.textContent = show(values[name]);
    input.setAttribute("aria-valuetext", output.textContent);
  };

  dial.querySelector(".name").textContent = label;
  input.setAttribute("aria-label", label);
  if (ends) [dial.querySelector(".from").textContent, dial.querySelector(".to").textContent] = ends;
  // Before the value, which is rounded to it.
  input.step = step;
  input.value = toDial ? toDial(values[name]) : values[name];
  showValue();
  // Without words at the ends of its scale, it is a small knob.
  const isKnob = isTuned || !ends;
  dial.querySelector(".dial").classList.add(isKnob ? "knob" : "fader");
  if (isKnob) makeKnob(dial.querySelector(".control"), input);
  input.addEventListener("input", () => {
    values[name] = toValue ? toValue(input.valueAsNumber) : input.valueAsNumber;
    showValue();
    showPython();
    onTurn(values[name]);
  });
  return dial;
}

/** Puts a sound file to use. Throws if anything in it is wrong, and changes nothing then. */
async function useSound(text, module) {
  await engineWith(text);
  const kind = ownSound(text);
  own.settings = { ...firstValues(kind.settings), ...keptValues(kind, own.settings) };
  own.place = { ...firstValues(placeSettings(kind)), ...own.place };
  if (!kind.hasLoop) delete own.place.loop;
  own.kind = kind;
  showDials(module, own);
  showPython();
  // The old version fades out before the new one can have its layer.
  const ending = whilePlaying(async (timbrel) => {
    sendQuickly(timbrel, [{ do: "stop", layer: own.layer }]);
    timbrel.send({ do: "add_sound", file: text });
    // The sound's own clock starts later than this one, and a start that comes too early is refused.
    await wait(QUICK_FADE_TIME + ECHO_FADE_TIME);
  });
  ownEnding = ending;
  ending.then(() => {
    // Someone may have changed it again since.
    if (ownEnding === ending) ownEnding = undefined;
  });
  if (own.on) startSound(own);
}

/** The values that a new version of a sound still has a place for. */
function keptValues({ settings }, values) {
  return Object.fromEntries(
    settings.flatMap(({ name, range: [lowest, highest] = [0, 1] }) =>
      values[name] >= lowest && values[name] <= highest ? [[name, values[name]]] : [],
    ),
  );
}

async function copy(text, done) {
  try {
    await navigator.clipboard.writeText(text);
    find("#copied").textContent = done;
  } catch {
    find("#copied").textContent = `Copy this yourself: ${text}`;
  }
}

/** Saves a text as a file with this name. */
function save(text, name, type = "application/json") {
  const url = URL.createObjectURL(new Blob([text], { type }));
  Object.assign(document.createElement("a"), { href: url, download: name }).click();
  // Some browsers have not read it yet when `click` returns.
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

function saveScene() {
  showProblem("");
  save(sceneFor(state), "timbrel-scene.json");
  find("#copied").textContent = [
    "Scene saved.",
    ...(own.on ? ["It needs the file of your own sound too."] : []),
    ...(state.song.on ? ["It has no place for the song."] : []),
  ].join(" ");
}

/** The name of a file, short enough to show, without marks that turn the text around it. */
function shownName({ name }) {
  const letters = [...name.replace(/[\p{Cc}\p{Cf}]/gu, "")];
  return letters.length > 60 ? `${letters.slice(0, 60).join("")}…` : letters.join("");
}

/** Sets the controls to a scene file and waits for Play. */
async function openScene({ target }) {
  const [file] = target.files;
  // So that choosing the same file again counts as a change.
  target.value = "";
  if (!file) return;
  chosenFile = file;
  const name = shownName(file);
  showProblem("");
  find("#copied").textContent = "";
  try {
    // One byte too many is enough for the engine to say that it is too big.
    const contents = new Uint8Array(await file.slice(0, MAX_FILE_BYTES + 1).arrayBuffer());
    // It may play the sound that you wrote.
    Engine.fromScene(await fetchBytes("timbrel.wasm"), contents, [new TextEncoder().encode(own.kind.file)]);
    const { link, isExact } = linkForScene(new TextDecoder().decode(contents), own.kind);
    const note = isExact
      ? `Opened ${name}`
      : `Opened ${name}. It will sound a little different here: this page has its own random numbers for each sound, loops of 60 seconds at most, and some dials that move in whole steps.`;
    await fallSilent();
    if (file !== chosenFile) return;
    // The page reads the link and the note as it starts afresh.
    history.pushState({ note }, "", link);
    // Or the browser scrolls back to where the page was, and away from the note.
    history.scrollRestoration = "manual";
    location.reload();
  } catch (error) {
    if (file === chosenFile) showProblem(`Could not open ${name}: ${error.message}`);
  }
}

async function runCheck({ currentTarget: button }) {
  button.disabled = true;
  showResults([]);
  try {
    const [bytes, ...goldens] = await Promise.all([
      fetchBytes("timbrel.wasm"),
      ...GOLDENS.map(async (name) => (await fetch(`${name}.json`)).json()),
    ]);
    const matches = await Promise.all(goldens.map((golden) => matchesGolden(bytes, golden)));
    const speed = await measureSpeed(bytes);
    showResults([
      ["Same sound as on file", matches.every(Boolean) ? "Yes" : "No, this is a bug"],
      ["Average block", `${speed.average.toFixed(3)} ms (limit 2.67)`],
      ["Slowest block", `under ${speed.slowestUnder.toFixed(2)} ms (limit 2.67)`],
    ]);
  } catch (error) {
    showResults([["Problem", error.message]]);
  } finally {
    button.disabled = false;
  }
}

function showResults(rows) {
  find("#results").replaceChildren(
    ...rows.flatMap(([name, value]) => {
      const [term, detail] = [document.createElement("dt"), document.createElement("dd")];
      term.textContent = name;
      detail.textContent = value;
      return [term, detail];
    }),
  );
}

const ownBox = state.sounds.map(addBox).at(-1);
addEditor(ownBox, { inUse: () => own.kind, use: (text) => useSound(text, ownBox), save });
addSongBox(state.song, {
  buildDial: (...given) => buildDial(EXPRESSION, ...given),
  check: checkSong,
  onSwitch: switchSong,
  save,
});
find("#master").append(
  ...MASTER.map((setting) =>
    buildDial(setting, state.master, (value) => {
      whilePlaying(({ send }) => send(masterCommand(setting.name, value)));
    }),
  ),
);
showPython();
showPlaying();
seedInput.value = state.seed;
playButton.addEventListener("click", play);
stopButton.addEventListener("click", stop);
seedInput.addEventListener("change", () => {
  if (seedInput.reportValidity()) state.seed = seedInput.valueAsNumber;
  showPython();
});
find("#copy-code").addEventListener("click", () => copy(python, "Code copied"));
find("#copy-link").addEventListener("click", () => {
  const missing = [...(own.on ? ["your own sound"] : []), ...(state.song.on ? ["the song"] : [])];
  const done = missing.length > 0 ? `Link copied, without ${missing.join(" or ")}` : "Link copied";
  copy(new URL(linkFor(state), location.href).href, done);
});
find("#save-scene").addEventListener("click", saveScene);
find("#open-scene").addEventListener("click", () => find("#scene-file").click());
find("#scene-file").addEventListener("change", openScene);
if (history.state?.note) {
  find("#copied").textContent = history.state.note;
  // The page has started afresh, so go back to where Open scene was pressed.
  find("#open-scene").focus({ preventScroll: true });
  find("#copied").scrollIntoView({ block: "center" });
}
// A link pasted over this page sets the controls afresh, and waits for Play.
addEventListener("hashchange", async () => {
  await fallSilent();
  location.reload();
});
find("#run").addEventListener("click", runCheck);
find("#minute").addEventListener("change", ({ target }) => {
  find("#history-start").textContent = target.checked ? "A minute ago" : "10 seconds ago";
});
const screens = { scope: find("#scope"), spectrum: find("#spectrum"), history: find("#history"), needles: find("#needles") };
runMeters(screens, () => ({
  // A paused analyser repeats the last thing it heard, for example during a phone call.
  analysers: analysers?.both.context.state === "running" ? analysers : undefined,
  holdWave: find("#hold").checked,
  showPeaks: find("#peaks").checked,
  historySeconds: find("#minute").checked ? 60 : 10,
}), ({ isSounding, isHot }) => {
  find("#signal").classList.toggle("lit", isSounding);
  find("#hot").classList.toggle("lit", isHot);
});
