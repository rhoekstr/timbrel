// Every sound and setting the console shows. Once the engine and web/engine.js know a
// sound, an entry here puts it on the console.

const percent = (value) => `${Math.round(value * 100)}%`;
const level = (value) => ({ name: "level", label: "Volume", ends: ["Off", "Full"], value, show: percent });
/** A dial that stops at each whole number. */
const wholeNumbers = (lowest, highest) => ({
  range: [lowest, highest],
  toValue: (dial) => Math.round(lowest + (highest - lowest) * dial),
  toDial: (value) => (value - lowest) / (highest - lowest),
});

/** Where a sound is. Every sound has these, except any it already has among its settings. */
const PLACE = [
  {
    name: "pan",
    label: "Pan",
    value: 0,
    range: [-1, 1],
    show: (pan) => (pan === 0 ? "Middle" : `${percent(Math.abs(pan))} ${pan < 0 ? "left" : "right"}`),
    // Rounded, so that the Python has short numbers.
    toValue: (dial) => Math.round((2 * dial - 1) * 100) / 100,
    toDial: (pan) => (pan + 1) / 2,
  },
  { name: "distance", label: "Distance", value: 0, show: percent },
  { name: "echo", label: "Echo", value: 0, show: percent },
];

/** What the whole mix has. The engine starts with these values too. */
export const MASTER = [
  { name: "volume", label: "Volume", value: 1, show: percent },
  { name: "space", label: "Space", value: 0.5, show: percent },
];

/**
 * Add new sounds at the end: a sound's place is its layer, and the layer is part of what
 * the seed decides. Its color comes from its place too, in style.css.
 *
 * `name` matches the command in web/engine.js and in Python, and so does the name of
 * each setting. Dials run from 0 to 1. `toValue` turns a dial into a setting if the
 * two differ, and `toDial` turns it back. An amount gets a fader. Something you tune
 * gets a knob, marked `isTuned`. A setting runs from 0 to 1 unless it has a `range`. One
 * with no `ends`, the words at each end of its scale, gets a small knob.
 * `switchStyle` is the look of its on/off switch, whichever suits the sound: a `lever`,
 * a `rocker`, a `latch`, a `chain` or a `breaker`.
 */
export const SOUNDS = [
  {
    name: "rain",
    label: "Rain",
    switchStyle: "lever",
    settings: [
      { name: "intensity", label: "Intensity", ends: ["Drizzle", "Downpour"], value: 0.45, show: percent },
      { name: "distance", label: "Distance", ends: ["All around", "Far away"], value: 0.1, show: percent },
      level(0.8),
    ],
  },
  { name: "noise", label: "White noise", switchStyle: "rocker", settings: [level(0.1)] },
  {
    name: "tone",
    label: "Tone",
    switchStyle: "latch",
    settings: [
      {
        name: "hertz",
        label: "Pitch",
        ends: ["20 Hz", "20 kHz"],
        value: 224,
        isTuned: true,
        range: [20, 20_000],
        show: (hertz) => `${Math.round(hertz)} Hz`,
        // Each octave gets the same width, as it does to the ear.
        toValue: (dial) => Math.round(20 * 1000 ** dial),
        toDial: (hertz) => Math.log(hertz / 20) / Math.log(1000),
      },
      level(0.15),
    ],
  },
  {
    name: "crickets",
    label: "Crickets",
    switchStyle: "chain",
    settings: [
      {
        name: "count",
        label: "How many",
        ends: ["1", "24"],
        value: 12,
        show: (count) => `${Math.round(count)}`,
        ...wholeNumbers(1, 24),
      },
      {
        name: "temperature",
        label: "Warmth",
        ends: ["Cool", "Hot"],
        value: 20,
        show: (degrees) => `${Math.round(degrees)} °C`,
        ...wholeNumbers(10, 35),
      },
      level(0.4),
    ],
  },
  {
    name: "brown_noise",
    label: "Brown noise",
    switchStyle: "breaker",
    settings: [
      { name: "brightness", label: "Brightness", ends: ["Deep", "Bright"], value: 0.3, show: percent },
      { name: "swell", label: "Swell", ends: ["Steady", "Waves"], value: 0, show: percent },
      level(0.4),
    ],
  },
];

/** The place settings that the sound on `layer` does not already have. */
export function placeOf(layer) {
  const taken = SOUNDS[layer].settings.map(({ name }) => name);
  return PLACE.filter(({ name }) => !taken.includes(name));
}

const firstValues = (settings) => Object.fromEntries(settings.map(({ name, value }) => [name, value]));

/** What the console shows before anyone touches it. A sound's index is also its layer. */
export function firstState() {
  return {
    seed: 7,
    master: firstValues(MASTER),
    sounds: SOUNDS.map(({ name, settings }, layer) => ({
      name,
      on: layer === 0,
      settings: firstValues(settings),
      place: firstValues(placeOf(layer)),
    })),
  };
}

/** The commands that start the sound on `layer` and put it in its place. */
export function startSound({ sounds }, layer) {
  const { name, settings, place } = sounds[layer];
  const moves = Object.entries(place).map(([setting, value]) => changeCommand(layer, setting, value));
  return [{ do: `start_${name}`, layer, ...settings }, ...moves];
}

/** The commands that make the whole mix, without any that would change nothing. */
export function startCommands(state) {
  const master = MASTER.filter(({ name, value }) => state.master[name] !== value).map(({ name }) =>
    masterCommand(name, state.master[name]),
  );
  const layers = [...state.sounds.keys()].filter((layer) => state.sounds[layer].on);
  const sounds = layers.flatMap((layer) => startSound(state, layer));
  return [...master, ...sounds.filter(({ do: action, value }) => action !== "set" || value !== 0)];
}

/** The command that moves one setting of a playing sound. */
export function changeCommand(layer, setting, value) {
  return setting === "level"
    ? { do: "set_level", layer, level: value }
    : { do: "set", layer, setting, value };
}

/** The command that moves one setting of the whole mix. */
export function masterCommand(setting, value) {
  return { do: `set_${setting}`, [setting]: value };
}

function pythonLine({ do: action, layer, setting, value, ...words }) {
  if (action === "set") return `engine.set(${layer}, "${setting}", ${value})`;
  if (layer === undefined) return `engine.${action}(${Object.values(words)})`;
  const named = Object.entries(words).map(([word, amount]) => `${word}=${amount}`);
  return `engine.${action}(${[layer, ...named].join(", ")})`;
}

/** The Python that makes the same sound, sample for sample. */
export function pythonFor(state) {
  return [
    "from timbrel import Engine",
    "",
    `engine = Engine(seed=${state.seed})`,
    ...startCommands(state).map(pythonLine),
    ...(state.sounds.some(({ on }) => on) ? [] : ["# Switch a sound on to see its code."]),
    "sound = engine.render(seconds=10)",
    'sound.save("timbrel.wav")',
  ].join("\n");
}

/** Changes only if old links can no longer be read. New sounds and settings are fine. */
const LINK_VERSION = "1";

/** The part of a web address after the #, which browsers never send to a server. */
export function linkFor({ seed, master, sounds }) {
  const words = new URLSearchParams({ v: LINK_VERSION, seed });
  for (const { name, value } of MASTER) {
    if (master[name] !== value) words.set(name, master[name]);
  }
  for (const { name, on, settings, place } of sounds) {
    if (!on) continue;
    const moved = Object.entries(place).filter(([, value]) => value !== 0);
    for (const [setting, value] of [...Object.entries(settings), ...moved]) {
      words.set(`${name}.${setting}`, value);
    }
  }
  return `#${words}`;
}

/** Fills in `values` from the words of a link. Says whether the link had any of them. */
function readSettings(words, prefix, settings, values) {
  let hasAny = false;
  for (const { name, range: [lowest, highest] = [0, 1] } of settings) {
    const word = words.get(prefix + name);
    if (word === null) continue;
    hasAny = true;
    const value = Number.parseFloat(word);
    if (!Number.isNaN(value)) values[name] = Math.min(Math.max(value, lowest), highest);
  }
  return hasAny;
}

/**
 * The settings in a link, or the usual ones if it has none. Anyone can write a link, so
 * only names on the console are looked up, and every value is held to its range.
 */
export function stateFromLink(link) {
  const state = firstState();
  const words = new URLSearchParams(link.slice(1));
  if (!words.has("v")) return state;

  const seed = Number(words.get("seed")?.trim() || NaN);
  if (Number.isSafeInteger(seed) && seed >= 0) state.seed = seed;
  readSettings(words, "", MASTER, state.master);
  for (const [layer, sound] of state.sounds.entries()) {
    const prefix = `${sound.name}.`;
    const isPlaced = readSettings(words, prefix, placeOf(layer), sound.place);
    sound.on = readSettings(words, prefix, SOUNDS[layer].settings, sound.settings) || isPlaced;
  }
  return state;
}
