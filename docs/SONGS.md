# Songs

A song file is a list of notes and the instruments that play them. It is JSON, so any editor can write one. This is a whole one:

```json
{
  "format": "timbrel-song/0.1",
  "title": "Three notes and a chord",
  "tempo": 120,
  "parts": [
    {
      "sound": "piano",
      "notes": [
        { "pitch": "C4" },
        { "pitch": "E4" },
        { "pitch": "G4" },
        { "pitch": "C4 E4 G4", "beats": 4 }
      ]
    }
  ]
}
```

To hear it in Python:

```python
from pathlib import Path
from timbrel import Engine

engine = Engine(seed=7)
song = Path("song.json").read_text(encoding="utf-8")
seconds = engine.play_song(song)
engine.render(seconds).save("song.wav")
```

[`frere_jacques.json`](../crates/timbrel-notes/songs/frere_jacques.json) is longer: a round for a piano, a flute and a clarinet, which slows down at the end.

The [console](https://timbrel.awrylabs.com/) has a box for songs at the end, with this one, two more, and a sheet to write your own on.

## The song

| Name | What it is |
| --- | --- |
| `format` | `"timbrel-song/0.1"` |
| `title` | What it is called. You can leave this out |
| `tempo` | Beats in a minute, from 10 to 1,000 |
| `tempo_changes` | A list of later tempos, in order, such as `[{ "at": 76, "tempo": 84 }]`. `at` counts beats from the start of the song, from 0 to 100,000. You can leave this out |
| `parts` | Those that play together |

## A part

| Name | What it is | If you leave it out |
| --- | --- | --- |
| `sound` | A sound that takes notes: one of the [built-in instruments](BUILT_IN.md), or [one of your own](SOUNDS.md#instruments) | |
| `notes` | What it plays, one after the other | |
| `level` | How loud it is, from 0 to 1 | 0.8 |
| `settings` | Any settings of the sound, and `pan`, `distance` and `echo`, such as `{ "brightness": 0.8, "pan": -0.4 }` | Each has its usual value |

Every part plays on a layer of its own, and an engine has 64. The first part takes the layer that you name, or 0, and each other the next. If one of them is busy, the song does not start. Until it ends they belong to it, so start nothing else there. After `engine.stop_songs()`, give them 1.5 seconds to fade.

Add a sound of your own with `engine.add_sound` before you play the song.

## A note

| Name | What it is | If you leave it out |
| --- | --- | --- |
| `pitch` | A letter from `C` to `B`, then one or two `#` or `b` if you need them, and an octave. `C4` is the middle C of a piano, and `A4` the A that orchestras tune to. A number of hertz works too, as in `"432.5"`. It can go from 8 to 20,000. Put spaces between the pitches of a chord | It is a rest |
| `beats` | How long it is. No note is held for longer than ten minutes | 1 |
| `at` | The beat at which it starts, counted from the start of the song | It follows the note before it in the list |
| `loudness` | `"ppp"`, `"pp"`, `"p"`, `"mp"`, `"mf"`, `"f"`, `"ff"` or `"fff"`, from the softest to the loudest. It stays until a later note in the list changes it | As before, and `"mf"` at first |
| `slur` | With `true`, the note is held for all of its beats, right up to the next, or three quarters if it is `staccato` as well. A note with no mark is held for nine tenths of its time | `false` |
| `staccato` | With `true`, the note is short: held for half of its beats, or three quarters if it has a `slur` or a `tenuto` as well | `false` |
| `tenuto` | With `true`, the note is held for all of its beats, though it is not tied to the next | `false` |
| `accent` | With `true`, the note is played harder than those around it, by about one step of loudness | `false` |
| `phrase` | With `true`, a new phrase starts here. See [expression](#expression) | The player finds the phrases of a part that marks none |
| `word` | What is sung to it. No sound can sing yet, so this makes no difference to what you hear | |

For two melodies on one instrument, use `at` to go back to where the second one starts.

## Expression

A person does not play like a clock, so a song adds a little that is not written:

- **It leans into each phrase,** which starts slowly, moves on in the middle and slows down again, and is loudest halfway. All parts keep the time of the first one.
- **It slows down before the last note,** over four beats. That is the last one of the first part that plays until the end. It does not if you change the tempo yourself in the eight beats before that note or later, or if the song has fewer than eight.
- **It wanders.** Each part is a few milliseconds early or late, and a little softer or louder, and changes slowly from note to note. Notes that start together in one part stay together. It is the same every time.

What you write comes first. Apart from the slowing at the end, a whole phrase is as long as you wrote it, and about as loud on average, unless that is already as loud as can be.

`expression` says how much of this there is, from 0 to 2. It is 1 if you leave it out, and with 0 every note comes exactly as it is written:

```python
engine = Engine(seed=7)
engine.play_song(song, expression=0)
```

If you mark no phrases in a part, the player looks for them: one ends after a rest, or after a note of two beats or more that is at least twice as long as the one before it. A phrase that it finds has at least four beats, except perhaps the last.

## Sheet music

Notation programs such as MuseScore, Finale, Sibelius and Dorico save sheet music as MusicXML. Timbrel reads it as a song, and writes a song as MusicXML:

```python
from pathlib import Path
from timbrel import Engine, read_score, write_score

song, left_out = read_score(Path("score.musicxml").read_text(encoding="utf-8"))
print("\n".join(left_out))
engine = Engine(seed=7)
engine.render(engine.play_song(song)).save("score.wav")

sheet, left_out = write_score(song)
Path("again.musicxml").write_text(sheet, encoding="utf-8")
```

`song` is a song file, so you can save it and change it by hand. On the console, Open song takes sheet music too, and Save sheet music writes it.

Save the score as uncompressed MusicXML in UTF-8, as most programs do. It ends in `.musicxml` or `.xml`. A file that ends in `.mxl` is compressed, and Timbrel does not open those.

**Both ways, these stay as they are:** the notes and how long they are, chords, voices, ties, slurs, staccato, tenuto, accents, loudness, changes of tempo, the words of the first verse, the volume and the place from left to right of each part.

**Reading also plays repeats with their endings,** and moves instruments that are not written as they sound, such as a clarinet in B flat, to where they do.

**`left_out` lists the rest, with its place.** From a sheet that is, for example, grace notes, trills, fermatas, pedals, jumps to a segno or a coda, and getting louder or softer little by little. From a song it is every setting but `pan`, where its phrases start, words on a rest, pitches below C0 or above B9, and any length that has to be rounded, by a ten-thousandth of a beat at most.

**An instrument that Timbrel does not have** gets the closest one, and `left_out` says which. A singer becomes a clarinet, because no sound can sing yet. To choose another, change `sound` in the song.

**Drums are written as drums:** each has its own line, and the number that other programs know it by. A part without pitches whose name speaks of a marching band or a drumline comes back as `marching_drums`, and any other as `drums`.

**A sheet can have up to 64 parts,** and 20,000 measures with its repeats. One part of a song can have 64 notes sound at once on a sheet, and `left_out` counts those beyond that.

**A song has no measures and no key,** so a sheet that Timbrel writes has four beats to a measure, and its sharps and flats stand beside the notes.

## What to know

- **The same song gives the same samples everywhere,** with the same seed.
- **It stays on for six seconds after its last note,** so that a piano can ring out, and then fades. That is why it lasts longer than its beats.
- **Up to 64 notes can start together.** If there are more, each 64 after the first come one block later than those before, which is 2.7 milliseconds.
- **If something is wrong, you are told what, and nothing plays.** You are also told where: the line, or the number of the note, the part or the tempo change.
- **A song can have up to 100,000 beats and 100,000 notes.** Every pitch of a chord counts as a note.

## In Rust

The crate [`timbrel-notes`](../crates/timbrel-notes/src/lib.rs) reads songs and plays them. It only sends the engine commands, as any app could, so an app without songs can leave it out.

[`timbrel-musicxml`](../crates/timbrel-musicxml/src/lib.rs) turns sheet music into songs and back. It is a crate of its own, so that songs do without it.

## In a web page

`readSong` in [`notes.js`](../web/notes.js) turns a song into commands, and `send` hands them over:

```js
import { readSong } from "./notes.js";
import { startTimbrel } from "./timbrel.js";

const timbrel = await startTimbrel({ seed: 7 });
timbrel.send({ do: "play_song", song: await readSong(text, { layer: 0, expression: 1 }) });
```

`{ do: "stop_songs" }` ends every song. This needs `notes.wasm`, which is 100 KB to download, and which a page without songs never loads.

`readSong` throws if the file or its notes are wrong. The engine is the one that knows its sounds and layers, so what it finds wrong goes to the `onProblem` that you gave `startTimbrel`. Either way, nothing plays.

For sheet music there is [`musicxml.js`](../web/musicxml.js). `await readScore(xml)` and `await writeScore(song)` both return `{ file, left_out }`, or throw a `RangeError` that says what is wrong. It needs `musicxml.wasm`, which is 194 KB to download, and only when you call one of them.
