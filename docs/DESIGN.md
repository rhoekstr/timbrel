# Design and roadmap

Timbrel is a library that makes sound from code instead of playing recordings, and a [console](https://timbrel.awrylabs.com/) that tests it. Apps that use it are projects of their own. This page says why it is built the way it is, and what comes next.

## Four decisions everything rests on

- **One fixed block of 128 samples inside the engine,** whatever size the host asks for. The result cannot depend on who is asking.
- **All memory is claimed at the start.** Adding a layer fills a slot that already exists, so nothing has to wait for memory while sound is playing.
- **Commands go in, samples come out.** The web and Python versions are thin and hold no sound logic, so they cannot disagree.
- **Fingerprints guard the sound.** Each test piece has a stored hash of its samples. Changing a sound on purpose means updating its hash in the same commit, so no sound changes by accident.

## Same seed, same sound

The same seed, the same files and the same commands at the same samples give the same output, bit for bit, on Linux, Mac, Windows and in a browser. So a mix can be shared as a few lines of text, a loop can be exact without being stored, and a bug can be played again.

What that takes:

- **Our own math.** The sine of one system differs from another's in the last bits, and so does a multiplication fused with an addition. The engine is built without the standard library, so the compiler refuses both.
- **A seed for every event.** The twelfth raindrop sounds the same whatever else is playing. Generators have 64 bits of state, because one with 32 would repeat within hours.
- **A sample number on every command.** A slider moved by hand lands at a different moment each time, but its commands can be written down and played again. The engine never decides anything from the clock.
- **No NaN gets through.** WebAssembly does not promise which bits a NaN has. Each layer is checked in every block, and a bad one falls silent and is counted in `broken_layers`.

## Why it works this way

**Sounds are files, and the engine knows none by name.** A small language of formulas describes each one, and the built-in sounds go through the same door as [yours](SOUNDS.md). Formulas take longer to work out than Rust would. In exchange, anyone can add a sound without building anything, and a file is checked in full before it plays, even for how long it could take.

**A loop is not a recording.** A sound that loops starts over from the same seed each time, and the end of one round fades into the next over two seconds, or over half of a short loop. Nothing is stored. While two rounds blend, that sound takes twice the work.

**An instrument is a sound file too.** A note is a command with a pitch in hertz, a force and a length. Hertz, not the number of a key, so any tuning works.

**What is built on top stays outside the engine.** Songs and sheet music have crates of their own, and work with recordings is only in Python. They send commands and add sound files, as any app can, and the engine never depends on them.

**No sample-rate converter.** The engine makes 48,000 samples a second. A browser converts that if the speakers want something else.

## Size and speed

An app that only needs rain should not have to carry what music needs. Echo, scene files and each group of sounds can be left out, and the type of an engine says how many layers and sounds it has room for. In the web version:

| | Download, compressed | Memory |
| --- | --- | --- |
| All of it, with 64 layers | 152 KB | 871 KB |
| A small one: 4 layers, the 12 sounds of weather and water, room for 6 at a time, no echo or scenes | 98 KB | 96 KB |

A page also needs room for the file being read and for work in progress. With those, all of it takes 1,152 KB, and the small one 320. Most of the memory goes to the echo, 127 KB, and to the layers, 8 KB each. Most of the download that can go is the reader of sound files, about 40 KB, but every sound needs it for now. Every push builds both, checks the size of their downloads, and compares their samples.

A silent layer takes no time. This is how long a block takes on average in WebAssembly on an Apple M4, in microseconds, with a chord on every layer each half second. There are 2,667 to spend:

| Layers that play | 16 | 40 | 64 | 128 |
| --- | --- | --- | --- | --- |
| Eight instruments, mixed | 164 | 407 | 655 | 1,311 |
| Pads, the heaviest instrument | 306 | 762 | 1,229 | 2,438 |
| Rain | 84 | 210 | 337 | 669 |

Nobody has measured a phone yet, so an app for phones should play fewer.

## The listening test

[The listening test](LISTENING.md) asks people to tell a sound from a recording. A sound passes with 5 of 15 answers fooled. That rejects bad sounds well, and says little about middling ones:

| How often the sound really fools people | Chance it passes |
| --- | --- |
| 10% | 1% |
| 20% | 16% |
| 30% | 48% |
| 40% | 78% |
| 50%, a perfect fake | 94% |

So a near miss earns another test. These figures take each answer as independent, and three from one person are not quite that.

## Roadmap

**Working now:** 29 sounds and 22 instruments, nine of which still have to pass by ear, a mixer with one shared echo, exact loops, scene files, sound files, songs with expression, MusicXML in and out, and [fitting a sound to a recording](RECORDINGS.md).

**Next:**

- Ten sounds of nature are being made again, because they do not sound real enough yet: the tin roof, waterfall, drips, geyser, mud pots, leaves, wolves, geese, ravens and bees.
- The first release on PyPI, as an alpha.
- More songs in the public domain: classical, orchestral, marching band and swing.

**Later, in no promised order:**

- Songs from scans or photos of sheet music, saying which bars it is unsure of.
- Playing live, with notes whose end is not known yet.
- Sound from pictures and data.
- Voices.
- A version for Swift, through C, for iPhone and Mac apps.
- Sounds made ready ahead of time, so that an app that reads no files can leave the reader out.

**Not settled:** whether an app can ask for as much of a scene as its version understands. Today one mistake refuses the whole file, which catches a slip in spelling.

The file formats stay at version 0 until 1.0.0. Until then, a better way replaces the old one at once.
