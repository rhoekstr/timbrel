"""Songs, played by the real engine."""

import hashlib
from pathlib import Path

import pytest
from timbrel import Engine

ROUND = Path("crates/timbrel-notes/songs/frere_jacques.json").read_text(encoding="utf-8")
FINGERPRINT = Path("tests/frere_jacques.sha256").read_text().strip()

KAZOO = """{
  "format": "timbrel-song/0.1", "tempo": 60,
  "parts": [{ "sound": "kazoo", "notes": [{ "pitch": "C4" }] }]
}"""


def test_the_same_song_gives_the_same_samples_everywhere() -> None:
    engine = Engine(seed=7)
    seconds = engine.play_song(ROUND)
    assert 50 < seconds < 52
    heard = engine.render(seconds)
    assert hashlib.sha256(heard.samples).hexdigest() == FINGERPRINT


def test_a_song_can_be_played_exactly_as_it_is_written() -> None:
    three = KAZOO.replace("kazoo", "piano").replace('{ "pitch": "C4" }', '{ "pitch": "C4" }, ' * 15)
    song = three.replace('{ "pitch": "C4" }, ]', '{ "pitch": "C4" }]')
    engine = Engine(seed=7)
    # Fifteen beats of a second, six to ring out, and the fade
    assert engine.play_song(song, expression=0) == 22.5
    assert Engine(seed=7).play_song(song) > 23
    with pytest.raises(ValueError, match="expression must be from 0 to 2"):
        engine.play_song(song, layer=1, expression=3)


def test_a_song_starts_when_it_is_played() -> None:
    engine = Engine(seed=7)
    engine.render(1)
    engine.play_song(ROUND, layer=4)
    assert abs(engine.render(0.5).numpy()).max() > 0.01


def test_a_song_can_be_stopped() -> None:
    engine = Engine(seed=7)
    engine.play_song(ROUND)
    engine.render(5)
    engine.stop_songs()
    engine.render(8)
    assert abs(engine.render(1).numpy()).max() == 0


@pytest.mark.parametrize(
    ("song", "layer", "message"),
    [
        (KAZOO, 0, "kazoo"),
        (KAZOO.replace("kazoo", "piano").replace("C4", "H4"), 0, "note 1 of part 1"),
        (KAZOO.replace("kazoo", "rain"), 0, "rain"),
        (ROUND, 62, "layer"),
        (KAZOO.replace("kazoo", "piano"), -1, "layer"),
    ],
    ids=["no such sound", "no such pitch", "takes no notes", "too few layers", "no such layer"],
)
def test_a_song_that_cannot_be_played_says_why(song: str, layer: int, message: str) -> None:
    with pytest.raises(ValueError, match=message):
        Engine(seed=7).play_song(song, layer=layer)
