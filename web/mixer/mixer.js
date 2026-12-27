// The mixer: tap sounds, set how loud each is, and fall asleep.
import { createPlayer } from "../player.js";
import {
  SOUNDS,
  changeCommand,
  linkFor,
  masterCommand,
  soundCommands,
  startCommands,
  stateFromLink,
} from "../sounds.js";
import { fadeOut } from "./fade.js";
import { forget, readSaved, save } from "./saved.js";

/**
 * The ten sounds to fall asleep to, in the order of the tiles. White noise and Tone have none. A new
 * sound needs its name here, a drawing in icons.svg and a color in mixer.css.
 */
const TILES = ["rain", "surf", "stream", "wind", "fire", "crickets", "chimes", "drone", "fan", "brown_noise"];
/** Minutes until silence. 0 plays on. */
const TIMERS = [0, 15, 30, 60, 90];

const find = (selector) => document.querySelector(selector);
const fill = (template) => find(template).content.cloneNode(true).firstElementChild;

// A link opens somebody's mix. It replaces the one kept here only once it is played or changed.
const saved = readSaved();
const isLink = /[#&]v=/.test(location.hash);
const state = stateFromLink(isLink ? location.hash : (saved.mix ?? "#v=1"));
let minutes = TIMERS.includes(saved.minutes) ? saved.minutes : 0;
for (const sound of state.sounds) sound.on &&= TILES.includes(sound.name);

/** The sleep timer and the audio context, from when the speakers open until the sound stops. */
let playing;

const player = createPlayer({
  onChange() {
    if (!player.isPlaying) playing = undefined;
    showPlaying();
  },
  onProblem(message) {
    find("#problem").textContent = message;
  },
});

async function play() {
  keep();
  // Always another seed, so that no two nights are the same.
  const timbrel = await player.play(Date.now(), startCommands(state));
  if (!timbrel) return;
  const speakers = timbrel.output.context;
  // Someone may have paused and played again before this timer ends.
  const sleep = fadeOut(timbrel.output, () => playing?.sleep === sleep && player.stop());
  playing = { sleep, speakers };
  sleep.set(minutes);
  speakers.addEventListener("statechange", showPlaying);
  showPlaying();
}

const isAnyOn = () => state.sounds.some(({ on }) => on);

/** A phone call or another app can take the speakers away, and not every browser gives them back. */
const isHeld = () => playing !== undefined && playing.speakers.state !== "running";

function showPlaying() {
  const button = find("#play");
  button.querySelector("b").textContent = isHeld() ? "Resume" : player.isPlaying ? "Pause" : "Play";
  button.disabled = !isAnyOn();
  document.body.classList.toggle("playing", player.isPlaying && !isHeld());
  showTimeLeft();
}

function showTimeLeft() {
  const left = playing?.sleep.minutesLeft();
  find("#left").textContent =
    left === undefined ? "" : left > 1 ? `Silent in ${Math.ceil(left)} minutes` : "Fading out";
}

function showDeskLink() {
  find("#desk").href = `../${linkFor(state)}`;
}

function keep() {
  showDeskLink();
  save({ mix: linkFor(state), minutes });
  find("#forget").textContent = "Forget it";
  // The link has done its work. A reload should open what was kept last.
  if (location.hash) history.replaceState(null, "", location.pathname);
}

function addTile(name) {
  const layer = SOUNDS.findIndex((sound) => sound.name === name);
  const sound = state.sounds[layer];
  const tile = fill("#tile");
  const [button, volume] = [tile.querySelector("button"), tile.querySelector("input")];
  tile.style.setProperty("--color", `var(--${name.replace("_", "-")})`);
  tile.style.setProperty("--place", layer);
  tile.querySelector("use").setAttribute("href", `icons.svg#${name}`);
  tile.querySelector("span").textContent = SOUNDS[layer].label;
  volume.setAttribute("aria-label", `${SOUNDS[layer].label} volume`);
  volume.value = sound.settings.level;

  const showOn = () => {
    button.setAttribute("aria-pressed", String(sound.on));
    tile.classList.toggle("on", sound.on);
    volume.disabled = !sound.on;
  };
  button.addEventListener("click", () => {
    sound.on = !sound.on;
    showOn();
    keep();
    if (player.isPlaying && !isAnyOn()) player.stop();
    else if (player.isPlaying) player.send(...(sound.on ? soundCommands(state, layer) : [{ do: "stop", layer }]));
    else if (sound.on) play();
    showPlaying();
  });
  volume.addEventListener("input", () => {
    sound.settings.level = volume.valueAsNumber;
    keep();
    player.send(changeCommand(layer, "level", sound.settings.level));
  });
  showOn();
  find("#tiles").append(tile);
}

function addTimer(choice) {
  const label = fill("#choice");
  const input = label.querySelector("input");
  label.querySelector("span").textContent = choice === 0 ? "Off" : `${choice}`;
  input.setAttribute("aria-label", choice === 0 ? "Off" : `${choice} minutes`);
  input.checked = choice === minutes;
  // A click, because a tap on the choice already made starts it afresh. Arrow keys click too.
  input.addEventListener("click", () => {
    minutes = choice;
    keep();
    playing?.sleep.set(minutes);
    showTimeLeft();
  });
  find("#timer").append(label);
}

TILES.forEach(addTile);
TIMERS.forEach(addTimer);
find("#volume").value = state.master.volume;
find("#volume").addEventListener("input", ({ target }) => {
  state.master.volume = target.valueAsNumber;
  keep();
  player.send(masterCommand("volume", state.master.volume));
});
find("#play").addEventListener("click", () => (player.isPlaying && !isHeld() ? player.stop() : play()));
find("#forget").addEventListener("click", () => {
  forget();
  find("#forget").textContent = "Forgotten";
});
showDeskLink();
showPlaying();
setInterval(showTimeLeft, 5_000);
document.addEventListener("visibilitychange", () => {
  if (document.hidden || !isHeld()) return;
  // Hours after a phone call, picking up the phone must not wake anyone.
  if (playing.sleep.isOverdue()) player.stop();
  else play();
});
// So that an iPhone plays with its silent switch on.
if (navigator.audioSession) navigator.audioSession.type = "playback";
addEventListener("hashchange", () => location.reload());
navigator.serviceWorker?.register("offline.js").catch(() => {
  // Without it the page still works, but only online.
});
