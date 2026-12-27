// The console: switches and dials in, sound, pictures and Python out.
import { measureSpeed, matchesGolden } from "./checks.js";
import { makeKnob } from "./knob.js";
import { createAnalysers, runMeters } from "./meters.js";
import { createPlayer } from "./player.js";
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
import { fetchBytes } from "./timbrel.js";

const find = (selector) => document.querySelector(selector);
const [playButton, stopButton, seedInput] = [find("#play"), find("#stop"), find("#seed")];

const state = stateFromLink(location.hash);
/** What the screens show. It outlasts the playing, so they follow the fade. */
let analysers;
/** The Python on the page. */
let python;

const player = createPlayer({
  onChange: showPlaying,
  onProblem: (message) => {
    find("#problem").textContent = message;
  },
  onClosed: ({ output }) => {
    if (analysers?.both.context === output.context) analysers = undefined;
  },
});

async function play() {
  const timbrel = await player.play(state.seed, startCommands(state));
  if (timbrel) analysers = createAnalysers(timbrel.output);
}

function showPlaying() {
  const { isPlaying } = player;
  playButton.setAttribute("aria-pressed", String(isPlaying));
  stopButton.setAttribute("aria-pressed", String(!isPlaying));
  document.body.classList.toggle("playing", isPlaying);
  find("#power").classList.toggle("lit", isPlaying);
  // Play starts from exactly what the Python says.
  if (isPlaying) showMatch("Unchanged since you pressed Play", true);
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
  // Always up to date, because opening a link in a new tab is not always a click.
  find("#mixer").href = `mixer/${linkFor(state)}`;
  // Turning a dial back does not restore the match: the sound has already moved.
  if (player.isPlaying) showMatch("Changed since you pressed Play");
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
      player.send(changeCommand(layer, setting.name, value));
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

  const power = module.querySelector("input");
  power.setAttribute("aria-label", label);
  power.classList.add(switchStyle);
  power.checked = sound.on;
  module.classList.toggle("on", power.checked);
  power.addEventListener("change", () => {
    sound.on = power.checked;
    module.classList.toggle("on", power.checked);
    showPython();
    player.send(...(power.checked ? soundCommands(state, layer) : [{ do: "stop", layer }]));
  });
  find("#modules").append(module);
}

/** A dial that keeps `values` up to date, and calls `onTurn` with each new value. */
function buildDial({ name, label, ends, show, isTuned, toValue, toDial }, values, onTurn) {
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
      ...["plumbing.json", "rain.json", "night.json", "mix.json", "shore.json", "camp.json", "porch.json"].map(async (name) => (await fetch(name)).json()),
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
      player.send(masterCommand(setting.name, value));
    }),
  ),
);
showPython();
showPlaying();
seedInput.value = state.seed;
playButton.addEventListener("click", play);
stopButton.addEventListener("click", player.stop);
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
