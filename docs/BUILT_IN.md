# The built-in sounds

Every sound that comes with Timbrel, with its settings, and how loud it is. Any sound can also `set` its `pan` from -1 for left to 1 for right, its `distance` and `echo` from 0 to 1, and, if it needs no notes and is not a `tone`, a `loop` from 1 to 600 seconds.

The usual value of a setting is in parentheses. **The last column says how loud each one is on average at a level of 0.5, with its usual settings, in decibels, where 0 is as loud as can be.** They differ a lot: at the same level, `noise` drowns `rain`. Half the `level` is 6 decibels less. To an ear, 10 less is about half as loud. Animals and thunder come and go, so a short piece can differ by a few.

These play by themselves:

| Name | Settings | Loudness |
| --- | --- | --- |
| `tone` | `hertz` 20–20,000 (440) | -9 |
| `noise` | none | -11 |
| `rain` | `intensity` 0–1 (0.45), `distance` 0–1 (0.1) | -37 |
| `crickets` | `count` 1–24 (6), `temperature` 10–35 (20) | -38 |
| `brown_noise` | `brightness` 0–1 (0.3), `swell` 0–1 (0) | -25 |
| `wind` | `strength` 0–1 (0.4), `gustiness` 0–1 (0.5) | -37 |
| `surf` | `size` 0–1 (0.5) | -38 |
| `stream` | `flow` 0–1 (0.4) | -36 |
| `fire` | `size` 0–1 (0.4), `crackle` 0–1 (0.5) | -35 |
| `fan` | `speed` 0–1 (0.4) | -34 |
| `drone` | `warmth` 0–1 (0.6), `movement` 0–1 (0.4) | -26 |
| `chimes` | `pace` 0–1 (0.4), `size` 0–1 (0.3) | -32 |
| `strings` | `tune` 0–3 (0), `tempo` 40–200 (90), `melody` 0–1 (0.3), `touch` 0–1 (0.5), `timing` 0–1 (0.3) | -27 |
| `thunder` | `pace` 0–1 (0.4), `nearness` 0–1 (0.4) | -47 |
| `birds` | `count` 1–12 (5), `pace` 0–1 (0.5) | -36 |
| `frogs` | `count` 1–16 (7), `size` 0–1 (0.35) | -42 |
| `owls` | `kind` 0–2 (0), `pace` 0–1 (0.4) | -34 |
| `loons` | `pace` 0–1 (0.4), `laughter` 0–1 (0.3) | -37 |
| `cicadas` | `count` 1–12 (5), `heat` 0–1 (0.6) | -37 |

These wait for notes. Their loudness is that of one note after the other:

| Name | Settings | Loudness |
| --- | --- | --- |
| `piano` | `brightness` 0–1 (0.5) | -36 |
| `electric_piano` | `bark` 0–1 (0.5) | -30 |
| `organ` | `stops` 0–1 (0.5), `turning` 0–1 (0.3) | -31 |
| `guitar` | `brightness` 0–1 (0.5) | -32 |
| `bass` | `brightness` 0–1 (0.5) | -30 |
| `violin` | `vibrato` 0–1 (0.5) | -25 |
| `flute` | `breath` 0–1 (0.4) | -27 |
| `clarinet` | `brightness` 0–1 (0.5) | -26 |
| `bell` | `brightness` 0–1 (0.5) | -36 |
| `marimba` | `hardness` 0–1 (0.4) | -33 |
| `pad` | `brightness` 0–1 (0.5) | -28 |
| `drums` | `ring` 0–1 (0.5) | -33 |

`json.loads(timbrel.BUILT_IN_SOUNDS["rain"])["settings"]` says what each setting does.

`drums` has one drum for each pair of keys from C4: C4 kick, D4 snare, E4 closed hat, F#4 open hat, G#4 low tom, A#4 high tom, C5 cymbal.
