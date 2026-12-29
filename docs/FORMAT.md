# The scene file

A scene file says which sounds play together, and how. It is JSON, so any program can write one. It holds settings and never code or recordings. How one sound is made is a file of its own: [the sound file](SOUNDS.md).

```json
{
  "format": "timbrel-scene/0.1",
  "about": "Rain on a summer night, with crickets to one side.",
  "seed": 7,
  "mix": { "space": 0.3 },
  "sounds": [
    { "sound": "rain", "intensity": 0.45, "distance": 0.1, "level": 0.8 },
    { "sound": "crickets", "count": 12, "temperature": 20, "level": 0.4, "pan": 0.4, "echo": 0.5 }
  ]
}
```

All the sounds fade in together at the start, and play until the program stops. [`scenes/`](../scenes) has two files to start from.

| Language | Open a file with |
| --- | --- |
| Python | `Engine.open("night.json")`, or `Engine.from_scene(contents)` for bytes |
| JavaScript | `startTimbrel({ scene: text })` from `web/timbrel.js` for the speakers, or `Engine.fromScene(wasm, bytes)` from `web/engine.js` for samples |
| Rust | `Engine::new(0)`, and then `engine.open_scene(bytes)?` |

An engine [built without scenes](../README.md#make-it-smaller) cannot open these files.

**A scene can name sounds of your own.** Give their files as well: `Engine.open("night.json", sounds=[file])` in Python, `startTimbrel({ scene, sounds: [file] })` in JavaScript, or `add_sound` before `open_scene` in Rust. The scene holds only the name, so keep the two files together.

**The same file gives the same samples** in all three, on every platform. A scene keeps settings, not samples. To keep the exact sound, render it and save the WAV file.

**Timbrel reads one format,** version 0.1, and names it when it refuses another.

**To put a scene in a link,** encode the text of the file and give it to the same reader. The console's own links are shorter and only for the console.

## The whole file

| Name | What it is | |
| --- | --- | --- |
| `format` | Always `"timbrel-scene/0.1"` | Required |
| `seed` | A whole number from 0 to 9007199254740991. Another seed gives other raindrops | Required |
| `sounds` | A list of up to 64 sounds, or as many as the engine has layers. It can be empty | Required |
| `mix` | Settings of the whole mix | |
| `about` | Any text, for people. Timbrel ignores it | |
| `app` | Anything at all, for the program that wrote the file: a sleep timer, or sounds that are switched off. Timbrel ignores it | |

## The mix

| Name | Range | If left out |
| --- | --- | --- |
| `volume` | 0 to 1 | 1 |
| `space` | 0, a room, to 1, a valley: how long the echo lasts. Heard only on sounds with some `echo`, or some `distance` other than rain's own | 0.5 |
| `key` | 0 for C to 11 for B, in half steps. It moves the drone, the chimes and the strings | 0 |
| `scale` | 0 major, 1 minor, 2 hirajoshi, 3 slendro. It picks the notes of the chimes and the strings | 0 |

## Each sound

Every sound needs its `sound`, its `level` from 0 to 1, and all of its own settings:

| `sound` | Its own settings |
| --- | --- |
| `rain` | `intensity`, `distance` |
| `crickets` | `count` from 1 to 24, `temperature` from 10 to 35 °C |
| `brown_noise` | `brightness`, `swell` |
| `wind` | `strength`, `gustiness` |
| `surf` | `size` |
| `stream` | `flow` |
| `fire` | `size`, `crackle` |
| `fan` | `speed` |
| `drone` | `warmth`, `movement` |
| `chimes` | `pace`, `size` |
| `strings` | `tune` from 0 to 3, `tempo` from 40 to 200 beats a minute, `melody`, `touch`, `timing` |
| `thunder` | `pace`, `nearness` |
| `birds` | `count` from 1 to 12, `pace` |
| `frogs` | `count` from 1 to 16, `size` |
| `owls` | `kind` 0 great horned, 1 barred, 2 saw-whet, `pace` |
| `loons` | `pace`, `laughter` |
| `cicadas` | `count` from 1 to 12, `heat` |
| `waterfall` | `size` |
| `tin_roof` | `intensity`, `ringing` |
| `geyser` | `power` |
| `mud_pots` | `pace`, `thickness` |
| `drips` | `pace`, `cave` |
| `leaves` | `breeze`, `dryness` |
| `wolves` | `count` from 1 to 6, `pace` |
| `geese` | `count` from 1 to 12, `excitement` |
| `ravens` | `pace`, `hoarseness` |
| `bees` | `count` from 1 to 16, `temper` |
| `piano` | `brightness` |
| `electric_piano` | `bark` |
| `organ` | `stops`, `turning` |
| `guitar` | `brightness` |
| `bass` | `brightness` |
| `violin` | `vibrato` |
| `flute` | `breath` |
| `clarinet` | `brightness` |
| `bell` | `brightness` |
| `marimba` | `hardness` |
| `pad` | `brightness` |
| `drums` | `ring` |
| `double_bass` | `brightness` |
| `cello` | `vibrato` |
| `trumpet` | `brightness` |
| `trombone` | `brightness` |
| `french_horn` | `brightness` |
| `tuba` | `brightness` |
| `oboe` | `vibrato` |
| `saxophone` | `brightness`, `vibrato` |
| `timpani` | `hardness` |
| `marching_drums` | `ring` |
| `tone` | `hertz` from 20 to 20000 |
| `noise` | None |
| One of yours | Those in its file |

Those without a range here run from 0 to 1. The sound's own file has the range of each, and what it does. `kind`, `tune` and `scale` are rounded to a whole number, and everything else can have a fraction. Turn the dials on the [console](https://timbrel.awrylabs.com/) to hear what each does. Its Python shows their names as they are written here.

Any sound can also have these:

| Name | Range | If left out |
| --- | --- | --- |
| `pan` | -1, left, to 1, right | 0 |
| `distance` | 0, close, to 1, far away. Rain has its own, above | 0 |
| `echo` | 0 to 1 | 0 |
| `loop` | How many seconds until it starts over, from 1 to 600. Under 1, it never does. A tone has none, and neither has a sound that takes notes | 0 |
| `layer` | A whole number from 0 to 63, or to one less than the engine has layers. No two sounds can share one, so give every sound a layer, or none | Its place in the list, from 0 |

**A scene has no notes.** It can name a sound that [takes them](SOUNDS.md#instruments), which then waits in silence until your program sends some.

**Loop strings** for a whole number of rounds, or the beat will jump. A round lasts 480 / `tempo` seconds.

**The layer** is the number that commands use once the scene plays, as in `engine.set(1, "pan", 0.4)`. With the seed, it also decides a sound's random numbers: rain on another layer is the same rain with other drops.

## On the console

Save scene writes every setting of the sounds that are on. Open scene sets the dials from a file, with a few limits:

- There is one box for each sound, so it refuses a scene that has a sound twice.
- A sound of your own has to be in use in its box, which holds one.
- Each sound has a layer of its own there, so a file with other layers gets other drops and chirps.
- Loops stop at 60 seconds, and some dials stop only at whole numbers.
- `about` and `app` are gone if you save again.

It says so when what you hear will differ from the file.

## When something is wrong

Timbrel refuses the whole file and says what to fix, such as `line 7: intensity must be from 0 to 1`. A name that it does not know, or one that is there twice, is a mistake too, so a slip in spelling cannot pass unseen. A file can have 65536 bytes at most. A full one needs about 6500.
