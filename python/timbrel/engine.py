"""The engine, as Python sees it."""

from __future__ import annotations

import math
import os
from collections.abc import Sequence
from pathlib import Path
from typing import Self

from timbrel import _engine
from timbrel._engine import BLOCK_FRAMES, MAX_FILE_BYTES, SAMPLE_RATE
from timbrel.audio import Audio

_SECONDS_PER_DAY = 86_400


class Engine(_engine.Engine):
    """Turns commands into sound.

    The same seed and the same commands always give the same samples, here and
    in the browser. ``seed`` is a whole number from 0 to 2**64 - 1. Layers are
    numbered from 0 to 63, and levels run from 0 to 1. ``at`` is the frame a
    command applies on, counted from the first one rendered. Leave it out to
    mean the next frame.

    ``start`` plays a sound by its name, such as "rain", with any of the settings that it
    has. ``timbrel.BUILT_IN_SOUNDS`` has the file of each that comes with Timbrel, by name.
    ``add_sound`` reads files of your own. docs/SOUNDS.md in the repository describes them.

    ``play_note`` plays one note on a sound that takes them, such as "piano", and
    ``play_song`` a whole song file. docs/SONGS.md describes those.

    While a sound plays, ``set`` moves its settings, ``set_level`` its loudness, and
    ``stop`` fades it out. ``set_fade`` says how long the next fades take.

    ``set`` also places a sound: its "pan" from left to right, its "distance", and how
    much "echo" it gets. Its "loop" makes it start over after that many seconds. Start the
    sound first, because ``set`` does nothing to a silent layer. ``set_volume``,
    ``set_space``, ``set_key`` and ``set_scale`` change the whole mix. A mix that would be
    too loud is turned down before it can break up.

    Starting a different kind of sound on a busy layer is ignored and counted in
    ``refused_starts``. Stop the layer and let it fade first, which takes 1.5 seconds unless you
    change that. If nearly
    every layer loops a long sound, there can also be no room for another start.

    ``open`` plays a scene file, and ``from_scene`` the bytes of one. docs/FORMAT.md in the
    repository describes them.

    >>> from timbrel import SAMPLE_RATE, Engine
    >>> engine = Engine(seed=7)
    >>> engine.start(0, "rain", intensity=0.4, distance=0.2, level=0.8)
    >>> engine.start(1, "tone", hertz=220, level=0.2, at=SAMPLE_RATE)
    >>> engine.render(seconds=2).save("two-seconds.wav")
    """

    @classmethod
    def open(cls, path: str | os.PathLike[str], *, sounds: Sequence[bytes | str] = ()) -> Self:
        """Open a scene file and play it from the start.

        A scene file is JSON that says which sounds play together. The console writes them
        too. If it plays sounds that do not come with Timbrel, give what is in their files as
        ``sounds``. Raises ``ValueError``, naming the line, if anything is wrong.

        >>> Engine.open("scenes/night.json").render(seconds=60).save("night.wav")
        """
        with Path(path).open("rb") as file:
            # One byte too many is enough for the engine to see that a file is too big.
            return cls.from_scene(file.read(MAX_FILE_BYTES + 1), sounds=sounds)

    def render(self, seconds: float) -> Audio:
        """Render what comes next, carrying on from the last call.

        The engine works in blocks of 128 frames, so the result can run up to
        2.7 ms longer than asked. An hour takes 1.4 GB of memory, so render a
        long night in pieces.
        """
        if not 0 <= seconds <= _SECONDS_PER_DAY:
            raise ValueError("seconds must be from 0 to 86,400, which is one day")
        return Audio(self.render_blocks(math.ceil(seconds * SAMPLE_RATE / BLOCK_FRAMES)))
