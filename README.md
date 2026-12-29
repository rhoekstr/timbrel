# Timbrel

A Rust library that makes sound from code instead of playing recordings.

[Play with it](https://timbrel.awrylabs.com/) · [About the project](https://awrylabs.com/timbrel.html) · [Scene files](docs/FORMAT.md) · [Sound files](docs/SOUNDS.md) · [Songs](docs/SONGS.md) · [The listening test](docs/LISTENING.md) · [The plan](docs/PLAN.md)

**Early days.** Seventeen sounds and twelve instruments are ready to try on [the console](https://timbrel.awrylabs.com/), which has a dial for every setting and shows the Python to match: rain, crickets, brown noise, wind, surf, a stream, a fire, thunder, a fan, birds, frogs, owls, loons, cicadas, a drone, chimes and plucked strings. The instruments play the notes you send them: a piano, an electric piano, an organ, a guitar, a bass, a violin, a flute, a clarinet, a bell, a marimba, a pad and drums. The mixer places each one left or right, near or far, in an echo from a small room to a valley. See [the plan](docs/PLAN.md).

- **Same seed, same sound.** Tests check that Python and WebAssembly give identical numbers on Linux, Mac and Windows.
- **Add your own sounds.** Each sound is a short file of settings and formulas, read as the program runs. The built-in ones are the same kind of file as yours, with nothing that yours cannot have. [Here is how to write one](docs/SOUNDS.md), and the console has a box to try it in.
- **Loop or never repeat.** Sound is made fresh as it plays, so rain never repeats by itself. Any sound but a plain tone, or one that takes notes, can also loop, with the same samples each time before any echo. A sound can take notes, too, and play whatever a program sends it. And the strings can play a tune the same way every time or a little differently, like a person.
- **Take only what you need.** The echo, scene files and each group of sounds can be left out, and an engine can have fewer layers. The web version is 144 KB to download, or 94 for six sounds of weather and water.
- **Private by design.** No server, no tracking, no recordings.

## Try it

You need [Rust](https://rustup.rs), Node 22 and Python 3.11 or later. On Windows, use Git Bash.

```sh
./scripts/check.sh
```

That builds everything, runs every test, and puts the Python package in `.venv`. Then make a sound file with `.venv/bin/python`, or `.venv/Scripts/python` on Windows:

```python
from timbrel import Engine

engine = Engine(seed=7)
engine.start(0, "rain", intensity=0.45, distance=0.1, level=0.8)
engine.start(1, "crickets", count=12, temperature=20, level=0.4)
engine.set(1, "pan", 0.4)
engine.set(1, "echo", 0.5)
engine.start(2, "surf", size=0.6, level=0.5)
engine.set(2, "distance", 0.3)
engine.set(2, "loop", 45)
engine.render(seconds=60).save("night.wav")
```

An instrument waits for the notes you send it. Each has a pitch in hertz, a length, and the sample it starts on, 48,000 to a second:

```python
engine = Engine(seed=7)
engine.start(0, "piano", level=0.7)
for index, hertz in enumerate([261.63, 329.63, 392.0, 523.25]):
    engine.play_note(0, hertz, seconds=0.6, at=240 + index * 24_000)
engine.render(seconds=5).save("piano.wav")
```

A [song file](docs/SONGS.md) holds notes in beats, and the instruments that play them:

```python
from pathlib import Path

engine = Engine(seed=7)
song = Path("crates/timbrel-notes/songs/frere_jacques.json").read_text(encoding="utf-8")
engine.render(engine.play_song(song)).save("round.wav")
```

[Sheet music](docs/SONGS.md#sheet-music) from a notation program becomes a song too, if you save it as MusicXML.

A scene file holds the settings of a mix, and [the format](docs/FORMAT.md) is short. [`scenes/night.json`](scenes/night.json) is the mix from the start:

```python
Engine.open("scenes/night.json").render(seconds=60).save("night.wav")
```

Or open the console at <http://localhost:8000>:

```sh
python3 -m http.server --bind 127.0.0.1 --directory web/dist
```

The engine needs Chrome or Edge 91, Firefox 89 or Safari 16.4. The console looks right from Chrome or Edge 125, Firefox 121 and Safari 16.4.

## Make it smaller

`./scripts/build-small.sh` builds a web engine with four layers and the six sounds of weather and water, and nothing else. Change the names and numbers in it to suit your page. The result is `target/timbrel-small.wasm`. On your page, call it `timbrel.wasm` and put it beside `timbrel.js`, `worklet.js`, `song.js` and `engine.js` from `web/`. The console needs the full one. In Rust, the same choices are features in `Cargo.toml` and the type of the engine, such as `Engine::<4, 6>`. The help of the crate lists them: `cargo doc --open --package timbrel`.

What is left gives the same samples as in the full engine, except that nothing echoes if you leave out the echo. A test compares them on every push.

## Find your way around

| Folder | What it does |
| --- | --- |
| `crates/timbrel/sounds` | How each sound is made. Start here to change one |
| `crates/timbrel/src` | Reads those files and plays them |
| `crates/timbrel-notes` | Reads songs, and sends the engine their notes. The engine does not know it |
| `crates/timbrel-musicxml` | Turns sheet music into songs, and back |
| `crates/timbrel-py`, `python` | Lets Python send commands and receive samples |
| `crates/timbrel-wasm`, `crates/timbrel-notes-wasm`, `crates/timbrel-musicxml-wasm`, `web` | Does the same for a web page, and holds the console |
| `scenes` | Example scene files |
| `tests/golden` | Fingerprints that catch any change in the sound |

Run `./scripts/check.sh` again after a change.

Made by [Awry Labs](https://awrylabs.com). Licensed under [Apache 2.0](LICENSE).
