// The console: switches and dials in, sound, pictures and Python out.
import { measureSpeed, matchesGolden } from "./checks.js";
import { makeKnob } from "./knob.js";
import { createAnalyser, runMeters } from "./meters.js";
import { SOUNDS, changeCommand, firstState, pythonFor, startCommand, startCommands } from "./sounds.js";
import { fetchBytes, startTimbrel } from "./timbrel.js";

/** How long to wait for the engine's own 1.5 second fade, in milliseconds. */
const FADE_TIME = 1_600;

const find = (selector) => document.querySelector(selector);
const [playButton, stopButton, seedInput] = [find("#play"), find("#stop"), find("#seed")];

const state = firstState();
/** What is playing now, as a promise, because the speakers take a moment to open. */
let playing;

function showProblem(message) {
  find("#problem").textContent = message;
}

/** Runs something that needs the speakers, if they are on. */
async function whilePlaying(use) {
  try {
    if (playing) await use(await playing);
  } catch {
    // Whoever opened the speakers has already said what went wrong.
  }
}

async function openSpeakers() {
  const timbrel = await startTimbrel({
    seed: state.seed,
    commands: startCommands(state),
    onProblem: showProblem,
  });
  return { ...timbrel, analyser: createAnalyser(timbrel.output) };
}

async function play() {
  showProblem("");
  if (playing) return whilePlaying((timbrel) => timbrel.resume());
  const opening = openSpeakers();
  playing = opening;
  showPower();
  try {
    analyser = (await opening).analyser;
  } catch (error) {
    if (playing === opening) playing = undefined;
    showPower();
    showProblem(`Could not start the sound: ${error.message}`);
  }
}

async function stop() {
  await whilePlaying((timbrel) => {
    playing = undefined;
    showPower();
    for (const layer of SOUNDS.keys()) timbrel.send({ do: "stop", layer });
    setTimeout(() => {
      timbrel.close();
      if (analyser === timbrel.analyser) analyser = undefined;
    }, FADE_TIME);
  });
}

/** What the screens show. It outlasts `playing`, so they follow the fade. */
let analyser;

function showPower() {
  playButton.setAttribute("aria-pressed", String(Boolean(playing)));
  stopButton.setAttribute("aria-pressed", String(!playing));
  document.body.classList.toggle("playing", Boolean(playing));
}

function showPython() {
  find("#python").textContent = pythonFor(state);
}

function buildModule({ label, settings }, layer) {
  const module = find("#module").content.cloneNode(true);
  const power = module.querySelector(".power input");
  module.querySelector("h2").textContent = label;
  power.setAttribute("aria-label", `${label} on`);
  power.checked = state.sounds[layer].on;
  power.addEventListener("change", () => {
    state.sounds[layer].on = power.checked;
    showPython();
    whilePlaying(({ send }) =>
      send(power.checked ? startCommand(state, layer) : { do: "stop", layer }),
    );
  });
  module.querySelector(".dials").append(...settings.map((setting) => buildDial(setting, layer)));
  return module;
}

function buildDial({ name, label, ends, show, isTuned, toValue, toDial }, layer) {
  const dial = find("#dial").content.cloneNode(true);
  const input = dial.querySelector("input");
  const output = dial.querySelector("output");
  const { settings } = state.sounds[layer];
  const showValue = () => {
    output.textContent = show(settings[name]);
    input.setAttribute("aria-valuetext", output.textContent);
  };

  dial.querySelector(".name").textContent = label;
  [dial.querySelector(".from").textContent, dial.querySelector(".to").textContent] = ends;
  input.value = toDial ? toDial(settings[name]) : settings[name];
  showValue();
  dial.querySelector(".dial").classList.add(isTuned ? "knob" : "fader");
  if (isTuned) makeKnob(dial.querySelector(".control"), input);
  input.addEventListener("input", () => {
    settings[name] = toValue ? toValue(input.valueAsNumber) : input.valueAsNumber;
    showValue();
    showPython();
    if (state.sounds[layer].on) {
      whilePlaying(({ send }) => send(changeCommand(layer, name, settings[name])));
    }
  });
  return dial;
}

async function runCheck({ currentTarget: button }) {
  button.disabled = true;
  try {
    const [bytes, ...goldens] = await Promise.all([
      fetchBytes("timbrel.wasm"),
      ...["plumbing.json", "rain.json"].map(async (name) => (await fetch(name)).json()),
    ]);
    const matches = await Promise.all(goldens.map((golden) => matchesGolden(bytes, golden)));
    const speed = measureSpeed(bytes);
    showResults([
      ["Identical sound", matches.every(Boolean) ? "Yes" : "No, this is a bug"],
      ["Average block", `${speed.average.toFixed(4)} ms of 2.67`],
      ["Slowest block", `under ${speed.slowestUnder.toFixed(2)} ms of 2.67`],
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

find("#modules").append(...SOUNDS.map(buildModule));
showPython();
playButton.addEventListener("click", play);
stopButton.addEventListener("click", stop);
seedInput.addEventListener("change", () => {
  if (seedInput.reportValidity()) state.seed = seedInput.valueAsNumber;
  showPython();
});
find("#copy").addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(pythonFor(state));
    find("#copied").textContent = "Copied";
  } catch {
    find("#copied").textContent = "Select the code to copy it";
  }
});
find("#run").addEventListener("click", runCheck);
runMeters(find("#scope"), find("#spectrum"), () => ({
  analyser,
  holdWave: find("#hold").checked,
  showPeaks: find("#peaks").checked,
}));
