"""Rendered sound, and what can be done with it."""

from __future__ import annotations

import os
import struct
from dataclasses import dataclass
from pathlib import Path
from typing import TYPE_CHECKING

from timbrel._engine import SAMPLE_RATE

if TYPE_CHECKING:
    import numpy as np
    import numpy.typing as npt

_CHANNELS = 2
_BYTES_PER_SAMPLE = 4
_BYTES_PER_FRAME = _CHANNELS * _BYTES_PER_SAMPLE
_WAV_HEADER = struct.Struct("<4sI4s4sIHHIIHH4sII4sI")
_FLOAT_SAMPLES = 3


@dataclass(frozen=True, repr=False)
class Audio:
    """Stereo sound at 48,000 frames a second.

    ``samples`` holds 32-bit little-endian floats, left then right.
    """

    samples: bytes

    def __repr__(self) -> str:
        return f"Audio(seconds={self.seconds:g})"

    @property
    def frames(self) -> int:
        """How many moments of sound there are, each with a left and a right sample."""
        return len(self.samples) // _BYTES_PER_FRAME

    @property
    def seconds(self) -> float:
        """How long it lasts."""
        return self.frames / SAMPLE_RATE

    def save(self, path: str | os.PathLike[str]) -> None:
        """Write a WAV file with the exact samples, nothing rounded.

        The samples are 32-bit floats, which Python's own ``wave`` module reads
        only from Python 3.15 on.
        Raises ``ValueError`` past the 4 GB a WAV file can hold, about three hours.
        """
        size = len(self.samples)
        if size + _WAV_HEADER.size > 0xFFFF_FFFF:
            raise ValueError("a WAV file holds about three hours at most, so save shorter pieces")
        header = _WAV_HEADER.pack(
            b"RIFF",
            size + _WAV_HEADER.size - 8,
            b"WAVE",
            b"fmt ",
            16,
            _FLOAT_SAMPLES,
            _CHANNELS,
            SAMPLE_RATE,
            SAMPLE_RATE * _BYTES_PER_FRAME,
            _BYTES_PER_FRAME,
            _BYTES_PER_SAMPLE * 8,
            b"fact",
            4,
            self.frames,
            b"data",
            size,
        )
        with Path(path).open("wb") as file:
            file.write(header)
            file.write(self.samples)

    def numpy(self) -> npt.NDArray[np.float32]:
        """The samples as a read-only array of shape (frames, 2). Needs NumPy."""
        import numpy as np

        return np.frombuffer(self.samples, dtype="<f4").reshape(-1, _CHANNELS)
