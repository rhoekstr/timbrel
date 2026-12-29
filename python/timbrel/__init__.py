"""Makes sound from code instead of playing recordings.

>>> from timbrel import Engine
>>> engine = Engine(seed=7)
>>> engine.start(0, "rain", level=0.8)
>>> engine.render(seconds=10).save("rain.wav")

``BUILT_IN_SOUNDS`` has the file of every sound, by name, with what each of its settings does.
``help(timbrel.Engine)`` shows all that an engine can do. Whole programs to start from are at
https://github.com/rhoekstr/timbrel/tree/main/examples
"""

from timbrel._engine import BLOCK_FRAMES, BUILT_IN_SOUNDS, SAMPLE_RATE, read_score, write_score
from timbrel.audio import Audio
from timbrel.engine import Engine

__all__ = [
    "BLOCK_FRAMES",
    "BUILT_IN_SOUNDS",
    "SAMPLE_RATE",
    "Audio",
    "Engine",
    "read_score",
    "write_score",
]
