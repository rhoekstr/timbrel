"""Bringing sounds closer to recordings. Timbrel plays the recordings here too."""

import json
import math
import re
from pathlib import Path

import numpy as np
import pytest
from timbrel import BUILT_IN_SOUNDS, Audio, Engine
from timbrel.fitting import Note, Recording, SoundFile, fit
from timbrel.recordings import Noise, Samples, Stretch, Stroke, describe, loudness, pitch

HUM = json.dumps(
    {
        "format": "timbrel-sound/0.1",
        "name": "hum",
        "settings": {"force": {"from": 0, "to": 1, "usual": 0.5}},
        "tables": {"unused": [3, 4]},
        "start": ["air = stream()"],
        "update": ["# 7 in a remark stays", "swell = 1 + 0.3 * drift(0.5)"],
        "play": ["out = 0.4 * force * glide(swell) * band(noise(air), 900, 1800)"],
    }
)


def played(sound: str, seconds: float = 6, seed: int = 9, **settings: float) -> Audio:
    engine = Engine(seed=seed)
    engine.add_sound(sound)
    engine.start(0, json.loads(sound)["name"], level=0.5, at=0, **settings)
    engine.render(2)
    return engine.render(seconds)


def test_it_finds_numbers_that_were_changed() -> None:
    target = HUM.replace("900, 1800", "500, 1100")
    fitted = fit(HUM, [Recording(played(target).numpy(), {"force": 0.5})], rounds=15)
    assert fitted.after < fitted.before / 3
    assert 0 <= fitted.settings[0]["force"] <= 1
    assert "7 in a remark stays" in fitted.sound
    # It is as loud as before, whatever changed.
    now, before = (loudness(played(it).numpy()) for it in (fitted.sound, HUM))
    assert now == pytest.approx(before, abs=1.5)


def test_the_same_seed_gives_the_same_file() -> None:
    recording = Recording(played(BUILT_IN_SOUNDS["fire"]).numpy())
    one, other = (fit(HUM, [recording], rounds=2, seed=4) for _ in range(2))
    assert one == other


def test_only_numbers_in_formulas_and_tables_change() -> None:
    file = SoundFile(HUM)
    assert file.numbers == [3, 4, 0.3, 0.5, 0.4, 900, 1800]
    twice = json.loads(file.with_factors(np.full(7, 2.0)))
    assert twice["tables"] == {"unused": [6, 8]}
    assert twice["play"] == ["out = 0.8 * force * glide(swell) * band(noise(air), 1800, 3600)"]
    assert twice["settings"] == json.loads(HUM)["settings"]


def test_a_line_can_be_kept() -> None:
    file = SoundFile(HUM, keep=["swell", "unused"])
    assert file.numbers == [0.4, 900, 1800]
    assert json.loads(file.with_factors(np.full(3, 2.0)))["update"] == json.loads(HUM)["update"]


@pytest.mark.parametrize("name", sorted(BUILT_IN_SOUNDS))
def test_every_built_in_sound_can_be_taken_apart(name: str) -> None:
    file = SoundFile(BUILT_IN_SOUNDS[name])
    chance = np.random.default_rng(1)
    for spread in (0, 0.1, 0.5, 3):
        factors = np.exp(chance.normal(0, spread, len(file.numbers)))
        Engine(seed=1).add_sound(file.with_factors(factors))


def test_loudness_does_not_count_when_sounds_are_compared() -> None:
    rain = played(BUILT_IN_SOUNDS["rain"]).numpy()
    assert Stretch(5).distance(describe(rain), describe(rain * 0.1)) == pytest.approx(0, abs=0.01)
    again = played(BUILT_IN_SOUNDS["rain"], seed=10).numpy()
    wind = played(BUILT_IN_SOUNDS["wind"]).numpy()
    assert (
        Stretch(5).distance(describe(rain), describe(again))
        < 1
        < Stretch(5).distance(describe(rain), describe(wind))
    )
    assert loudness(rain * 0.1) == pytest.approx(loudness(rain) - 20, abs=0.1)


def test_a_file_is_read_at_its_own_rate(tmp_path: Path) -> None:
    import soundfile

    time = np.arange(44_100 * 8) / 44_100
    soundfile.write(tmp_path / "a.wav", 0.5 * np.sin(2 * math.pi * 1_000 * time), 44_100)
    read = Recording.open(tmp_path / "a.wav", start=1, seconds=6).samples
    assert read.shape == (6 * 48_000, 1)
    assert np.abs(np.fft.rfft(read[:, 0])).argmax() == 6_000
    assert np.abs(read).max() == pytest.approx(0.5, abs=0.02)


def test_what_cannot_work_is_refused() -> None:
    good = played(HUM).numpy()
    six = np.repeat(good, 3, axis=1)
    wrong = {"5 to 60": good[:1_000], "two columns": six, "silent": good * 0, "not": good * np.nan}
    for why, samples in wrong.items():
        with pytest.raises(ValueError, match=why):
            Recording(samples)
    with pytest.raises(ValueError, match="nothing to compare"):
        fit(HUM, [])
    with pytest.raises(ValueError, match="speed"):
        fit(HUM, [Recording(good, {"speed": 1})])
    with pytest.raises(ValueError, match="level"):
        fit(HUM, [Recording(good, {"level": 1})])
    with pytest.raises(ValueError, match="wait for notes"):
        fit(BUILT_IN_SOUNDS["piano"], [Recording(good)])
    with pytest.raises(ValueError, match="rounds"):
        fit(HUM, [Recording(good)], rounds=0)
    with pytest.raises(ValueError, match="line 1"):
        fit("{", [Recording(good)])


def test_files_that_cannot_be_compared_are_refused(tmp_path: Path) -> None:
    import soundfile

    soundfile.write(tmp_path / "a.wav", np.ones(8_000 * 8) / 2, 8_000)
    with pytest.raises(ValueError, match="no high pitches"):
        Recording.open(tmp_path / "a.wav")
    for start, seconds in [(-1, 10), (0, 1), (0, 1_000)]:
        with pytest.raises(ValueError, match="start must be"):
            Recording.open(tmp_path / "a.wav", start=start, seconds=seconds)


def note_of(name: str, hertz: float) -> Samples:
    return Stroke(2, hertz, 0.7, 1.2).render(BUILT_IN_SOUNDS[name], name, {}, seed=3)


def test_an_instrument_finds_its_way_back_to_a_note() -> None:
    file = SoundFile(BUILT_IN_SOUNDS["marimba"])
    chance = np.random.default_rng(4)
    changed = file.with_factors(np.exp(chance.normal(0, 0.3, len(file.numbers))))
    notes = [Note(note_of("marimba", hertz), hertz, held=1.2) for hertz in (131, 523)]
    fitted = fit(changed, notes, rounds=12)
    assert fitted.after < 0.6 * fitted.before
    # It learned the instrument, and not only those two notes.
    trial = Stroke(2, 262, 0.7, 1.2)
    wanted = trial.describe(note_of("marimba", 262))
    before, after = (
        trial.distance(trial.describe(trial.render(sound, "marimba", {}, 5)), wanted)
        for sound in (changed, fitted.sound)
    )
    assert after < 0.7 * before


@pytest.mark.parametrize("name", ["piano", "guitar", "violin", "flute", "clarinet", "marimba"])
def test_the_pitch_of_a_note_is_found(name: str) -> None:
    for hertz in (55, 110, 440, 1318.5):
        assert pitch(note_of(name, hertz)) == pytest.approx(hertz, rel=0.005)


def test_a_note_is_read_without_the_silence_before_it(tmp_path: Path) -> None:
    import soundfile

    heard = note_of("guitar", 220)
    # Later than the seconds that are wanted.
    late = np.concatenate([np.zeros((250_000, 2)), heard])
    soundfile.write(tmp_path / "a.wav", late, 48_000, subtype="FLOAT")
    note = Note.open(tmp_path / "a.wav")
    assert note.hertz == pytest.approx(220, rel=0.005)
    assert abs(len(note.samples) - len(heard)) < 480


def test_notes_that_cannot_be_compared_are_refused() -> None:
    good = note_of("guitar", 220)
    with pytest.raises(ValueError, match="takes no notes"):
        fit(BUILT_IN_SOUNDS["rain"], [Note(good, 220)])
    with pytest.raises(ValueError, match=r"0\.2 to 20"):
        Note(good[:4_000], 220)
    with pytest.raises(ValueError, match="hertz"):
        Note(good, 0)
    for force in (0, 2):
        with pytest.raises(ValueError, match="force"):
            Note(good, 220, force=force)
    with pytest.raises(ValueError, match="no pitch"):
        pitch(np.random.default_rng(1).normal(size=(48_000, 1)))
    with pytest.raises(ValueError, match=r"0\.2 seconds"):
        pitch(good[1_000:1_100])


def test_a_note_that_begins_slowly_is_nothing_apart_from_itself() -> None:
    trial = Stroke(2, 220, 0.7, 1.2)
    heard = trial.render(BUILT_IN_SOUNDS["pad"], "pad", {}, seed=3)
    again = Note(heard, 220, held=1.2)
    assert trial.distance(trial.describe(heard), again.trial.describe(again.samples)) < 0.01


def test_tables_are_tuned_too() -> None:
    bell = BUILT_IN_SOUNDS["bell"]
    assert 4.17 in SoundFile(bell).numbers
    assert 4.17 not in SoundFile(bell, keep=["ratios"]).numbers


def test_noise_behind_a_recording_does_not_count(tmp_path: Path) -> None:
    import soundfile

    file = SoundFile(BUILT_IN_SOUNDS["marimba"])
    chance = np.random.default_rng(4)
    changed = file.with_factors(np.exp(chance.normal(0, 0.3, len(file.numbers))))
    heard = note_of("marimba", 262)
    hiss = chance.normal(size=(48_000 + len(heard), 2)) * np.sqrt((heard**2).mean() / 10)
    hiss[48_000:] += heard
    soundfile.write(tmp_path / "a.wav", hiss, 48_000, subtype="FLOAT")
    noisy = Note.open(tmp_path / "a.wav", held=1.2, seconds=1.9, noise=(0, 0.9))
    assert noisy.hertz == pytest.approx(262, rel=0.005)
    # The right one is found to be right, though it has no noise.
    assert fit(BUILT_IN_SOUNDS["marimba"], [noisy], rounds=1).before < 1.5
    plain = Note(noisy.samples, 262, held=1.2)
    assert fit(BUILT_IN_SOUNDS["marimba"], [plain], rounds=1).before > 5
    fitted = fit(changed, [noisy], rounds=12)
    assert fitted.after < 0.7 * fitted.before
    for where in [(0, 0.1), (0, -1), (-1, 1), (math.nan, 1), (0, math.inf)]:
        with pytest.raises(ValueError, match="noise is where it starts"):
            Note.open(tmp_path / "a.wav", noise=where)
    only = Note(hiss[:48_000], 262, noise=Noise.of(hiss[:48_000]))
    with pytest.raises(ValueError, match="hardly louder"):
        fit(changed, [only])


def test_a_hum_and_a_rumble_are_known_too() -> None:
    heard = note_of("marimba", 262)
    seconds = np.arange(48_000 + len(heard))[:, None] / 48_000
    for hertz, softer in ((60, 2), (30, 2)):
        tone = np.repeat(np.sin(2 * np.pi * hertz * seconds), 2, axis=1)
        tone *= 10 ** ((loudness(heard) - loudness(tone)) / 20) / softer
        recording = tone.copy()
        recording[48_000:] += heard
        noise = Noise.of(tone[:43_000])
        assert 10 * math.log10(noise.power) == pytest.approx(loudness(tone), abs=1)
        note = Note(recording, 262, held=1.2, noise=noise)
        assert abs(len(note.samples) - len(heard)) < 480
        assert pitch(note.samples, noise) == pytest.approx(262, rel=0.005)


def test_what_no_comparison_can_tell_stays() -> None:
    file = SoundFile(BUILT_IN_SOUNDS["marimba"])
    changed = file.with_factors(np.full(len(file.numbers), 1.5))
    # Which bar a note strikes, which ring is set, and where the bar is
    assert json.loads(changed)["note"] == json.loads(BUILT_IN_SOUNDS["marimba"])["note"]
    assert re.findall(r"set_ring\(\w+", changed) == re.findall(
        r"set_ring\(\w+", BUILT_IN_SOUNDS["marimba"]
    )
    assert "place(clamp(0.3 + 0.0004 * pitch, 0.3, 0.7))" in changed
    assert "due / 140" in changed
