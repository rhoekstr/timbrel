# Timbrel

A Rust library that makes sound from code instead of playing recordings.

**Early days.** Ten sounds are ready to try on [the console](https://timbrel.awrylabs.com/), which has a dial for every setting and shows the Python to match: rain, crickets, brown noise, wind, surf, a stream, a fire, a fan, a drone and chimes. Each one can sit left or right, near or far, in an echo from a small room to a valley. [The mixer](https://timbrel.awrylabs.com/mixer/) is a small page for bedtime, with a tile for each sound and a sleep timer. See [the plan](docs/PLAN.md).

- **Same seed, same sound.** Tests check that Python and WebAssembly give identical numbers on Linux, Mac and Windows.
- **Nothing loops.** Sound is made fresh as it plays.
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
engine.start_rain(0, intensity=0.45, distance=0.1, level=0.8)
engine.start_crickets(1, count=12, temperature=20, level=0.4)
engine.set(1, "pan", 0.4)
engine.set(1, "echo", 0.5)
engine.start_surf(2, size=0.6, level=0.5)
engine.set(2, "distance", 0.3)
engine.render(seconds=60).save("night.wav")
```

Or open the console at <http://localhost:8000>:

```sh
python3 -m http.server --bind 127.0.0.1 --directory web/dist
```

The mixer is at <http://localhost:8000/mixer/>. It keeps a copy of itself for offline use, so after you rebuild, an ordinary reload still shows the old page. Close all its tabs and open it again, or reload while holding Shift.

## Find your way around

| Folder | What it does |
| --- | --- |
| `crates/timbrel` | Makes every sound. Start here to change one |
| `crates/timbrel-py`, `python` | Lets Python send commands and receive samples |
| `crates/timbrel-wasm`, `web` | Does the same for a web page, and holds the console |
| `web/mixer` | The mixer page. `scripts/list-offline.mjs` lists what it keeps for offline use, on every build |
| `tests/golden` | Fingerprints that catch any change in the sound |

Run `./scripts/check.sh` again after a change.

Made by [Awry Labs](https://awrylabs.com). Licensed under [Apache 2.0](LICENSE).
