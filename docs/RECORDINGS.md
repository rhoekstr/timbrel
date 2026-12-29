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

This takes a minute or two and happens on your computer. To hear the result, give the file to `add_sound`, or paste it into the box called Your own on the [console](https://timbrel.awrylabs.com/).

## What works

- **It suits sounds that go on and on,** such as rain, wind, water, fire or a machine. It cannot copy a single event, a tune or a voice, and refuses instruments that wait for notes.
- **Start from the closest sound.** Only numbers change. A sound without crackles never learns to crackle.
- **Pick 10 to 20 seconds with nothing else in them,** from a file with 28,000 samples a second or more. It copies the hiss of a cheap microphone as gladly as the rain.
- **Give several recordings if you can.** With one, it learns that one, faults and all. Keep another back, and see whether the new sound is closer to that one too.
- **Name the settings to start from.** Those that you name move as well, one value for each recording. `fitted.settings` has them. They are what suits the new sound, and no measurement of the weather.
- **Keep what a short stretch cannot show.** Ten seconds say nothing of gusts that come and go over a minute, so the search would flatten them. `keep=["gusty", "speed"]` leaves the lines alone that set these names.
- **Use more of your computer:** open a `ProcessPoolExecutor` and pass it as `executor`. In a script, this belongs under `if __name__ == "__main__":`.

## How it compares

`describe` turns a stretch of sound into numbers, for 20 bands of pitch from 80 to 14,000 Hz: how loud each is in its lulls, most of the time and in its peaks, how much it swells over seconds, and how closely it moves with its neighbors. Pitches count as much as ears hear them, by the usual A curve, so wind that rumbles on a microphone counts for little. How loud the whole is does not count.

`distance` is the average difference between two such lists, about in decibels. A sound with another seed is 0.2 to 0.7 from itself, and the two halves of one recording are usually 0.5 to 1.5 apart. So there is no point in going below that.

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

It learned from the three recordings of wind and the three of fire in [`clips.json`](../listening/clips.json), which are also in the listening test, and from three more fires:

| Recording | By | License |
| --- | --- | --- |
| [A fireplace in Neuffen, Germany](https://archive.org/details/aporee_51595_58873) | Hoerma | Public Domain Mark 1.0 |
| [A small fireplace in Voverynė, Lithuania](https://archive.org/details/aporee_48276_54907) | alas23/sala | Public Domain Mark 1.0 |
| [The Maple Fire, Yellowstone](https://www.nps.gov/nps-audiovideo/legacy/mp3/imr/avElement/yell-YELLMapleFire20160814T04ms3.mp3) | National Park Service and MSU Acoustic Atlas | Public domain, U.S. National Park Service |
