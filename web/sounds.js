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

const KEYS = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
const SCALES = ["Major", "Minor", "Hirajoshi", "Slendro"];

/** Where a sound is in the mix. Every sound has these, except any it already has among its settings. */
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
 * Add new sounds at the end: a sound's index is its layer, and the layer is part of what
 * the seed decides. Its color comes from its index too, in style.css.
 *
 * `name` matches the command in web/engine.js and in Python, and so does the name of
 * each setting. Dials run from 0 to 1. `toValue` turns a dial into a setting if the
 * two differ, and `toDial` turns it back. An amount gets a fader. Something you tune
 * gets a knob, marked `isTuned`. A setting runs from 0 to 1 unless it has a `range`. One
 * with no `ends`, the words at each end of its scale, gets a small knob beside the others.
 * `switchStyle` is the look of its on/off switch, one of its own that suits it, in style.css.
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
  {
    name: "wind",
    label: "Wind",
    switchStyle: "vane",
    settings: [
      { name: "strength", label: "Strength", ends: ["Breeze", "Gale"], value: 0.6, show: percent },
      { name: "gustiness", label: "Gusts", ends: ["Steady", "Gusty"], value: 0.6, show: percent },
      level(0.7),
    ],
  },
  {
    name: "surf",
    label: "Surf",
    switchStyle: "float",
    settings: [
      { name: "size", label: "Wave size", ends: ["Lapping", "Crashing"], value: 0.6, show: percent },
      level(0.7),
    ],
  },
  {
    name: "stream",
    label: "Stream",
    switchStyle: "spigot",
    settings: [
      { name: "flow", label: "Flow", ends: ["Trickle", "Rush"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "fire",
    label: "Fire",
    switchStyle: "burner",
    settings: [
      { name: "size", label: "Size", ends: ["Embers", "Bonfire"], value: 0.5, show: percent },
      { name: "crackle", label: "Crackle", ends: ["None", "Snapping"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "fan",
    label: "Fan",
    switchStyle: "rotor",
    settings: [
      { name: "speed", label: "Speed", ends: ["Low", "High"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "drone",
    label: "Drone",
    switchStyle: "stomp",
    settings: [
      {
        name: "key",
        label: "Key",
        value: 2,
        ...wholeNumbers(0, KEYS.length - 1),
        show: (key) => KEYS[key],
      },
      { name: "warmth", label: "Warmth", ends: ["Bright", "Mellow"], value: 0.4, show: percent },
      { name: "movement", label: "Movement", ends: ["Calm", "Restless"], value: 0.5, show: percent },
      level(0.6),
    ],
  },
  {
    name: "chimes",
    label: "Chimes",
    switchStyle: "bell",
    settings: [
      {
        name: "scale",
        label: "Scale",
        value: 2,
        ...wholeNumbers(0, SCALES.length - 1),
        show: (scale) => SCALES[scale],
      },
      { name: "pace", label: "Pace", ends: ["Now and then", "Windy"], value: 0.5, show: percent },
      { name: "size", label: "Size", ends: ["Chimes", "Bowls"], value: 0.2, show: percent },
      level(0.6),
    ],
  },
];

/** The settings in `PLACE` that the sound on `layer` does not already have. */
export function placeSettings(layer) {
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
      place: firstValues(placeSettings(layer)),
    })),
  };
}

/** Each name and value in `values` that is no longer the first one in `settings`. */
const changed = (settings, values) =>
  settings.filter(({ name, value }) => values[name] !== value).map(({ name }) => [name, values[name]]);

const startCommand = ({ name, settings }, layer) => ({ do: `start_${name}`, layer, ...settings });

/**
 * The commands that start the sound on `layer` and put it in its place. The layer may still be
 * fading out somewhere else, so this gives every place setting, changed or not.
 */
export function soundCommands({ sounds }, layer) {
  const moves = Object.entries(sounds[layer].place).map((move) => changeCommand(layer, ...move));
  return [startCommand(sounds[layer], layer), ...moves];
}

/** The commands that make the whole mix on a new engine, without any that would change nothing. */
export function startCommands({ master, sounds }) {
  return [
    ...changed(MASTER, master).map((change) => masterCommand(...change)),
    ...sounds.flatMap((sound, layer) => {
      if (!sound.on) return [];
      const moves = changed(placeSettings(layer), sound.place);
      return [startCommand(sound, layer), ...moves.map((move) => changeCommand(layer, ...move))];
    }),
  ];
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
  for (const [setting, value] of changed(MASTER, master)) words.set(setting, value);
  for (const [layer, { name, on, settings, place }] of sounds.entries()) {
    if (!on) continue;
    const moves = changed(placeSettings(layer), place);
    for (const [setting, value] of [...Object.entries(settings), ...moves]) {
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
    // Both are read before either is asked about, so that `||` cannot skip one.
    const hasSettings = readSettings(words, prefix, SOUNDS[layer].settings, sound.settings);
    const hasPlace = readSettings(words, prefix, placeSettings(layer), sound.place);
    sound.on = hasSettings || hasPlace;
  }
  return state;
}
