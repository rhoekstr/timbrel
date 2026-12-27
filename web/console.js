// The console: switches and dials in, sound, pictures and Python out.
import { GOLDENS, measureSpeed, matchesGolden } from "./checks.js";
import { makeKnob } from "./knob.js";
import { createAnalysers, runMeters } from "./meters.js";
import {
  MASTER,
  SOUNDS,
  changeCommand,
  linkFor,
  masterCommand,
  placeSettings,
  pythonFor,
  soundCommands,
  startCommands,
  stateFromLink,
} from "./sounds.js";
import { fetchBytes, startTimbrel } from "./timbrel.js";

/** How long the engine takes to fade out its sounds, in milliseconds. */
const FADE_TIME = 1_500;
/** Long enough after that to turn down an echo that is still going, in milliseconds. */
const ECHO_FADE_TIME = 150;
/** How long the speakers may take to open before the page says so, in milliseconds. */
const SLOW_START = 5_000;

const find = (selector) => document.querySelector(selector);
const [playButton, stopButton, seedInput] = [find("#play"), find("#stop"), find("#seed")];

const state = stateFromLink(location.hash);
/** What is playing now, as a promise, because the speakers take a moment to open. */
let playing;
/** What the screens show. It outlasts `playing`, so they follow the fade. */
let analysers;
/** The Python on the page. */
let python;

function showProblem(message) {
  find("#problem").textContent = message;
}

/** Runs something that needs the speakers, if they are on. */
async function whilePlaying(use) {
  // If the speakers did not open, `play` has already said why.
  const timbrel = await playing?.catch(() => undefined);
  if (timbrel) await use(timbrel);
}

async function openSpeakers(onEnd) {
  const timbrel = await startTimbrel({
    seed: state.seed,
    commands: startCommands(state),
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

async function stop() {
  // Off at once, even if the speakers are still opening, so Play can always start afresh.
  const opening = playing;
  playing = undefined;
  showPlaying();
  const timbrel = await opening?.catch(() => undefined);
  if (!timbrel) return;
  for (const layer of SOUNDS.keys()) timbrel.send({ do: "stop", layer });
  setTimeout(() => {
    timbrel.send(masterCommand("volume", 0));
    // Counted from here. If a busy page runs late, the echo still gets its whole fade.
    setTimeout(() => {
      timbrel.close();
      if (analysers === timbrel.analysers) analysers = undefined;
    }, ECHO_FADE_TIME);
  }, FADE_TIME);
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
  if (playing) showMatch("Changed since you pressed Play");
  // A line too long for the page wraps with an indent, so each line is its own block.
  const lines = python.split("\n").map((line) => {
    const block = document.createElement("span");
    block.textContent = `${line}\n`;
    return block;
  });
  find("#python").replaceChildren(...lines);
}

/** Dials that change one sound, whenever it is playing. */
function buildSoundDials(layer, settings, values) {
  return settings.map((setting) =>
    buildDial(setting, values, (value) => {
      if (!state.sounds[layer].on) return;
      whilePlaying(({ send }) => send(changeCommand(layer, setting.name, value)));
    }),
  );
}

/** Adds a box with a sound's switch and its dials. */
function addSound({ label, switchStyle, settings }, layer) {
  const module = find("#module").content.cloneNode(true).firstElementChild;
  const title = module.querySelector("h2");
  title.textContent = label;
  title.id = `sound-${layer}`;
  // The first three rows of stickers belong to the header, the Python and the footer.
  module.style.setProperty("--row", 3 + layer);
  module.setAttribute("aria-labelledby", title.id);
  const sound = state.sounds[layer];
  const [dials, smallKnobs] = [true, false].map((hasEnds) =>
    buildSoundDials(layer, settings.filter(({ ends }) => Boolean(ends) === hasEnds), sound.settings),
  );
  module.querySelector(".dials").append(...dials);
  module.querySelector(".mix").append(...buildSoundDials(layer, placeSettings(layer), sound.place), ...smallKnobs);

  // More small knobs than two rows hold.
  module.classList.toggle("tall", module.querySelector(".mix").children.length > 4);
  const power = module.querySelector("input");
  power.setAttribute("aria-label", label);
  power.classList.add(switchStyle);
  power.checked = sound.on;
  module.classList.toggle("on", power.checked);
  power.addEventListener("change", () => {
    sound.on = power.checked;
    module.classList.toggle("on", power.checked);
    showPython();
    const commands = power.checked ? soundCommands(state, layer) : [{ do: "stop", layer }];
    whilePlaying(({ send }) => commands.forEach((command) => send(command)));
  });
  find("#modules").append(module);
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

async function copy(text, done) {
  try {
    await navigator.clipboard.writeText(text);
    find("#copied").textContent = done;
  } catch {
    find("#copied").textContent = `Copy this yourself: ${text}`;
  }
}

async function runCheck({ currentTarget: button }) {
  button.disabled = true;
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

SOUNDS.forEach(addSound);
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
  copy(new URL(linkFor(state), location.href).href, "Link copied");
});
// A link pasted over this page sets the controls afresh, and waits for Play.
addEventListener("hashchange", () => location.reload());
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
