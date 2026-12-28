// A sound that you write yourself, as an entry like those in sounds.js.
import { SOUNDS, level, percent } from "./sounds.js";

/** The last layer, far from those that new sounds of Timbrel will take. */
const OWN_LAYER = 15;

/** What the box holds at first. docs/SOUNDS.md explains it line by line. */
export const FIRST_SOUND = `{
  "format": "timbrel-sound/0.1",
  "name": "old_fridge",
  "about": "An old refrigerator, and something on it that rattles.",
  "settings": {
    "hum": {
      "from": 40, "to": 120, "usual": 60,
      "about": "The pitch of its motor, in hertz."
    },
    "rattle": {
      "from": 0, "to": 1, "usual": 0.4,
      "about": "How often the rattle comes."
    }
  },
  "start": ["air = stream()", "rattling = 0"],
  "update": ["rattling = 12 * rattle * rattle / samples"],
  "often": { "chance": "rattling", "do": ["start clink from stream()"] },
  "play": [
    "# The motor: one tone, and two softer ones above it",
    "motor = phase(hum / samples)",
    "out = 0.2 * sine(motor)",
    "out += 0.08 * sine(motor, 2) + 0.03 * sine(motor, 5)",
    "# The air that it moves",
    "out += 0.15 * band(noise(air), 150, 700)",
    "out += clink"
  ],
  "voices": {
    "clink": {
      "room": 8,
      "start": [
        "hertz = between(1800, 2600)",
        "ears = between(0.02, 0.08) * place(between(0.5, 0.8))",
        "fade = fading(0.03)",
        "life = 0.2 * samples"
      ],
      "play": [
        "ringing = sine(phase(hertz / samples))",
        "out = leak(0, fade, 1) * ringing * ears"
      ]
    }
  }
}
`;

/** How the keys of the box play a note. Its pitch comes from the key. */
export const TOUCH = [
  { name: "force", label: "Force", ends: ["Soft", "Hard"], value: 0.7, show: percent },
  {
    name: "seconds",
    label: "Length",
    ends: ["Short", "Long"],
    value: 0.5,
    show: (seconds) => `${seconds} s`,
    toValue: (dial) => Math.round(dial * 400) / 100,
    toDial: (seconds) => seconds / 4,
  },
];

/** An octave of keys from middle C: what each is called, and its pitch in hertz. */
export const KEYS = ["C", "C sharp", "D", "D sharp", "E", "F", "F sharp", "G", "G sharp", "A", "A sharp", "B", "High C"].map(
  (name, index) => ({ name, hertz: Math.round(44_000 * 2 ** ((index - 9) / 12)) / 100 }),
);

/** "wave_size" as "Wave size" */
const labelFor = (name) => (name[0].toUpperCase() + name.slice(1)).replaceAll("_", " ");

/** A fader for a setting of a sound file, which says no more than its range. */
function dialFor([name, { from, to, usual }]) {
  return {
    name,
    label: labelFor(name),
    ends: [String(from), String(to)],
    value: usual,
    range: [from, to],
    show: String,
    // Four digits, so that the Python has short numbers.
    toValue: (dial) => Number((from + (to - from) * dial).toPrecision(4)),
    toDial: (value) => (value - from) / (to - from),
  };
}

/**
 * The entry for the text of a sound file, which the engine has already accepted. Throws if this
 * page has no room for it.
 */
export function ownSound(file) {
  const { name, settings = {}, note, loop = !note } = JSON.parse(file);
  if (SOUNDS.some((sound) => sound.name === name)) {
    throw new Error(`there is a box for ${name} already, so give yours another name`);
  }
  return {
    name,
    label: "Your own",
    switchStyle: "jack",
    layer: OWN_LAYER,
    hasLoop: loop,
    takesNotes: Boolean(note),
    file,
    settings: [...Object.entries(settings).map(dialFor), level(0.5)],
  };
}
