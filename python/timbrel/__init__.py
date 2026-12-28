"""Makes sound from code instead of playing recordings."""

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
