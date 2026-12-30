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

## The mixer, December 26, 2026

Six reviewers covered pan, distance, the shared echo, volume, the limiter and their controls. None found a loud noise, a NaN, a panic or a difference between builds. An hour of 16 full tones, on a pitch where the echo rings most, stayed at the ceiling of 0.891.

### Fixed

| Found | Fix |
| --- | --- |
| Once the echo was over, a sound too soft to wake it, such as an echoing one turned down to 0, emptied the echo's whole memory on every frame. A block took 30 times longer | The memory is emptied once, and then left alone. A test compares the times |
| A pan away from the right stepped over the middle, a click of up to 0.0025 on a deep tone | The sides change over only once nothing moves. This changed the `mix` fingerprint, by at most 0.0002 and only while a pan moves. Everything else is within rounding |
| On a phone, scrolling with a thumb on a small knob turned it all the way up | Knobs turn sideways there, up and down scrolls the page, and a press that became a scroll is undone |
| If the page was busy, Stop could close the speakers before the echo had faded | The second wait starts when the first one ends |
| Python never said that `set` before a start does nothing, and the docs were wrong about rain, whose distance adds no echo | Rewritten |
| The tests changed settings only where a tone crosses zero, so jumps in pan and volume got past them | They change at the tone's peak now, and a new test looks for sharp bends in a deep tone |
| A layer silenced for making something that is not a number was counted, but the page never said so | The page says so |
| Each layer cleared a buffer of its own for every stretch between two commands | One buffer for all of them. 64 commands in a block cost half as much |
| The speed example ran the placing code even for sounds with no place | It no longer does |
| Filters could be left with numbers so small that some processors slow down | They end at zero |
| A 16-digit seed was cut off at 1024 wide, and the ring around a focused knob could hardly be seen | Both fixed |
| "Place" meant three things and "volume" two | Clearer names |

Also removed: a second set of test helpers, four tests that others fully covered, and three copies of one test for "has this moved".

### Measured

Microseconds for one block of 16 layers on an Apple M4, as average, 99.9% and slowest. A block has 2,667.

| | Native | WebAssembly in Node |
| --- | --- | --- |
| Fields of 24 crickets, the mixer unused | 70, 90, 91 | 145, 171, 202 |
| The same, all placed and echoing | 86, 106, 107 | 160, 185, 239 |
| The same, with everything moving and 64 commands a block | 89, 110, 110 | 167, 191, 206 (without the commands) |

The engine takes 183 kilobytes of memory, most of it the echo. The web file grew from 71 to 212, but nearly all of that is zeros: 11.7 compressed, which is what is sent.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Shrink the web file by filling in the engine's memory only when it starts | It saves under one kilobyte of what is sent, and makes a rule that is easy to break |
| Glide the echo's strength on every frame while Space moves, not every 64 | The steps are tiny, and it would slow every block. Look again if anyone hears it |
| Let go of the limiter faster after extremes | Faster can be heard as pumping. The loudest mix the console can make takes about 5 seconds to recover |
| Stop and then Play overlaps two engines for a moment, so together they can pass the ceiling | Only with everything at full, and it is older than the mixer |
| Put the small knobs beside the faders, which makes each box a third shorter | There would be no room for stickers. This one is for Robert |

## Wind, surf, stream and fire, December 26, 2026

Seven reviewers this time. The new one compared each sound with published measurements of the real thing, because nobody here can hear.

### Fixed

| Found | Fix |
| --- | --- |
| Wind, surf and fire each carried a steady hiss, as loud at 16,000 Hz as at 2,500. That is close to static | Highs fall off twice as fast, as measured outdoors. Surf now falls by 4.6 decibels an octave up there, where real surf falls by 5 to 6 |
| The noise meant to be grainy, for leaves and foam, was as smooth as plain noise | Only the rarest 8 samples in 100 are kept, so single grains stand out |
| The two ears shared nothing in the bass, which sounds like it is inside your head | They now share most of it, as they do outdoors |
| Waves were too alike, and the sea between them too dull | Each wave falls between a thump and a long spill, and the far sea is brighter |
| A crackle dial moved off 0 set off a loud pop at once | The wait for a pop stops while there is no crackle |
| The stream leaned to the right by about 1 decibel | It spreads evenly now |
| Of 19 mistakes planted in the new sounds, 15 got past `cargo test` | New tests catch all but five, and the fingerprints catch those |
| The tests for loud peaks could not fail, because the limiter had already held the peaks back. A crash 3.5 times too loud got through | They now measure each sound before the limiter, over ten minutes |
| No test filled every place for a wave, or knew all the new settings by name | Both are tested |
| A sticker of a shark in a jacket looked like a hood and robe | Drawn again. So were a nun that could offend and a few that could not be read |
| Surf's switch hardly showed the keyboard's focus, and the tap looked like a gun sight | Fixed. The tap has five spokes |
| Several numbers in the docs were wrong, such as how long a gust takes and how often waves break | Measured, and corrected |
| Each sound repeated the same wiring, about 40 lines for two settings | About 12. The whole change removed 191 lines and kept every sample |

### Measured

Microseconds for one block, on an Apple M4, as average, 99.9% and slowest. A block has 2,667. Taken before the sounds were tuned, which made them 3 to 7% slower.

| | Native | WebAssembly in Node |
| --- | --- | --- |
| 16 winds | 27, 27, 28 | 34, 36, 114 |
| 16 of the biggest surf | 35, 48, 48 | 40, 55, 97 |
| 16 rushing streams | 98, 117, 118 | 130, 154, 194 |
| 16 bonfires | 19, 27, 29 | 26, 35, 104 |
| 16 rushing streams, placed and echoing | 114, 133, 136 | 149, 173, 212 |
| All seven nature sounds, placed and echoing | 29, 35, 36 | 39, 46, 93 |

Peaks before the limiter, at full level, over 63 simulated hours before the tuning: surf 1.33, fire 1.12, wind 0.90, stream 0.78. The console starts them at 0.7, and the limiter turns down what is left. After the tuning, 15 minutes at half level gave 0.60, 0.45, 0.51 and 0.43. A longer soak was stopped before it gave a result, so rarer peaks may be higher.

In a new page the very first block can take up to 1,300, while the browser compiles the engine. It falls at the start of the fade-in.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Shorten the ring of each bubble, because one study found that people prefer it | The physics supports it as it is. Robert will judge |
| A pool of short sounds without `Option` | It saves 6 kilobytes and hardly any time |
| Give every setting its range by name again, so that the compiler asks for a new one | Nearly all are 0 to 1, and a test covers each |
| Let a wave already rolling in follow the size dial | It would swell or shrink halfway. The docs say that it keeps its size |
| Time streams, not crickets, in "Check this device" | In WebAssembly the two cost the same |
| More than six box colors | One for Robert. Repeats are never side by side |

## Fan, drone, chimes, two more screens and eight-hour checks, December 26, 2026

Seven reviewers again, one of them comparing the sounds with published measurements.

### Fixed

| Found | Fix |
| --- | --- |
| A new key made the drone slide there like a siren | Each note fades out, moves while it is silent, and fades back in at its own pace |
| On one speaker the drone's lowest note vanished every eight seconds or so, when its two tones canceled | They are no longer equally loud, so it only dips |
| The fan had more hiss than any fan in the published figures, by about 6 decibels at 4,000 Hz and 8 at 8,000 | Its highs now fall off as theirs do |
| Rounded to half steps, slendro had the same five notes as the major scale | It uses the average that people measured in Java, which falls between our half steps |
| All eight chimes rang equally long | High ones die away sooner |
| Many bowls at once reached 1.39, so the limiter would have ducked the whole mix | Each is softer. The highest peak in 15 minutes was 1.05 |
| The night check for rain failed, and would have failed every night | Rain has weather that lasts a quarter of an hour, so its hours differ by up to 1.3 decibels in either direction, measured with six seeds. The check allows for that |
| The night checks heard only the left ear, and missed clicks in the first hour | They hear both, and compare with the smoothest hour |
| Of 20 mistakes planted in the new sounds, 14 got past `cargo test` | New tests catch the worst: a silent right ear, a scale that was ignored, and only one chime ever struck |
| The second pair of screens made the page taller than a laptop | They scroll with the Python. The page fits its window again |
| The history could say "a minute ago" over a picture of ten seconds, or join two pictures across a pause | It starts afresh |
| In a browser without `OffscreenCanvas`, every screen and lamp was dead | It uses an ordinary canvas |
| The fan's switch kept spinning for people who ask for less movement | It stands still for them, and for everyone when nothing plays |
| Needle pivots cut off on a phone on its side, a focus ring behind the bell, a caption that ran into the next | Fixed |
| Small chimes "above the top of a flute", and other facts that were wrong | Corrected |
| Four small knobs in a row ran past the edge of the narrowest phones, so the page scrolled sideways | They make two rows there |

Robert also asked for shorter boxes, with the small knobs beside the faders and not below. They went from 326 pixels to 229 on a 1440 by 900 screen. The design reviewer looked again afterward. A drone's key and the scale of chimes are now small knobs too.

### Measured

Microseconds for one block, on an Apple M4, as average, 99.9% and slowest. A block has 2,667. Each figure is the fastest of 7 to 20 identical runs.

| | Native | WebAssembly in Node |
| --- | --- | --- |
| 16 fans | 25, 26, 26 | 30, 32, 105 |
| 16 drones | 97, 98, 98 | 140, 141, 216 |
| 16 sets of the biggest bowls | 110, 126, 130 | 143, 164, 168 |
| Ten nature sounds, placed and echoing | 43, 50, 51 | 60, 67, 131 |
| For comparison: 16 fields of 24 crickets | 72, 96, 96 | 139, 173, 224 |

With the new screens the page needs 0.6 milliseconds of script a frame, up from 0.4, and holds 60 frames a second even with the processor slowed six times. "Check this device" now times bowls, the heaviest sound.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Chimes with a knock of the clapper, softer overtones, and harder strikes in a gust | Choices of sound, for Robert |
| Numbers on the needles, and paper edges on the new stickers | Taste, for Robert |
| Split the function that draws all four screens | It is long but reads in order. Worth doing with the next screen |
| Plain loops for the loudness meters | They would save a tenth of a millisecond |
| A click that comes back every hour would pass the night checks | The short tests look for clicks |

## Back to the library, December 27, 2026

A small bedtime mixer was built, reviewed and published here overnight. Robert decided the next morning that it is a separate project with its own style and goals. This repository keeps only the library and the console that tests it.

The console went back to the exact files that the review above covers, so nothing in it is new. A fresh reviewer checked the removal and asked for clearer wording in the plan. It also found that two tests of the console had gone with the mixer: that Play can try again when the speakers do not open, and that the screens stay with a new sound while the one before it closes. Both are back. The mixer and its review are in the history, up to commit `9036d2a`. One thing is worth knowing for the next page that works offline: a browser that has opened such a page may keep showing it after the page is deleted, until the site's data is cleared.

## Strings, loops and one key for the whole mix, December 27, 2026

Six separate reviewers. None found a panic, a NaN, an overflow or a loud noise, in 337 runs of random commands and 1,824 hostile links. No sample went above 0.891.

### Fixed

| Found | Fix |
| --- | --- |
| "Check this device" said it compared eight test pieces and compared seven. The one it skipped was the new one | It uses one list, and a test holds that list to the files in `tests/golden` |
| A setting changed while a loop blends two rounds took up to 2 seconds, because the fading round kept the old value | Both rounds take it |
| A looped tone nearly vanished at each join, or swelled | A tone has no loop. It repeats already |
| The help promised the very same samples each time round, which is not true of the echo that sounds share | It says so, and what else a loop does: where it starts over, and that the first round differs |
| The key of C was 1,046.5 hertz for strings and 1,050 for chimes, a twentieth of a half step apart | One number for all three sounds. This changed the fingerprints of `porch` and `tunes`, the two pieces with chimes or strings |
| Tempo could not be set to 60 or 100 beats a minute, and it took many presses of a key to reach the next tune | Knobs for whole numbers move by whole numbers |
| A link could set a key between two notes while the knob showed one | Rounded |
| Below 1024 pixels, the six small knobs of the strings bunched on the left, and the panel for the whole mix was twice as wide as it needed | Both fill their row |
| The cassette sticker's tape was cut off, a tuning fork ran into its words, and the peg sat a pixel off its post | Redrawn |
| 13 of 17 mistakes planted in the engine got past `cargo test`. Fingerprints caught 7 of them | New tests for the worst: a loop of exactly one second, a sound started again, a new key in later rounds, and a setting changed during a blend |
| The help for `Engine` did not list strings, loops, key or scale, and nobody said that G to B are below C for chimes and strings | It does now |
| One function in `layer.rs` timed rounds, started them and blended them. The push of a finger, the highest pitch and the strength of a beat were each worked out twice | Split, and shared |

About 100 lines went as well: a fast path that did what the slow one did, setters that only set, and two Python tests of things the engine's tests and the fingerprints cover.

### Measured

Microseconds for one block of 16 layers, on an Apple M4, as average, 99.9% and slowest. A block has 2,667. Each figure is the fastest of 3 to 8 identical runs, and a second set of runs agreed within 1%, but for the slowest WebAssembly blocks.

| | Native | WebAssembly in Node |
| --- | --- | --- |
| 16 sets of strings | 82, 92, 93 | 247, 275, 309 |
| The same with 4-second loops, so two rounds play half the time | 97, 170, 170 | 283, 520, 522 |
| 16 drones | 99, 100, 100 | 144, 145, 170 |
| 16 sets of the biggest bowls | 83, 115, 115 | 86, 117, 117 |
| 16 fields of 24 crickets | 69, 92, 93 | 95, 123, 131 |
| 16 brown noises | 9, 9, 10 | 11, 11, 25 |

The review found that brown noise had become 70% slower and that the compiler worked out strings one resonator at a time. Three changes to how the code is laid out fixed both: strings went from 156 to 82 without a loop, and brown noise from 13.6 to 8.9. The samples stayed the same to the last bit. "Check this device" now times looping strings, the heaviest sound.

The engine grew from 189 to 277 kilobytes, because each layer has room for a second round. The WebAssembly file is 27.5 kilobytes compressed, up from 26.3. All thirteen eight-hour checks pass, and so do a thousand rounds of a loop and of a tune.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Give `Strings::new` five numbers and not an array | The linter allows seven arguments, and it already has three others that matter more |
| Ban loops under two seconds for strings, whose first note comes after one | They do no harm, and the help says how long a round of a tune is |
| A looped drone swells by up to 4 decibels where two rounds meet, because both hold the same notes | The help says so. Whether it bothers anyone is for Robert to hear |
| Move the loop knob to the same corner of every box | Taste, for Robert. Knobs fill by column |
| Show all six stickers of the strings | Its box has room for one or two |
| Let WebAssembly use SIMD, which takes strings from 247 to about 96 | The page would no longer open on older devices, such as an iPhone before iOS 16.4. Robert's choice. An ordinary mix does not need it |
| A test for an old key that lingers in a round that is fading out | It lasts two seconds at most, and the fix is one line beside one that has a test |

### After it was published

An old link whose only drone setting was the key moved the key of the mix but left the drone off, and the same went for chimes and their scale. The session that keeps the Awry Labs website found it. The test had tried only an old link with other settings in it. Now a former name switches its sound on, and the test tries each alone. Every setting that a link could hold before was then compared one at a time, in the old console and the new one: 469 links, and all switch on the same sound.

That does not mean every old link sounds the same. The drone used to start in D and the chimes in hirajoshi, and the whole mix now starts in C major. Links that the console made always named both, so they keep them. A link written by hand that left them out needs `key=2` or `scale=2` added.

## Scene files, December 27, 2026

Six separate reviewers. Hardening compared 300,000 damaged files with a second reader written from the format page, and 15,000 of them in Rust, Python and WebAssembly. There was no disagreement, no crash and nothing loud. The look review found the worst problems, on phones.

### Fixed

| Found | Fix |
| --- | --- |
| At the end of the page on a phone, a problem message covered Play, and Play was the only thing that cleared it | The message stays above Play |
| A long file name made the page wider than a phone | Names wrap, and are cut at 60 letters. Marks that turn text around are taken out |
| After a file opened, the note about it was off the screen, so it looked as if nothing had happened | The page goes back to the button, with the note in view |
| Old and new messages stayed side by side and disagreed | Each new action clears them |
| A file opened during a fade cut the sound off, and with two files the first could win | The page waits for every fade, and the last file chosen wins. The same goes for a link pasted over the page |
| A pan, distance or echo written out as 0 gave samples that differed by up to 0.00000002 from a file that left it out | It is the same as none |
| A loop under a second means never, and the console made it a second | It means never there too |
| `Engine.open` read a file of any size into memory before it refused it | It reads one byte past the limit and stops |
| The line number was wrong for a file that is not UTF-8, and 17 sounds gave a message about layers | Both say what is wrong, and where |
| A saved scene left out settings at their defaults, so a new default would have changed it | It has every setting |
| The format page left out what the console changes, how to loop strings, what the layer is for, and more | Rewritten. A test compares its table of sounds with the engine, and opens its example |
| Opening a scene built a second large engine on the stack and copied it several times, which took up to 3.4 megabytes. A Windows program starts with one, and the example in the help crashed there | `Engine::open_scene` works inside an engine that is already in place. A file that it refuses changes nothing |
| The test for rounding could not fail, and nothing tested `startTimbrel({ scene })`, Save scene or the note after opening | New tests. 14 of 32 planted mistakes had got through |
| A comparison in a web test took minutes to fail, and another compiled the engine 20,000 times | Bytes are compared, and one engine reads all 20,000 texts, in under half a second |

Also removed: the `Scene` type, which only stood between a file and an engine, the array of commands inside it, and two tests that others covered. Function names no longer go into the web build. Together this took 2.4 KB off the page's download.

### Measured

On an Apple M4, while other programs ran. A block has 2,667 microseconds.

| | Before | After |
| --- | --- | --- |
| Native, slowest block of any sound, 16 at once | 112 | 120. The averages are within 2% |
| The web engine, compressed | 27.5 KB | 55.0 KB |
| The web engine, compiled and started in Node | 0.16 ms | 0.18 ms, or 1 ms with a scene |
| Reading `night.json` once warm, native and web | | 0.010 and 0.013 ms |
| Reading the worst file found, 65 KB of brackets | | 1.2 ms |

Reading time grows in step with the size of a file. Half of what the web engine gained is code, and half is the table that exact numbers need. No phone has been measured.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Read numbers without Rust's own `parse`, to save 13.7 KB | It would be 50 lines of careful arithmetic in place of one line that everyone uses. The engine is well under its limit of 100 KB. **Look again** if that gets close |
| Build the web engine for size, to save 3 KB | Sixteen sets of chimes would be 18% slower |
| Read `\/` and no other escapes, to save 15 lines | Any program may write a name with escapes, and that is valid JSON |
| One function for lists and objects, and names inside the list of sounds | Shorter, but harder to follow |
| Build links and scene files from one list | Links leave out defaults to stay short, and scenes keep them |

### After the first push

The checks on Windows failed, and nothing was published. The speed review had found the reason, and only the help had been changed. Two more reviewers then looked at the repair, and at the picture and tags that a link to the console now has.

| Found | Fix |
| --- | --- |
| A test for "a refused file changes nothing" could not tell when that was false | It plays another scene first, and the mistake is one that would be heard |
| In a square cut from the middle, the name on the picture read "REL" | The name is in the middle, and larger |
| Half of the strips in the picture had another color than on the console | Six sounds with their own colors |
| Safari on an iPhone shares a page's canonical address in place of the real one, so a shared mix would be lost | The page takes that tag out when its address holds a mix. Not tried on a phone |

## Sound files, December 27, 2026

Every sound is now a file that the engine reads, those that come with Timbrel too. Six separate reviewers. Hardening wrote files to break the engine, and found a hang, two crashes and a sound that could read another layer's numbers. Only a file of your own could cause any of them.

### Fixed

| Found | Fix |
| --- | --- |
| A voice that struck itself again after 0 samples never let time pass, and the program hung | While something is being struck, the next wait is at least 64 samples, wherever it is written |
| A file without voices could need more numbers than there is room for, and crashed as it started | It is counted before the voices too |
| A formula that was only another name, as in `out = wave`, took that signal away from its own name. What used it then got numbers of another layer, or crashed | A result with a name stays where it is |
| The guard against slow files let through one that took 55 milliseconds of the 2.7 that a block has, and with 16 layers another took 174 | It now counts how often a run can be cut in two, both ears, and what `%` and `sine` really take. `%` of a huge number no longer takes a hundred times as long. The slowest file found that gets through takes 1.1 |
| Voices started by chance were sometimes struck too early or never. One could act after its life was over. A name made in `often`, or `rings` used twice, came out differently depending on how the time was cut up | Fixed, or refused with a reason. A test cuts the time in many ways and compares every sample |
| Reading one file could take 11 milliseconds | At most 2,048 numbers in all formulas. The slowest file found takes 0.9, and those here up to 0.11 |
| `tone` hid a number that is no number | It lets it through, so the layer is silenced and counted |
| With many voices, one sound took 65 milliseconds to start. `leak` ignored the right ear of its input, and `stream` could not be the name of a setting | Counted, fixed and allowed |
| A setting could be called `do`, `file` or a word of Python, and then no command could reach it | Those names are refused |
| On the console, a new version of your own sound was often refused, because the old one was still fading | It waits a little longer |
| Your own sound's box ran off the side of a phone, hid its error message, and took up a screen even when it was off | Ten changes to its layout |
| The new page about sound files left out rules that a first sound runs into | Rewritten. A test plays every example on it |

The formulas were one file of 1,900 lines and are now six. Eleven names that meant two things have one each. The editor on the console has a file of its own. 131 lines went, most of them checks that were made twice.

### Measured

On an Apple M4, 16 layers of one sound at its busiest, while other programs ran. A block has 2,667 microseconds.

| Average and slowest | Before the review | After |
| --- | --- | --- |
| Native, downpours | 229 and 270 | 203 and 234 |
| Native, crickets | 292 and 362 | 224 and 287 |
| Native, strings | 147 and 241 | 146 and 228 |
| Web engine, crickets | 611 and 740 | 424 and 550 |
| Web engine, streams | 435 and 493 | 352 and 413 |
| Web engine, drones | 409 and 464 | 394 and 448 |

Before sounds were files, the slowest native block of any sound took 120. So reading them costs up to twice the time, and Robert has accepted that. The web engine went from 55 KB to 133 KB compressed, and an engine from about 280 to 440 KB of memory. No phone has been measured.

Tone, noise, brown noise and the fan give the same samples as before to the last bit. The other nine differ by at most 0.00000018, which is rounding. The golden piece of only tone and noise kept its fingerprint, and the seven others have new ones.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Do not cut a layer when the key changes, unless it reads the key at that moment | 64 key changes in one block, with 16 layers of strings, can take the whole block. Nobody plays that. **Look again** if notes ever come from a keyboard |
| Hold the time guard to 16 layers and not one | It would refuse the crickets that come with Timbrel. Many heavy sounds of your own can still be too much together |
| Four voices at a time with instructions that work on four numbers in the web engine | Robert has yet to decide on that |
| Work out two or three voices one by one in the web engine | Faster drones, slower downpours, more code |
| Leave out `sign`, and starting one voice by its number | Short, and a sound of your own may want them |

### After the first push

It was pushed twice before it could be published, because GitHub's checks found what no reviewer had: making an engine needs too much stack.

| Found | Fix |
| --- | --- |
| A test that made several engines overflowed the 2 MB that a test gets on all four systems. It had passed here with little to spare | Tests get 8 MB |
| On Windows, a program starts with 1 MB, and an unoptimized build made two or three copies of the engine there. Even the examples in the help failed | The compiler makes the engine, straight into a box, and the new `start_over` gives it its seed. The help shows how, and Python and the web engine do the same. The examples pass here on half a megabyte |

## An engine in parts, December 27, 2026

Five separate reviewers. The page looks the same, so nobody reviewed the look. None found a wrong sample, a panic or a loud noise. One played small engines and usual ones side by side at random, in eight sizes and 25 seeds each, and they never differed.

### Fixed

| Found | Fix |
| --- | --- |
| Ask `build-small.sh` for 8 layers, as the README invited you to, and the web engine crashed as it was made. It was built on the stack first | It starts over in place, which takes no stack at all. No size needs more than 30 KB now, up to 128 layers |
| An engine with room for 6 sounds forgot four of them when the fifth came, though all six fit. Each was then read again when it next started, up to a millisecond on the audio thread | It forgets sounds only when the new one really does not fit |
| A megabyte of stack was set aside in the web engine, and never used | It gets 64 KB |
| The help said that leaving out the echo changes no samples | Sounds that send something to the echo do change. It says so |
| The line for `Cargo.toml` in the help did not work, because Timbrel is not on crates.io yet | It names the repository |
| "There is no room for another sound" was also the answer of an empty engine that was too small | "There is not enough room for this sound". The help says how much room sounds take |
| An engine with room for no sounds could be made | It does not compile |
| `with_room(7)` read as room for 7, but 7 is the seed. `MAX_LAYERS` was no longer the most | `with_seed`, `USUAL_LAYERS` and `USUAL_SOUNDS` |
| The code that all files share knew what can be wrong with a scene, in six separate conditions | `scene.rs` knows it, and one condition is left |
| Nothing tested a small engine that is crowded and busy, or that asks for an echo it lacks | Both are tested |
| The format page gave limits that hold only for a usual engine | It says what holds for others |

Also removed: comments that repeated the help, a second example, a setting that did nothing, and an error that was worked out twice. New tests hold a sound to its limits on formulas and numbers.

### Measured

| | Before | After |
| --- | --- | --- |
| Web engine, compressed | 132 KB | 125 KB |
| Web engine, memory of a page | 1,664 KB | 704 KB |
| Small web engine, compressed | | 90 KB |
| Small web engine, memory of a page | | 320 KB |

Two cuts by the performance reviewer made both smaller without changing a sample: letting the compiler see the whole web engine at once, and one copy of the code that looks up names in a file.

One block in the web engine, in microseconds, with 16 layers, or 4 in the small one. A block has 2,667.

| Average and slowest | Before | After | Small |
| --- | --- | --- | --- |
| Downpours | 287 and 402 | 238 and 267 | 125 and 162 |
| Crickets | 361 and 565 | 346 and 528 | 226 and 410 |
| Streams | 349 and 408 | 352 and 421 | 222 and 294 |
| Fires | 94 and 107 | 67 and 80 | 32 and 48 |
| Drones | 394 and 471 | 388 and 410 | |

The small one is built for size, so each of its layers takes about twice as long. The worst found for it, crickets with 64 new settings in every block, takes 1,412 on average and 1,797 at most. Outside the web, nothing changed by more than chance: 0.3% over 22 mixes.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Let the compiler see everything at once outside the web too | Rain and fire get faster, but streams 8% slower, crickets 5% and drones 4% |
| Work out rare formulas for one voice at a time, to save 1.8 KB | Wind and surf get 13% slower outside the web |
| Write our own reader of numbers, to save 14 KB | It has to round every number exactly right. Still the largest cut left. **Look again** if a page needs less than 90 KB |
| A linker flag that saves another 0.9 KB | Hard to explain for 1% |
| Run the tests with parts left out as well | They play all kinds of sounds. Every part is compiled alone on each push, and the small web engine is played against the full one |
| Let a new sound take the place of its older version when the engine is full | The old one has to stay until the new one proves right. The help says that there has to be room for both |
| Allow unused code where scenes are left out, in place of a condition | It would hide code that really is unused |

## The listening test, December 28, 2026

Six reviewers read and tried the listening test: 21 pairs of a real recording and Timbrel, on one page that can be sent to people. The engine did not change.

### Fixed

| Found | Fixed |
| --- | --- |
| Two recordings were the same on both sides, and Timbrel never is. With headphones, that gives it away. Two reviewers measured it separately | Both halves of every pair play one side in both ears |
| Two of our three fires had no crackle at all, against recordings with 15 and 76 crackles. The search for settings had compared only how loud each band of pitch was | It counts the crackles too. The three fires now have about as many as their recordings |
| The hiss behind two of the crickets was up to 21 decibels too bright | Set again by its lowest and highest bands. All three are now within 2 decibels of their recordings above 8,000 Hz |
| Closing the page at the end, or opening a link to a recording there, lost all 21 answers without a warning | It warns until the answers are saved, and links open in a new tab |
| If the browser had put the page's sound to sleep, answers counted without anything being heard | Playing wakes the sound, and the answers unlock after three seconds of each clip have really played |
| One clip that could not be read would have ended the test | That pair is left out, and the rest counts |
| "Play the noise" and then "Start the test" at once played the noise over the first pair | It plays only on the first screen |
| The Tab key reached "B is real" sooner than "A is real", and on a phone a pressed button could stay a different color from its twin | Both sides are the same for keys and for touch |
| A damaged or edited file of answers was counted wrongly, or stopped the tally without saying which file it was | Each file is checked and named. Two different files from one listener are refused |
| A download stopped halfway left a broken file that blocked every later run | It is moved into place when it is whole |
| The guide's commands failed on a new Mac, and it gave the wrong size for the download | Commands that make their own Python, and the measured size |

Also done: the buttons no longer move or blink between pairs, a playing clip keeps its letter, a strip of label tape ties the page to the console, and names say what they hold. The table of scores for each sound and a list of seven questions are gone.

### Measured

| | |
| --- | --- |
| Making the page, with the recordings already here | 6 seconds |
| The page | 12 MB |
| Two clips ready to play | 20 milliseconds, 42 at most |
| Loudness of two halves of a pair | Within 0.1 decibels |
| MP3 quality | 160 kilobits a second for one side. That is about 320 for two, where the reviewer's estimate put the errors well below what can be heard, equally for both halves. Not measured again for one side |

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| The page's own audio player in place of Web Audio, to save 20 lines | Stopping a clip would click, and the two halves could become ready at different times |
| Match real peaks by making our cracks and drops louder | That changes a sound, so it waits for Robert's ears. The plan lists what the recordings say |
| Commit the search that chose the settings | It was used once. Its result is in clips.json. **Look again** when sounds are tuned against recordings |

Not checked: Safari, Firefox, and whether a bird or a voice is in one of the calm stretches. Someone has to listen to all 21 pairs once.

## Notes, December 28, 2026

Six reviewers read and tried the first step of phase 2: a command that sends a note, a list in sound files that says what to do with it, and keys on the console. No existing fingerprint changed.

### Fixed

| Found | Fixed |
| --- | --- |
| A file built for it could take twice the time that a block has, with 64 notes in one block. Every note cuts the time that is worked out in one go, and the check of a file did not count that. Two reviewers found it separately | It counts 64 cuts for a sound that takes notes. The slowest such file that still passes takes half a millisecond of the 2.7, outside the web |
| An instrument that was started again while it faded out came back over 1.5 seconds, so its first notes were nearly lost | It is back within 5 milliseconds, as a new one is |
| Keys pressed while an older version of a sound faded out were kept, and then all sounded at once | They do nothing until the new version is there |
| Two keys pressed quickly could both play the second pitch. A test found this one during the fixes | Each press keeps its own |
| The lamp beside the Python stayed lit when the same key was played twice | Any note puts it out |
| A signal in `play` could not have the name of a number of the note | Each list has its own names, as the guide says |
| On a phone, a switched-off box had lost its explanation, and the two faders had their words on the wrong ends | Both as in the other boxes |
| A right click played a note, a focused key covered its neighbors, and the keys were too clean for this desk | Left clicks only, a ring inside the key, and grime |
| The guide did not say that notes are dropped if they come before the start or find every voice busy, that high notes need care with harmonics, or how a held note ends | It does, with the ranges and what Python uses if you leave a number out |
| Four places still said that every sound but a tone can loop | They name sounds that take notes too |

87 lines went as well: three kinds of error that one existing kind covers, a second copy of the last note, and tests that repeated others.

### Measured

Microseconds for a block of 16 layers with all voices sounding, average and slowest, on an Apple M4. A block has 2,667.

| | Outside the web | With 64 notes | On the web | With 64 notes |
| --- | --- | --- | --- | --- |
| The small organ | 144 and 147 | 254 and 256 | 252 and 273 | 371 and 404 |
| The thumb piano | 68 and 70 | 127 and 128 | 110 and 126 | 179 and 197 |
| 8 strings with 12 rings each | 99 and 99 | 211 and 213 | 216 and 238 | 353 and 380 |
| 16 voices with 8 harmonics each | 250 and 251 | 436 and 438 | 505 and 543 | 715 and 750 |

What existed is as fast as before, within 2%. The engine for the web grew by 1.7 KB to 127 KB to download.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Build the web engine with SIMD, which works out four numbers at once | It is 10 to 49% faster now that sounds are files: drones take 196 instead of 381, strings 135 instead of 232. Every fingerprint is the same, and it costs 6 KB. But a browser without it could not load the page at all. **Robert's to decide** |
| Count the cuts of other commands too | 64 changes of a setting in one block can take a hostile file to 2.9 milliseconds, more than a block has. That was so before. A stricter check would refuse our own crickets. **Look again** when settings no longer cut the time |
| Play a key on a phone when the finger lifts, so that a scroll that starts on the keys plays nothing | Notes would come late |
| Wider keys on a phone | White ones are 37 to 41 pixels wide. An octave has no room for more |
| A shorter fade at the start of an instrument than 5 milliseconds | One that also hums would click. The guide says how to keep the edge of a first drum |

Not checked: Safari, Firefox, a real phone, and how any of it sounds.

## Only the newest version counts, December 28, 2026

Robert decided that Timbrel ignores backwards compatibility until he says otherwise. What existed only for older versions is gone: the page on getting an earlier sound back, the reader for the key of a drone and the scale of chimes in old links, and the version number in links. No fingerprint changed.

The same decision settled the SIMD question from the last two reviews. The web engine now uses it, and needs a browser from March 2023 or later.

Microseconds for a block of 16 layers in WebAssembly, on an Apple M4: the average, and what 99 of 100 blocks stay under. A block has 2,667.

| | Before | With SIMD |
| --- | --- | --- |
| Drones | 373 and 389 | 195 and 209 |
| Strings | 408 and 448 | 231 and 270 |
| Crickets | 418 and 468 | 301 and 340 |
| Streams | 361 and 400 | 272 and 323 |
| Rain | 226 and 254 | 214 and 257 |
| Surf | 120 and 191 | 93 and 146 |
| Chimes | 128 and 140 | 83 and 98 |
| Wind | 94 and 102 | 78 and 91 |
| Fan | 74 and 83 | 52 and 60 |
| Fire | 70 and 82 | 60 and 73 |

It costs 6 KB to download, 133 in all. The small engine grows by 1.3 KB to 93.

A small change, so two reviewers read it, one the code and one the documentation. Speed was measured as above, and the console was played in Chrome.

| Found | Fixed |
| --- | --- |
| The README named browsers that can run the engine, but the console's styling needs newer ones | It gives both |
| Seven sentences still said how something used to be, or what a later version might change | They say what there is |

A hundred thousand hostile links did no harm. Not checked: Safari, Firefox and a real phone.

## Six sounds of nature and 32 layers, December 28, 2026

Thunder, birds, frogs, owls, loons and cicadas, each with a box on the console, and room for 32 sounds at once instead of 16. Four reviewers: hardening and speed, clean code and less of it, documentation, and the look of the page. No older fingerprint changed. `dawn` is new.

| Found | Fixed |
| --- | --- |
| Every cicada gave a buzz of one second before its first song | It is silent until then |
| An owl `kind` between two whole numbers mixed the rhythms of both | It is rounded |
| After the birds were switched on, it could take five seconds until one sang | The first of each kind of animal calls at once |
| The owls and frogs said that they answer each other. They do not | They say what they do |
| Between 1024 and 1125 pixels wide, the box of the owls cut off a knob | Five small knobs take two rows there |
| The zipper of the cicadas lost its teeth when it was open | They follow both edges |
| The check of a device timed the strings, but cicadas are heavier now | It times 32 trees of cicadas |
| The haze of the cicadas jumped when Heat changed | It takes a third of a second |
| The nearest thunder went past the limit, so the limiter turned the rest down with it | A third softer |
| A change of Pace can wait a minute for the next call or strike, and nothing said so | The files say so |
| Names that misled, a number worked out three times, and values that nothing read | Renamed, shared or gone |
| Five numbers in the documentation were from before | They are from now |
| The test of the limiter took more layers for flat tops | It counts the samples at the very top: 2 in 10,000 |

Microseconds for a block of 16 layers in WebAssembly, on an Apple M4: the average, and what 99 of 100 blocks stay under. A block has 2,667.

| | Average | 99 of 100 |
| --- | --- | --- |
| Cicadas, 12 each | 300 | 315 |
| Birds, 12 each | 155 | 182 |
| Frogs, 16 each | 118 | 150 |
| Thunder | 55 | 75 |
| Loons | 24 | 51 |
| Owls | 22 | 57 |

With 32 layers of cicadas, all looping, the average is 850 and the slowest block took 2,000. A device three times slower could not keep up with that. A cheaper formula for them is worth trying.

The full engine is 137 KB to download, 4 more than before, and takes 896 KB of memory. All six sounds played for eight hours without a click, a repeat or a change in loudness.

Not checked: how any of them sounds, Safari, Firefox and a real phone.

## Twelve instruments, December 28, 2026

A piano, an electric piano, an organ, a guitar, a bass, a violin, a flute, a clarinet, a bell, a marimba, a pad and drums. Each is a sound file that takes notes, and each has keys on the console. Four reviewers looked at hardening and speed, clean code, documentation, and the look.

### Found and fixed

| Found | Now |
| --- | --- |
| A bright bass or guitar, played hard, got louder with every overtone, and clipped | Each overtone is softer than the one before |
| Once all the strings of a piano rang, the next note took one of them with a click. Five more did the same | The old note fades out in three milliseconds first. A test listens for the corner |
| The highest notes of the piano and electric piano were silent | They sound. A test plays them. Only a guitar and a bass fade away that high, octaves above any real one |
| Loud chords went past the limit, so the limiter turned the rest down with them | Piano, guitar, bass and marimba are softer |
| Overtones too high to play were played at a wrong pitch | They are left out |
| The organ sounded for a note without force | It is silent |
| Instruments that hold a note leave out the next one when all their voices are busy, and nothing said so | Each says how many notes it has room for |
| Eight of the twelve switches did not look like what they are | Drawn again |
| Nothing on the keys of the drums said which drum they play | They have names |
| At 1024 pixels wide, a box was too tall to see its dials and keys together | It is shorter |
| The keys were 39 pixels wide on a phone | 43 |
| Bell, marimba and drums had a dial for the length of a note, which did nothing | It is gone from their boxes |
| The page was built with a file that only its tests need | The tests read the original |
| No example of an instrument in the README, and sentences that were hard to follow | A piano plays a chord there |

The fade took the piano and the guitar over the limit of what a sound may take to work out, so that limit is a tenth higher. The slowest file found that it lets through takes half a millisecond, and 1.3 with 64 changes of a setting in every block.

### Speed

Microseconds for a block of 16 layers in WebAssembly, on an Apple M4, with four notes for every layer each tenth of a second: the average, and what 99 of 100 blocks stay under. A block has 2,667.

| | Average | 99 of 100 |
| --- | --- | --- |
| Pad | 305 | 321 |
| Organ | 295 | 314 |
| Clarinet | 234 | 251 |
| Violin | 198 | 211 |
| Flute | 189 | 202 |
| Electric piano | 185 | 262 |
| Piano | 169 | 310 |
| Marimba | 163 | 228 |
| Guitar | 134 | 260 |
| Bell | 130 | 256 |
| Drums | 125 | 137 |
| Bass | 84 | 201 |

The full engine is 141 KB to download, 4 more than before. The small one stays at 93.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Let a held instrument take over a busy voice too | A note that is still held would stop under the finger. A chord of more than six on one violin is rare |

Not checked: how any of them sounds, Safari, Firefox and a real phone.

## Songs, December 28, 2026

A song file, read by a crate of its own, plays from Rust, Python and the browser, and the console has a box for it. An engine has 40 layers instead of 32. One reviewer looked at the crate first, and then three at everything: hardening and speed, code and documentation, and the look of the page. No older fingerprint changed. `frere_jacques` is new, and is the same in Python and the browser.

| Found | Fixed |
| --- | --- |
| A song with a mistake in one part silenced other sounds, or left its layers busy | All of it is checked before any of it starts |
| In a browser, the other parts of such a song played on, and its lamp said "In use" | There too, all or nothing. The box tries a song on a spare engine first |
| With 64 commands waiting, a song was silent and said nothing | What is for now needs no room |
| Two songs could share a layer | A busy layer is refused |
| An error while a block was made lost the sound around it | Only the start of a song can fail |
| The tempo was looked up again from the start for every note | It is found at once |
| A file of 120 MB broke the reader until the page was loaded again | A song has at most 100,000 notes, and its file 16 MB |
| A chord of 30,000 notes held up one block for 11.7 milliseconds | At most 64 go in a block, and that chord's slowest takes 3.8 |
| Stopping a song of 100,000 notes took 40 milliseconds | 0.7 |
| A song that was read slowly could switch off the one after it | Only the last turn of the switch counts |
| Mistakes in a level or a setting did not say which part, and a wrong layer gave a number of 20 digits | They say so |
| On a phone, a mistake switched the box off, which hid the mistake | The box stays open while there is one |
| The list of songs could name one that was not on the sheet | It only offers songs to start from |
| The record player was wider than any other switch, and its lamp touched it | It is a fifth smaller |
| Two stickers were too small to read | Fewer and larger words |
| On Windows, two examples ran out of stack: with 40 layers, one engine takes 760 KB of its megabyte, and starting over took another 124 for the echo | The echo is cleared in place |
| A test of the song box waited a fixed number of turns, too few for a slower machine | It waits until the song is read |
| The guide to songs left out the range of pitches, how many sharps a note can have, and where loudness carries over | It has them |

### Speed

| Notes in the song | To read it in a browser | To hand it to the audio thread |
| --- | --- | --- |
| 1,000 | 2 ms | 0.6 ms |
| 20,000 | 14 ms | 12 ms |
| 100,000 | 67 ms | 42 ms |

The round takes 24 microseconds a block on average, and its first block 363. Eight parts of four-note chords at 600 beats a minute take 66 and 466.

The full engine is 144 KB to download, 3 more than before, and takes 1,024 KB of memory. What reads songs is another 72 KB, and only a page with songs loads it.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Hand over a very long song in pieces | It happens once, as the song starts, and only matters for songs far longer than most |
| Keep the rule for what goes in each block in one place | The audio thread cannot use the crate. A test compares the samples of both |
| Show more of the stickers on small screens | The text comes first there, as in every box |

Not checked: how the songs sound, Safari, Firefox and a real phone.

## Expression, December 28, 2026

A song leans into its phrases, slows down before its last note, and strays a little in time and loudness. Two reviewers: hardening, music and speed, and code, documentation and look. At 0, the round still has the fingerprint from before. At 1, the usual, it has a new one.

| Found | Fixed |
| --- | --- |
| Notes on the same beat of one part, such as a kick and a hi-hat, came up to 18 milliseconds apart | They stray together |
| 35 notes of the violin in "Ode to Joy" ran up to 9 milliseconds into the next | A note ends with the start of the next, wherever that strays to. None does now |
| A phrase of one note was always softer than written, and an accompaniment by a quarter of the step between two marks | The average of a phrase's notes is worked out from those notes |
| "When the Saints" slowed into its last hi-hat, after the last chord | It slows into the last chord |
| In a long phrase, a new tempo came more than a beat early | It comes on its beat |
| The player split the lines of the round at odd places | They are marked in its file |
| `powi` does not promise the same bits on every machine | Plain multiplication |
| On a phone, the dial stayed in the box while the song was off | It hides with the rest |
| The guide said more about phrases and slowing than was true, and one example did not run | It says what happens |

A song of 100,000 notes takes as long to read with expression as without. What reads songs is 77 KB to download, 5 more than before.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| A part that comes in late counts the silence as the start of its first phrase | Only the first few notes are a little softer. Marking the phrase puts it right |

Not checked: whether anyone prefers it to playing as written. That is what the listening test with ten people is for.

## 64 layers, December 28, 2026

What playing sounds remember lies in one place now, and each takes only what it needs. So 64 layers fit where 40 did. Two reviewers: hardening and speed, and code and documentation. No fingerprint changed.

| Found | Fixed |
| --- | --- |
| A sound without settings wrote past what it had, which was harmless as long as each had room for the largest | It writes only the settings that it has |
| A start with no room beside many loops was only counted, so a song could have lost a part | One for now is refused with the reason, and a song does not start at all |
| An engine with one layer could never loop rain, and did not say so | It refuses the loop |
| The help blamed a busy layer for every start that was ignored | It names both reasons |
| A test said that a loop goes on once there is room, and never checked it | It does |
| Three places still said 40 layers, and one 32 | 64 |

The first reviewer played about 1.6 million blocks of random commands on engines with 1 to 4 layers, next to one with 64. All samples were the same, and what the sounds remember never overlapped or leaked. Blocks take as long as before. When 32 sounds end one after the other in a single block, moving the rest together costs less than 30 microseconds.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| With 49 or more streams that all loop at once, the last ones never get the room for a second round | They play on without a gap. Nobody needs 49 streams |
| Keep room free for layers that are silent | Then four loops of rain could wait for each other in an engine that is nearly empty |

## Links to the privacy and project pages, December 28, 2026

A small change to the footer, so only the design reviewer looked at it, in four sizes from 320 to 1,440 pixels wide. It found one thing: on a phone, the Privacy link was 43 pixels wide, and a finger needs 44. It has them now.

## Sheet music, December 28, 2026

Timbrel reads sheet music as songs, and writes it, in Python and on the console. Three reviewers: hardening and speed, code and documentation, and the look of the page. Forty-eight real scores, free of copyright and written by MuseScore, were read with this and with a small reader made only to compare. In the 34 without repeats, the notes and their lengths are the same, but for one place where the small reader was wrong. In the 14 with repeats, no note is missing. All stay the same after writing them out and reading them again. All files that were written pass the official rules of MusicXML 4.0.

| Found | Fixed |
| --- | --- |
| A file of 80 KB could ask for 9 GB of memory, in five ways: marks under a repeat, entities, thousands of parts, very long words, and long lists of endings | There is a limit for each. The worst of those files now takes 0.2 seconds, and none over 210 MB |
| An octave of -3,000,000,000 stopped the reader | It is a pitch that cannot be played, like any other |
| A song of 52 KB could become 6.4 GB of sheet music, most of it rests | Only the first voice is filled with rests, and one part has up to 64 voices |
| Many slurs that never end took 7 seconds to read | A tenth of a second |
| A tie that leads into another voice became two notes | One note |
| Signs that repeat a measure, swing, pedals and changes of instrument in the middle, plucked strings, second words on a chord, and words on a rest went missing without a word | They are listed |
| Singers became pianos, and the list did not say who plays what | They become clarinets, and the list says so |
| Drums were written as notes with a pitch | They are written as drums |
| A length could change in its last digit when a song was saved and read | It stays the same to the last bit. This adds 22 KB to what reads songs in a web page, which is now 100 KB to download |
| The first fix for the memory left out the repeats of a part that ends before the others | It plays them, and a test makes sure |
| A mark for a tempo far past the end refused the whole file | It changes nothing, so it is ignored |
| On the console, the list of what is left out was black on black, went away as the song began, and could not be scrolled with a keyboard | It can be read, stays, and takes the keyboard |

The hardening reviewer also changed the real scores at random, about 220,000 times. Nothing else stopped the reader. Songs without the new staccato, tenuto and accents play as before: 450,384 commands, all the same.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| List a sign for several measures of rest | The measures are in the file as well. The sign only draws them together |
| Refuse a sound that Timbrel does not have | It can be one of your own, added before the song plays |
| Share the few lines that both web modules for songs begin with | There are two of them, with about 35 lines in common |

Not checked: files from Finale, Sibelius and Dorico, how the scores sound, Safari, Firefox and a real phone.

## Documentation that a language model can use, December 28, 2026

The first screen of the README now has what Timbrel is, the command to install it and an example that runs. Four whole programs are in `examples/`, one of which checks a result in numbers. All of them, the Python in the README and the tables in [BUILT_IN.md](BUILT_IN.md) are tested against the engine. The example for a web page was tried by hand, with only the files that it names.

Two small models with nothing but a draft of this and the documents it links to each did a job: a piece of music with birds behind it, and a new sound with two settings. Both worked, going by the numbers.

| Found | Fixed |
| --- | --- |
| Nothing said how to fade a sound out, or that a song lasts 7.5 seconds longer than its notes | Two of the examples do both |
| The example of a check only worked for 30 seconds of sound | It works for any length |
| Nothing said that samples come in two columns, or that a voice is left out when all of its kind are busy | The example and the guide to sound files do |
| Two things in a sound file cannot share a name, which the guide did not say | It does |
| The message about a formula where only a name can go did not say what to do | It does |
| The default of `loop` was missing | It is in the table |

One try with each job shows where a reader can stumble, and not how often.

## Sounds from recordings, December 28, 2026

`fit` brings a sound closer to recordings, and wind and fire were retuned with it. One reviewer looked at all of it: hardening, code, documentation, speed and the two sounds. Tests that were already here found two of the problems.

| Found | Fixed |
| --- | --- |
| The first comparison counted the rumble of wind on a microphone as much as the rustle of leaves, so sounds went dark | Pitches count as much as ears hear them |
| Ten seconds cannot show gusts, so the search flattened them: from a swing of 11 decibels to 7. A test noticed | `keep` leaves lines alone. The gusts are as they were |
| No recording of wind howls, and the search moved the howl up an octave | The howl is as it was |
| Nine built-in sounds could not be fitted, because some of their numbers must be whole | Such numbers stay. A test moves the numbers of every sound at random |
| Very small numbers were written as 1e-05, which formulas do not know, so good versions were thrown away | They are written out |
| An instrument that waits for notes came back unchanged, as if it had worked | It is refused, with the reason |
| A file with few samples a second would have made any sound dull | It is refused below 28,000 |
| Wrong stretches, settings, rounds and channels ended in odd errors or were accepted, and a long recording took a gigabyte | Each is checked, and a stretch has 60 seconds at most |
| The guide could be read as if the fitted settings measured the weather | It says that they do not |

The search does what the published method, separable CMA-ES, says. Most of its time goes into rendering: 15 seconds of sound take about 45 milliseconds, and describing them 13. Four processes make it 2.9 times faster.

### Left alone, and why

| Suggestion | Reason |
| --- | --- |
| Use several processes unless told otherwise | On a Mac or Windows, that breaks any script without a main guard. The guide says how |
| Compare shorter stretches first, and longer ones later | It would save up to 40 percent. **Look again** if fits take longer than people want to wait |
| Stop one part of the search from growing while its steps are large | A small safeguard that made no difference here |

Not checked: how the new wind and fire sound, and recordings made with a phone.

## Quick switches and menus that remember, December 28, 2026

Robert found that the song menu forgot what was picked, and that switches took their time while the console played. Every fade took 1.5 seconds, and nothing could change that. Now `set_fade` can, and the console uses a tenth of a second for its switches. One reviewer looked at the code, the documentation and the races, and one at the page.

| Found | Fixed |
| --- | --- |
| The first version left the quick fade on, so it also cut off bells that still rang at the end of a song | Only switches are quick. Stop and the end of a song take 1.5 seconds, as the Python beside them does |
| After an edit, the menu still named the song, and picking that one again did nothing | It goes back to "Pick a song" once the text changes |
| The menu for your own sound would have said "Rain" before anything was picked | It starts with nothing picked |
| A wrong song file, opened while another plays, ended the music | The first one plays on, and the box says what is wrong |
| Going through the sounds one after another asked every time whether to replace the text | It only asks if something was typed |
| Two descriptions in Python still promised 1.5 seconds | They name `set_fade` |

A fade of 0 takes 5 milliseconds, so it does not click. The largest step there was smaller than those of the rain itself. A new sound is heard within a tenth of a second of its switch, and another song after a quarter.

## Instruments from notes, December 29, 2026

`fit` learns from single notes as well now. One reviewer tried odd input, every real note, the example in the guide and the speed.

| Found | Fixed |
| --- | --- |
| Low plucked strings and high notes of a flute were heard an octave or more off | The pitch is found in finer steps, without hiss, and checked for an octave. All 30 real notes come out right |
| A note after more than four seconds of silence was refused as silent | The silence before a note does not count |
| An instrument that begins slowly was apart from itself, because the end was missing | It plays half a second more, and that is cut off again |
| The guide said that no instrument is more than 0.5 from itself. A pad is 1.6 | It says 1.6 |
| Noise had a pitch, and very short notes, a force of 0 or a start that is no number ended in odd errors | Each is refused, with the reason |
| Drums pick a drum by pitch, so the one that is found can mean another drum | The guide says to give it |

Rendering takes about three quarters of the time. Two processes make a search 1.5 times faster, and four 2.9 times.

Left alone: a loud click before a note counts as its beginning. The guide says to cut it away. Not checked: how a fitted instrument sounds.

## Noise behind recordings, December 29, 2026

Taking the noise off a recording was tried first, and left marks that counted as part of the sound. So the same kind of noise goes under each sound that is tried. One reviewer tried odd input, other kinds of noise, the guide and the speed.

| Found | Fixed |
| --- | --- |
| A hum came back as broad noise, 3.7 decibels too loud | It is learned in finer steps, and comes back within 1 decibel. It still swells a little, where a real one is steady |
| A negative length, or a stretch that was all note, was taken as noise | Both are refused |
| A rumble that people hardly hear hid where a note begins | Only what people hear counts there |
| Noise by itself passed for a recording now and then | The sound has to be a quarter of what is heard |
| Noise that was the same in both ears had a pitch | It has none |
| The same noise was made again for every try, which was up to 40% of the time | It is kept for the whole round |

A test for the hum found one more: a note could be read two octaves too low, because the check for that ran only once.

Not checked: a real recording with noise of its own.

## Ten more instruments, December 29, 2026

Three reviewers: one tried to break the instruments and timed them, one read the code and the documentation, and one looked at the page.

| Found | Fixed |
| --- | --- |
| On the console, the new boxes took the layers of songs and of your own sound | Your own sound comes after the last box, and songs after that, wherever that is |
| A song with more parts than there are layers left would have been refused | It begins on an earlier layer, and plays as long as the boxes there are off |
| Marching drums were written to sheet music as notes with a pitch, and never came back | Each has its own line and number, and a part named after a marching band or a drumline comes back as them |
| "Flute 1" became a guitar, because of the lute in it. A string bass became an electric one | Both are right, and so are kettle drums, a basset horn and three foreign names of the double bass |
| `fit` had moved how long a plucked string has to make way for the next | It leaves that alone, and the double bass has the right number again |
| One loud stroke on the timpani was as loud as the limiter allows | They are 4 decibels softer |
| Tuning was only tested at three pitches | It is tested at both ends of the range that each instrument names |
| The octave knob of both drum kits made the names on the keys wrong | Drums have none |
| Four switches looked like something else, or hardly moved. A sticker looked like a soldier, which is not the style | Drawn again |

Also gone: a variable that never varied, in seven files, and factors of 1. The samples stayed the same.

Microseconds for a block with 64 notes on 16 layers, of the 2,667 that there are: the double bass takes 64, the marching drums 256, and the others 326 to 407. A piano takes 423.

Left alone: the lowest and the highest notes of the cello, the double bass and the timpani are 13 decibels apart in loudness, where our other instruments have 2 to 9. Some of that is how the real ones are. **Look again** once Robert has heard them.

Not checked: how nine of the ten sound. Robert likes the double bass.

## Ten sounds of nature, December 29, 2026

Three reviewers: one tried to break the sounds and timed them, one read the code and the documentation, and one looked at the page.

| Found | Fixed |
| --- | --- |
| The ravens clicked if Hoarseness was changed in the middle of a call, and the mud ticked with Thickness | Both glide |
| Green leaves were 7 decibels louder than dry ones, and the test for peaks only tried the dry end | They are equally loud, and the test tries the loudest end |
| A downpour on a roof that rings was no louder than medium rain, because long rings left no room for three drops in four | Rings get shorter as the rain grows, and the drumming grows faster |
| The slaps of the waterfall could not be told from the rest, and a third of them never began | They are louder, and make way as soon as they have faded |
| A geyser at full power was the loudest sound there is | It is 2 decibels softer, a compromise between that and Old Faithful |
| "Every few seconds" was not true of drips and mud | Drips wait that long now. For mud, the words say what it does |
| One cave could be 5 decibels louder than another, by its seed alone | The seven places have set distances, so it is less than 3 |
| Six settings could have stopped working without any test noticing | Each has a test |
| The Song box showed the stickers of the guitar, and three long names pushed their switch to the right | The row of stickers follows from the number of sounds, and every switch and lamp lines up |
| Two switches did not show that the keyboard had reached them | They do |
| Checking a device took 42 seconds, not a few | It times ten seconds of sound instead of a minute, and takes 8 |
| The plan said that all ten were fitted to recordings, and the small engine was said to have six sounds where it has twelve | Both are right, and the small one is tested with all twelve |
| Nine sticker pictures and nine slogans were hard to make out, and one looked like a soldier | Drawn again |

Two recordings turned out not to be what their file names said. The ravens of Sussex were crows, so only one raven was compared. Both recordings of leaves were of dry ones, and the sound had them at the green end of its dial.

Microseconds for a block with 16 layers, of the 2,667 that there are: ravens take 20, the tin roof 245, bees 289, and the rest 72 to 130. Cicadas take 230. A bee now starts only when it is needed, so a single one takes a sixth of a swarm.

All ten play for eight hours without a change in loudness or a repeat.

Left alone: the answer of a cave is cut if the same place drips again within half a second. It is 35 decibels below the drop. Many older stickers are as faint as those that were drawn again.

Not checked: how any of the ten sound.

## Ready for a first release, December 29, 2026

Two reviewers: one checked the release setup against the rules of GitHub, PyPI and crates.io, and one followed the documentation as a newcomer. No sound and nothing on the page changed, so nobody timed it or looked at the console.

| Found | Fixed |
| --- | --- |
| The Release workflow tried each package with a line that raises an error, so nothing could ever have been published | The line works |
| The steps for a release would have left "It is not on PyPI yet" on PyPI for good | They say which words change |
| Without an environment made first, any tag would publish without asking | The steps make it first |
| A tag with the wrong version would publish | The workflow compares the two |
| One crate could have been used with a later alpha of another, which may not fit | Each asks for the exact version |
| The build tool could be a version whose source package PyPI refuses | It has to be 1.16 or later |
| Two examples in the README failed when pasted alone, and the test did not notice | They work alone, and the test runs them alone |
| Python's `wave` module was said not to read our files, but since 3.15 it does | The README and the help say so |
| "Give the file to `add_sound`" failed with the name of the file | It says to give the text, and that the sound keeps its name |
| The README called ten sounds ready and unfinished at once, and gave no way to start in Rust | Both are right |

The address of the author's mail is no longer in the packages. Links in the README are complete, for PyPI, and a test checks that they are and that their files exist.

Left alone: a tag builds the packages again instead of publishing the ones that were tried, and the crates do not carry the text of the license, only its name.

Not checked: the Release workflow on GitHub, and publishing itself.

## Files that loop, December 29, 2026

The session that looks after our website gave a new agent only the name of Timbrel and a job: a loop of surf and piano for a game. It finished, but the file had a hole at its start, and one error sent it the wrong way. Two reviewers checked the repair: one the code, and one the example, by measuring where the end of a file meets its start.

| Found | Fixed |
| --- | --- |
| A saved loop drops out each time it starts over, because its first round fades in | The README says so, and an example makes a loop that does not |
| `start` with a loop or a pan said that the sound has none, though `set` takes both | It says to start the sound and then set it |
| A loop that is too long was called too long, even for a sound that has no loop at all | It says that there is none |
| The first advice in the README made loud clicks if the sounds of a scene had different loops, or none, or a loop was not in whole seconds | It says that all need the same one, in whole seconds |
| The example broke with another length | It makes as many notes as fit |
| The last note of a pad can jump where the file starts over | The example says how much room to leave |
| One number for the loudness of the surf, which changes by 14 decibels with its size | The list says so |

The end of the example meets its start as smoothly as the sound around it, with five seeds. Nobody has listened to it.

## A guide for contributors, December 30, 2026

One reviewer compared the new guide with the code, the tests and the last commit that added sounds.

| Found | Fixed |
| --- | --- |
| The steps for adding a sound left out the order that three lists must share, how instruments are tested, and the counts that no test checks | They are in the steps |
| The guide did not say that the eight-hour test is not part of `check.sh` | It says so, and how to run it |
| It said that every setting glides, but fifteen sounds have one that jumps on purpose | It names `at_once` |
| The README said that the console looks right in Firefox and Safari, where nobody has tried it | It says that only Chrome has been tried |
| The small engine takes 98 KB to download, not 97 | The README says 98 |
| Two comments in the code had an old count and an old order | Both are right |
