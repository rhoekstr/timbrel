# Timbrel

A Rust library that makes sound from code instead of playing recordings. It runs in a web page and in Python, and later in iPhone and Mac apps.

Read `docs/PLAN.md` for the order of work and the reasons behind the design. `notes/prd/` holds the original PRD on Robert's machine only. It is advice, not a contract.

## Every enhancement closes with a hardening pass

Robert's standing rule: no phase or enhancement is finished until a multi-agent review has run and its findings are dealt with. Use separate reviewers, each with a fresh view of the code, for:

1. **Hardening:** bad input, overflow, NaN, panics, unsafe code, anything that could make a loud noise.
2. **Clean code:** clear names, one job each, no surprises.
3. **Documentation:** a newcomer can follow it, and it says what the code really does.
4. **Performance:** measured, not guessed. Record the slowest block as well as the average.
5. **Less code:** remove what is unused, repeated or built for a phase that has not started.
6. **Look and spacing:** whenever anything in `web/` changes, `.claude/agents/design-reviewer.md` looks at the real page on desktop and phone sizes.

Check each finding before acting on it. Fix the real ones, rerun every test, and record what was found, fixed and declined in `docs/REVIEWS.md`.

## Rules for the engine

- `crates/timbrel` has no dependencies and no standard library. That lets the compiler reject the system's `sin`, `exp`, `sqrt` and `mul_add`, which differ between platforms.
- The same seed, files and commands give the same bits on every platform. Never use relaxed SIMD, flush-to-zero, or anything read from the clock.
- Rendering never allocates, locks, waits, reads files or logs. The WebAssembly build has no allocator, so code that allocates fails to link there.
- The engine renders fixed blocks of 128 samples at 48,000 Hz, whatever the host asks for.
- Every command carries a sample number. Every event has its own seed.
- Every change of level or setting glides.
- A NaN never reaches the output.
- A changed fingerprint in `tests/golden/` means a changed sound. Compare the old and new samples first, so nothing changes by accident. Then paste in the new hash from the failing test, in the same commit, and say why.

## The console

`web/` holds a console styled as the battered mixing desk of a punk studio. No sound or setting is finished until it has a switch or knob there, and the Python shown beside it matches. To add a sound: write it in `crates/timbrel/src`, add it to `command.rs` and `layer.rs`, pass it through `crates/timbrel-py`, `_engine.pyi`, `crates/timbrel-wasm` and `web/engine.js`, add a file to `tests/golden`, then add an entry to `web/sounds.js` and a row of six new stickers to `web/stickers.svg`. No sticker is ever used twice. Each kind of action has one style of control, listed at the top of `web/style.css`. On/off switches are the exception: Robert wants each sound to have one that suits it, in the same box as its dials. Each sound gets the next of six colors there by itself, for its whole box, and every lamp reports something true.

## Checking your work

`./scripts/check.sh` runs everything CI runs. `cargo run --release --package timbrel --example speed` times single blocks. Try anything that touches `web/` in a real browser too.

## Stops for listening

Claude cannot hear. When the plan says "Listen", stop and wait for Robert.

## Never commit

- `notes/`: it names projects that are not public.
- Recordings, even free ones. Commit the list of sources and licenses instead.

## Style

Plain words in docs and messages. Conventional commits. Small, atomic changes.
