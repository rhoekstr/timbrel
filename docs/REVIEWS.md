# Reviews

Every phase and enhancement closes with a multi-agent hardening pass. This is what each one found.

## Phase 0, December 26, 2026

Five separate reviewers covered hardening, clean code, documentation, performance and less code. No finding was severe.

### Fixed

| Found | Fix |
| --- | --- |
| When 64 commands were waiting, `Stop` was refused and the sound could not be turned off | A command for "now" applies at once and never waits |
| Long fades added up rounding errors and ended in a jump of up to 0.002 | A glide is measured back from its target. This changed the fingerprints. The old and new sound differ only during fades, by at most 0.0007 in the golden sound |
| Moving a slider during a fade-in cut the fade from 1.5 seconds to 50 ms | A level change takes at least as long as the fade that is left |
| In JavaScript, a missing layer meant layer 0, so an incomplete `stop` stopped the wrong sound | `layer` and `at` are checked before they reach WebAssembly |
| The web page never heard about a start that was ignored | The worklet reports it |
| A page silenced by a phone call stayed silent | Each tap wakes the sound again |
| Python gave three different errors for lengths that are too long | One message, with a limit of a day per call |
| The test page's "slowest block" mostly showed how coarse the browser's clock is | It now shows the time the slowest block stayed under |
| 19 deliberate bugs got past every test | New tests catch 16. The other three are minor: the page's `send`, how `Audio` prints, and Python's `stop` landing one frame late |
| The check script installed into whatever Python was active | It makes and uses its own `.venv` |
| The README did not say how to build, test or play anything | It does now, along with what lives where |
| Docs promised an allocation-counting test that did not exist | The docs now say what really guards this: the web build has no allocator |

Also removed: a second copy of the golden renderer, a `close` function nothing called, two tests that others fully covered, and settings that only repeated defaults.

### Measured

On an Apple M4, one block of eight layers. A block has 2,667 microseconds.

| | Average | Slowest repeatable |
| --- | --- | --- |
| Native, steady | 0.7 to 1.1 | 1.3 |
| Native, 64 commands in one block | 1.5 to 1.7 | 1.8 |
| WebAssembly in Node, 64 commands in one block, before the fixes | 2.0 to 2.3 | 2.5, for 99.9% of blocks |

The first block after the web engine loads takes about 54 microseconds. An hour of sound takes Python under two seconds and 1.4 GB. The engine needs no speed work yet. No phone has been measured.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Treat levels below 1e-20 as zero, in case a browser flushes tiny values | Far too quiet to hear, and it only matters if a browser breaks the WebAssembly rules. **Look again in phase 1**, when filters fade through tiny values |
| A faster path for steady volume | Speeds up steady tones and slows the worst case |
| WebAssembly SIMD | No faster, and larger |
| Give web pages the engine's position | Nothing uses it yet. It belongs with scenes in phase 1 |
| Test the page's own `send` in Node | It would mostly test stand-ins. The page is tried in a real browser |
| Refuse `true` as a level in JavaScript | It means 1, a level anyone may ask for |

## Rain and the console, December 26, 2026

Five separate reviewers again. None found a panic, a NaN or a difference between platforms in the engine. The hardening findings were in the console.

### Fixed

| Found | Fix |
| --- | --- |
| A tap in the middle of a knob turned it to full | The middle does nothing |
| A second finger on a knob made it jump back and forth | A knob follows the finger that touched it first |
| If the speakers never finished opening, Stop did nothing and Play could not try again | Stop works at once, and a slow start says so after five seconds |
| Play, Stop, Play in quick succession ended in silence | The same fix |
| The speed check froze the page while it ran | It gives the page a turn every 500 blocks |
| The planned sounds would not fit in 8 layers | There are 16 now, at Robert's request. The engine takes 64 kilobytes and the web file 76, or 5.2 compressed |
| An unknown setting number in the web bridge quietly meant distance, and setting names and ranges lived in six files | Each setting knows its own name and range, and both bridges ask it |
| Screen readers read out the whole scale with every step, and called three sliders just "Volume" | Plain names, inside named sections |
| The pitch knob could not return to its own starting value | It starts on a step of its scale |
| The console kept redrawing a still picture | It rests once everything has faded |
| Rain at full distance still worked out drops nobody could hear | It skips them. This made eight layers of it eight times faster in WebAssembly |
| 13 deliberate bugs got past every test | New tests catch the eight that matter most, including two that could have crashed the engine |
| The note about the seed was wrong, sizes were out of date, and nobody said that rain grows and eases by itself | Rewritten |

Also removed: repeated styles, a repeated test helper, and guards that could never apply. No fingerprint changed.

### Measured

On an Apple M4, one block of sixteen layers, native. A block has 2,667 microseconds.

| | Average | Slowest |
| --- | --- | --- |
| Downpours | 77 | 90 |
| Downpours, 64 commands in one block | 80 | 94 |
| Drizzles | 24 | 27 |
| Tones | 2.4 | 2.8 |

In the desktop app's browser, sixteen downpours average 92 microseconds a block, and the slowest stayed under 400. No phone has been measured.

One full downpour peaked at 0.955 in 40 hours of sound, so it does not clip, but there is little room to make rain louder. No tiny values reach the filters, which settles the question left open in phase 0.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Several loud layers together clip: rain, noise and tone at full volume clip a third of all samples | The limiter in step 1.2 is the fix. Until then the output still never passes full scale |
| Build silent drops and filters with `Default` | Saves 19 lines but makes the web file bigger and starting slower |
| Lay drops out field by field | A third faster native, but 45% slower in WebAssembly. Look again if an iPhone app needs it |
| Name every number that shapes the rain | They are tuned together. A comment says how to read them, and Robert's ears come first |
| Test the page's Play and Stop in Node | It would mostly test stand-ins. They are tried in a real browser, with the output muted |

## The downpour and the two-sided console, December 26, 2026

Robert heard static in a downpour, and asked for a layout that keeps the screens in view. Six reviewers looked at the result, one of them new: it looks only at the page's spacing and style.

### Fixed

| Found | Fix |
| --- | --- |
| On a small laptop, or with 14 sounds, the screens scrolled out of view | The switches scroll with the Python. The page fits its window down to 576 pixels tall |
| On a phone, a problem message appeared where nobody would see it | It stays just above Play |
| Long names of sounds ran into each other, and a long seed was cut off | Smaller names, a wider seed box |
| Some words were too faint, and the focus ring crossed out others | Darker paint, a tighter ring |
| Before Play, sounds that are on and off looked the same on the right side | A small lamp by each name |
| Dials took more room than they needed | About a fifth less with 14 sounds |
| One control had three names, and the fader's cap was drawn in four places | One name, one place |
| A full downpour could pass the ceiling for a sample or two, three times in 240 hours | Softer close drops, after Robert listened. It now peaks at 0.89 in 60 hours |
| Notes said a downpour has fewer drops than lighter rain, and that the screens never leave a phone | Corrected |
| 23 of 32 deliberate bugs in the new code got past every test, fingerprints aside. The whole patter could vanish | New tests catch 17 of them. Most of the rest are matters of taste |
| The patter was too faint to matter | Louder, after Robert compared three strengths and heard no static in any |
| The design reviewer was told to mute the page too late, in a way that would have blanked the screens | It mutes first, and only the speakers |

### Measured

High ticks that stand out by more than 6 decibels, each second: 17 in medium rain, 2 in the old downpour, and about 10 in the new one. White noise has none. The version that was reviewed had 26. Robert no longer heard static, but wanted it more overwhelming, with more background and less foreground. So the wash went up by 2 decibels, the patter by 3.5, and the close drops down by 3. It is about 3 decibels quieter than the old one. Up to half intensity the samples did not change, but medium rain that swells past half by itself picks up a little of the new layers.

On an Apple M4, one block of sixteen layers, in microseconds. A block has 2,667.

| | Average | Slowest |
| --- | --- | --- |
| Downpours, native | 42 | 51 |
| Downpours, WebAssembly in Node | 52 | 62 |
| Medium rain, native | 20 | 22 |

The old downpour took 74 native and 102 in WebAssembly. The engine shrank from 64 kilobytes to 50, and the web file from 76 to 63. The new layout does no extra work while playing. No phone, Safari or Firefox has been tried.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| On a phone, someone moving by keyboard or screen reader meets the Python before the dials | The page has one order in its code and two layouts. Swapping it would make the desktop order jump from side to side |
| Smaller switches on phones | Three sounds fit well. Look again when there are ten |
| Two ways to speed up the rain | Measured, no gain |

Also removed: styles for buttons and phones that never took effect.

## The punk mixing desk, December 26, 2026

Robert found the army radio too harsh, and asked for the mixing desk of a punk studio, with chipped paint, more colors, lamps and band stickers. Then he asked for each sound's switch to sit in the same box as its dials, in a style that suits the sound, and for no sticker ever to appear twice. Six reviewers looked at it. Five of them also checked the later version.

### Fixed

| Found | Fix |
| --- | --- |
| The Hot lamp listened to the average of both ears, so one loud ear could hide | It listens to each ear |
| During a phone call, Signal and Hot stayed lit in silence | They go out when the sound is paused |
| If the engine died, the page still said it was playing, and Play did nothing | The lamps go out, the message stays, and Play starts again |
| For people who ask for less movement, Hot missed most short peaks. It was lit 15% of the time instead of 55% | The lamps look at the last third of a second |
| "Matches what you hear" showed when nothing could be heard | It says "Unchanged since you pressed Play" |
| A screen reader could hear the same words at every step of a dial | They are written once |
| A blank seed in a link meant 0, and a long pitch in one covered the next dial | It means the usual seed, and the window shows whole numbers |
| Worn paint and new colors left some words too faint, and wear ran through others | Darker teal and crimson, fainter wear, none of it across a word |
| The ring around the chosen control could not be seen on yellow, or on the round button | It matches the lettering, and sits clear of the button |
| Dials and lamps sat at different places in each box | They line up |
| With 14 sounds, half of every box was stickers | Two boxes share a row where both fit |
| On a phone on its side, paint chips were drawn around the whole window | They stay on their panel |
| The chipped paint was worked out again at every resize, which stuttered | It is drawn as plain shapes |
| 18 deliberate bugs in the lamps got past every test | Two new tests press Play on a stand-in for the speakers, and catch all 18 |
| With five or more sounds, a narrow window would put two boxes in a row | One box to a row there, whatever the number |

### Measured

In Chromium on an Apple M4, with 14 sounds on a 1440 by 900 page at double resolution:

| | Before the new look | New look, first try | Now |
| --- | --- | --- | --- |
| One step of a resize | 17 ms | 80 ms | 17 ms |
| One frame while playing | 16.7 ms, slowest 16.8 | the same | not measured again |
| The whole page, compressed | 26.5 KB | 34.8 KB | about 37 KB |

In WebKit, Safari's engine, one redraw of the whole page went from 13 ms to about 210, nearly all of it for the worn paint and grime. That was measured with snapshots, which may not match Safari on a screen. A picture of the worn paint would fix it, but at 140 KB or more, so it waits until someone sees Safari struggle.

The trimmed styles were compared with the old ones at seven sizes, with every sound on and every sound off. No part of the page moved or changed color. No phone, Safari or Firefox has been tried.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Darken the rocker's lit half, because it is the one pressed in | A lit half reads as chosen. The note in the code was wrong, not the switch |
| Turn the worn paint and grime into pictures now | Four times the size of the page, for a problem nobody has seen yet |

Also removed: colors that repeated the usual one, styles that never took effect, and a second set of sticker rules.

## Crickets and brown noise, December 26, 2026

Robert listened first. A hot, crowded field sounded mechanical, so each cricket's chirps now vary more, and skip a beat or rest. Brown noise sounded good but could not be waves, so it got a Swell dial. Then six reviewers looked at both sounds and their boxes.

### Fixed

| Found | Fix |
| --- | --- |
| Three cricket tests passed with every chirp alike, every cricket dead center, or a chirp cut off | New tests measure whole chirps, and compare a changed field with an unchanged twin. They catch all three |
| A swell that jumped at once got past every test | A test for it |
| Swapping two of the web's error messages got past every test | A test sends every setting a bad number |
| No test held the four new settings to their ranges, or started brown noise a second time | Tests for both. The `night` test piece has one more command, so its fingerprints changed though the engine did not |
| "Same sound as on file" never checked the new sounds | It checks the `night` piece too |
| "Check this device" timed downpours, though crickets take longer | It times sixteen full fields of crickets |
| The engine mixed in the zeros of crickets that were silent | It skips them, with the same bits |
| Tests took 45 seconds, because they ran the engine unoptimized | It is optimized for tests, and overflow is still checked. They take 3 |
| The pull chain hung longer when off, and switches sat at different heights | Pulled down is on, and every switch lines up |
| Comments and names that no longer matched the code | Corrected. `slowness` replaces a `pace` that was higher for slower crickets |
| Numbers shared by three sounds were written three times | They are written once, in `layer.rs` |

### Measured

Microseconds for a block, on an Apple M4 with other work running. A block has 2,667.

| | Average | Slowest |
| --- | --- | --- |
| 16 fields of 24 crickets, before | 82 to 84 | 102 to 106 |
| 16 fields of 24 crickets, now | 66 to 67 | 91 to 92 |
| 16 brown noises | 6 | 6 |
| 16 downpours | 40 to 41 | 48 to 50 |

In WebAssembly, crickets take about 112 on average and 140 at worst. The engine is 71 KB, or 8.3 KB compressed.

| | 10 °C | 20 °C | 30 °C |
| --- | --- | --- | --- |
| Chirps a minute from one cricket | 36 | 96 | 159 |

Waves come every 7 to 13 seconds. Their tops are as loud as steady brown noise, and the lulls are 9 decibels softer at half Swell and 18 at full.

To look for anything loud or broken, the review rendered 96 hours of both sounds in every corner of their dials, then eight hours without a break for each of eight seeds. Every sample was a number, and the highest peaks were 0.74 for brown noise and 0.38 for crickets, where 1 is the limit. Forty random scripts gave the same bits in Rust and WebAssembly. No phone, Safari or Firefox has been tried.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Work out one cricket at a time, which takes a third off in WebAssembly | Forty more lines and a second way to write a sound. Waiting for a phone that struggles |
| Stop crickets that are turned down | They keep time while silent, so stopping them would change the sound |
| Four ways to shorten the code that change the sound a little | Robert liked what he heard |
| Make a new temperature take hold at once | It waits for each cricket's next chirp, so none is cut off. With one cricket on a cold night that can take 14 seconds, which is for Robert to judge |
