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
seconds = engine.play_song(Path("song.json").read_text())
engine.render(seconds).save("song.wav")
```

[`frere_jacques.json`](../crates/timbrel-notes/songs/frere_jacques.json) is longer: a round for a piano, a flute and a clarinet, which slows down at the end.

## The song

| Name | What it is |
| --- | --- |
| `format` | `"timbrel-song/0.1"` |
| `title` | What it is called. You can leave this out |
| `tempo` | Beats in a minute, from 10 to 1,000 |
| `tempo_changes` | A list of later tempos, in order, such as `[{ "at": 76, "tempo": 84 }]`. `at` counts beats from the start of the song. You can leave this out |
| `parts` | Those that play together |

## A part

| Name | What it is | If you leave it out |
| --- | --- | --- |
| `sound` | A sound that takes notes: one of the [twelve instruments](../README.md), or [one of your own](SOUNDS.md#instruments) | |
| `notes` | What it plays, one after the other | |
| `level` | How loud it is, from 0 to 1 | 0.8 |
| `settings` | Any settings of the sound, and `pan`, `distance` and `echo`, such as `{ "brightness": 0.8, "pan": -0.4 }` | Each has its usual value |

Every part plays on a layer of its own, and an engine has 32.

## A note

| Name | What it is | If you leave it out |
| --- | --- | --- |
| `pitch` | A letter from `C` to `B`, any `#` or `b`, and an octave. `C4` is the middle C of a piano, and `A4` the A that orchestras tune to. A number of hertz works too, as in `"432.5"`. Put spaces between the pitches of a chord | It is a rest |
| `beats` | How long it is | 1 |
| `at` | The beat at which it starts, counted from the start of the song | It follows the note before it in the list |
| `loudness` | `"ppp"`, `"pp"`, `"p"`, `"mp"`, `"mf"`, `"f"`, `"ff"` or `"fff"`, from the softest to the loudest. It stays until another note changes it | As before, and `"mf"` at first |
| `slur` | With `true`, the note is held until the next one starts. Others are held for nine tenths of their time | `false` |
| `word` | What is sung to it. No sound can sing yet, so this makes no difference to what you hear | |

For two melodies on one instrument, use `at` to go back to where the second one starts.

## What to know

- **The same song gives the same samples everywhere,** with the same seed.
- **It stays on for six seconds after its last note,** so that a piano can ring out, and then fades. That is why it lasts longer than its beats.
- **Notes that start together can come up to a block late,** which is 2.7 milliseconds, but only if there are more than 64 of them.
- **If something is wrong, you are told where:** the line, or the number of the note and the part.

## In Rust

The crate [`timbrel-notes`](../crates/timbrel-notes/src/lib.rs) reads songs and plays them. It only sends the engine commands, as any app could, so an app without songs can leave it out.
