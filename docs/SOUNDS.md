# The sound file

A sound file says how one sound is made. It is JSON with short formulas in it, and no recordings. **Every sound that comes with Timbrel is one of these files,** read in the same way as yours, so yours can do whatever they do. They are in [`crates/timbrel/sounds/`](../crates/timbrel/sounds), and they make good places to start.

This is a whole one:

```json
{
  "format": "timbrel-sound/0.1",
  "name": "distant_road",
  "settings": { "traffic": { "from": 0, "to": 1, "usual": 0.5 } },
  "play": ["out = 0.6 * traffic * smooth(noise(main), 300)"]
}
```

To try it, open the [console](https://timbrel.awrylabs.com/), find the box called Your own, switch it on, paste the file in and press Use it. Each setting gets a fader. In a program, give the file to an engine and then start the sound by its name:

```python
from pathlib import Path

from timbrel import Engine

engine = Engine(seed=7)
engine.add_sound(Path("distant_road.json").read_bytes())
engine.start(0, "distant_road", traffic=0.5, level=0.8)
engine.render(seconds=10).save("road.wav")
```

In JavaScript, `startTimbrel` in `web/timbrel.js` plays to the speakers:

```js
const audio = await startTimbrel();
audio.send({ do: "add_sound", file: text });
audio.send({ do: "start", layer: 0, sound: "distant_road", traffic: 0.5, level: 0.8 });
```

And in Rust:

```rust
engine.add_sound(bytes)?;
let settings = &[("traffic", 0.5)];
engine.schedule(0, Command::Start { layer: 0, sound: "distant_road", settings, level: 0.8 })?;
```

A [scene](FORMAT.md) can name your sound too, if the engine that opens it was given the file first.

**Timbrel reads one format,** version 0.1, and names it when it refuses another.

## One sound, line by line

This is the file that the box on the console starts with: an old refrigerator with something loose on top.

```json
{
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
```

- **`settings`** are what people can change. Their names mean their values in any formula.
- **`start`** runs once. `air` is a stream of random numbers of its own, for the noise, and `rattling` is a number to remember.
- **`update`** runs 750 times a second. It works out how likely a clink is on any one sample: up to 12 a second, at full rattle. `samples` is how many there are in a second, 48,000.
- **`often`** draws a random number on every sample, and starts a clink when the chance comes up.
- **`play`** makes the sound itself, sample by sample. `phase` goes round `hum` times a second, and `sine` turns that into a tone. The other two sines go round 2 and 5 times as fast, for the harmonics of a motor. `band` keeps the part of the noise between 150 and 700 hertz. What is in `out` at the end is what you hear.
- **`voices`** are parts that can sound several times at once. Each clink picks a pitch, a loudness and a place between your ears as it starts, and is over after a fifth of a second. `leak(0, fade, 1)` starts at 1 and fades, as anything that is struck does. `room` says that up to 8 can sound at once.

## The lists

| List | When it runs | What it is for |
| --- | --- | --- |
| `start` | Once | Numbers to remember, and streams |
| `update` | Every 64 samples, which is 750 times a second | Slow changes, and what starts when |
| `play` | On every sample | The sound |

Work out in `update` whatever does not have to change on every sample. It takes far less time.

There are three more, for things that happen now and then: `often`, `struck` and `note`. They come further down.

**What `start` names is remembered.** The other lists can use and change it, but `play` can only use it. What `update` names for the first time is worked out again each time, and `play` can use that too.

**What `play` names is a signal,** different on every sample. Only `play` can use it, and the `play` of any voice that is added after it.

**In `play`, a setting glides.** It takes a quarter of a second to reach a new value, so nothing clicks. In the other lists, and as the pitch or time of a filter, it is where that glide has got to. A setting with `"at_once": true` jumps instead, for things such as which tune to play. If a number from `update` sets how loud something is, write `glide(number)` in `play`.

## The whole file

| Name | What it is | |
| --- | --- | --- |
| `format` | Always `"timbrel-sound/0.1"` | Required |
| `name` | What commands and scenes call it. One with the name of a built-in sound takes its place in that engine. The console refuses those, because it has a box for each already | Required |
| `play` | A list that sets `out` | Required |
| `about` | Any text, for people | |
| `app` | Anything at all, for the program that wrote the file. Timbrel ignores it | |
| `loop` | `false` if starting over makes no sense, as for a steady tone. Then it has no `loop` setting | `true`, or `false` if it takes notes |
| `settings` | Up to 8. Each has `from` and `to`, which are whole numbers, and `usual`, a value to begin with. `at_once` and `about` are up to you | |
| `tables` | Lists of numbers that never change, by name: `"steps": [0, 3, 7]` | |
| `rows` | Rows of numbers that can change, by name, with how many each has: `"heights": 8`. They begin at 0 | |
| `rings` | How many `rings` there are, up to 16. See below | |
| `start`, `update` | Lists | |
| `struck` | A list for what happens at a set time, such as the steps of a tune. See below | |
| `often` | What happens by chance. `chance` is the name of a number, not a formula: how likely it is on any one sample, up to 1 in 32, or about 1,500 times a second. `do` is the list. `stream` names the stream that decides, if not `main`, and no noise can use that one. Names that are new in this list are forgotten when it ends | |
| `note` | What the sound does with a note that it is sent. See [Instruments](#instruments) | |
| `voices` | Up to 6 kinds | |

A name has up to 20 small letters, digits and underscores, and starts with a letter. Those that mean something already are taken, such as `start` or `key`, and for a setting also the words of commands, such as `level`, `pan`, `echo` and `loop`, and those of Python, such as `in`. A setting, a voice and a number to remember can never share a name.

## Lines

| Line | What it does |
| --- | --- |
| `speed = 2 * size` | Gives a number a name, or a new value |
| `speed += 0.1` | Adds to it |
| `heights[2] = 0.5` | Changes one number of a row, counted from 0 |
| `out += wave` | In the `play` of the sound: adds every `wave` that is sounding. Each kind of voice needs this once |
| `# anything` | A note to people |

Two objects can stand between the lines, with more lines inside:

```json
{ "when": "size > 0.5", "do": ["speed = 2"], "else": ["speed = 1"] }
{ "repeat": 4, "as": "n", "do": ["heights[n] = between(0, 1)"] }
```

`else` can be left out. `n` counts 0, 1, 2 and 3. A `repeat` goes up to 64 times, and not in `play`. **A name that is new inside one of these is gone when it ends,** so name it before, as in `speed = 0`. A condition cannot be a signal, and in the `play` of a voice there is no `when`. Use `if(...)` for both.

## Formulas

From what is done first to what is done last: brackets, `-` before a number, then `*` `/` `%`, then `+` `-`, then `<` `<=` `>` `>=` `==` `!=`, then `and`, then `or`. A comparison is 1 if it holds and 0 if not. Any number but 0 counts as true. Write numbers as `0.5`, not `.5` or `5e-1`. There is no `-=`, so write `+= -1`.

| | |
| --- | --- |
| `samples`, `updates` | How many there are in a second: 48,000 and 750 |
| `key`, `scale` | Those of the whole mix |
| `index` | In a voice: which of its kind it is, from 0 |

| Arithmetic | |
| --- | --- |
| `exp2(x)` | 2 to the power of `x`. Every step of 1 doubles it, which suits loudness and pitch |
| `abs(x)`, `sign(x)` | The size of `x`, and -1 or 1 |
| `whole(x)` | `x` without what is after the point |
| `min(a, b)`, `max(a, b)`, `clamp(x, low, high)` | |
| `if(condition, a, b)` | `a` if the condition holds, or else `b` |
| `ease(x)` | From 0 to 1 as `x` goes from 0 to 1, starting and ending gently |
| `sine(turns)` | A sine, where 1 is a whole turn |
| `fading(seconds)` | What to multiply by on each sample, to fade to about a third in that time. For `leak` |
| `table[x]`, `row[x]` | One number, counted from 0. What is after the point is dropped, and past the end it is the last. `x` cannot be a signal |

| Two ears | |
| --- | --- |
| `pair(left, right)` | One number for each ear. Any formula can work with pairs |
| `left(x)`, `right(x)`, `swap(x)` | One ear of a pair, or the pair the other way round |
| `place(x)` | How loud something is in each ear, from 0, all left, to 1, all right |

### Random numbers

They come from streams. The seed of the engine and the number of the layer decide every one of them, so the same sound comes out the same each time.

| | |
| --- | --- |
| `name = stream()` | A new stream of its own |
| `between(low, high)` | A random number, a new one each time |
| `drift(seconds, stream)` | Wanders between -1 and 1, with a new goal about that often. Only in `update` |
| `repeatable(count, which, stream)` | A random number from -1 to 1 that is the same each time for the same two whole numbers, as long as nothing else draws from its stream. For something that has to repeat exactly |

`between`, `drift` and `repeatable` use the stream that comes last in their brackets, or the usual one: `main`, or a voice's own if it was started `from` one. None of the three goes in `play`, and `drift` not in a `repeat`.

**Give each noise, each drift and each kind of event a stream of its own.** Then a change to one part leaves the others as they were. For noise it is a rule, and a voice that makes noise has to be started `from` a stream. Then it writes `noise()`.

### Notes

| | |
| --- | --- |
| `note(hertz, n)` | The pitch of note `n` of the scale, for a sound whose note 0 is at `hertz` in C. Every scale has 5 notes, so note 5 is an octave up. `note(261.626, 0)` is middle C, moved to the key. For lower notes, halve `hertz`: anything below note 0 is note 0 |
| `neighbor(n, root, which)` | Another note near `n`, from the chord that is built on the note `root`: the nearest if `which` is 0, the next if it is 1, and so on. If there are not that many, it is `n` |

### Signals

These work in `play` only. The pitches and times that they are given have to hold still between updates, so they cannot be signals. Settings and numbers from the other lists do, and pitches can be pairs.

| | |
| --- | --- |
| `noise(stream)` | White noise, different in each ear |
| `grains(noise)` | Turns noise into about 4,000 separate grains a second, for foam or leaves |
| `smooth(x, hertz)` | Keeps what is below `hertz`, gently |
| `band(x, low, high)` | Keeps what is between two pitches. A `1` after them makes the lower edge gentler |
| `ring(x, hertz, seconds)` | Rings at a pitch when `x` pushes it, and fades to about a third in that time. A fourth number gives it a push as it starts, if it is for one ear |
| `phase(turns)` | Goes round by `turns` on each sample. Write `phase(hertz / samples)`, and give it to `sine` or `turn` |
| `sine(phase)`, `sine(phase, 3)` | A tone, or its third harmonic |
| `turn(phase)` | How far round it is, from 0 to 1 |
| `tone(hertz)` | A sine that slides to each new pitch |
| `leak(x, keep)` | Adds `x` to what is left of the last sum, `keep` of it. A third number is what it starts from |
| `line(first, step)` | Starts at `first` and grows by `step` on each sample |
| `glide(x)` | Takes the steps out of a number from `update` |
| `touch(seconds)` | One soft push that is over after that time, for `rings` |
| `due` | How many samples are left until the next strike, or 0 |

## Voices

A voice has lists of its own: `start`, `struck`, `update`, `play` and `often`. It can use what the sound's `start` and `update` name, but not change it: `n = 1` in a voice makes an `n` of its own. Its first `update` can come up to 64 samples after its `start`, so name whatever its `play` needs in `start`.

| Name | What it is |
| --- | --- |
| `room` | How many can sound at once, up to 64. If all are busy, a new one is left out, and nothing says so. 1 if you leave it out |
| `with` | Names for the numbers that it is given as it starts |
| `rows`, `rings` | As above, for each voice |

| Line | What it does |
| --- | --- |
| `start drop` | Starts one that is free |
| `start drop(size = 2, gain = 0.1)` | Gives it all the numbers in its `with` |
| `start drop from stream()` | Gives it a stream of its own as well. Do this if it uses any random numbers |
| `start chime[3]`, `start all chime` | Starts that one, or every one. With `all` you can leave its numbers out until it is struck |
| `life = 0.5 * samples` | In a voice: it is over after this many samples. One with a `struck` list only falls silent, and can be struck again |
| `end` | In a voice: it is over now |

A voice that never says when it is over sounds until the sound itself stops, and keeps its place.

### Things that are struck

A string or a chime is not started again for every note. It is there all the time, and is struck. That is what `struck` is for: a list that runs when it happens. The sound itself can have one too, as a clock. This is a whole tune:

```json
{
  "format": "timbrel-sound/0.1",
  "name": "small_tune",
  "tables": { "tune": [0, 2, 4, 7, 5, 4, 2, 3] },
  "start": ["start all bar", "step = 0", "again after 0"],
  "struck": [
    "strike bar[step % 2](hertz = note(261.626, tune[step]))",
    "step = (step + 1) % 8",
    "again after 0.3 * samples"
  ],
  "play": ["out = pair(0, 0)", "out += bar"],
  "voices": {
    "bar": {
      "room": 2,
      "with": ["hertz"],
      "rings": 2,
      "struck": [
        "set_ring(0, hertz, 0.4, 0.3)",
        "set_ring(1, 4 * hertz, 0.1, 0.1)",
        "life = 4 * samples"
      ],
      "play": ["out = rings(touch(0.002))"]
    }
  }
}
```

Two bars take turns, so that one rings on while the other is struck.

| Line | What it does |
| --- | --- |
| `strike chime[3](hertz = 440, force = 1)` | Strikes one that is on, with new numbers for its `with` |
| `strike chime[3](hertz = 440, force = 1) after 480` | Strikes it that many samples later. The new numbers reach it at once, so let `struck` copy those that `play` uses. Only one strike can wait for each voice, and a second takes its place |
| `again after 0.5 * samples` | Runs the `struck` list of the sound or voice that says it, that many samples later. **It never runs by itself the first time,** so say this in `start` as well. While something is being struck, the shortest wait is 64 samples |

A strike also starts over each `leak`, `line`, `phase` and `touch` in the `play` of what is struck, and the push of a `ring`. The sound itself is no exception. If it has a `struck` list and a steady hum, make the hum with `tone`, or a `phase` would click at every step.

Metal, wood and strings ring at several pitches at once. `rings` holds up to 16 of them, which takes far less time than as many `ring`s:

| | |
| --- | --- |
| `"rings": 4` | How many there are |
| `set_ring(which, hertz, seconds, force)` | Sets one of them, counted from 0. They keep ringing while they change |
| `stop_rings()` | Silences them all |
| `rings(touch(0.002))` | In `play`: pushes them all, and is the sum of them. Use it once |

[`chimes.json`](../crates/timbrel/sounds/chimes.json) shows all of this in one short file.

## Instruments

A sound with a `note` list plays what it is sent, one note at a time. This is a small organ:

```json
{
  "format": "timbrel-sound/0.1",
  "name": "small_organ",
  "about": "The pipes of a small organ. It plays the notes that it is sent.",
  "note": {
    "with": ["hertz", "force", "seconds"],
    "do": ["start pipe(pitch = hertz, loud = force, held = seconds * samples)"]
  },
  "play": ["out = pair(0, 0)", "out += pipe"],
  "voices": {
    "pipe": {
      "room": 16,
      "with": ["pitch", "loud", "held"],
      "start": ["wind = 0", "life = held + 0.3 * samples"],
      "update": [
        "wind += 0.1 * (if(held > 0, loud, 0) - wind)",
        "held += -samples / updates"
      ],
      "play": [
        "air = phase(pitch / samples)",
        "wave = sine(air) + 0.4 * sine(air, 2) + 0.2 * sine(air, 3)",
        "out = 0.1 * glide(wind) * wave * place(0.5)"
      ]
    }
  }
}
```

And this plays an A on it, three seconds in:

```python
engine.start(0, "small_organ", level=0.8)
engine.play_note(0, 440, force=0.7, seconds=1.5, at=3 * 48_000)
```

In JavaScript that is `{ do: "play_note", layer: 0, hertz: 440, force: 0.7, seconds: 1.5, at: 144_000 }`, and in Rust `Command::PlayNote`. The pitch goes from 8 to 20,000 hertz, the force from 0 to 1 and the length from 0 to 600 seconds. Python uses 0.7 and 0.5 if you leave out the last two. JavaScript and Rust need them all.

**Send the start first.** A note for a silent layer is dropped, and nothing tells you. Up to 64 commands can wait, so send a long tune in parts, and render in between.

- **`with`** gives names to the numbers of the note, always in this order: its pitch in hertz, its force from 0 to 1, and how long it is held in seconds. Leave out the last ones if you have no use for them, as a drum has none for the length. Only `do` knows these names.
- **`do`** is a list like any other. It runs on the very sample that the note is meant for. Names that are new in it are forgotten when it ends. Here it starts a pipe. `held` counts down the samples that are left. Until it reaches 0, `wind` rises to the force of the note, and then it falls. `life` leaves 0.3 seconds for that, so no note clicks.
- **Start or strike a voice for each note.** A note does not start over a `leak` or a `phase` in the `play` of the sound itself.
- **It waits in silence.** Any other sound fades in over 1.5 seconds, unless `set_fade` changes that. One with `note` is there within 5 milliseconds. That still takes the edge off a drum that comes with the start, so send its first note 240 samples later or more.
- **It has no loop,** because each round would start without its notes.
- **The key and the scale do nothing here,** unless your formulas use them.
- **Mind the harmonics of high notes.** A `sine` above 24,000 hertz comes back as a lower, wrong pitch. The third harmonic does that from 8,000 up.

A string or a bell rings on when the next note comes, so give it several voices. With `start`, a note that finds them all busy is left out. With `strike`, let them take turns, and a note takes the voice that was struck longest ago. [`thumb_piano.json`](sounds/thumb_piano.json) does that.

All 64 commands that can wait may be notes for one sound, and come at once. So a `do` list has to be short. Each sum or change of a number is a step, counted each time that a `repeat` runs it, and so are those of the voices that it starts. A few hundred fit. With more, the file is refused with `there are too many steps to finish in time`.

On the console, a sound with `note` gets an octave of keys. To begin with one of Timbrel's twelve instruments, pick it under Start from in the last box, and press Use it.

## Make it sound right

- **Keep it quiet.** Most sounds here peak at a third of full loudness or less. The mix has a limiter, but one loud sound pushes the others down.
- **Nothing starts or stops at full loudness.** That clicks. Use `leak`, `ease` or `touch` at the start of a voice, and let it fade before its `life` is over.
- **Leave the volume, the place and the echo out.** Every sound has `level`, `pan`, `distance` and `echo` already. Only `distance` can be a setting of your own instead, as in rain, which loses its single drops as it moves away.
- **Real things are never the same twice.** Give each voice its own pitch and loudness, and let slow things `drift`.

## When something is wrong

Timbrel refuses the whole file and says why, such as `line 17: sky is not a stream`. What plays already goes on. A file that would take too long to work out is refused as well, so no file can hold up the sound. One that comes to a number that is no number, by dividing by 0 for example, is silenced as it plays, and counted in `broken_layers`.

| What | At most |
| --- | --- |
| The file | 65,536 bytes |
| Sounds in one engine | 32, or fewer if they are long: 19 as long as the strings. [A smaller engine](../README.md#make-it-smaller) has room for fewer. A built-in one that is not playing makes way |
| Numbers in one of the `rows`, turns of a `repeat`, and voices of one kind | 64 |
| Different numbers in the file, with its tables | About 220 |
| All numbers in its formulas, counting each time that one is written | About 2,000 |
| What all the voices remember together | About 1,400 numbers. A ring takes 6, so 12 voices can have 16 rings each, and 64 cannot |
| Names in `with` | 16, or 3 in `note` |
| Brackets inside each other | 11 |

**Adding a sound takes place in the audio itself,** and takes about a tenth of a millisecond, or up to one for a file that is as long as it can be. If you add one with the name of a sound that is playing, the one that plays stays as it is. To hear the new one, stop the layer, give it a second and a half to fade, and start it again.
