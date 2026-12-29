"""Checks a mix in numbers, for whoever cannot hear it. It needs NumPy: `pip install numpy`."""

import math

import numpy as np
from timbrel import SAMPLE_RATE, Engine


def decibels(samples: np.ndarray) -> float:
    """How loud it is on average, where 0 is as loud as can be, and -90 is silence."""
    average = float(np.sqrt(np.mean(np.square(samples, dtype=np.float64))))
    return round(20 * math.log10(max(average, 10**-4.5)), 1)


engine = Engine(seed=7)
engine.start(0, "surf", level=0.8)
engine.set(0, "pan", -0.4)
engine.start(1, "chimes", level=0.5, at=5 * SAMPLE_RATE)
# One row for each frame, with a left and a right sample from -1 to 1
heard = engine.render(seconds=20).numpy()

print("seconds", len(heard) / SAMPLE_RATE)
print("left", decibels(heard[:, 0]), "right", decibels(heard[:, 1]))
print(
    "each second",
    [decibels(heard[at : at + SAMPLE_RATE]) for at in range(0, len(heard), SAMPLE_RATE)],
)

assert engine.refused_starts == 0, "a sound was started on a layer that was busy"
assert engine.broken_layers == 0, "a sound file made something that is not a number"
assert decibels(heard) > -50, "nearly silent: raise the levels"
assert abs(heard).max() < 0.95, "so loud that it is held back: lower the levels"
assert decibels(heard[:, 0]) > decibels(heard[:, 1]), "the surf should be on the left"

# To balance a mix, measure each sound alone.
for sound, level in [("surf", 0.8), ("chimes", 0.5)]:
    alone = Engine(seed=7)
    alone.start(0, sound, level=level)
    print(sound, decibels(alone.render(seconds=20).numpy()))
