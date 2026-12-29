"""What the Python package adds on top of the engine."""

import struct
from collections.abc import Callable
from pathlib import Path

import numpy as np
import pytest
from timbrel import BLOCK_FRAMES, SAMPLE_RATE, Audio, Engine


def noise(seconds: float) -> Audio:
    engine = Engine(seed=7)
    engine.start(0, "noise", level=0.5)
    return engine.render(seconds)


def test_render_rounds_up_to_whole_blocks() -> None:
    assert noise(0).frames == 0
    assert noise(1 / SAMPLE_RATE).frames == BLOCK_FRAMES
    assert noise(1).seconds == 1


def test_rendering_in_pieces_changes_nothing() -> None:
    engine = Engine(seed=7)
    engine.start(0, "noise", level=0.5)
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
    size = len(audio.samples)
    assert saved[-size:] == audio.samples
    riff = (b"RIFF", len(saved) - 8, b"WAVE")
    float_samples, channels, bits = 3, 2, 32
    layout = (float_samples, channels, SAMPLE_RATE, SAMPLE_RATE * 8, 8, bits)
    counts = (b"fact", 4, audio.frames, b"data", size)
    header = struct.unpack("<4sI4s4sIHHIIHH4sII4sI", saved[:-size])
    assert header == (*riff, b"fmt ", 16, *layout, *counts)


def test_a_file_too_big_for_wav_is_refused(tmp_path: Path) -> None:
    class FourGigabytes(bytes):
        def __len__(self) -> int:
            return 2**32

    with pytest.raises(ValueError, match="three hours at most"):
        Audio(FourGigabytes()).save(tmp_path / "night.wav")
    assert not list(tmp_path.iterdir())


@pytest.mark.parametrize("seconds", [-1, 86_401, 1e308, float("nan"), float("inf")])
def test_impossible_lengths_are_refused(seconds: float) -> None:
    with pytest.raises(ValueError, match="seconds must be"):
        noise(seconds)


@pytest.mark.parametrize(
    ("command", "reason"),
    [
        (lambda engine: engine.stop(64), "layer must be"),
        (lambda engine: engine.stop(-1), "layer must be"),
        (lambda engine: engine.stop(0, at=-1), "at must be"),
        (lambda engine: engine.set_level(0, 1.5), "level must be"),
        (lambda engine: engine.set(0, "color", 0.5), "noise has no color"),
        (lambda engine: engine.start(0, "tone", hertz=float("nan"), level=1), "hertz must be"),
        (lambda engine: engine.set(0, "pan", -2), "pan must be from -1 to 1"),
        (lambda engine: engine.set_fade(61), "fade must be from 0 to 60"),
        (lambda engine: engine.set_volume(1.5), "volume must be from 0 to 1"),
        (lambda engine: engine.set_space(-1), "space must be from 0 to 1"),
        (lambda engine: engine.set_key(12), "key must be from 0 to 11"),
        (lambda engine: engine.set_scale(4), "scale must be from 0 to 3"),
        (lambda engine: engine.start(0, "kazoo", level=1), "no sound called .kazoo."),
        (lambda engine: engine.start(0, "rain", hue=1, level=1), "rain has no hue"),
        (
            lambda engine: engine.start(0, "rain", loop=32, level=1),
            "start takes no loop: start the sound, then set its loop",
        ),
        (lambda engine: engine.set(0, "loop", 601), "loop must be from 0 to 600"),
    ],
)
def test_bad_commands_say_why(command: Callable[[Engine], None], reason: str) -> None:
    engine = Engine(seed=7)
    engine.start(0, "noise", level=0.5)
    with pytest.raises(ValueError, match=reason):
        command(engine)


def test_the_mixer_can_move_a_sound_and_turn_it_all_down() -> None:
    engine = Engine(seed=7)
    engine.start(0, "noise", level=0.3)
    engine.set(0, "pan", -1)
    left, right = engine.render(seconds=3).numpy()[-4_800:].T
    assert abs(left).max() > 0.1
    assert abs(right).max() < 1e-6
    engine.set_volume(0)
    assert abs(engine.render(seconds=1).numpy()[-4_800:]).max() == 0
    assert engine.broken_layers == 0


def test_ignored_starts_are_counted() -> None:
    engine = Engine(seed=7)
    engine.start(0, "noise", level=0.5)
    engine.start(0, "tone", hertz=220, level=0.5)
    assert engine.refused_starts == 1


def test_commands_apply_on_their_frame() -> None:
    engine = Engine(seed=7)
    engine.start(0, "noise", level=0.5, at=1_000)
    first_sound = int(np.flatnonzero(engine.render(1).numpy()[:, 0])[0])
    assert first_sound == 1_000


@pytest.mark.parametrize("blocks", [2**53, 2**60])
def test_too_much_sound_is_an_error_not_a_crash(blocks: int) -> None:
    with pytest.raises(MemoryError):
        Engine(seed=7).render_blocks(blocks)
