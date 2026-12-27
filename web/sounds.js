// Every sound and setting the console shows. A new sound only needs an entry here.

const percent = (value) => `${Math.round(value * 100)}%`;
const level = (value) => ({ name: "level", label: "Volume", ends: ["Off", "Full"], value, show: percent });

/**
 * `name` matches the command in web/engine.js and in Python, and so does the name of
 * each setting. Dials run from 0 to 1. `toValue` turns a dial into a setting if the
 * two differ, and `toDial` turns it back. An amount gets a fader. Something you tune
 * gets a knob, marked `isTuned`.
 */
export const SOUNDS = [
  {
    name: "rain",
    label: "Rain",
    settings: [
      { name: "intensity", label: "Intensity", ends: ["Drizzle", "Downpour"], value: 0.45, show: percent },
      { name: "distance", label: "Distance", ends: ["All around", "Far away"], value: 0.1, show: percent },
      level(0.8),
    ],
  },
  { name: "noise", label: "Noise", settings: [level(0.1)] },
  {
    name: "tone",
    label: "Tone",
    settings: [
      {
        name: "hertz",
        label: "Pitch",
        ends: ["20 Hz", "20 kHz"],
        value: 220,
        isTuned: true,
        show: (hertz) => `${hertz} Hz`,
        // Each octave gets the same width, as it does to the ear.
        toValue: (dial) => Math.round(20 * 1000 ** dial),
        toDial: (hertz) => Math.log(hertz / 20) / Math.log(1000),
      },
      level(0.15),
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
    'engine.render(seconds=10).save("timbrel.wav")',
  ].join("\n");
}
