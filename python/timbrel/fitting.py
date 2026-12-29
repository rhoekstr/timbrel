"""Brings a sound closer to recordings by changing the numbers in its file.

>>> from pathlib import Path
>>> from timbrel import BUILT_IN_SOUNDS
>>> from timbrel.fitting import Recording, fit
>>> creek = Recording.open("creek.wav", start=20, seconds=15, settings={"flow": 0.5})
>>> fitted = fit(BUILT_IN_SOUNDS["stream"], [creek])
>>> print(fitted.before, fitted.after)
>>> Path("creek.json").write_text(fitted.sound)

A ``Recording`` is a stretch of something that goes on and on, such as rain, wind or a fire. It
is compared by how it behaves, never sample by sample, because no two seconds of rain are the
same. A ``Note`` is one note of an instrument.

It needs NumPy, and soundfile to open files. It runs on this computer only, and keeps nothing of
a recording. docs/RECORDINGS.md in the repository says more.
"""

from __future__ import annotations

import itertools
import json
import math
import re
from collections.abc import Callable, Collection, Iterator, Mapping, Sequence
from concurrent.futures import Executor
from dataclasses import dataclass
from typing import Any

import numpy as np

from timbrel.engine import Engine
from timbrel.recordings import Noise, Note, Recording, Trial, Vector, loudness, with_power

__all__ = ["Fitted", "Note", "Recording", "SoundFile", "fit"]

# How far a number may move: to a quarter, or to four times as much.
_FARTHEST = math.log(4)
# How much it costs to move all numbers by a factor of e, in decibels.
_COST_OF_CHANGE = 0.5
_FIRST_STEP = 0.15

# A number that can be tuned. Before that come three that cannot, so that they are skipped whole:
# which ring is set, how long an old voice has to make way, which has to match the `note` list, and
# a `place(...)` with up to two more brackets inside. A comparison adds both ears up, so it cannot
# tell where a sound should be.
_NUMBER = re.compile(
    r"\bset_ring\(\d+|\bdue / \d+|\bplace\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)"
    r"|(?<![\w.])\d+(?:\.\d+)?(?![\w.])"
)


@dataclass(frozen=True)
class Fitted:
    """What came out. Distances are in decibels, and smaller is closer."""

    sound: str
    # The settings that come closest to each recording.
    settings: tuple[dict[str, float], ...]
    before: float
    after: float


class SoundFile:
    """The numbers in the formulas and tables of a sound file that can be tuned."""

    def __init__(self, text: str, keep: Collection[str] = ()) -> None:
        """Read a file. The lines and tables that set a name in ``keep`` stay as they are."""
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
            return _plain(moved(float(match[0]))) if match[0][0].isdigit() else match[0]

        def moved(number: float) -> float:
            # Those stand for silence, for all of something, and for sides and signs.
            return number if number in (0, 1, 2) else change(number)

        def table(name: str, numbers: list[float]) -> list[float]:
            return numbers if name in self._keep else [moved(number) for number in numbers]

        return {
            key: {name: within(voice) for name, voice in item.items()}
            if key == "voices"
            else {name: table(name, numbers) for name, numbers in item.items()}
            if key == "tables"
            else within(item)
            if key in _FORMULAS
            else item
            for key, item in self._sound.items()
        }


_FORMULAS = {"start", "update", "play", "often", "struck", "do", "else"}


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


# A sound file, the name of its sound, its settings for each recording, and a seed.
_Try = tuple[str, str, tuple[dict[str, float], ...], int]


@dataclass(frozen=True)
class _Target:
    """What a sound should come close to."""

    trial: Trial
    description: Vector
    noise: Noise | None
    # The power of the recording without that noise.
    power: float

    @classmethod
    def of(cls, it: Recording | Note) -> _Target:
        power = it.noise.rest_of(it.samples) if it.noise else 0
        return cls(it.trial, it.trial.describe(it.samples), it.noise, power)

    def distance_to(self, sound: str, name: str, settings: Mapping[str, float], seed: int) -> float:
        heard = self.trial.render(sound, name, settings, seed)
        if self.noise:
            heard = self.trial.heard_through(with_power(heard, self.power), self.noise.power)
            heard = self.noise.under(heard, seed)
        return self.trial.distance(self.trial.describe(heard), self.description)


@dataclass(frozen=True)
class _Judge:
    """Says how far a sound is from the recordings."""

    targets: tuple[_Target, ...]

    def __call__(self, attempt: _Try) -> float:
        sound, name, all_settings, seed = attempt
        try:
            distances = [
                target.distance_to(sound, name, settings, seed)
                for target, settings in zip(self.targets, all_settings, strict=True)
            ]
        except ValueError:
            return math.inf
        return float(np.mean(distances))


def fit(
    sound: str,
    recordings: Sequence[Recording | Note],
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

    For an instrument, give a few notes from low to high, so that it suits all of them.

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
        if not it.trial.render(sound, file.name, it.settings, seed).any():
            raise ValueError(f"{file.name} makes no sound by itself, as those that wait for notes")
    if not file.numbers:
        raise ValueError("its formulas have no numbers to change")
    judge = _Judge(tuple(_Target.of(it) for it in recordings))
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
            loudness(it.trial.render(sound, file.name, now, seed))
            - loudness(it.trial.render(fitted, file.name, now, seed))
            for now, it in zip(settings, recordings, strict=True)
        ]
    )
    fitted = scaled(fitted, 10 ** (float(louder) / 20))
    return Fitted(fitted, settings, *found)
