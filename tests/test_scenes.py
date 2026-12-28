"""Scene files, as Python opens them."""

import json
import struct
from pathlib import Path

import pytest
from timbrel import Engine

NIGHT = Path(__file__).parents[1] / "scenes" / "night.json"


def test_a_scene_sounds_like_the_same_commands() -> None:
    engine = Engine(seed=7)
    engine.start(0, "rain", intensity=0.45, distance=0.1, level=0.8)
    engine.start(1, "crickets", count=12, temperature=20, level=0.4)
    engine.set(1, "pan", 0.4)
    engine.set(1, "echo", 0.5)
    engine.start(2, "surf", size=0.6, level=0.5)
    engine.set(2, "distance", 0.3)
    engine.set(2, "loop", 45)
    assert Engine.open(NIGHT).render(seconds=5) == engine.render(seconds=5)


def test_numbers_round_the_same_way_as_in_a_command() -> None:
    # Halfway between two 32-bit floats, and a hair above it. Read straight into 32 bits, the
    # hair would count. Python and JavaScript go through 64 bits, which lose it.
    low, high = struct.unpack("<2f", struct.pack("<2I", 0x3F000000, 0x3F000001))
    level = f"{(low + high) / 2:.40f}".rstrip("0") + "000000001"
    engine = Engine(seed=7)
    engine.start(0, "noise", level=float(level))
    sounds = f'[{{ "sound": "noise", "level": {level} }}]'
    file = f'{{ "format": "timbrel-scene/0.1", "seed": 7, "sounds": {sounds} }}'
    assert Engine.from_scene(file.encode()).render(seconds=2) == engine.render(seconds=2)


def test_a_wrong_scene_says_where(tmp_path: Path) -> None:
    path = tmp_path / "loud.json"
    path.write_text(NIGHT.read_text(encoding="utf-8").replace("0.8", "8"), encoding="utf-8")
    with pytest.raises(ValueError, match=r"^line 6: level must be from 0 to 1$"):
        Engine.open(path)


def test_an_engine_of_your_own_can_open_a_scene() -> None:
    class Mine(Engine):
        pass

    scene = {"format": "timbrel-scene/0.1", "seed": 2**53 - 1, "sounds": []}
    engine = Mine.from_scene(json.dumps(scene).encode())
    assert type(engine) is Mine
    assert not any(engine.render(seconds=0.1).samples)


@pytest.mark.skipif(not Path("/dev/zero").exists(), reason="Windows has no endless file")
def test_a_file_that_never_ends_is_refused() -> None:
    with pytest.raises(ValueError, match="at most 65536 bytes"):
        Engine.open("/dev/zero")
