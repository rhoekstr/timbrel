# From recordings to sounds

Give Timbrel a recording and one of its sounds, and it changes the numbers in the sound's file until the two behave alike. What comes out is an ordinary [sound file](SOUNDS.md), which every app can play. Nothing of the recording is in it.

```sh
pip install "timbrel[recordings] @ git+https://github.com/rhoekstr/timbrel"
```

```python
from pathlib import Path

from timbrel import BUILT_IN_SOUNDS
from timbrel.fitting import Recording, fit

creek = Recording.open("creek.wav", start=20, seconds=15, settings={"flow": 0.5})
fitted = fit(BUILT_IN_SOUNDS["stream"], [creek])
print(fitted.before, "->", fitted.after, fitted.settings)
Path("creek.json").write_text(fitted.sound)
```

This takes a few minutes and happens on your computer. To hear the result, give the text of the file to an engine with `engine.add_sound(fitted.sound)`. It is still called `stream`, and that engine plays it instead of the built-in one. Or paste it into the box called Your own on the [console](https://timbrel.awrylabs.com/).

An instrument learns from notes instead, each in a file of its own:

```python
from timbrel.fitting import Note

notes = [Note.open(name, held=1.5) for name in ["low.wav", "middle.wav", "high.wav"]]
fitted = fit(BUILT_IN_SOUNDS["marimba"], notes)
```

`Note.open` finds the pitch, and leaves out the silence before the note. Cut away clicks and breaths before it yourself. A bell has no clear pitch, and an organ often sounds an octave lower as well, and drums play another drum for each pitch, so give those as `hertz`. `held` is how long it was held, and `force` how hard it was played.

## Noise behind a recording

Hiss, a hum or a fan would be learned as part of the sound. Say where it can be heard by itself, as the second where that starts and how many seconds it lasts:

```python
note = Note.open("middle.wav", held=1.5, noise=(0, 0.9))
```

`Recording.open` takes `noise` as well. It has to be in the same file, 0.3 to 60 seconds long, and steady. If the noise is most of what is heard, the recording is refused.

Nothing is taken off the recording, because that leaves marks, and what the noise covers would still be missing. Instead, the same kind of noise goes under each sound that is tried, so that both have it. Six sounds had their numbers changed at random, and learned from their own recordings with hiss 10 decibels softer than the sound, in 15 rounds. Then they were compared with clean ones that they had not heard:

| | Changed | Noise ignored | Noise known |
| --- | --- | --- | --- |
| Rain | 2.6 | 0.5 | 0.4 |
| Fire | 1.9 | 3.0 | 1.1 |
| Stream | 2.8 | 2.3 | 1.9 |
| Marimba | 4.0 | 6.7 | 1.2 |
| Guitar | 4.3 | 4.2 | 1.5 |
| Flute | 2.4 | 5.5 | 3.0 |

So this helps a lot, but a cleaner recording is better still. The flute came out worse than it went in.

## What works

- **A recording suits what goes on and on,** such as rain, wind, water, fire or a machine. A note suits one note of an instrument. Neither can copy a tune or a voice.
- **Give notes from low to high.** With only one, the others may come out worse than they were.
- **Start from the closest sound.** Only numbers change. A sound without crackles never learns to crackle.
- **Pick 10 to 20 seconds with nothing else in them,** from a file with 28,000 samples a second or more. It copies the hiss of a cheap microphone as gladly as the rain.
- **Give several recordings if you can.** With one, it learns that one, faults and all. Keep another back, and see whether the new sound is closer to that one too.
- **Name the settings to start from.** Those that you name move as well, one value for each recording. `fitted.settings` has them. They are what suits the new sound, and no measurement of the weather.
- **Keep what a short stretch cannot show.** Ten seconds say nothing of gusts that come and go over a minute, so the search would flatten them. `keep=["gusty", "speed"]` leaves the lines alone that set these names.
- **Some numbers never move:** where a sound sits between left and right, which ring is which, and all of the `note` list. No measurement here could tell whether a change to them was right.
- **Use more of your computer:** open a `ProcessPoolExecutor` and pass it as `executor`. In a script, this belongs under `if __name__ == "__main__":`.

## How it compares

`describe` turns a stretch of sound into numbers, for 20 bands of pitch from 80 to 14,000 Hz: how loud each is in its lulls, most of the time and in its peaks, how much it swells over seconds, and how closely it moves with its neighbors. Pitches count as much as ears hear them, by the usual A curve, so wind that rumbles on a microphone counts for little. How loud the whole is does not count.

The distance is the average difference between two such lists, about in decibels. A sound with another seed is 0.2 to 0.7 from itself, and the two halves of one recording are usually 0.5 to 1.5 apart. So there is no point in going below that.

A note is described by how loud each quarter of an octave is, counted from its own pitch, at 12 moments from 10 milliseconds to its end, and by how the first fifth of a second rises. What is soft in both hardly counts. The same instrument with another seed is 0 to 1.6 from itself, and two of ours are 2.7 or more apart. Two real takes of one note were 3 to 7 apart.

`fit` tries a few dozen versions in each round, goes on from the best half, and learns how far to move each number. The further a number moves, the more it costs, so what does not help stays as it was.

**It measures, and it does not listen.** A smaller distance is a good sign. Whether it sounds better is for ears to say.

## What it did for ours

On December 28, 2026, `fit` changed the numbers of wind and fire. The first test was on recordings that it had not used: it learned from the others, and then both versions of the sound were compared with the one left out, each at the settings that suited it best.

| Left out | Before | After | Two halves of the recording |
| --- | --- | --- | --- |
| Wind, Gem Lake | 5.6 | 3.2 | 1.5 |
| Wind, Lower Geyser Basin | 3.3 | 1.9 | 0.9 |
| Wind, a cabin in Yellowstone | 5.1 | 2.4 | 1.4 |
| Fire, Marley Lagoon | 5.0 | 2.4 | 0.7 |
| Fire, Kłodzko | 4.1 | 3.6 | 1.1 |
| Fire, Neuffen | 6.9 | 4.4 | 1.6 |

The numbers that ship were then learned from all of them. The first try flattened the gusts of the wind, which swing over a minute, and a test of ours noticed. So the lines that make them stay as they were, as in the table. The howl, which none of the three recordings has, was put back afterward. Rain came no closer to recordings that it had not used, and streams only a little, so both stay as they were. More of the same numbers will not help them. They need something new, such as single drops that stand out.

**Instruments** stayed as they were. Six of them had their numbers changed at random, by about a third, and learned from three of their own notes. On notes that they had not heard, all six came most of the way back:

| | Changed | After |
| --- | --- | --- |
| Piano | 5.8 | 0.9 |
| Guitar | 3.1 | 0.3 |
| Violin | 1.5 | 0.3 |
| Flute | 2.5 | 0.4 |
| Bell | 6.4 | 1.6 |
| Marimba | 4.4 | 0.8 |

Then they learned from three real notes each, from [VSCO 2 Community Edition](https://github.com/sgossner/VSCO-2-CE), which is CC0, and were compared with a fourth:

| | Before | After |
| --- | --- | --- |
| Marimba | 14.0 | 7.5 |
| Clarinet | 10.6 | 7.7 |
| Flute | 5.8 | 4.0 |
| Piano | 7.0 | 6.7 |
| Violin | 8.6 | 8.4 |
| Bass, from a plucked double bass | 10.3 | 10.9 |

Our piano and violin were already about as close to a real note as a soft and a loud take of that note are to each other. Our bass is another kind of instrument, and new numbers do not turn it into a double bass. That needs new formulas.

**Ten more instruments** came next, among them a double bass with formulas of its own. For nine of them, the first draft learned from real notes of that collection. In this test, one note was kept back each time:

| | Draft | After |
| --- | --- | --- |
| Double bass, three notes in turn | 9.4 to 11.2 | 5.6 to 9.1 |
| Cello | 6.0 | 5.2 |
| Trumpet | 4.3 | 4.0 |
| Trombone | 12.0 | 7.1 |
| French horn | 9.3 | 6.6 |
| Tuba | 7.4 | 5.9 |
| Oboe | 7.2 | 4.6 |
| Timpani | 7.5 | 4.3 |
| Marching drums | 13.6 | 8.2 |

In the first row, the draft is our plucked bass from above. The numbers that ship were then learned from all of the notes. Afterward, the overtones of the timpani were set to those measured in real ones, and the marching drums were balanced against each other by hand. The collection has no saxophone, so ours is written from what is known of the instrument and has not been compared with a real one.

Wind and fire learned from the three recordings of wind and the three of fire in [`clips.json`](../listening/clips.json), which are also in the listening test, and from three more fires:

| Recording | By | License |
| --- | --- | --- |
| [A fireplace in Neuffen, Germany](https://archive.org/details/aporee_51595_58873) | Hoerma | Public Domain Mark 1.0 |
| [A small fireplace in Voverynė, Lithuania](https://archive.org/details/aporee_48276_54907) | alas23/sala | Public Domain Mark 1.0 |
| [The Maple Fire, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-YELLMapleFire20160814T04ms3.mp3) | National Park Service and MSU Acoustic Atlas | Public domain, U.S. National Park Service |

**Ten more sounds of nature** began as drafts written from what recordings show: how loud each pitch is, how a howl or a honk bends, and how long the calls last. Six of them go on and on, so they could learn. In this test, one recording was kept back each time:

| | Draft | After learning |
| --- | --- | --- |
| Geyser, four recordings in turn | 5.3 to 12.8 | 1.7 to 4.4 |
| Mud pots, three stretches of two recordings | 3.6 to 5.5 | 1.9 to 2.8 |
| Leaves, three stretches of two recordings | 6.4 to 7.5 | 4.0 to 4.8 |
| Bees | 6.6 to 9.9 | 3.4 to 5.4 |
| Waterfall | 2.3 to 2.6 | 2.0 to 2.9 |
| Tin roof | 1.9 to 4.3 | 2.6 to 3.7 |

**A better number is not always a better sound.** The bees came closer by falling almost silent under a steady rush of noise. So ours are the draft, with bees that differ more from each other, at 5.3 to 7.2. The waterfall and the roof gained nothing on what they had not heard, so they were only changed by hand, and are now at 2.4 to 2.9 and at 2.6 to 4.1. The geyser had learned a rumble that would have been far too loud at full power, so that was set by hand, and it is now at 3.0 to 6.6. The mud pots ship with what they learned from all of their recordings, and so do the leaves, except for one dial: both recordings are of dry leaves, so that is the end that was compared. The green end is a guess.

Wolves, geese, ravens and drips come and go, which `fit` cannot follow. Their pitches and lengths were set by hand to be like those in the recordings.

| Recording | By | License |
| --- | --- | --- |
| [A small waterfall in Selce, Slovenia](https://archive.org/details/aporee_47314_53761) | Bojan Marusic | Public Domain Mark 1.0 |
| [A waterfall in Mizarai, Lithuania](https://archive.org/details/aporee_58153_66678) | alas23/sala | Public Domain Mark 1.0 |
| [A waterfall in Swindale, England](https://archive.org/details/aporee_64815_74846) | Justin Bennett | Public Domain Mark 1.0 |
| [Rain on an old shed in Halls Gap, Australia](https://archive.org/details/aporee_66172_76498) | Duane Null | Public Domain Mark 1.0 |
| [Rain on a tin roof in Paarl, South Africa](https://archive.org/details/aporee_32732_37616) | See the page | Public Domain Mark 1.0 |
| [Rain on a rail bridge in Auckland, New Zealand](https://archive.org/details/aporee_33479_38513) | See the page | Public Domain Mark 1.0 |
| [Dry leaves in the wind in Utena, Lithuania](https://archive.org/details/aporee_12911_15132) | alas23/sala | Public Domain Mark 1.0 |
| [Dry leaves up close, also in Utena](https://archive.org/details/aporee_52016_59395) | alas23/sala | Public Domain Mark 1.0 |
| [Water dripping in an empty hotel in the Azores, Portugal](https://archive.org/details/aporee_44162_50232) | RorySmith | Public Domain Mark 1.0 |
| [Drips in a lava cave in Auckland](https://archive.org/details/aporee_51675_58977) | eleanor.l.cooper | Public Domain Mark 1.0 |
| [A bee hive](https://archive.org/details/aporee_56887_65067) | abyssence | Public Domain Mark 1.0 |
| [A bee hive in Lekkerkerk, Netherlands](https://archive.org/details/aporee_67365_77954) | Josue Amador | Public Domain Mark 1.0 |
| [Wild bees on Duburys Island, Lithuania](https://archive.org/details/aporee_32387_37237) | alas23/sala | Public Domain Mark 1.0 |
| [Geese that take off from a lake in Bredenbury, England](https://archive.org/details/aporee_53156_60742) | david.j.pitt | Public Domain Mark 1.0 |
| [Old Faithful, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-YELLOldFaithful20150322T02ms.mp3) | National Park Service | Public domain, U.S. National Park Service |
| [Beehive Geyser, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-YELLBeehiveGeyser20150322T03ms01.mp3) | National Park Service | Public domain, U.S. National Park Service |
| [Castle Geyser, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-CastleGeyser.mp3) | National Park Service | Public domain, U.S. National Park Service |
| [Sawmill Geyser, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-SawmillGeyser2.mp3) | National Park Service | Public domain, U.S. National Park Service |
| [Artist Paintpots, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-YELLArtistPaintPots141124.mp3) | National Park Service | Public domain, U.S. National Park Service |
| [Fountain Paint Pot, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-FountainPaintPot.mp3) | National Park Service | Public domain, U.S. National Park Service |
| [Wolves, January 2016, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-YELLWolves20160111T20ms2.mp3) | National Park Service | Public domain, U.S. National Park Service |
| [Wolves, December 2013, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-YELLWolvesDec252013.mp3) | National Park Service | Public domain, U.S. National Park Service |
| [Canada geese, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-YELLCAGE20160914T04ms.mp3) | National Park Service | Public domain, U.S. National Park Service |
| [A raven, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-RavenBlackSandBasin.mp3) | National Park Service | Public domain, U.S. National Park Service |
