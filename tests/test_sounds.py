"""Sound files, as Python reads them."""

import json
from pathlib import Path

import pytest
from timbrel import BUILT_IN_SOUNDS, SAMPLE_RATE, Engine

HUM = {
    "format": "timbrel-sound/0.1",
    "name": "hum",
    "settings": {"hertz": {"from": 40, "to": 400, "usual": 110}},
    "play": ["out = 0.3 * sine(phase(hertz / samples))"],
}


def test_a_sound_of_your_own_plays_like_any_other() -> None:
    engine = Engine(seed=7)
    engine.add_sound(json.dumps(HUM))
    engine.start(0, "hum", hertz=55, level=0.8)
    assert abs(engine.render(seconds=2).numpy()).max() > 0.2


def test_a_copy_of_a_built_in_sound_is_the_same_to_the_last_bit() -> None:
    engines = [Engine(seed=7), Engine(seed=7)]
    copied = BUILT_IN_SOUNDS["rain"].replace('"name": "rain"', '"name": "my_rain"')
    engines[1].add_sound(copied.encode())
    engines[0].start(0, "rain", intensity=0.7, level=0.8)
    engines[1].start(0, "my_rain", intensity=0.7, level=0.8)
    assert engines[0].render(seconds=3) == engines[1].render(seconds=3)


def test_a_wrong_sound_says_where() -> None:
    wrong = json.dumps(HUM, indent=1).replace("sine(", "sin(")
    with pytest.raises(ValueError, match=r"^line 12: .*sin"):
        Engine(seed=7).add_sound(wrong)


def test_an_instrument_plays_the_notes_that_it_is_sent() -> None:
    organ = Path(__file__).parents[1] / "docs" / "sounds" / "small_organ.json"
    engine = Engine(seed=7)
    engine.add_sound(organ.read_bytes())
    engine.start(0, "small_organ", level=0.8)
    engine.play_note(0, 440, force=0.7, seconds=0.2, at=SAMPLE_RATE)
    heard = abs(engine.render(seconds=2).numpy())
    assert heard[:SAMPLE_RATE].max() == 0
    assert heard[SAMPLE_RATE:].max() > 0.04
    with pytest.raises(ValueError, match=r"^hertz must be from 8 to 20000$"):
        engine.play_note(0, 0)
    engine.start(1, "rain", level=0.5)
    with pytest.raises(ValueError, match=r"^rain takes no notes$"):
        engine.play_note(1, 440)


def test_a_scene_can_play_a_sound_of_your_own() -> None:
    scene = json.dumps(
        {
            "format": "timbrel-scene/0.1",
            "seed": 7,
            "sounds": [{"sound": "hum", "hertz": 55, "level": 0.8}],
        }
    )
    engine = Engine.from_scene(scene, sounds=[json.dumps(HUM)])
    assert any(engine.render(seconds=1).samples)
    with pytest.raises(ValueError, match="no sound called"):
        Engine.from_scene(scene)
