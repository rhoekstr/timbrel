# Getting an earlier sound back

Timbrel keeps one version of each sound, the latest. Sounds get better over time, and a default sometimes changes, so a link, a scene or a program from before can sound different with a later version. "The same seed gives the same sound" is true within one version.

This page says how to undo a change when settings can do it, newest first. To keep a sound exactly as it is, stay on the version that made it, or render it and save the WAV file.

## December 27, 2026: one way to start every sound

Every sound is now a file, and starts by its name.

| Before | Now |
| --- | --- |
| `engine.start_rain(0, intensity=0.4, …)` | `engine.start(0, "rain", intensity=0.4, …)` |
| `{ do: "start_rain", layer: 0, … }` | `{ do: "start", layer: 0, sound: "rain", … }` |

The same goes for the others. Nine of them differ from before in the last digits, about 140 dB below the sound, which nobody can hear. Links and scenes from before still work.

## December 27, 2026: one key and scale for the whole mix

The drone used to have a key of its own, and the chimes a scale.

| Before | Now |
| --- | --- |
| `engine.start_drone(0, key=9, …)` | `engine.set_key(9)`, then `engine.start(0, "drone", …)` |
| `engine.start_chimes(1, scale=2, …)` | `engine.set_scale(2)`, then `engine.start(1, "chimes", …)` |
| `engine.set(0, "key", 9)` | `engine.set_key(9)` |
| `engine.set(1, "scale", 2)` | `engine.set_scale(2)` |

JavaScript changed in the same way: `{ do: "set_key", key: 9 }`.

- **On the console,** a new drone was in D and new chimes were in hirajoshi. Now both start in C major. For the old ones, turn Key to D and Scale to Hirajoshi. Links that the console made before still open with their own key and scale.
- **The key now moves the chimes too.** They used to stay in C, so a drone in D beside chimes in C cannot be had any more.
- **Chimes are lower by a twentieth of a half step,** to be in tune with the drone. No setting undoes that.
