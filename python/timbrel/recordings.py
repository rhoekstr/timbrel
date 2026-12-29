"""What sounds are compared with, and how: stretches of a sound that goes on, and single notes."""

from __future__ import annotations

import math
import os
from collections.abc import Mapping
from dataclasses import dataclass, field
from typing import Any, Protocol, Self

import numpy as np
import numpy.typing as npt

from timbrel._engine import SAMPLE_RATE
from timbrel.engine import Engine

Samples = npt.NDArray[np.floating[Any]]
Vector = npt.NDArray[np.float64]

# In seconds. Swells take a while to show, and a long stretch takes a lot of memory.
_SHORTEST = 5
_LONGEST = 60

_WINDOW = 1024
_HOP = 512
_BANDS = 20
_LOWEST_HERTZ = 80
_HIGHEST_HERTZ = 14_000
# What is softer than this, in decibels below the usual level, is as good as silent.
_FLOOR = -40.0
# One in so many moments is louder than each of these. The last ones hear drops and crackles.
_SHARES = (5, 25, 50, 75, 95, 99.5)
# How many decibels a wrong link between two bands counts for, if it is wrong by 1.
_LINK_WEIGHT = 10.0

# For notes. The long window tells pitches apart, and the short one hears how a note begins.
_LONG_WINDOW = 4096
_SHORT_WINDOW = 256
_BANDS_IN_AN_OCTAVE = 4
_NOTE_FLOOR = -60.0
_MOMENTS = 12
_FIRST_MOMENTS = 14
# In seconds.
_SHORTEST_NOTE = 0.2
_LONGEST_NOTE = 20
_BEGINNING = 0.2
# A note begins when it comes within this many decibels of its loudest moment.
_BEGINS_AT = -30.0
# Steps in a frame, to find a pitch.
_FINER = 8


class Trial(Protocol):
    """How a sound is put to the test. It is small, so that other processes can have one."""

    def render(self, sound: str, name: str, settings: Mapping[str, float], seed: int) -> Samples:
        """Let the sound do what was recorded."""

    def describe(self, samples: Samples) -> Vector:
        """Say what that is like, in numbers that do not depend on how loud it is."""

    def distance(self, one: Vector, other: Vector) -> float:
        """How far apart two descriptions are, about in decibels."""


@dataclass(frozen=True)
class Recording:
    """A stretch of 5 to 60 seconds, and settings of the sound that may come close to it."""

    # One row for each frame, 48,000 to a second, with one column or two.
    samples: Samples
    settings: Mapping[str, float] = field(default_factory=dict)

    def __post_init__(self) -> None:
        """Refuse what cannot be compared."""
        _check_samples(self.samples)
        if not _SHORTEST <= len(self.samples) / SAMPLE_RATE <= _LONGEST:
            raise ValueError(f"a recording needs {_SHORTEST} to {_LONGEST} seconds")

    @property
    def trial(self) -> Stretch:
        """How a sound is put to the test against it."""
        return Stretch(len(self.samples) / SAMPLE_RATE)

    @classmethod
    def open(
        cls,
        path: str | os.PathLike[str],
        *,
        start: float = 0,
        seconds: float = 15,
        settings: Mapping[str, float] | None = None,
    ) -> Self:
        """Read a stretch of an audio file, such as a WAV, FLAC or MP3."""
        if not (0 <= start < math.inf and _SHORTEST <= seconds <= _LONGEST):
            raise ValueError(f"start must be 0 or more, and seconds from {_SHORTEST} to {_LONGEST}")
        return cls(_read(path, start, seconds), settings or {})


@dataclass(frozen=True)
class Note:
    """One note of an instrument, how it was played, and settings that may come close to it."""

    # One row for each frame, 48,000 to a second, with one column or two.
    samples: Samples
    # Its pitch.
    hertz: float
    # How hard it was played, from 0 to 1.
    force: float = 0.7
    # How long it was held, in seconds. What is plucked or struck may ring on after that.
    held: float = math.inf
    settings: Mapping[str, float] = field(default_factory=dict)

    def __post_init__(self) -> None:
        """Refuse what cannot be compared, and leave out the silence before the note."""
        _check_samples(self.samples)
        if len(self.samples) >= _SHORTEST_NOTE * SAMPLE_RATE:
            object.__setattr__(self, "samples", _from_beginning(self.samples))
        length = len(self.samples) / SAMPLE_RATE
        if not _SHORTEST_NOTE <= length <= _LONGEST_NOTE:
            raise ValueError(f"a note needs {_SHORTEST_NOTE} to {_LONGEST_NOTE} seconds")
        if not 20 <= self.hertz <= _HIGHEST_HERTZ / 2:
            raise ValueError(f"hertz must be from 20 to {_HIGHEST_HERTZ // 2}")
        if not (0 < self.force <= 1 and self.held > 0):
            raise ValueError("force must be more than 0 and up to 1, and held more than 0")

    @property
    def trial(self) -> Stroke:
        """How a sound is put to the test against it."""
        length = len(self.samples) / SAMPLE_RATE
        return Stroke(length, self.hertz, self.force, min(self.held, length))

    @classmethod
    def open(
        cls,
        path: str | os.PathLike[str],
        *,
        hertz: float | None = None,
        force: float = 0.7,
        held: float = math.inf,
        start: float = 0,
        seconds: float = 4,
        settings: Mapping[str, float] | None = None,
    ) -> Self:
        """Read one note from an audio file. Leave ``hertz`` out to have the pitch found."""
        if not (0 <= start < math.inf and _SHORTEST_NOTE <= seconds <= _LONGEST_NOTE):
            raise ValueError(
                f"start must be 0 or more, and seconds from {_SHORTEST_NOTE} to {_LONGEST_NOTE}"
            )
        # The silence before the note does not count.
        samples = _read(path, start, _LONGEST_NOTE + seconds)
        _check_samples(samples)
        samples = _from_beginning(samples)[: int(seconds * SAMPLE_RATE)]
        found = pitch(samples) if hertz is None else hertz
        return cls(samples, found, force, held, settings or {})


@dataclass(frozen=True)
class Stretch:
    """Listens to a sound that goes on by itself for some seconds."""

    seconds: float

    def render(self, sound: str, name: str, settings: Mapping[str, float], seed: int) -> Samples:
        """Let the sound play, once it has faded in."""
        engine = _engine_with(sound, name, settings, seed)
        engine.render(2)
        return _rendered(engine, self.seconds)

    def describe(self, samples: Samples) -> Vector:
        """Say how the sound behaves. See :func:`describe`."""
        return describe(samples)

    def distance(self, one: Vector, other: Vector) -> float:
        """The average difference."""
        return float(np.abs(one - other).mean())


@dataclass(frozen=True)
class Stroke:
    """Plays one note, and listens for some seconds."""

    seconds: float
    hertz: float
    force: float
    held: float

    def render(self, sound: str, name: str, settings: Mapping[str, float], seed: int) -> Samples:
        """Let the instrument play the note."""
        engine = _engine_with(sound, name, settings, seed)
        engine.play_note(0, self.hertz, force=self.force, seconds=self.held)
        # Some begin slowly, and what is before that does not count.
        heard = _from_beginning(_rendered(engine, self.seconds + 0.5))
        return heard[: int(self.seconds * SAMPLE_RATE)]

    def describe(self, samples: Samples) -> Vector:
        """Say how loud each pitch is as the note goes on, and how the whole of it begins.

        The bands are a quarter of an octave apart, counted from the pitch of the note. The
        moments get farther apart, because most happens at first.
        """
        moments = np.geomspace(0.01, self.seconds - 0.05, _MOMENTS)
        pitches = _power_at(samples, _LONG_WINDOW, moments) @ self._bands()
        moments = np.geomspace(0.002, _BEGINNING, _FIRST_MOMENTS)
        hertz = np.asarray(np.fft.rfftfreq(_SHORT_WINDOW, 1 / SAMPLE_RATE), dtype=np.float64)
        beginning = _power_at(samples, _SHORT_WINDOW, moments) @ _audible(hertz)
        return np.concatenate([_levels(pitches).ravel(), _levels(beginning)])

    def distance(self, one: Vector, other: Vector) -> float:
        """Half for the pitches, where what is soft in both hardly counts, and half for the rest."""
        apart = np.abs(one - other)
        weights = np.maximum(one, other)[:-_FIRST_MOMENTS] - _NOTE_FLOOR
        pitches = np.average(apart[:-_FIRST_MOMENTS], weights=weights)
        return float(pitches + apart[-_FIRST_MOMENTS:].mean()) / 2

    def _bands(self) -> Vector:
        """How much of each frequency goes into each band. They overlap, so none is lost."""
        steps = np.arange(-_BANDS_IN_AN_OCTAVE, 10 * _BANDS_IN_AN_OCTAVE)
        middles = self.hertz * 2 ** (steps / _BANDS_IN_AN_OCTAVE)
        middles = middles[(middles > 40) & (middles < _HIGHEST_HERTZ)]
        hertz = np.asarray(np.fft.rfftfreq(_LONG_WINDOW, 1 / SAMPLE_RATE), dtype=np.float64)
        octaves = np.abs(np.log2(np.maximum(hertz, 1)[:, None] / middles))
        inside = np.maximum(1 - _BANDS_IN_AN_OCTAVE * octaves, 0)
        return np.asarray(inside * _audible(hertz)[:, None])


def describe(samples: Samples) -> Vector:
    """Say how a sound behaves, in numbers that do not depend on how loud it is.

    For each of 20 bands of pitch: how loud it is most of the time, in its lulls and in its
    peaks, how much it swells over seconds, and how closely it moves with its neighbors.
    """
    power = np.zeros((0, _BANDS))
    for ear in np.atleast_2d(samples.T):
        frames = np.lib.stride_tricks.sliding_window_view(ear, _WINDOW)[::_HOP]
        spectrum = np.abs(np.fft.rfft(frames * np.hanning(_WINDOW), axis=1)) ** 2
        banded = spectrum @ _bands()
        power = banded if not len(power) else power + banded
    levels = 10 * np.log10(power + 1e-12)
    usual = np.median(levels, axis=0).max()
    levels = np.maximum(levels - usual, _FLOOR)

    shares = np.percentile(levels, _SHARES, axis=0)
    half_second = SAMPLE_RATE // 2 // _HOP
    whole = len(levels) // half_second * half_second
    slow = levels[:whole].reshape(-1, half_second, _BANDS).mean(axis=1).std(axis=0)
    steady = levels - levels.mean(axis=0)
    steady /= steady.std(axis=0) + 0.1
    links = [
        _LINK_WEIGHT * (steady[:, apart:] * steady[:, :-apart]).mean(axis=0) for apart in (1, 4)
    ]
    return np.concatenate([shares.ravel(), slow, *links])


def _bands() -> Vector:
    """How much of each frequency goes into each band."""
    edges = np.geomspace(_LOWEST_HERTZ, _HIGHEST_HERTZ, _BANDS + 1)
    hertz = np.asarray(np.fft.rfftfreq(_WINDOW, 1 / SAMPLE_RATE), dtype=np.float64)
    inside = (hertz[:, None] >= edges[:-1]) & (hertz[:, None] < edges[1:])
    # The lowest bands are narrower than the steps between frequencies.
    nearest = np.abs(hertz[:, None] - np.sqrt(edges[:-1] * edges[1:])).argmin(axis=0)
    inside[nearest, np.arange(_BANDS)] = True
    return np.asarray(inside / inside.sum(axis=0) * _audible(hertz)[:, None])


def _audible(hertz: Vector) -> Vector:
    """How well ears hear each frequency, as power: the A curve, which is 1 at 1,000 Hz.

    Without it, wind that rumbles on a microphone would count as much as leaves that rustle.
    """
    square = np.square(hertz, dtype=np.float64)
    middle = np.sqrt((square + 107.7**2) * (square + 737.9**2))
    curve = 12194**2 * square**2 / ((square + 20.6**2) * middle * (square + 12194**2))
    return np.asarray((1.2589 * curve) ** 2)


def pitch(samples: Samples) -> float:
    """Find the pitch of one note, in hertz, from 27 to 4,200.

    It is the lowest of the pitches whose whole row of overtones is there. A bell has no such
    row, so give its pitch yourself.
    """
    _check_samples(samples)
    if len(samples) < _SHORTEST_NOTE * SAMPLE_RATE:
        raise ValueError(f"a pitch needs {_SHORTEST_NOTE} seconds or more")
    samples = _from_beginning(samples)
    # Past the noise of the hammer or the bow.
    steady = samples[SAMPLE_RATE // 20 :][: 2 * SAMPLE_RATE].sum(axis=1)
    spectrum = np.abs(np.fft.rfft(steady * np.hanning(len(steady)), 2 * len(steady)))
    hertz = np.asarray(np.fft.rfftfreq(2 * len(steady), 1 / SAMPLE_RATE), dtype=np.float64)
    # Hiss and the noise of a room have no pitch, and a soft overtone tells as much as a loud one.
    spectrum[(hertz < 25) | (hertz > 6_000)] = 0
    # How alike the note is to itself after each delay, in steps finer than a frame, because
    # high notes repeat after very few of those.
    alike = np.fft.irfft(spectrum**0.7, 2 * _FINER * len(steady))[: len(steady) * _FINER]
    dips = np.flatnonzero(alike < 0)
    first = max(int(dips[0]) if len(dips) else 0, SAMPLE_RATE * _FINER // 4_200)
    part = alike[first : SAMPLE_RATE * _FINER // 27]
    peaks = np.flatnonzero((part[1:-1] > part[:-2]) & (part[1:-1] >= part[2:])) + 1
    # Plain noise comes to 0.07 here, and real notes to 0.13 or more.
    if not len(peaks) or part[peaks].max() < 0.1 * alike[0]:
        raise ValueError("no pitch can be found. Give it as hertz")
    # Twice the delay fits as well, so the first that is nearly the best is the one.
    best = peaks[np.argmax(part[peaks] > 0.8 * part[peaks].max())]
    rough = SAMPLE_RATE * _FINER / (first + best)
    overtones = [_strongest_near(rough * number, hertz, spectrum) for number in range(1, 7)]
    strengths = [spectrum[place] for place in overtones]
    # With next to nothing on the odd ones, this is an octave too low.
    octave = 2 if max(strengths[::2]) < 0.05 * max(strengths[1::2]) else 1
    # The delay is a little short for high notes. The strongest overtone knows better.
    number = octave * (1 + int(np.argmax(strengths[octave - 1 :: octave][:3])))
    return float(hertz[overtones[number - 1]] / number * octave)


def _strongest_near(wanted: float, hertz: Vector, spectrum: Vector) -> int:
    """Where the strongest frequency within 4 percent is, or the nearest if there is none."""
    around = np.flatnonzero(np.abs(hertz / wanted - 1) < 0.04)
    return int(around[np.argmax(spectrum[around])]) if len(around) else 0


def loudness(samples: Samples) -> float:
    """How loud people hear it, in decibels, where 0 is as loud as can be."""
    power = np.abs(np.fft.rfft(samples, axis=0)) ** 2
    hertz = np.asarray(np.fft.rfftfreq(len(samples), 1 / SAMPLE_RATE), dtype=np.float64)
    heard = 2 * float((_audible(hertz) @ power).mean()) / len(samples) ** 2
    return 10 * math.log10(heard + 1e-12)


def _check_samples(samples: Samples) -> None:
    if samples.ndim != 2 or samples.shape[1] not in (1, 2):
        raise ValueError("a recording needs one row for each frame, with one or two columns")
    if not np.isfinite(samples).all() or not np.any(samples):
        raise ValueError("a recording is silent, or has samples that are not numbers")


def _read(path: str | os.PathLike[str], start: float, seconds: float) -> Samples:
    """A stretch of an audio file, at 48,000 frames a second."""
    import soundfile

    with soundfile.SoundFile(path) as file:
        if file.samplerate < 2 * _HIGHEST_HERTZ:
            raise ValueError(
                f"at {file.samplerate} samples a second, a file has no high pitches to compare"
            )
        file.seek(min(int(start * file.samplerate), file.frames))
        samples = file.read(int(seconds * file.samplerate), always_2d=True)
        return _resampled(samples, file.samplerate)


def _resampled(samples: Samples, rate: int) -> Samples:
    """The same sound at 48,000 frames a second."""
    if rate == SAMPLE_RATE or not len(samples):
        return samples
    frames = len(samples) * SAMPLE_RATE // rate
    spectrum = np.fft.rfft(samples, axis=0)[: frames // 2 + 1]
    return np.asarray(np.fft.irfft(spectrum, frames, axis=0) * (frames / len(samples)))


def _from_beginning(samples: Samples) -> Samples:
    """A note without the silence before it."""
    size = 64
    power = (samples[: len(samples) // size * size] ** 2).reshape(-1, size * samples.shape[1])
    # Over a few of them, because a low note takes long to swing.
    smooth = np.convolve(power.mean(axis=1), np.ones(4) / 4, "same")
    first = int(np.argmax(smooth > smooth.max() * 10 ** (_BEGINS_AT / 10)))
    return samples[max(first * size - SAMPLE_RATE // 200, 0) :]


def _power_at(samples: Samples, window: int, moments: Vector) -> Vector:
    """How strong each frequency is around each moment."""
    padded = np.pad(samples, ((window // 2, window), (0, 0)))
    starts = np.minimum((moments * SAMPLE_RATE).astype(int), len(samples))
    pieces = np.stack([padded[start : start + window] for start in starts])
    spectrum = np.fft.rfft(pieces * np.hanning(window)[:, None], axis=1)
    return np.asarray((np.abs(spectrum) ** 2).sum(axis=2))


def _levels(power: Vector) -> Vector:
    """In decibels below the loudest."""
    levels = 10 * np.log10(power + 1e-12)
    return np.asarray(np.maximum(levels - levels.max(), _NOTE_FLOOR))


def _engine_with(sound: str, name: str, settings: Mapping[str, float], seed: int) -> Engine:
    engine = Engine(seed=seed)
    engine.add_sound(sound)
    engine.start(0, name, level=0.5, at=0, **settings)
    return engine


def _rendered(engine: Engine, seconds: float) -> Samples:
    heard = engine.render(seconds).numpy()
    if engine.broken_layers:
        raise ValueError("it made something that is not a number")
    return heard
