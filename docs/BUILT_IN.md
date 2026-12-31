# The built-in sounds

Every sound that comes with Timbrel, with its settings, and how loud it is. Any sound can also `set` its `pan`, from -1 for left to 1 for right, and its `distance` and `echo`, from 0 to 1. Those that play by themselves, except `tone`, also have a `loop`, from 1 to 600 seconds.

The usual value of a setting is in parentheses. **The last column says how loud each one is on average at a level of 0.5, with its usual settings, in decibels, where 0 is as loud as can be.** Use `level` to balance them: at the same one, `noise` drowns `rain`. Settings change it too: `surf` is 14 decibels louder at its largest than at its smallest. Half the `level` is 6 decibels less. To an ear, 10 less is about half as loud. Animals, thunder and drips come and go, so a short piece can differ by a few.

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
| `waterfall` | `size` 0–1 (0.5) | -30 |
| `tin_roof` | `intensity` 0–1 (0.45), `ringing` 0–1 (0.4) | -34 |
| `geyser` | `power` 0–1 (0.5) | -32 |
| `mud_pots` | `pace` 0–1 (0.45), `thickness` 0–1 (0.5) | -29 |
| `drips` | `pace` 0–1 (0.4), `cave` 0–1 (0.5) | -38 |
| `leaves` | `breeze` 0–1 (0.45), `dryness` 0–1 (0.35) | -38 |
| `wolves` | `count` 1–6 (3), `pace` 0–1 (0.4) | -30 |
| `geese` | `count` 1–12 (5), `excitement` 0–1 (0.4) | -36 |
| `ravens` | `pace` 0–1 (0.4), `hoarseness` 0–1 (0.5) | -36 |
| `bees` | `count` 1–16 (7), `temper` 0–1 (0.25) | -32 |

These wait for notes. Their loudness is that of one middle C after the other. Those that are at home far below it are louder there:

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
| `double_bass` | `brightness` 0–1 (0.5) | -40 |
| `cello` | `vibrato` 0–1 (0.5) | -32 |
| `trumpet` | `brightness` 0–1 (0.5) | -31 |
| `trombone` | `brightness` 0–1 (0.5) | -29 |
| `french_horn` | `brightness` 0–1 (0.5) | -27 |
| `tuba` | `brightness` 0–1 (0.5) | -27 |
| `oboe` | `vibrato` 0–1 (0.5) | -29 |
| `saxophone` | `brightness` 0–1 (0.5), `vibrato` 0–1 (0.5) | -30 |
| `timpani` | `hardness` 0–1 (0.5) | -42 |
| `marching_drums` | `ring` 0–1 (0.5) | -29 |

`json.loads(timbrel.BUILT_IN_SOUNDS["rain"])["settings"]` says what each setting does.

`drums` has one drum for each pair of keys from C4: C4 kick, D4 snare, E4 closed hat, F#4 open hat, G#4 low tom, A#4 high tom, C5 cymbal.

`marching_drums` also has one for each pair: C4 bass drum, D4 snare, E4 snare with the rim, F#4 low tenor, G#4 high tenor, A#4 cymbals that are choked, C5 cymbals that ring on.

Each one from `double_bass` to `timpani` says in its `about` which pitches it is at home with, and is in tune there. All of the instruments from `double_bass` on but `saxophone` learned from real notes.
