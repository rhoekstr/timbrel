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

/**
 * Add new sounds at the end: a sound's place is its layer, and the layer is part of what
 * the seed decides. Its color comes from its place too, in style.css.
 *
 * `name` matches the command in web/engine.js and in Python, and so does the name of
 * each setting. Dials run from 0 to 1. `toValue` turns a dial into a setting if the
 * two differ, and `toDial` turns it back. An amount gets a fader. Something you tune
 * gets a knob, marked `isTuned`. A setting runs from 0 to 1 unless it has a `range`.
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

/** What the console shows before anyone touches it. A sound's place is also its layer. */
export function firstState() {
  return {
    seed: 7,
    sounds: SOUNDS.map(({ name, settings }, index) => ({
      name,
      on: index === 0,
      settings: Object.fromEntries(settings.map((setting) => [setting.name, setting.value])),
    })),
  };
}

/** The command that starts the sound on `layer`. */
export function startCommand({ sounds }, layer) {
  const { name, settings } = sounds[layer];
  return { do: `start_${name}`, layer, ...settings };
}

/** The commands that start every sound that is switched on. */
export function startCommands(state) {
  return [...state.sounds.keys()]
    .filter((layer) => state.sounds[layer].on)
    .map((layer) => startCommand(state, layer));
}

/** The command that moves one setting of a playing sound. */
export function changeCommand(layer, setting, value) {
  return setting === "level"
    ? { do: "set_level", layer, level: value }
    : { do: "set", layer, setting, value };
}

/** The Python that makes the same sound, sample for sample. */
export function pythonFor(state) {
  const starts = startCommands(state).map(({ do: name, layer, ...settings }) => {
    const words = Object.entries(settings).map(([setting, value]) => `${setting}=${value}`);
    return `engine.${name}(${[layer, ...words].join(", ")})`;
  });
  return [
    "from timbrel import Engine",
    "",
    `engine = Engine(seed=${state.seed})`,
    ...(starts.length > 0 ? starts : ["# Switch a sound on to see its code."]),
    "sound = engine.render(seconds=10)",
    'sound.save("timbrel.wav")',
  ].join("\n");
}

/** Changes only if old links can no longer be read. New sounds and settings are fine. */
const LINK_VERSION = "1";

/** The part of a web address after the #, which browsers never send to a server. */
export function linkFor({ seed, sounds }) {
  const words = new URLSearchParams({ v: LINK_VERSION, seed });
  for (const { name, on, settings } of sounds) {
    if (!on) continue;
    for (const [setting, value] of Object.entries(settings)) words.set(`${name}.${setting}`, value);
  }
  return `#${words}`;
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
  for (const [layer, sound] of state.sounds.entries()) {
    sound.on = false;
    for (const { name, range: [lowest, highest] = [0, 1] } of SOUNDS[layer].settings) {
      const word = words.get(`${sound.name}.${name}`);
      if (word === null) continue;
      sound.on = true;
      const value = Number.parseFloat(word);
      if (!Number.isNaN(value)) {
        sound.settings[name] = Math.min(Math.max(value, lowest), highest);
      }
    }
  }
  return state;
}
