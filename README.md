# Timbrel

Procedural audio in Rust, for Python and the web: rain, surf, birds, a piano, whole songs and sounds of your own, all made from code.

```sh
pip install "git+https://github.com/rhoekstr/timbrel"
```

Until the first release on PyPI, this builds it from GitHub in about half a minute. It needs Python 3.11 or later and [Rust](https://rustup.rs).

In Rust, run `cargo add --git https://github.com/rhoekstr/timbrel timbrel`. The help of the crate begins with [an example](https://github.com/rhoekstr/timbrel/blob/main/crates/timbrel/src/lib.rs).

```python
from timbrel import SAMPLE_RATE, Engine

engine = Engine(seed=7)
# Each sound has a layer of its own.
engine.start(0, "rain", intensity=0.45, level=0.8)
engine.start(1, "crickets", count=12, level=0.4)
engine.set(1, "pan", 0.4)  # From -1, left, to 1, right
# An instrument waits for notes, each with a pitch in hertz. `at` counts frames.
engine.start(2, "piano", level=0.7)
for index, hertz in enumerate([261.63, 329.63, 392.0, 523.25]):
    engine.play_note(2, hertz, seconds=0.9, at=(index + 2) * SAMPLE_RATE)
engine.render(seconds=30).save("night.wav")
```

| To | Start from |
| --- | --- |
| Mix sounds, and fade them in and out | [`mix_nature_sounds.py`](https://github.com/rhoekstr/timbrel/blob/main/examples/mix_nature_sounds.py) |
| Make a file that loops, as for a game | [`make_a_loop.py`](https://github.com/rhoekstr/timbrel/blob/main/examples/make_a_loop.py) |
| Play music | [`play_a_song.py`](https://github.com/rhoekstr/timbrel/blob/main/examples/play_a_song.py), and [the song file](https://github.com/rhoekstr/timbrel/blob/main/docs/SONGS.md), which can also come from sheet music |
| Make a sound of your own | [`make_a_new_sound.py`](https://github.com/rhoekstr/timbrel/blob/main/examples/make_a_new_sound.py), and [the sound file](https://github.com/rhoekstr/timbrel/blob/main/docs/SOUNDS.md) |
| Bring a sound closer to a recording | [From recordings to sounds](https://github.com/rhoekstr/timbrel/blob/main/docs/RECORDINGS.md) |
| Check the result by numbers instead of by ear | [`check_the_result.py`](https://github.com/rhoekstr/timbrel/blob/main/examples/check_the_result.py), which needs `pip install numpy` |

[What has changed](https://github.com/rhoekstr/timbrel/blob/main/CHANGELOG.md) · [Try the console in your browser](https://timbrel.awrylabs.com/), a page with a dial for every setting and the Python to match · [Every sound and its settings](https://github.com/rhoekstr/timbrel/blob/main/docs/BUILT_IN.md) · [Scene files](https://github.com/rhoekstr/timbrel/blob/main/docs/FORMAT.md) · [About the project](https://awrylabs.com/timbrel.html) · [The listening test](https://github.com/rhoekstr/timbrel/blob/main/docs/LISTENING.md) · [Design and roadmap](https://github.com/rhoekstr/timbrel/blob/main/docs/DESIGN.md)

**Alpha.** It has twenty-nine sounds and twenty-two instruments. Until 1.0.0, any update may change anything, so pin the commit that you use: `pip install "git+https://github.com/rhoekstr/timbrel@COMMIT"`, with its hash for `COMMIT`. Ten sounds are being remade to sound more real: the tin roof, waterfall, drips, geyser, mud pots, leaves, wolves, geese, ravens and bees. Nine of the instruments are still to be checked by ear.

## Good to know

- **Set the `level` of each sound to balance them.** At the same level, white noise is about 26 decibels louder than rain. [The list](https://github.com/rhoekstr/timbrel/blob/main/docs/BUILT_IN.md) says how loud each one is.
- **`at` counts frames:** 48,000 to a second, from the first one that the engine rendered. `render` goes on where the last call ended.
- **To save a file that loops,** give every sound that plays by itself the same `loop`, in whole seconds from 2 up. `render` one round and leave it out, because it fades in. Save the next one. Scene files work the same way.
- **`start` a sound first.** `set` changes one that is playing, and a silent layer ignores it.
- **Each layer plays one sound at a time.** Starting another there is ignored, and counted in `engine.refused_starts`. Take a free layer, or `stop` the first and wait for its fade: 1.5 seconds, or what `set_fade` says.
- **Thunder and animals choose their own moments.** For a sound at a moment that you choose, write one that takes notes, as the instruments do.
- **`save` writes a WAV file of 32-bit floats,** which Python's own `wave` module reads from Python 3.15 on. With NumPy installed, `render(...).numpy()` gives the samples, with a left and a right one in each row.

## Why

- **Same seed, same sound.** Tests check that Python and WebAssembly give identical numbers on Linux, Mac and Windows.
- **Add your own sounds.** Each sound is a short file of settings and formulas, read as the program runs. The built-in ones are the same kind of file, so yours can do all that they do. [Here is how to write one](https://github.com/rhoekstr/timbrel/blob/main/docs/SOUNDS.md), and the console has a box to try it in.
- **Loop or never repeat.** Sound is made fresh as it plays, so rain is new from one minute to the next. Every sound that plays by itself, except a plain tone, can also loop, with the same samples each time after the first, before any echo.
- **Play notes.** The instruments play whatever a program sends them, and a sound of yours can too. The strings can play a tune the same way every time or a little differently, like a person.
- **Take only what you need.** The echo, scene files and each group of sounds can be left out, and an engine can have fewer layers. The web version is 152 KB to download, or 98 for the twelve sounds of weather and water.
- **Private by design.** Everything runs on your own computer.

## Files

These two open files from the [repository](https://github.com/rhoekstr/timbrel), so run them in a copy of it. A [song file](https://github.com/rhoekstr/timbrel/blob/main/docs/SONGS.md) holds notes in beats, and the instruments that play them:

```python
from pathlib import Path

from timbrel import Engine

engine = Engine(seed=7)
song = Path("crates/timbrel-notes/songs/frere_jacques.json").read_text(encoding="utf-8")
engine.render(engine.play_song(song)).save("round.wav")
```

[Sheet music](https://github.com/rhoekstr/timbrel/blob/main/docs/SONGS.md#sheet-music) from a notation program becomes a song too, if you save it as MusicXML.

A scene file holds the settings of a mix, and [the format](https://github.com/rhoekstr/timbrel/blob/main/docs/FORMAT.md) is short:

```python
from timbrel import Engine

Engine.open("scenes/night.json").render(seconds=60).save("night.wav")
```

## Build it yourself

You need [Rust](https://rustup.rs), Node 22 and Python 3.11 or later. On Windows, use Git Bash.

```sh
git clone https://github.com/rhoekstr/timbrel
cd timbrel
./scripts/check.sh
```

That builds everything, runs every test, and puts the Python package in `.venv`. Then open the console at <http://localhost:8000>:

```sh
python3 -m http.server --bind 127.0.0.1 --directory web/dist
```

The engine is made for Chrome or Edge 91, Firefox 89 and Safari 16.4, or later. The console is made for Chrome or Edge 125, Firefox 121 and Safari 16.4, or later. Tested in Chrome.

## In a web page

Copy `timbrel.js`, `engine.js`, `worklet.js`, `song.js` and `timbrel.wasm` from `web/dist` into one folder of your site. Browsers allow sound after a click, so start it from a button:

```js
import { startTimbrel } from "./timbrel.js";

button.onclick = async () => {
  const timbrel = await startTimbrel({
    seed: 7,
    commands: [{ do: "start", layer: 0, sound: "rain", intensity: 0.45, level: 0.8 }],
  });
  timbrel.send({ do: "set", layer: 0, setting: "pan", value: -0.3 });
};
```

Songs need [a few files more](https://github.com/rhoekstr/timbrel/blob/main/docs/SONGS.md#in-a-web-page).

## Make it smaller

`./scripts/build-small.sh` builds a web engine with four layers, the twelve sounds of weather and water, and room for six of them at a time. It leaves out the echo and scene files. Change the names and numbers in it to suit your page. The result is `target/timbrel-small.wasm`. On your page, call it `timbrel.wasm` and put it beside `timbrel.js`, `worklet.js`, `song.js` and `engine.js` from `web/`. The console uses the full one. In Rust, the same choices are features in `Cargo.toml` and the type of the engine, such as `Engine::<4, 6>`. The help of the crate lists them: `cargo doc --open --package timbrel`.

What you keep gives the same samples as in the full engine, apart from an echo that you leave out. A test compares them on every push.

## Find your way around

| Folder | What it does |
| --- | --- |
| `crates/timbrel/sounds` | How each sound is made. Start here to change one |
| `crates/timbrel/src` | Reads those files and plays them |
| `crates/timbrel-notes` | Reads songs, and sends the engine their notes |
| `crates/timbrel-musicxml` | Turns sheet music into songs, and back |
| `crates/timbrel-py`, `python` | Lets Python send commands and receive samples |
| `crates/timbrel-wasm`, `crates/timbrel-notes-wasm`, `crates/timbrel-musicxml-wasm`, `web` | Does the same for a web page, and holds the console |
| `examples`, `scenes` | Programs and scene files to start from |
| `tests/golden` | Fingerprints that catch any change in the sound |

Run `./scripts/check.sh` again after a change. [CONTRIBUTING.md](https://github.com/rhoekstr/timbrel/blob/main/CONTRIBUTING.md) says what fits, the rules that the engine depends on, and how to add a sound.

Made by [Awry Labs](https://awrylabs.com). Licensed under [Apache 2.0](https://github.com/rhoekstr/timbrel/blob/main/LICENSE).
