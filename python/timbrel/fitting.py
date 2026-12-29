"""Brings a sound closer to recordings by changing the numbers in its file.

>>> from pathlib import Path
>>> from timbrel import BUILT_IN_SOUNDS
>>> from timbrel.fitting import Recording, fit
>>> creek = Recording.open("creek.wav", start=20, seconds=15, settings={"flow": 0.5})
>>> fitted = fit(BUILT_IN_SOUNDS["stream"], [creek])
>>> print(fitted.before, fitted.after)
>>> Path("creek.json").write_text(fitted.sound)

It compares how sounds behave, never sample by sample, because no two seconds of rain are the
same. So it suits what goes on and on, such as rain, wind or a fire, and not a single note.

It needs NumPy, and soundfile to open files. It runs on this computer only, and keeps nothing of
a recording. docs/RECORDINGS.md in the repository says more.
"""

from __future__ import annotations

import itertools
import json
import math
import os
import re
from collections.abc import Callable, Collection, Iterator, Mapping, Sequence
from concurrent.futures import Executor
from dataclasses import dataclass, field
from typing import Any, Self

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

# How far a number may move: to a quarter, or to four times as much.
_FARTHEST = math.log(4)
# How much it costs to move all numbers by a factor of e, in decibels.
_COST_OF_CHANGE = 0.5
_FIRST_STEP = 0.15

_NUMBER = re.compile(r"(?<![\w.])\d+(?:\.\d+)?(?![\w.])")


@dataclass(frozen=True)
class Recording:
    """A stretch of 5 to 60 seconds, and settings of the sound that may come close to it."""

    # One row for each frame, 48,000 to a second, with one column or two.
    samples: Samples
    settings: Mapping[str, float] = field(default_factory=dict)

    def __post_init__(self) -> None:
        """Refuse what cannot be compared."""
        if self.samples.ndim != 2 or self.samples.shape[1] not in (1, 2):
            raise ValueError("a recording needs one row for each frame, with one or two columns")
        if not _SHORTEST <= len(self.samples) / SAMPLE_RATE <= _LONGEST:
            raise ValueError(f"a recording needs {_SHORTEST} to {_LONGEST} seconds")
        if not np.isfinite(self.samples).all() or not np.any(self.samples):
            raise ValueError("a recording is silent, or has samples that are not numbers")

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
        import soundfile

        if start < 0 or not _SHORTEST <= seconds <= _LONGEST:
            raise ValueError(f"start must be 0 or more, and seconds from {_SHORTEST} to {_LONGEST}")
        with soundfile.SoundFile(path) as file:
            if file.samplerate < 2 * _HIGHEST_HERTZ:
                raise ValueError(
                    f"at {file.samplerate} samples a second, a file has no high pitches to compare"
                )
            file.seek(min(int(start * file.samplerate), file.frames))
            samples = file.read(int(seconds * file.samplerate), always_2d=True)
            return cls(_resampled(samples, file.samplerate), settings or {})


@dataclass(frozen=True)
class Fitted:
    """What came out. Distances are in decibels, and smaller is closer."""

    sound: str
    # The settings that come closest to each recording.
    settings: tuple[dict[str, float], ...]
    before: float
    after: float


def _resampled(samples: Samples, rate: int) -> Samples:
    """The same sound at 48,000 frames a second."""
    if rate == SAMPLE_RATE or not len(samples):
        return samples
    frames = len(samples) * SAMPLE_RATE // rate
    spectrum = np.fft.rfft(samples, axis=0)[: frames // 2 + 1]
    return np.asarray(np.fft.irfft(spectrum, frames, axis=0) * (frames / len(samples)))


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


def loudness(samples: Samples) -> float:
    """How loud people hear it, in decibels, where 0 is as loud as can be."""
    power = np.abs(np.fft.rfft(samples, axis=0)) ** 2
    hertz = np.asarray(np.fft.rfftfreq(len(samples), 1 / SAMPLE_RATE), dtype=np.float64)
    heard = 2 * float((_audible(hertz) @ power).mean()) / len(samples) ** 2
    return 10 * math.log10(heard + 1e-12)


def distance(one: Vector, other: Vector) -> float:
    """How far apart two descriptions are, in decibels."""
    return float(np.abs(one - other).mean())


class SoundFile:
    """The numbers in the formulas of a sound file that can be tuned."""

    def __init__(self, text: str, keep: Collection[str] = ()) -> None:
        """Read a file. The lines that set a name in ``keep`` stay as they are."""
        self._sound: dict[str, Any] = json.loads(text)
        self._keep = keep
        self.name: str = self._sound["name"]
        found: list[float] = []

        def note(number: float) -> float:
            found.append(number)
            return number

        self._rewrite(note)
        # Some have to stay, such as those that must be whole.
        self._can_move = [self._works_without(index) for index in range(len(found))]
        self.numbers = [
            number for number, moves in zip(found, self._can_move, strict=True) if moves
        ]

    def _works_without(self, index: int) -> bool:
        """Whether the file can still be read after its number at ``index`` moves."""
        count = itertools.count()
        moved = self._rewrite(lambda number: number * (1.37 if next(count) == index else 1))
        try:
            Engine(seed=0).add_sound(json.dumps(moved))
        except ValueError:
            return False
        return True

    def range_of(self, setting: str) -> tuple[float, float]:
        """The lowest and the highest value of a setting."""
        settings = self._sound.get("settings", {})
        if setting not in settings:
            raise ValueError(f"{self.name} has no setting called {setting}")
        return settings[setting]["from"], settings[setting]["to"]

    def with_factors(self, factors: Vector) -> str:
        """The file with each number multiplied by its factor."""
        left: Iterator[float] = iter(factors.tolist())
        moves = iter(self._can_move)
        return _written(
            self._rewrite(lambda number: _rounded(number * next(left)) if next(moves) else number)
        )

    def _rewrite(self, change: Callable[[float], float]) -> dict[str, Any]:
        def within(value: Any) -> Any:
            if isinstance(value, str):
                is_kept = value.startswith("#") or value.split(" ")[0] in self._keep
                return value if is_kept else _NUMBER.sub(literal, value)
            if isinstance(value, list):
                return [within(item) for item in value]
            if isinstance(value, dict):
                return {
                    key: within(item) if key in _FORMULAS or key == "voices" else item
                    for key, item in value.items()
                }
            return value

        def literal(match: re.Match[str]) -> str:
            number = float(match[0])
            # Those stand for silence, for all of something, and for sides and signs.
            if number in (0, 1, 2):
                return match[0]
            return _plain(change(number))

        return {
            key: {name: within(voice) for name, voice in item.items()}
            if key == "voices"
            else within(item)
            if key in _FORMULAS
            else item
            for key, item in self._sound.items()
        }


_FORMULAS = {"start", "update", "play", "often", "do", "else"}


def scaled(sound: str, gain: float) -> str:
    """The same sound file, but louder or softer."""
    file = json.loads(sound)
    file["play"].append(f"out = {_plain(_rounded(gain))} * out")
    return _written(file)


def _written(sound: dict[str, Any]) -> str:
    return json.dumps(sound, indent=2, ensure_ascii=False) + "\n"


def _plain(number: float) -> str:
    """Without an exponent, which formulas do not know."""
    return f"{number:.12f}".rstrip("0").rstrip(".")


def _rounded(number: float) -> float:
    return float(f"{number:.3g}")


def _render(
    sound: str, name: str, settings: Mapping[str, float], seconds: float, seed: int
) -> Samples:
    engine = Engine(seed=seed)
    engine.add_sound(sound)
    engine.start(0, name, level=0.5, at=0, **settings)
    # It fades in.
    engine.render(2)
    heard = engine.render(seconds).numpy()
    if engine.broken_layers:
        raise ValueError("it made something that is not a number")
    return heard


# A sound file, the name of its sound, its settings for each recording, and a seed.
_Try = tuple[str, str, tuple[dict[str, float], ...], int]


@dataclass(frozen=True)
class _Judge:
    """Says how far a sound is from the recordings."""

    # What each recording is like, and how many seconds it lasts.
    targets: tuple[tuple[Vector, float], ...]

    def __call__(self, attempt: _Try) -> float:
        sound, name, all_settings, seed = attempt
        try:
            distances = [
                distance(describe(_render(sound, name, settings, seconds, seed)), target)
                for (target, seconds), settings in zip(self.targets, all_settings, strict=True)
            ]
        except ValueError:
            return math.inf
        return float(np.mean(distances))


def fit(
    sound: str,
    recordings: Sequence[Recording],
    *,
    rounds: int = 60,
    seed: int = 0,
    keep: Collection[str] = (),
    executor: Executor | None = None,
) -> Fitted:
    """Change the numbers in a sound file until it behaves like the recordings.

    Each round tries a few dozen versions, and goes on from the mean of the best. It also moves
    the settings that each recording names. The result is about as loud as the sound was.

    The formulas that set a name in ``keep`` stay as they are. That is for what a short recording
    cannot show, such as gusts that come and go over a minute.

    With several recordings, it looks for numbers that suit all of them. Keep one back to see
    whether it learned the sound or only those recordings. A ``ProcessPoolExecutor`` makes it
    several times faster.

    Raises ``ValueError`` if there is no recording, or if the sound or a setting is wrong.
    """
    if not recordings:
        raise ValueError("there is nothing to compare with. Give one recording or more")
    if rounds < 1:
        raise ValueError("rounds must be 1 or more")
    # Says what is wrong with the file, if anything is.
    Engine(seed=seed).add_sound(sound)
    file = SoundFile(sound, keep)
    for it in recordings:
        for setting in it.settings:
            file.range_of(setting)
        if not _render(sound, file.name, it.settings, len(it.samples) / SAMPLE_RATE, seed).any():
            raise ValueError(f"{file.name} makes no sound by itself, as those that wait for notes")
    if not file.numbers:
        raise ValueError("its formulas have no numbers to change")
    judge = _Judge(
        tuple((describe(it.samples), len(it.samples) / SAMPLE_RATE) for it in recordings)
    )
    dials = [
        (index, name, file.range_of(name), float(value))
        for index, recording in enumerate(recordings)
        for name, value in recording.settings.items()
    ]
    run = executor.map if executor else map
    changes = len(file.numbers)
    count = changes + len(dials)
    chance = np.random.default_rng(seed)
    tries = 8 + 4 * math.ceil(math.log(count + 1)) * 2
    kept = tries // 2
    weights = np.log(kept + 0.5) - np.log(np.arange(1, kept + 1))
    weights /= weights.sum()
    strength = 1 / float((weights**2).sum())

    # A search that learns how far to step for each number: the separable kind of CMA-ES.
    mean, spread = np.zeros(count), np.ones(count)
    step = _FIRST_STEP
    path, step_path = np.zeros(count), np.zeros(count)
    pull_step = (strength + 2) / (count + strength + 5)
    damping = 1 + pull_step + 2 * max(0.0, math.sqrt((strength - 1) / (count + 1)) - 1)
    pull = (4 + strength / count) / (count + 4 + 2 * strength / count)
    learn_one = 2 / ((count + 1.3) ** 2 + strength) * (count + 2) / 3
    learn_many = min(
        1 - learn_one,
        2 * (strength - 2 + 1 / strength) / ((count + 2) ** 2 + strength) * (count + 2) / 3,
    )
    usual_length = math.sqrt(count) * (1 - 1 / (4 * count) + 1 / (21 * count**2))

    def settings_after(move: Vector) -> tuple[dict[str, float], ...]:
        settings: tuple[dict[str, float], ...] = tuple({} for _ in recordings)
        for (index, name, (low, high), value), by in zip(dials, move[changes:], strict=True):
            settings[index][name] = _rounded(min(max(value + by * (high - low), low), high))
        return settings

    def attempt(move: Vector, seed: int) -> _Try:
        return file.with_factors(np.exp(move[:changes])), file.name, settings_after(move), seed

    def cost(moves: Vector, seed: int) -> Vector:
        found = np.array(list(run(judge, [attempt(move, seed) for move in moves])))
        return np.asarray(found + _COST_OF_CHANGE * np.abs(moves[:, :changes]).mean(axis=1))

    for round_number in range(rounds):
        draws = chance.standard_normal((tries, count))
        moves = np.clip(mean + step * np.sqrt(spread) * draws, -_FARTHEST, _FARTHEST)
        # Another seed each time, so that it cannot learn one stretch of noise by heart.
        best = np.argsort(cost(moves, seed + round_number))[:kept]
        before, mean = mean, weights @ moves[best]
        moved = (mean - before) / step
        step_path = (1 - pull_step) * step_path + math.sqrt(
            pull_step * (2 - pull_step) * strength
        ) * moved / np.sqrt(spread)
        path = (1 - pull) * path + math.sqrt(pull * (2 - pull) * strength) * moved
        spread = (
            (1 - learn_one - learn_many) * spread
            + learn_one * path**2
            + learn_many * (weights @ ((moves[best] - before) / step) ** 2)
        )
        length = float(np.linalg.norm(step_path))
        step *= math.exp(pull_step / damping * (length / usual_length - 1))

    # Seeds that the search has not heard.
    seeds = range(seed + rounds, seed + rounds + 4)
    found = [
        float(np.mean(list(run(judge, [attempt(move, it) for it in seeds]))))
        for move in (np.zeros(count), mean)
    ]
    fitted, _, settings, _ = attempt(mean, seed)
    louder = np.mean(
        [
            loudness(_render(sound, file.name, now, seconds, seed))
            - loudness(_render(fitted, file.name, now, seconds, seed))
            for now, (_, seconds) in zip(settings, judge.targets, strict=True)
        ]
    )
    fitted = scaled(fitted, 10 ** (float(louder) / 20))
    return Fitted(fitted, settings, *found)
