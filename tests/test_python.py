"""What the Python package adds on top of the engine."""

import struct
from collections.abc import Callable
from pathlib import Path

import numpy as np
import pytest
from timbrel import BLOCK_FRAMES, SAMPLE_RATE, Audio, Engine


def noise(seconds: float) -> Audio:
    engine = Engine(seed=7)
    engine.start_noise(0, level=0.5)
    return engine.render(seconds)


def test_render_rounds_up_to_whole_blocks() -> None:
    assert noise(0).frames == 0
    assert noise(1 / SAMPLE_RATE).frames == BLOCK_FRAMES
    assert noise(1).seconds == 1


def test_rendering_in_pieces_changes_nothing() -> None:
    engine = Engine(seed=7)
    engine.start_noise(0, level=0.5)
    pieces = [engine.render(0.5) for _ in range(4)]
    rejoined = b"".join(piece.samples for piece in pieces)
    assert engine.position == len(rejoined) // 8
    whole = noise(3).samples
    assert whole.startswith(rejoined)


def test_numpy_is_stereo() -> None:
    samples = noise(2).numpy()
    assert samples.shape == (2 * SAMPLE_RATE, 2)
    assert samples.dtype == np.float32
    assert not np.array_equal(samples[:, 0], samples[:, 1])


def test_a_saved_file_holds_the_exact_samples(tmp_path: Path) -> None:
    audio = noise(1)
    audio.save(tmp_path / "noise.wav")
    saved = (tmp_path / "noise.wav").read_bytes()
    header, samples = saved[: -len(audio.samples)], saved[-len(audio.samples) :]
    assert samples == audio.samples
    riff, size, wave, _, _, kind, channels, rate = struct.unpack_from("<4sI4s4sIHHI", header)
    assert (riff, size, wave) == (b"RIFF", len(saved) - 8, b"WAVE")
    assert (kind, channels, rate) == (3, 2, SAMPLE_RATE)
    assert header.endswith(b"data" + struct.pack("<I", len(audio.samples)))


@pytest.mark.parametrize("seconds", [-1, float("nan"), float("inf")])
def test_impossible_lengths_are_refused(seconds: float) -> None:
    with pytest.raises(ValueError, match="zero or more"):
        noise(seconds)


@pytest.mark.parametrize(
    ("command", "reason"),
    [
        (lambda engine: engine.stop(8), "layer must be"),
        (lambda engine: engine.set_level(0, 1.5), "level must be"),
        (lambda engine: engine.start_tone(0, hertz=float("nan"), level=1), "pitch must be"),
    ],
)
def test_bad_commands_say_why(command: Callable[[Engine], None], reason: str) -> None:
    with pytest.raises(ValueError, match=reason):
        command(Engine(seed=7))


def test_too_much_sound_is_an_error_not_a_crash() -> None:
    with pytest.raises(MemoryError):
        Engine(seed=7).render(1e15)
