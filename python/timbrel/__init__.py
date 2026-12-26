"""Makes sound from code instead of playing recordings."""

from importlib.metadata import version

from timbrel._engine import BLOCK_FRAMES, SAMPLE_RATE
from timbrel.audio import Audio
from timbrel.engine import Engine

__version__ = version("timbrel")
__all__ = ["BLOCK_FRAMES", "SAMPLE_RATE", "Audio", "Engine"]
