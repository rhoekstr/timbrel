"""Makes the page for the listening test: pairs of a real recording and Timbrel.

Run it from the repository, after installing Timbrel and the "listening" group. See
docs/LISTENING.md. It downloads the recordings that clips.json lists into recordings/, which
git ignores, and writes recordings/listening-test.html. That one file is the whole test.
"""

from __future__ import annotations

import base64
import hashlib
import io
import json
import urllib.request
from pathlib import Path
from typing import Any

import numpy as np
import numpy.typing as npt
from timbrel import SAMPLE_RATE, Engine

HERE = Path(__file__).parent
RECORDINGS = HERE.parent / "recordings"
PAGE = RECORDINGS / "listening-test.html"

SECONDS = 10
# Extra sound on both sides of a clip, so that filtering leaves no trace at its ends.
MARGIN = 1
# Sounds take a while to settle: a fan speeds up, and a wave has to come in first.
SETTLING = 20
# The pitches that both halves of a pair keep. Some recordings hold nothing higher, which would
# give them away, and the wind on a microphone rumbles lower.
LOWEST_HERTZ = 100
HIGHEST_HERTZ = 13_000
# In decibels under the loudest a file can hold, as people hear it.
LOUDNESS = -34.0
CEILING = 0.89
FADE_SECONDS = 0.05

Samples = npt.NDArray[np.float64]
Clip = dict[str, Any]


def read_clips() -> list[Clip]:
    """The pairs of the test, as clips.json lists them."""
    clips: list[Clip] = json.loads((HERE / "clips.json").read_text(encoding="utf-8"))
    return clips


def fetch(clip: Clip) -> Path:
    """Download a recording, unless it is here already, and check that it is the right one."""
    path: Path = RECORDINGS / (clip["sha256"][:16] + Path(clip["file"]).suffix)
    if not path.exists():
        print("downloading", clip["file"])
        request = urllib.request.Request(clip["file"], headers={"User-Agent": "timbrel-listening"})
        with urllib.request.urlopen(request, timeout=300) as response:
            data = response.read()
        check(data, clip)
        RECORDINGS.mkdir(exist_ok=True)
        # Moved into place when it is whole, so that a stop halfway leaves nothing broken behind.
        part = path.with_suffix(".part")
        part.write_bytes(data)
        part.replace(path)
    else:
        check(path.read_bytes(), clip)
    return path


def check(data: bytes, clip: Clip) -> None:
    """Raise ValueError if this is not the recording that was chosen."""
    if hashlib.sha256(data).hexdigest() != clip["sha256"]:
        raise ValueError(f"{clip['file']} is not the recording it was when it was chosen")


def recorded(clip: Clip) -> Samples:
    """The stretch of a recording that the test plays, ready to compare."""
    import soundfile

    with soundfile.SoundFile(fetch(clip)) as file:
        file.seek((clip["start"] - MARGIN) * file.samplerate)
        samples = file.read((SECONDS + 2 * MARGIN) * file.samplerate, always_2d=True)
        return prepare(samples, file.samplerate)


def rendered(clip: Clip, seed: int) -> Samples:
    """The same length of Timbrel, with the settings that clips.json gives it."""
    engine = Engine(seed=seed)
    engine.start(0, clip["sound"], level=0.5, **clip["settings"])
    # Every recording has some hiss and hum in it, and silence between two chirps would stand out.
    for layer, (sound, level) in enumerate(clip.get("behind", {}).items(), start=1):
        engine.start(layer, sound, level=level)
    engine.render(SETTLING)
    return prepare(engine.render(SECONDS + 2 * MARGIN).numpy(), SAMPLE_RATE)


def prepare(samples: npt.NDArray[Any], rate: int) -> Samples:
    """One side of a clip, with the pitches both halves keep, at 48,000 Hz, cut to length.

    Some recordings are the same on both sides. With headphones, that would give them away.
    """
    spectrum = np.fft.rfft(samples[:, 0])
    hertz = np.fft.rfftfreq(len(samples), 1 / rate)
    too_low = np.clip(hertz / LOWEST_HERTZ, 0, 1) ** 2
    too_high = np.clip((HIGHEST_HERTZ * 1.1 - hertz) / (HIGHEST_HERTZ * 0.1), 0, 1)
    spectrum *= too_low * too_high
    frames = len(samples) * SAMPLE_RATE // rate
    resampled = np.fft.irfft(spectrum, frames) * (frames / len(samples))
    cut: Samples = resampled[MARGIN * SAMPLE_RATE : (MARGIN + SECONDS) * SAMPLE_RATE]
    return cut


def loudness(samples: Samples) -> float:
    """How loud people hear it, in decibels, by the usual A curve."""
    power = np.abs(np.fft.rfft(samples)) ** 2
    square = np.fft.rfftfreq(len(samples), 1 / SAMPLE_RATE) ** 2
    curve = (
        12194**2
        * square**2
        / (
            (square + 20.6**2)
            * np.sqrt((square + 107.7**2) * (square + 737.9**2))
            * (square + 12194**2)
        )
    )
    heard = 2 * np.sum(power * curve**2) / len(samples) ** 2
    # The curve is defined to leave 1,000 Hz as it is, which takes 2 decibels more.
    return float(10 * np.log10(heard + 1e-20) + 2.0)


def match(one: Samples, other: Samples) -> tuple[Samples, Samples]:
    """Make two clips equally loud, with a short fade at each end.

    Both are turned down if a peak of either would be cut off.
    """
    level = [clip * 10 ** ((LOUDNESS - loudness(clip)) / 20) for clip in (one, other)]
    down = min(1.0, CEILING / max(float(np.abs(clip).max()) for clip in level))
    ends = np.minimum(np.arange(len(one)), np.arange(len(one))[::-1]) / (FADE_SECONDS * SAMPLE_RATE)
    fade = np.clip(ends, 0, 1) * down
    return level[0] * fade, level[1] * fade


def packed(samples: Samples) -> str:
    """An MP3 as text, which can sit inside the page."""
    import soundfile

    file = io.BytesIO()
    soundfile.write(
        file, samples, SAMPLE_RATE, format="MP3", bitrate_mode="CONSTANT", compression_level=0.5
    )
    return base64.b64encode(file.getvalue()).decode("ascii")


def main() -> None:
    """Write the page."""
    clips = read_clips()
    pairs = []
    for number, clip in enumerate(clips):
        real, ours = match(recorded(clip), rendered(clip, seed=number))
        source = {key: clip[key] for key in ("sound", "recorded_by", "place", "license", "page")}
        pairs.append({**source, "pair": number, "real": packed(real), "timbrel": packed(ours)})
        print(f"{clip['sound']:9} {clip['place']}")
    # The same test has the same name, so results of two different ones are never added up.
    name = hashlib.sha256(json.dumps(pairs).encode()).hexdigest()[:12]
    rushing = rendered({"sound": "brown_noise", "settings": {}}, seed=0)
    noise, _ = match(rushing, rushing)
    test = {"test": name, "pairs": pairs, "noise": packed(noise)}
    data = json.dumps(test).replace("<", "\\u003c")
    page = (HERE / "page.html").read_text(encoding="utf-8").replace('"THE TEST"', data)
    PAGE.write_text(page, encoding="utf-8")
    print(f"{PAGE}: {PAGE.stat().st_size / 1e6:.0f} MB")


if __name__ == "__main__":
    main()
