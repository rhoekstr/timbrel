# Contributing to Timbrel

Fixes, new sounds, clearer docs and reports of anything that sounds wrong are all welcome. This page says what fits, the rules the engine depends on, and how to check a change.

## What fits

- **Sounds and instruments.** Each one is a [sound file](docs/SOUNDS.md): settings and short formulas, with no recording in it. You can write one and try it on the [console](https://timbrel.awrylabs.com/) without building anything.
- **Fixes,** with a test that fails without the fix.
- **Docs** that are clearer, or closer to what the code does.
- **Speed.** Say what you measured, before and after, on which computer.

Please [open an issue](https://github.com/rhoekstr/timbrel/issues) before you start on something large, such as a port to another language or system, or a change to a file format.

What does not fit:

- **Recordings,** even free ones. Timbrel makes sound from code. If you compared a sound with recordings, list where they are and their licenses, as in [RECORDINGS.md](docs/RECORDINGS.md). Only recordings in the public domain or under CC0 are used.
- **Dependencies in the engine.** `crates/timbrel` has none.
- **Apps.** This repository holds the library and the console that tests it. An app that uses Timbrel is a project of its own.

Your contribution comes under the [Apache 2.0 license](LICENSE), like the rest.

## Build and check it

You need [Rust](https://rustup.rs), Node 22 and Python 3.11 or later. On Windows, use Git Bash.

```sh
./scripts/check.sh
```

This builds everything and runs what GitHub runs on every push. Python tools go into `.venv`, never into the Python that you already have. Two more commands help:

| To | Run |
| --- | --- |
| Open the console at <http://localhost:8000> | `python3 -m http.server --bind 127.0.0.1 --directory web/dist` |
| Time single blocks of sound | `cargo run --release --package timbrel --example speed` |

The README says [which folder does what](README.md#find-your-way-around).

## Rules for the engine

The same seed, files and commands give the same samples, down to the last bit, on every platform. Tests, loops and shared scenes all depend on that. Most of these rules protect it. The others protect ears.

- **Only our own math.** The system's `sin`, `exp`, `sqrt` and `mul_add` can differ between platforms. `crates/timbrel` does without the standard library, so the compiler refuses them.
- **Nothing that varies.** No relaxed SIMD, no flushing of tiny numbers to zero, and nothing read from the clock.
- **Fixed blocks.** The engine makes 128 samples at a time, at 48,000 a second, whatever the host asks for.
- **All memory is claimed at the start.** Rendering never allocates, locks, waits, reads files or logs. The WebAssembly build has no allocator, so code that allocates does not link there.
- **Every command has a sample number, and every event a seed of its own.** Then one more event does not change the others.
- **Every change of loudness glides,** because a jump is a click. So does every setting, unless its file says `at_once`, as for which tune to play.
- **A NaN never reaches the output.** Each layer is checked in every block, and a bad one falls silent.
- **No sound is special.** The built-in sounds are files like anyone else's, and the engine has no part made for only one of them.
- **Python and the web hold no sound logic.** Commands go in and samples come out. Songs, sheet music and recordings live outside the engine, and only send it commands and sound files.

### When a fingerprint changes

`tests/golden/` holds short pieces and the hash of their samples, and `tests/frere_jacques.sha256` is the hash of a song. If one fails, the sound has changed.

If you did not mean to change it, that is a bug. If you did, compare the old and new samples first. Then put the hash from the failing test into the file, in the same commit, and say in the message what changed and why.

## Add a sound

Write the file first and listen to it, on the console or in Python. [SOUNDS.md](docs/SOUNDS.md) takes you through one line by line. Then, to make it one of the built-in sounds:

1. Put the file in `crates/timbrel/sounds/`, and add it to the list in `crates/timbrel/src/library.rs`, with the line above it that names its group, such as `weather`. Sounds that play by themselves come before the instruments.
2. Test what makes it that sound in `crates/timbrel/tests/sounds/`, such as its pitch or how often it comes. An instrument goes in the lists in `instruments.rs` there. Any other sound also goes in `eight_hours.rs`, which looks for clicks and drift over a whole night. That one takes minutes, so `check.sh` leaves it out: run `cargo test --package timbrel --test eight_hours -- --ignored`.
3. Play it in a piece in `tests/golden/`. A new piece also goes in the list in `web/checks.js`, which is in the order of the alphabet.
4. Add it to the tables in `docs/BUILT_IN.md` and `docs/FORMAT.md`, in the same order as `library.rs`, and to the groups at the top of `crates/timbrel/src/lib.rs`.
5. Put it on the console, as below.
6. Change the counts, which no test checks: the sounds in the README, the changelog and `docs/DESIGN.md`, and the test pieces in `web/index.html`.

In the pull request, attach a clip of ten to twenty seconds, with one sound in each file. Numbers cannot tell whether a sound is real, so someone will listen before it goes in.

## The console

`web/` holds a page with a control for everything that the library can do. **A sound or setting is finished once it is there,** and the Python beside it does the same. For a new sound:

- Add an entry to `web/sounds.js`, in the same order as `library.rs`. Its box and its color come from that.
- Draw a switch that suits the sound, in `web/style.css`. It goes in the same place in the box as every other, and has a `switchStyle` that no other sound uses.
- Draw six stickers in a new row of `web/stickers.svg`, in the order of `sounds.js`. Move the rows below it down, and make the picture taller. No sticker appears twice on the page, and a test checks it.

The look is the battered mixing desk of a punk studio: chipped enamel in many colors, names on label tape, and stickers from bands that never existed. Worn and loud, never cute, with no wood grain and nothing military.

- **One style of control for each kind of action.** The list is at the top of `web/style.css`. The switches of the sounds are the exception.
- **Every lamp says something true.** None is there only to look good.
- **Dense, like real equipment.** Space groups things. It does not fill the page.
- **Easy to touch and read.** On a phone, whatever you tap is at least 44 pixels in size. Words are at least 12 pixels, with a contrast of at least 4.5 to 1.
- **Stickers and chipped paint never touch words or controls,** and nothing is cut off or scrolls sideways.
- **No server and no tracking.** What someone sets or pastes stays on their own computer.

A window narrower than 1,024 pixels gets the layout for phones. Try a change in a real browser in both layouts, with the sound on and off.

## Send a pull request

A good one:

- passes `./scripts/check.sh`,
- does one thing, in small commits with names such as `fix: …`, `feat: …` or `docs: …`,
- explains any fingerprint that changed,
- changes the docs along with the code, in plain words.

Before version 1.0.0, a better way simply replaces the old one. There is no need to keep old names or files working.
