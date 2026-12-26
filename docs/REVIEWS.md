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
