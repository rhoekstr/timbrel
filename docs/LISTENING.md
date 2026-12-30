# The listening test

Can people tell Timbrel from the real thing? They hear 21 pairs of clips, ten seconds each: three for each of rain, crickets, wind, surf, stream, fire and fan. One half of every pair is a recording. They say which.

A sound passes if at least a third of its answers take Timbrel for the recording, once there are 15 or more. Five people give 15. It is a filter, not proof: see [how much it can tell](DESIGN.md#the-listening-test). Noise, the drone and the chimes have no real thing to compare with, so they are judged by ear.

## Make it

You need Rust, and Python 3.11 or later.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install --upgrade pip
.venv/bin/python -m pip install . --group listening
.venv/bin/python listening/make.py
```

This downloads the recordings, about 460 MB, into `recordings/`, which git ignores, and writes `recordings/listening-test.html`. That file, about 12 MB, is the whole test, so you can send it to people. It needs a computer with headphones, and no connection.

**Listen to all 21 pairs yourself before you send it to anyone**, and do not add your own answers to the tally. The calm stretches were chosen by looking at pictures of the sound, so a bird, a voice or a far-off car may have slipped through. To move a clip, change its `start` in [clips.json](../listening/clips.json), in seconds.

## Add up the answers

At the end, the listener presses "Save the file" and sends that small file back. Nothing is sent by itself, and the file says nothing about who they are. Make the folder `recordings/results/`, put the files in it and run:

```sh
.venv/bin/python listening/tally.py recordings/results/*.json
```

A file that arrives twice counts once. The tally cannot tell when someone takes the test a second time, so ask people to take it once.

Do not make the test again until everyone has answered. A changed sound makes a different test, and the tally refuses to add up two of them.

## What keeps it fair

- **Equally loud.** Both halves are matched by the A curve, which follows how people hear. A pair is turned down together if a loud crack would be cut off.
- **The same range of pitch.** Both are filtered alike. Below 100 Hz they fade away, and above 13,000 Hz they fade out. Some recordings have nothing higher, and the wind on a microphone rumbles lower.
- **One side for both ears.** Some of the recordings are the same on the left and the right, and Timbrel never is. So both halves play their left side in both ears.
- **Settings picked to match.** The dials for each clip are in clips.json. A search compared how loud each band of pitch is. For the fires it also counted the crackles. Then it kept the settings that came closest.
- **An order of their own.** The pairs, and the two halves of each, are shuffled for every listener.
- **Both have to be heard.** The answers unlock after three seconds of each clip.
- **Some hiss behind the crickets.** Recordings of crickets are never silent between chirps. So ours have Timbrel's own noise behind them, about as loud as the noise in the recording.

What is left is what the test is about: whether it sounds real. A recording can still have a small bump or a bird in it that Timbrel would never make.

## The recordings

All are in the public domain or CC0, and none are in this repository. [clips.json](../listening/clips.json) lists who recorded each one, where, its license, its page and a fingerprint of the file. The end of the test names them too. Our thanks go to everyone who gave these recordings away, on [radio aporee](https://aporee.org/maps/) and elsewhere, and to the U.S. National Park Service.
