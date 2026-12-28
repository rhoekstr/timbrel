# Timbrel build plan

Approved by Robert on December 26, 2026.

Timbrel is a Rust library that makes sound from code instead of playing recordings. This plan covers phases 0 to 2 in detail and the later phases only in outline. It treats the PRD as advice: most of it stands, and the changes are listed first.

**This repository holds the library and the console that tests it, and nothing else.** Robert decided this on December 27. Apps that use the library, such as the soundscape mixer, are projects of their own, with their own style, goals and repositories.

## What I would change in the PRD

### Order

**1. Leave the apps out.** The PRD plans a soundscape mixer and other apps beside the library. They are separate projects now. What stays here is what they would need from a library, such as a way to call it from Swift.

**2. Make the sounds before the file format.** The PRD wants both in phase 1. A format designed before three sounds exist will be a guess. So the sounds are written in plain Rust first. Once Robert is happy with them, the format is drawn out of what they turned out to need.

**3. Settle "five of ten" against "all of them".** The PRD's requirement says at least five sounds are described entirely by a file. Its file section says every built-in sound is. The plan: all ten load from files, and at least five need no building block made only for them.

### Design

**4. Read files where they are played.** The PRD bans allocation in the audio path but does not say where a web page parses its files. The first plan was a second copy of the engine that reads them outside the audio thread. It turned out not to be needed: the reader claims no memory, and a sound file takes it about 50 microseconds of the 2,667 that a block has. The page does run a second copy to check a file, so that a mistake is found before anything stops.

**5. Give every event its own seed.** An exact loop needs event 12 to sound the same on every pass, whatever else is playing. That only works if each event's randomness comes from its own number, and adding it later would change every sound. It goes in from the start.

**6. Use generators with 64 bits of state, one per layer.** A 32-bit generator repeats after 2^32 numbers. Eight stereo layers sharing one would repeat in about an hour and a half, which would break the "no repeats" promise.

**7. Test exact loops on the layer, not the final output.** The echo and limiter are shared and remember the past, so the finished mix may never repeat bit for bit even when every layer does.

**8. Say what "same seed, same sound" covers.** It covers the same seed, the same files and the same commands at the same sample. A slider moved by hand lands at a different moment each time. So every command carries a sample number and can be logged and replayed, which also makes bugs reproducible. For the same reason, thinning out voices on a slow phone is a logged command, never something the engine decides from the clock.

**9. Never let a NaN through.** WebAssembly does not promise the bits of a NaN, so one would break exact matching as well as the sound. Each layer is checked every block, and a bad one is silenced and counted in `broken_layers`.

**10. Write no sample-rate converter.** The page asks the browser for a 48,000 Hz audio context and Apple's audio engine converts on its side, so Timbrel never has to.

### Tests

**11. Read the listening test as a filter, not proof.** The pass mark is 5 of 15.

| How often the sound really fools people | Chance it passes |
| --- | --- |
| 10% | 1% |
| 20% | 16% |
| 30% | 48% |
| 40% | 78% |
| 50%, a perfect fake | 94% |

It rejects bad sounds well and says little about middling ones. A perfect set of seven would still lose at least one about a third of the time, so a near miss earns a retest, not removal. These figures assume independent answers, and three from one person are not quite that. Clips must also be matched for loudness, or people will judge that instead.

**12. "Four of five call it the same tune" is weak.** Guessing passes 19% of the time. Adding a few different tunes as decoys fixes it without needing more people.

**13. One Python build does not cover every Python.** It covers every ordinary version from 3.11, but not the free-threaded builds. Leave those out until someone asks.

## What I checked today

| Question | Result |
| --- | --- |
| Does Apple silicon match x86? | Yes in a small test: 10 minutes of noise, filter, decay and sine, bit for bit, including 11 million subnormal values. The x86 side ran under Rosetta, so phase 0 repeats this on real hardware |
| Does fusing a multiply and an add really break it? | Yes. The same code with fusing on gave different output |
| Can the compiler enforce the "own math only" rule? | Yes. Built without the standard library, Rust rejects `sin`, `exp`, `powf`, `sqrt` and `mul_add` on plain numbers. No discipline needed |
| Is the name free? | No package called `timbrel` on crates.io, PyPI or npm. Nothing is reserved yet |
| What does the first release on PyPI need? | Full addresses for the links in the README, because PyPI does not know where `docs/` is |

The first row covers a gap the PRD names, that nobody had compared an Apple chip.

## Where the repository is heading

Everything here exists but `crates/timbrel-c/`, which arrives with the phase that needs it. A crate, its web and Python versions and the console change together, so they share one repository.

```
crates/timbrel/        the engine: no dependencies, no standard library
  sounds/              the built-in sounds, the same kind of file people can write
  src/                 the reader of sound and scene files, the player, the mixer
crates/timbrel-wasm/   hand-written bridge, no wasm-bindgen
crates/timbrel-py/     PyO3 bindings
crates/timbrel-c/      C interface, which the Swift version will call
python/timbrel/        Python package and type hints
web/                   worklet, JavaScript interface, console
scenes/                example scenes
tests/golden/          expected fingerprints of rendered sound
docs/                  this plan, both file formats, reviews
.claude/agents/        instructions for reviewers, such as the one for the console's look
```

### Four decisions everything rests on

- **One fixed block of 128 samples inside the engine**, whatever size the host asks for. The result cannot depend on who is asking.
- **All memory is claimed at the start.** Adding a layer fills a slot that already exists.
- **Commands go in, samples come out.** The web, Python and Swift versions are thin and hold no sound logic.
- **Fingerprints guard the sound.** Each test render has a stored hash. Changing a sound on purpose means updating its hash in the same commit, so no sound changes by accident.

## How every phase ends

With a multi-agent hardening pass, as `CLAUDE.md` describes. The next phase does not start before its findings are dealt with and written up in [REVIEWS.md](REVIEWS.md).

## Phase 0: plumbing

| Step | Done when | Now |
| --- | --- | --- |
| 0.1 Workspace, license, working rules, tests on every push | An empty build passes on Linux, Mac and Windows | Done |
| 0.2 Own sine and random numbers | Accuracy is measured against the standard library and written down | Done. The sine is within 2.5e-7 |
| 0.3 Engine skeleton: commands, blocks, one tone, one noise | Code that allocates cannot ship | Done. The web build has no allocator to link |
| 0.4 Python package | `render()` returns samples and saves a WAV | Done |
| 0.5 Web bridge, worklet and test page | Both sounds play in Chrome, Firefox and Safari | Chrome checked. Firefox and Safari still to do. The console has replaced the test page |
| 0.6 Fingerprint check | Linux x86, Linux ARM, Apple silicon, Windows and WebAssembly give the same hash over 30 minutes | Done, on every push |
| 0.7 Slowest-block test page | Robert opens it on his own phone and we record the slowest block, not the average | Published at <https://timbrel.awrylabs.com/>. Waiting for Robert to run the check on his phone |

**Gate:** 0.6 is all green. If it can't be, stop and rethink before writing any sounds.

## Phase 1: ten sounds, and mixing them

Rain came first, so that Robert could judge one sound before the others copied its parts. It brought its own filters, exponent and drift. Crickets and brown noise followed. The mixer (1.2) is the part of the engine that puts each sound somewhere from left to right, near or far, in one echo they all share, under a limiter that keeps the whole mix from breaking up. The other building blocks came with the sounds that needed them.

**The order changed on December 26.** Robert asked for the remaining sounds to be built overnight, so that he can judge them all in one morning. So 1.5 now comes before 1.4, and the first listening stop covers all ten sounds instead of three. This also helps the file format: ten sounds say more about what it needs than three. At first each of them was plain Rust.

| Step | Done when |
| --- | --- |
| 1.1 Building blocks: noise colors, filters, envelopes, random timing, drift, voice pool | Each is tested for its spectrum or statistics, and for NaN and tiny values |
| 1.2 Mixer: gliding volume, left and right, distance, shared echo, limiter | Everything at full volume stays under the ceiling. No jumps on start, stop or change |
| 1.3 Rain, crickets and brown noise in plain Rust | Each one is on the console, below, and ready to hear |
| 1.5 Wind, surf, stream, fire, fan, drone and chimes in plain Rust | Each one is on the console and ready to hear. Done |
| **Listen 1** | **Robert says keep, change or drop for each. Done on December 27: he keeps all ten** |
| 1.4a Scene files: which sounds play together, and their settings | A file gives the same samples as the commands it stands for, in Rust, Python and the browser. Broken files give a clear message. The console saves and opens them. Done: see [the format](FORMAT.md) |
| 1.4b Sound files: how one sound is made | Every built-in sound is a file, read in the same way as one from outside. An app can add its own in Rust, Python and the browser, and the console has a box for it. Done: see [the format](SOUNDS.md) |
| 1.6 Eight-hour checks, run nightly | No clicks, NaNs, repeats or drift away from the settings. Done, in `crates/timbrel/tests/eight_hours.rs` |
| 1.7 Listening test page | Loudness-matched pairs in random order, with results saved to a file. Done: see [the listening test](LISTENING.md) |
| **Listen 2** | **Five people take the test. Robert judges noise, chimes and drone** |

**The console** replaces the plain test page. Robert asked for it on December 26: a page with a switch or knob for every setting the library has, play and stop, an oscilloscope, a spectrum analyzer with bouncing bars, and a readout of the Python code that makes the same sound. It began as an army field radio. Robert found that too harsh, so now it is the mixing desk of a punk studio: chipped enamel, a color for each sound, and a dingy placard for a name. Its lamps say whether it is on, whether there is a signal, whether the limiter is holding the mix back, which sounds are on, and whether the Python still matches. On a wide screen the left side has Play and Stop, the seed, the volume, space, key and scale of the whole mix, the screens, the Python and the links, and the right side has a box for each sound, with its dials and a switch that suits it. The two scroll separately, so the scope and the spectrum stay in view. The other two screens scroll with the Python. Phones and narrow windows have a layout of their own, with the first two screens pinned at the top unless the phone is on its side. Two more screens show the pitches of the last ten seconds or the last minute, and how loud the sound is in each ear. It is published at <https://timbrel.awrylabs.com/>. **No sound or setting is finished until it is on the console.** It is a workbench that shows everything.

**Links carry the settings.** Robert asked for this on December 26. "Copy link" puts the seed, the settings of the whole mix, and every switched-on sound after the `#`, a part of the address browsers never send to a server. A link never plays by itself, and values out of range are held to the range. It starts with a version number, so old links can still be understood if the format changes. A link keeps settings, not samples: if a sound is improved later, the same link plays the improved one. Robert decided on December 27 that Timbrel keeps no old versions of its sounds. When settings can bring an earlier one back, [this page](OLD-SOUNDS.md) says how.

**Scene files came before sound files.** Step 1.4 covers two kinds of file, and Robert asked to start on December 27. A scene names the sounds it wants, so it is small, useful at once, and ready to name sounds from files later. Sound files are the hard half: ten sounds with parts of their own have to be described without changing one bit. One reader, in the engine, serves Rust, Python and the browser, so they cannot disagree about a file. It claims no memory, and it runs before the first block, which is why change 4 above came out as it did.

**The engine knows no sound by name.** Robert decided this on December 27: the package should be made of sound files entirely, set up just as someone outside would provide them. So the engine has a small language of formulas, and all thirteen sounds are written in it. No sound has a building block made only for it. `add_sound` takes a file from anyone, and the built-in ones go through the same door. A file is checked in full before it plays, down to how long it could take, so a wrong one cannot stop the sound.

Moving them changed nine of the thirteen by rounding in the last bit, at most 1.8 parts in 10 million, which is 140 dB below the music. Tone, noise, brown noise and the fan are the same to the last bit. It also made them slower to work out, two to six times for most. Robert accepted both. Finding ways to make them quicker is worth trying in each review, and not essential: the heaviest mix of all takes a seventh of the time there is.

**To settle before the format reaches 1.0:** whether an app can ask for as much of a scene as this version understands, with a list of what was skipped. Today one mistake refuses the whole file, which is what catches a slip in spelling. An app that shares scenes will want this, and should help decide what it does.

**Recordings** for the listening test must be public domain or CC0. They stay out of the repository, with a list of sources and licenses in it.

**What the recordings already say.** Making the pairs meant measuring Timbrel against 21 real recordings, before anyone has listened. Each of these can be a change to a sound's file, once Robert has heard the pairs:

| Sound | Against the recordings |
| --- | --- |
| Wind | Too bright. Above 3,000 Hz it has 5 to 20 decibels more than any of the three, at every strength |
| Rain, stream | The balance of low and high is close, mostly within 3 decibels. But both are too even. In real ones, a few single drops and splashes in ten seconds stand 20 to 30 decibels above the rest, and ours stop at about 18 |
| Fire | The number of crackles can be matched. Real fires have more of a low roar, and their loudest cracks are sharper |
| Crickets | One recorded cricket has four pulses a chirp, about 50 milliseconds apart, twice a second. One of ours does nearly the same |
| Surf, fan | Close below 3,000 Hz. Ours are brighter above it than most of the recordings |

**Gate:** the PRD's phase 1 table, with the changes above.

## Phase 1b: loop or vary

Robert asked on December 27 to go on with the library, before his verdicts on the ten sounds. So this phase came ahead of step 1.4.

| Step | Done when |
| --- | --- |
| Patterns, shared key and chord, one plucked string | A pattern plays on a steady beat. Done: four short tunes, for eight strings and two bass strings |
| Exact loop | Passes 2 to 1,000 are identical on the layer, with no gap or click. Done for every sound that never repeats by itself |
| Three controls: melody, touch, timing | Each at 0 changes nothing. Changed notes always fit the chord. Done |
| Connected timing wiggle | The link between neighboring notes is measured. The beat holds for an hour. Done: a note is about 0.67 like the one before it, and none is more than 30 ms from its beat |
| **Listen 3** | **Robert compares no wiggle, unconnected and connected without knowing which is which** |

**A loop is not a recording.** The first plan was to record each loop as it played, at about 23 MB a minute. Instead a sound that loops starts over from the same seed each time round, and the end of one round fades into the start of the next over two seconds. The seed decides every sample, so the rounds are the same to the last bit, and nothing is stored. A loop lasts from 1 to 600 seconds, and while two rounds blend, that sound takes twice the work.

**Key and scale belong to the whole mix.** The drone used to have a key and the chimes a scale. Now `set_key` moves everything that plays notes, and `set_scale` picks the notes of the chimes and the strings, so they always agree. Links made before this still open with their key and scale.

**Timing** wanders the way a person's does. Six slow wanderings add up, the quickest new at each note and the slowest new every 32 notes, so a late note is mostly followed by late ones. The beat underneath never moves.

Left for later: several sets of strings that share a tempo and wander together, and tunes of your own. Tunes of your own need a place in a file.

## An engine in parts

Robert asked for this on December 27: an app that only needs simple sounds should not have to carry what music needs. This is where the room goes, in the web version:

| | Download, compressed | Memory |
| --- | --- | --- |
| All of it | 125 KB | 466 KB |
| The echo | 1 KB | 127 KB |
| Each of the 16 layers | 0 | 12 KB |
| Room for each of the 32 sounds | 0 | 3 KB |
| The files of the drone, chimes and strings | 2 KB | 0 |
| Scene files | 4 KB | 0 |
| The reader of sound files | 40 KB | 0 |
| Being built for speed, not size | 26 KB | 0 |
| **A small one:** 4 layers, 6 sounds, no echo, no scenes, built for size | **90 KB** | **114 KB** |

A page also needs room for the file that is being read and for work in progress. With those, all of it takes 704 KB of a page's memory, and the small one 320.

Music costs almost nothing yet, because its sounds are files as well. Notes, recordings and voices will cost far more, so the split came before them.

1. **What comes next stays outside the engine.** Notes, MusicXML, recordings and voices each get a crate of their own, and a web module of their own that a page loads only if it wants it. They may send commands and add sound files, as any app can. The engine never depends on them. This holds from the next phase on.
2. **An app chooses its parts when it builds.** Done: `echo`, `scenes`, `noises`, `nature` and `music` are Cargo features, all on unless switched off. An app with its own sounds can leave ours out.
3. **An app chooses its size.** Done: the type of an engine says how many layers and sounds there is room for, with 16 and 32 if it says nothing.
4. **Sounds made ready ahead of time,** so that an app which never reads a file can leave the reader out. This comes last, once the format holds still.

Every push builds the small one, holds it to 95 KB to download and 320 KB of memory, and compares its samples with the full one.

## Later: a realism round

Robert asked for this on December 26: collect real recordings of some of the sounds, and use something like an adversarial neural net to bring ours closer to them. It fits after phase 1, when sounds are files whose numbers a program can change.

1. **Collect recordings.** Public domain or CC0 only, matched for loudness, and from several places and microphones. They stay out of the repository, with a list of sources and licenses in it.
2. **Train a judge** to tell short clips of ours from real ones. Some recordings are held back, to show whether it learned the sound or only the microphone.
3. **Tune each sound against the judge.** A search changes the numbers in the sound's file, the judge is trained again on the result, and the two take turns. Where that stops helping, what the judge still hears says which part of the sound needs new code.
4. **Listen.** Robert compares before and after without knowing which is which. A net can be fooled in ways people are not, so his ears decide.

Only the tuned numbers ship, never the net. The engine stays small, and the same seed still gives the same bits.

## Phase 2: notes

An app sends notes, and Timbrel plays them on an instrument. A whole song is played with some feeling. MusicXML, which most notation programs write, can be read and written.

**A note is a command.** It has a pitch in hertz, a force from 0 to 1 and a length in seconds, and like every command it carries a sample number. Hertz, not the number of a key, so that any tuning works. A note whose end is not known yet, as from a keyboard under someone's hands, waits for live control in phase 4.

**An instrument is a sound file.** One more list in it, `note`, says what the sound does with a note. So an app can bring its own instruments, as it can bring its own sounds, and the engine learns one new thing instead of seven.

**The song stays outside the engine,** in a crate of its own, `timbrel-notes`, with a web module that a page loads only if it wants it. It reads songs and MusicXML, works out how each note should be played, and sends the engine commands. The engine never depends on it.

| Step | Done when |
| --- | --- |
| 2.1 Notes reach a sound: a command, and a `note` list in the file | A tune sent as notes plays the same in Rust, Python and the browser, and so many notes at once cannot hold up the sound. Done: see [instruments](SOUNDS.md#instruments) |
| 2.2 Seven instruments: plucked string, bell, electric piano, flute, soft pad, bass and simple drums | Each is a file, and has a box on the console with keys to play |
| **Listen 4** | **Robert says keep, change or drop for each** |
| 2.3 Songs: a file of notes in beats, with tempo, loudness, slurs and words | The same song file gives the same samples everywhere |
| 2.4 Expression: leaning into a phrase, slowing at the end, and the connected timing from phase 1b | It can be turned off and up. What the score asks for comes first |
| 2.5 MusicXML 4.0, read and written | Notes, ties, slurs, loudness and articulations survive a round trip. Anything that is left out is listed, never dropped in silence |
| **Listen 5** | **Ten people hear a piece played flat and played with expression. Most prefer the second** |

## Later phases

Recordings, live control, pictures and data, one voice, several voices, in the PRD's order. The C interface and the Swift version, which iPhone and Mac apps would need, are parked. Robert asked for that on December 27. The apps that will use them live elsewhere. Each gets its own short plan when it is next. Nothing for them is built early, with two exceptions that would be costly to add later: per-event seeds and commands stamped with a sample number.

## Main risks

| Risk | What this plan does about it |
| --- | --- |
| A sound works on paper and sounds fake | Robert listens to every sound before it becomes a file. Drop a sound rather than ship a bad one |
| It grows for a year and nothing ships | The library is public and the console is live, and each phase adds to both |
| Claude writes the sounds but cannot hear them | Spectra, statistics and clicks are measured. Realism is not, so the three listening stops are real gates |
| Phones drop out | Measure the slowest block on a real phone in phase 0, before any sound depends on it |
| The format is wrong for instruments | It stays at version 0 until phase 2 has used it |

## Packages

The engine has none. Python uses PyO3, built with maturin, and NumPy stays optional. Test-only tools are allowed but listed, and none reach a release.

## Still Robert's to decide

Each has a default, so none holds up the work.

| Question | Default | Needed by |
| --- | --- | --- |
| Who takes the listening test? | Five people with headphones, about 15 minutes each | Step 1.7 |
