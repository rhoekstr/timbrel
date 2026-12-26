"""The engine, as Python sees it."""

from __future__ import annotations

import math

from timbrel import _engine
from timbrel._engine import BLOCK_FRAMES, SAMPLE_RATE
from timbrel.audio import Audio


class Engine(_engine.Engine):
    """Turns commands into sound.

    The same seed and the same commands always give the same samples, here and
    in the browser. Layers are numbered from 0 to 7, and levels run from 0 to 1.
    ``at`` is the frame a command applies on, counted from the first one
    rendered. Leave it out to mean the next frame.

    >>> engine = Engine(seed=7)
    >>> engine.start_noise(0, level=0.3)
    >>> engine.start_tone(1, hertz=220, level=0.2, at=SAMPLE_RATE)
    >>> engine.render(seconds=2).save("two-seconds.wav")
    """

    def render(self, seconds: float) -> Audio:
        """Render what comes next, carrying on from the last call.

        The engine works in blocks of 128 frames, so the result can run up to
        2.7 ms longer than asked.
        """
        if not (math.isfinite(seconds) and seconds >= 0):
            raise ValueError("seconds must be zero or more")
        return Audio(self.render_blocks(math.ceil(seconds * SAMPLE_RATE / BLOCK_FRAMES)))
