// Every sound and setting the console shows. Once the engine has a sound, an entry here puts it
// on the console. own.js makes one more entry, from a sound file that you write.

export const percent = (value) => `${Math.round(value * 100)}%`;
export const level = (value) => ({ name: "level", label: "Volume", ends: ["Off", "Full"], value, show: percent });
/** A dial that stops at each whole number. Links are rounded to one too. */
const wholeNumbers = (lowest, highest) => ({
  range: [lowest, highest],
  step: 1 / (highest - lowest),
  toValue: (dial) => Math.round(lowest + (highest - lowest) * dial),
  toDial: (value) => (value - lowest) / (highest - lowest),
});
/** A dial that picks one of these. */
const oneOf = (names) => ({
  ...wholeNumbers(0, names.length - 1),
  show: (index) => names[index],
});

const KEYS = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
const SCALES = ["Major", "Minor", "Hirajoshi", "Slendro"];
const TUNES = ["Porch", "Rowboat", "Stars", "Walk"];
const OWLS = ["Great horned", "Barred", "Saw-whet"];

/**
 * Where a sound is in the mix, and whether it repeats. Every sound has these, except any it
 * already has among its settings.
 */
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
  {
    name: "loop",
    label: "Loop",
    value: 0,
    ...wholeNumbers(0, 60),
    show: (seconds) => (seconds === 0 ? "Never" : `${seconds} s`),
  },
];

/** An octave of keys. */
export const NOTE_NAMES = ["C", "C sharp", "D", "D sharp", "E", "F", "F sharp", "G", "G sharp", "A", "A sharp", "B", "High C"];

/** How the keys of an instrument play a note. */
export const TOUCH = [
  {
    name: "octave",
    label: "Octave",
    value: 0,
    ...wholeNumbers(-3, 3),
    show: (octaves) => (octaves === 0 ? "Middle" : `${Math.abs(octaves)} ${octaves < 0 ? "down" : "up"}`),
  },
  { name: "force", label: "Force", ends: ["Soft", "Hard"], value: 0.7, show: percent },
  {
    name: "seconds",
    label: "Length",
    ends: ["Short", "Long"],
    value: 0.5,
    range: [0, 4],
    toValue: (dial) => Math.round(400 * dial) / 100,
    toDial: (seconds) => seconds / 4,
    show: (seconds) => `${seconds} s`,
  },
];

/** What the whole mix has. The engine starts with these values too. */
export const MASTER = [
  { name: "volume", label: "Volume", value: 1, show: percent },
  { name: "space", label: "Space", value: 0.5, show: percent },
  { name: "key", label: "Key", value: 0, ...oneOf(KEYS) },
  { name: "scale", label: "Scale", value: 0, ...oneOf(SCALES) },
];

/** How much the player of a song adds that is not written. */
export const EXPRESSION = {
  name: "expression",
  label: "Expression",
  value: 1,
  show: percent,
  toValue: (dial) => Math.round(200 * dial) / 100,
  toDial: (amount) => amount / 2,
};

/**
 * In the order of library.rs: sounds that play by themselves, then instruments. A sound's index
 * is its layer, and the layer is part of what the seed decides. Its color comes from its index
 * too, in style.css.
 *
 * `name` is what the sound is called in its file, and so is the name of each setting. Dials run
 * from 0 to 1. `toValue` turns a dial into a setting if the two differ, and `toDial` turns it
 * back. They move in hundredths unless they have a `step`. An amount gets a fader. Something you
 * tune gets a knob, marked `isTuned`. A setting runs from 0 to 1 unless it has a `range`. One
 * with no `ends`, the words at each end of its scale, gets a small knob beside the others. One
 * that `takesNotes` gets keys, and `touch` is how they play it at first, where that differs from
 * `TOUCH`. `drums` names what each key hits. One that `ringsOn` has no use for the length of a
 * note, so it has no dial for that. `switchStyle` is the look of its on/off switch, one of its
 * own that suits it, in style.css.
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
    hasLoop: false,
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
        show: String,
        ...wholeNumbers(1, 24),
      },
      {
        name: "temperature",
        label: "Warmth",
        ends: ["Cool", "Hot"],
        value: 20,
        show: (degrees) => `${degrees} °C`,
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
      { name: "pace", label: "Pace", ends: ["Now and then", "Windy"], value: 0.5, show: percent },
      { name: "size", label: "Size", ends: ["Chimes", "Bowls"], value: 0.2, show: percent },
      level(0.6),
    ],
  },
  {
    name: "strings",
    label: "Strings",
    switchStyle: "peg",
    settings: [
      { name: "tune", label: "Tune", value: 0, ...oneOf(TUNES) },
      {
        name: "tempo",
        label: "Tempo",
        value: 90,
        ...wholeNumbers(40, 200),
        show: (beats) => `${beats} bpm`,
      },
      { name: "melody", label: "Melody", ends: ["As written", "Wandering"], value: 0.3, show: percent },
      { name: "touch", label: "Touch", ends: ["Even", "Lively"], value: 0.4, show: percent },
      { name: "timing", label: "Timing", ends: ["Exact", "Loose"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "thunder",
    label: "Thunder",
    switchStyle: "blade",
    settings: [
      { name: "pace", label: "Pace", ends: ["Now and then", "Often"], value: 0.4, show: percent },
      { name: "nearness", label: "Nearness", ends: ["Far off", "Overhead"], value: 0.4, show: percent },
      level(0.8),
    ],
  },
  {
    name: "birds",
    label: "Birds",
    switchStyle: "cuckoo",
    settings: [
      { name: "count", label: "How many", ends: ["1", "12"], value: 5, show: String, ...wholeNumbers(1, 12) },
      { name: "pace", label: "Pace", ends: ["Now and then", "Dawn"], value: 0.5, show: percent },
      level(0.6),
    ],
  },
  {
    name: "frogs",
    label: "Frogs",
    switchStyle: "clicker",
    settings: [
      { name: "count", label: "How many", ends: ["1", "16"], value: 7, show: String, ...wholeNumbers(1, 16) },
      { name: "size", label: "Size", ends: ["Peepers", "Bullfrogs"], value: 0.35, show: percent },
      level(0.6),
    ],
  },
  {
    name: "owls",
    label: "Owls",
    switchStyle: "eyes",
    settings: [
      { name: "kind", label: "Kind", value: 0, ...oneOf(OWLS) },
      { name: "pace", label: "Pace", ends: ["Now and then", "Often"], value: 0.4, show: percent },
      level(0.5),
    ],
  },
  {
    name: "loons",
    label: "Loons",
    switchStyle: "choke",
    settings: [
      { name: "pace", label: "Pace", ends: ["Now and then", "Often"], value: 0.4, show: percent },
      { name: "laughter", label: "Laughter", ends: ["Wails", "Laughs"], value: 0.3, show: percent },
      level(0.5),
    ],
  },
  {
    name: "cicadas",
    label: "Cicadas",
    switchStyle: "zipper",
    settings: [
      { name: "count", label: "How many", ends: ["1", "12"], value: 5, show: String, ...wholeNumbers(1, 12) },
      { name: "heat", label: "Heat", ends: ["Mild", "Blazing"], value: 0.6, show: percent },
      level(0.5),
    ],
  },
  {
    name: "waterfall",
    label: "Waterfall",
    switchStyle: "sluice",
    settings: [
      { name: "size", label: "Size", ends: ["Small", "Great"], value: 0.5, show: percent },
      level(0.3),
    ],
  },
  {
    name: "tin_roof",
    label: "Tin roof",
    switchStyle: "shutter",
    settings: [
      { name: "intensity", label: "Intensity", ends: ["Few drops", "Drumming"], value: 0.45, show: percent },
      { name: "ringing", label: "Ringing", ends: ["Dull", "Rings"], value: 0.4, show: percent },
      level(0.4),
    ],
  },
  {
    name: "geyser",
    label: "Geyser",
    switchStyle: "whistle",
    settings: [
      { name: "power", label: "Power", ends: ["Steam", "Eruption"], value: 0.5, show: percent },
      level(0.4),
    ],
  },
  {
    name: "mud_pots",
    label: "Mud pots",
    switchStyle: "plunger",
    settings: [
      { name: "pace", label: "Pace", ends: ["Lazy", "Boiling"], value: 0.45, show: percent },
      { name: "thickness", label: "Thickness", ends: ["Thin", "Thick"], value: 0.5, show: percent },
      level(0.6),
    ],
  },
  {
    name: "drips",
    label: "Drips",
    switchStyle: "dropper",
    settings: [
      { name: "pace", label: "Pace", ends: ["Now and then", "Patter"], value: 0.4, show: percent },
      { name: "cave", label: "Cave", ends: ["Small", "Great hall"], value: 0.5, show: percent },
      level(0.6),
    ],
  },
  {
    name: "leaves",
    label: "Leaves",
    switchStyle: "leaf",
    settings: [
      { name: "breeze", label: "Breeze", ends: ["Still", "Restless"], value: 0.45, show: percent },
      { name: "dryness", label: "Dryness", ends: ["Green", "Dry"], value: 0.35, show: percent },
      level(0.7),
    ],
  },
  {
    name: "wolves",
    label: "Wolves",
    switchStyle: "moon",
    settings: [
      { name: "count", label: "How many", ends: ["1", "6"], value: 3, show: String, ...wholeNumbers(1, 6) },
      { name: "pace", label: "Pace", ends: ["Now and then", "Often"], value: 0.4, show: percent },
      level(0.4),
    ],
  },
  {
    name: "geese",
    label: "Geese",
    switchStyle: "horn",
    settings: [
      { name: "count", label: "How many", ends: ["1", "12"], value: 5, show: String, ...wholeNumbers(1, 12) },
      { name: "excitement", label: "Excitement", ends: ["Calm", "Take-off"], value: 0.4, show: percent },
      level(0.5),
    ],
  },
  {
    name: "ravens",
    label: "Ravens",
    switchStyle: "padlock",
    settings: [
      { name: "pace", label: "Pace", ends: ["Now and then", "Arguing"], value: 0.4, show: percent },
      { name: "hoarseness", label: "Hoarseness", ends: ["Clear", "Rasping"], value: 0.5, show: percent },
      level(0.5),
    ],
  },
  {
    name: "bees",
    label: "Bees",
    switchStyle: "comb",
    settings: [
      { name: "count", label: "How many", ends: ["1", "16"], value: 7, show: String, ...wholeNumbers(1, 16) },
      { name: "temper", label: "Temper", ends: ["Calm", "Angry"], value: 0.25, show: percent },
      level(0.4),
    ],
  },
  {
    name: "piano",
    label: "Piano",
    switchStyle: "pedal",
    takesNotes: true,
    settings: [
      { name: "brightness", label: "Brightness", ends: ["Soft", "Hard"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "electric_piano",
    label: "Electric piano",
    switchStyle: "tine",
    takesNotes: true,
    settings: [
      { name: "bark", label: "Bark", ends: ["Mellow", "Growling"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "organ",
    label: "Organ",
    switchStyle: "drawbar",
    takesNotes: true,
    settings: [
      { name: "stops", label: "Stops", ends: ["Flutes", "All of them"], value: 0.5, show: percent },
      { name: "turning", label: "Speaker", ends: ["Slow", "Spinning"], value: 0.3, show: percent },
      level(0.6),
    ],
  },
  {
    name: "guitar",
    label: "Guitar",
    switchStyle: "pickup",
    takesNotes: true,
    settings: [
      { name: "brightness", label: "Brightness", ends: ["Thumb", "Pick"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "bass",
    label: "Bass",
    switchStyle: "string",
    takesNotes: true,
    touch: { octave: -2 },
    settings: [
      { name: "brightness", label: "Brightness", ends: ["Thumb", "Pick"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "violin",
    label: "Violin",
    switchStyle: "bow",
    takesNotes: true,
    touch: { seconds: 1.5 },
    settings: [
      { name: "vibrato", label: "Vibrato", ends: ["None", "Wide"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "flute",
    label: "Flute",
    switchStyle: "cup",
    takesNotes: true,
    touch: { octave: 1, seconds: 1 },
    settings: [
      { name: "breath", label: "Breath", ends: ["Clean", "Windy"], value: 0.4, show: percent },
      level(0.7),
    ],
  },
  {
    name: "clarinet",
    label: "Clarinet",
    switchStyle: "reed",
    takesNotes: true,
    touch: { seconds: 1 },
    settings: [
      { name: "brightness", label: "Brightness", ends: ["Covered", "Reedy"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "bell",
    label: "Bell",
    switchStyle: "rope",
    takesNotes: true,
    ringsOn: true,
    settings: [
      { name: "brightness", label: "Hammer", ends: ["Felt", "Steel"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "marimba",
    label: "Marimba",
    switchStyle: "mallet",
    takesNotes: true,
    ringsOn: true,
    settings: [
      { name: "hardness", label: "Mallets", ends: ["Yarn", "Rubber"], value: 0.4, show: percent },
      level(0.8),
    ],
  },
  {
    name: "pad",
    label: "Pad",
    switchStyle: "pad",
    takesNotes: true,
    touch: { seconds: 4 },
    settings: [
      { name: "brightness", label: "Brightness", ends: ["Dark", "Glassy"], value: 0.5, show: percent },
      level(0.8),
    ],
  },
  {
    name: "drums",
    label: "Drums",
    switchStyle: "kick",
    takesNotes: true,
    ringsOn: true,
    // For each key. A black one plays the same as a white one beside it.
    drums: ["Kick", "Snare", "Hat", "Open", "Tom 1", "Tom 2"].flatMap((drum) => [drum, drum]).concat("Crash"),
    settings: [
      { name: "ring", label: "Ring", ends: ["Tight", "Loose"], value: 0.5, show: percent },
      level(0.8),
    ],
  },
  {
    name: "double_bass",
    label: "Double bass",
    switchStyle: "finger",
    takesNotes: true,
    touch: { octave: -2, seconds: 1.5 },
    settings: [
      { name: "brightness", label: "Finger", ends: ["Soft side", "Tip"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "cello",
    label: "Cello",
    switchStyle: "spike",
    takesNotes: true,
    touch: { octave: -1, seconds: 1.5 },
    settings: [
      { name: "vibrato", label: "Vibrato", ends: ["None", "Wide"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "trumpet",
    label: "Trumpet",
    switchStyle: "valve",
    takesNotes: true,
    touch: { seconds: 1 },
    settings: [
      { name: "brightness", label: "Brightness", ends: ["Covered", "Bold"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "trombone",
    label: "Trombone",
    switchStyle: "trombone",
    takesNotes: true,
    touch: { octave: -1, seconds: 1 },
    settings: [
      { name: "brightness", label: "Brightness", ends: ["Covered", "Bold"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "french_horn",
    label: "French horn",
    switchStyle: "rotary",
    takesNotes: true,
    touch: { octave: -1, seconds: 1.5 },
    settings: [
      { name: "brightness", label: "Brightness", ends: ["Covered", "Bold"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "tuba",
    label: "Tuba",
    switchStyle: "plug",
    takesNotes: true,
    touch: { octave: -2, seconds: 1 },
    settings: [
      { name: "brightness", label: "Brightness", ends: ["Covered", "Bold"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "oboe",
    label: "Oboe",
    switchStyle: "cane",
    takesNotes: true,
    touch: { seconds: 1 },
    settings: [
      { name: "vibrato", label: "Vibrato", ends: ["None", "Wide"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "saxophone",
    label: "Saxophone",
    switchStyle: "pearl",
    takesNotes: true,
    touch: { octave: -1, seconds: 1 },
    settings: [
      { name: "brightness", label: "Reed", ends: ["Mellow", "Bright"], value: 0.5, show: percent },
      { name: "vibrato", label: "Vibrato", ends: ["None", "Wide"], value: 0.5, show: percent },
      level(0.7),
    ],
  },
  {
    name: "timpani",
    label: "Timpani",
    switchStyle: "treadle",
    takesNotes: true,
    ringsOn: true,
    touch: { octave: -1 },
    settings: [
      { name: "hardness", label: "Mallets", ends: ["Felt", "Wood"], value: 0.5, show: percent },
      level(0.8),
    ],
  },
  {
    name: "marching_drums",
    label: "Marching drums",
    switchStyle: "strainer",
    takesNotes: true,
    ringsOn: true,
    // As above, two keys for each
    drums: ["Bass", "Snare", "Rim", "Tenor 1", "Tenor 2", "Choke"].flatMap((drum) => [drum, drum]).concat("Crash"),
    settings: [
      { name: "ring", label: "Ring", ends: ["Tight", "Loose"], value: 0.5, show: percent },
      level(0.8),
    ],
  },
];

/**
 * The settings in `PLACE` that a kind of sound does not already have. A plain tone has no loop,
 * because it repeats by itself, and neither has a sound that takes notes.
 */
export function placeSettings({ settings, takesNotes = false, hasLoop = !takesNotes }) {
  const skipped = settings.map(({ name }) => name);
  if (!hasLoop) skipped.push("loop");
  return PLACE.filter(({ name }) => !skipped.includes(name));
}

export const firstValues = (settings) => Object.fromEntries(settings.map(({ name, value }) => [name, value]));

/** What the console shows before anyone touches it. `own` is an entry from own.js, if any. */
export function firstState(own) {
  return {
    seed: 7,
    master: firstValues(MASTER),
    sounds: [...SOUNDS, ...(own ? [own] : [])].map((kind, index) => ({
      kind,
      layer: kind.layer ?? index,
      on: index === 0,
      settings: firstValues(kind.settings),
      place: firstValues(placeSettings(kind)),
      // Which key was the last, and how it is played. Only an instrument uses it.
      note: { key: 0, ...firstValues(TOUCH), ...kind.touch },
    })),
    // Its `text` is a song file, and `read` what `readSong` makes of it.
    song: { on: false, text: "", read: undefined },
  };
}

/** Each name and value in `values` that is no longer the first one in `settings`. */
const changed = (settings, values) =>
  settings.filter(({ name, value }) => values[name] !== value).map(({ name }) => [name, values[name]]);

const startCommand = ({ kind, layer, settings }) => ({ do: "start", layer, sound: kind.name, ...settings });

/**
 * The commands that start a sound and put it in its place. Its layer may still be fading out
 * somewhere else, so this gives every place setting, changed or not.
 */
export function soundCommands(sound) {
  const moves = Object.entries(sound.place).map((move) => changeCommand(sound.layer, ...move));
  return [startCommand(sound), ...moves, ...firstNote(sound)];
}

/** The commands that make the whole mix on a new engine, without any that would change nothing. */
export function startCommands({ master, sounds, song }) {
  const playing = sounds.filter(({ on }) => on);
  const isInSong = ({ kind }) => song.on && song.read.parts.some(({ sound }) => sound === kind.name);
  // A song can play your own sound, also while its box is off.
  const yours = sounds.filter((sound) => sound.kind.file && (sound.on || isInSong(sound)));
  return [
    ...yours.map(({ kind }) => ({ do: "add_sound", file: kind.file })),
    ...changed(MASTER, master).map((change) => masterCommand(...change)),
    ...playing.flatMap((sound) => {
      const moves = changed(placeSettings(sound.kind), sound.place);
      const placed = moves.map((move) => changeCommand(sound.layer, ...move));
      return [startCommand(sound), ...placed, ...firstNote(sound)];
    }),
    ...(song.on ? [songCommand(song)] : []),
  ];
}

/** The command that starts a song. */
export const songCommand = ({ read }) => ({ do: "play_song", song: read });

/** The command that moves one setting of a playing sound. */
export function changeCommand(layer, setting, value) {
  return setting === "level"
    ? { do: "set_level", layer, level: value }
    : { do: "set", layer, setting, value };
}

/** An instrument plays a note as it starts, so that its switch does something to hear. */
const firstNote = (sound) => (sound.kind.takesNotes ? [noteCommand(sound)] : []);

/** The command that plays the note that the keys and dials of a sound are set to. */
export function noteCommand({ layer, note: { key, octave, ...touch } }) {
  // Nine keys above middle C is the A of 440 hertz.
  const hertz = Math.round(44_000 * 2 ** (octave + (key - 9) / 12)) / 100;
  return { do: "play_note", layer, hertz, ...touch };
}

/** The command that moves one setting of the whole mix. */
export function masterCommand(setting, value) {
  return { do: `set_${setting}`, [setting]: value };
}

/** What the page calls the file of a song when it saves one. */
export const SONG_FILE = "song.json";

/** And of one saved as sheet music. */
export const SHEET_FILE = "song.musicxml";

/** What the page calls the file of a sound that you wrote, when it saves one. */
export const fileName = (name) => `${name}.json`;

function pythonLine({ do: action, layer, setting, value, sound, ...words }) {
  if (action === "add_sound") {
    return `engine.add_sound(Path("${fileName(JSON.parse(words.file).name)}").read_bytes())`;
  }
  if (action === "play_song") {
    return `engine.play_song(Path("${SONG_FILE}").read_text(encoding="utf-8"), layer=${words.song.parts[0].layer}, expression=${words.song.expression})`;
  }
  if (action === "set") return `engine.set(${layer}, "${setting}", ${value})`;
  if (layer === undefined) return `engine.${action}(${Object.values(words)})`;
  const named = Object.entries(words).map(([word, amount]) => `${word}=${amount}`);
  return `engine.${action}(${[layer, ...(sound ? [`"${sound}"`] : []), ...named].join(", ")})`;
}

/** The Python that makes the same sound, sample for sample. */
export function pythonFor(state) {
  const lines = startCommands(state).map(pythonLine);
  return [
    ...(lines.some((line) => line.includes("Path(")) ? ["from pathlib import Path", ""] : []),
    "from timbrel import Engine",
    "",
    `engine = Engine(seed=${state.seed})`,
    ...lines,
    ...([...state.sounds, state.song].some(({ on }) => on) ? [] : ["# Switch a sound on to see its code."]),
    "sound = engine.render(seconds=10)",
    'sound.save("timbrel.wav")',
  ].join("\n");
}

/**
 * The part of a web address after the #, which browsers never send to a server. It leaves out a
 * sound that you wrote, and any song, because whoever opens the link would not have the file.
 */
export function linkFor({ seed, master, sounds }) {
  const words = new URLSearchParams({ seed });
  for (const [setting, value] of changed(MASTER, master)) words.set(setting, value);
  for (const { kind, on, settings, place } of sounds) {
    if (!on || kind.file) continue;
    const moves = changed(placeSettings(kind), place);
    for (const [setting, value] of [...Object.entries(settings), ...moves]) {
      words.set(`${kind.name}.${setting}`, value);
    }
  }
  return `#${words}`;
}

/** The one format that the engine reads. docs/FORMAT.md describes it. */
const SCENE_FORMAT = "timbrel-scene/0.1";

/**
 * The text of a scene file with the same sound, sample for sample. It has every setting, so
 * that a new default never changes a scene that someone saved.
 */
export function sceneFor({ seed, master, sounds }) {
  const scene = {
    format: SCENE_FORMAT,
    seed,
    mix: master,
    sounds: sounds
      .filter(({ on }) => on)
      .map(({ kind, layer, settings, place }) => ({ sound: kind.name, layer, ...settings, ...place })),
  };
  return `${JSON.stringify(scene, null, 2)}\n`;
}

/**
 * The link that sets the console to a scene file, which the engine has already accepted, and
 * whether the console then plays exactly what the file says. Throws if it has no way to show it.
 * `own` is the sound that the page has a file for, if any.
 */
export function linkForScene(text, own) {
  const { seed, mix = {}, sounds: written } = JSON.parse(text);
  // Under a second means never. The dial would round it up to every second.
  const sounds = written.map((sound) => (sound.loop < 1 ? { ...sound, loop: 0 } : sound));
  const words = new URLSearchParams({ seed, ...mix });
  for (const { sound, layer: _, ...values } of sounds) {
    if (words.has(`${sound}.level`)) {
      throw new Error("it has the same sound twice, and this page has one box for each");
    }
    for (const [setting, value] of Object.entries(values)) words.set(`${sound}.${setting}`, value);
  }
  const link = `#${words}`;

  const state = stateFromLink(link, own);
  const isShown = (values, shown) => Object.entries(values).every(([name, value]) => shown[name] === value);
  const isExact =
    isShown(mix, state.master) &&
    sounds.every(({ sound, layer, ...values }, index) => {
      const shown = state.sounds.find((shown) => shown.layer === (layer ?? index));
      return shown?.kind.name === sound && isShown(values, { ...shown.settings, ...shown.place });
    });
  return { link, isExact };
}

/** Fills in `values` from the words of a link. Says whether the link had any of them. */
function readSettings(words, prefix, settings, values) {
  let hasAny = false;
  for (const { name, step, range: [lowest, highest] = [0, 1] } of settings) {
    const word = words.get(prefix + name);
    if (word === null) continue;
    hasAny = true;
    const value = Number.parseFloat(word);
    if (Number.isNaN(value)) continue;
    const held = Math.min(Math.max(value, lowest), highest);
    values[name] = step ? Math.round(held) : held;
  }
  return hasAny;
}

/**
 * The settings in a link, or the usual ones if it has no seed, as none of ours lacks one. Anyone can write a link, so
 * only names on the console are looked up, and every value is held to its range.
 */
export function stateFromLink(link, own) {
  const state = firstState(own);
  const words = new URLSearchParams(link.slice(1));
  if (!words.has("seed")) return state;

  const seed = Number(words.get("seed").trim() || NaN);
  if (Number.isSafeInteger(seed) && seed >= 0) state.seed = seed;
  readSettings(words, "", MASTER, state.master);
  for (const sound of state.sounds) {
    const prefix = `${sound.kind.name}.`;
    // Both are read before either is asked about, so that `||` cannot skip one.
    const hasSettings = readSettings(words, prefix, sound.kind.settings, sound.settings);
    const hasPlace = readSettings(words, prefix, placeSettings(sound.kind), sound.place);
    sound.on = hasSettings || hasPlace;
  }
  return state;
}
