"""The listening test: what it plays, and how its answers add up."""

import json
from collections import Counter
from pathlib import Path
from typing import Any

import make
import numpy as np
import pytest
import tally
from timbrel import SAMPLE_RATE

FREE = {"Public Domain Mark 1.0", "CC0 1.0", "Public domain, U.S. National Park Service"}


def test_every_recording_is_free_and_every_sound_has_three() -> None:
    clips = make.read_clips()
    assert {clip["license"] for clip in clips} <= FREE
    assert set(Counter(clip["sound"] for clip in clips).values()) == {3}
    assert len({clip["sha256"] for clip in clips}) == len(clips) == 21


def test_the_page_has_one_place_for_the_test() -> None:
    assert (make.HERE / "page.html").read_text(encoding="utf-8").count('"THE TEST"') == 1


def test_a_recording_that_changed_is_refused() -> None:
    with pytest.raises(ValueError, match="not the recording it was"):
        make.check(b"something else", make.read_clips()[0])


@pytest.mark.parametrize("rate", [44_100, 48_000, 96_000])
def test_a_clip_keeps_its_pitch_and_level_at_any_rate(rate: int) -> None:
    seconds = np.arange((make.SECONDS + 2 * make.MARGIN) * rate) / rate
    clip = make.prepare(0.5 * np.sin(2 * np.pi * 1000 * seconds)[:, None], rate)
    assert clip.shape == (make.SECONDS * SAMPLE_RATE,)
    assert abs(clip).max() == pytest.approx(0.5, abs=1e-3)
    assert np.argmax(abs(np.fft.rfft(clip))) == 1000 * make.SECONDS
    # The A curve leaves 1,000 Hz as it is, and a sine is 3 dB under its peak.
    assert make.loudness(clip) == pytest.approx(20 * np.log10(0.5) - 3.01, abs=0.05)


def test_a_pair_is_equally_loud_and_never_cut_off() -> None:
    noise = np.random.default_rng(1).normal(size=make.SECONDS * SAMPLE_RATE)
    cracks = noise * 0.01
    cracks[SAMPLE_RATE::SAMPLE_RATE] = 100
    for one, other in (make.match(noise, noise * 5), make.match(noise, cracks)):
        assert make.loudness(one) == pytest.approx(make.loudness(other), abs=0.2)
        assert max(abs(one).max(), abs(other).max()) <= make.CEILING + 1e-9
        assert one[0] == one[-1] == 0


def result(listener: str, found: int, test: str = "a") -> dict[str, Any]:
    answers = [{"pair": n, "sound": "rain", "found_real": n < found} for n in range(3)]
    return {"test": test, "listener": listener, "answers": answers}


def test_the_tally_counts_each_listener_once() -> None:
    results = [result("one", 1), result("one", 1), result("two", 3)]
    assert tally.tally(results) == {"rain": (2, 6)}
    with pytest.raises(ValueError, match="different tests"):
        tally.tally([result("one", 1), result("two", 1, test="b")])
    with pytest.raises(ValueError, match="different answers"):
        tally.tally([result("one", 1), result("one", 2)])


def test_a_damaged_file_of_results_is_named(tmp_path: Path) -> None:
    good = json.dumps(result("one", 1))
    repeated = result("one", 1)
    repeated["answers"] *= 2
    path = tmp_path / "from-a-friend.json"
    path.write_text(good, encoding="utf-8-sig")
    assert tally.read(path) == result("one", 1)
    for bad in (good[:-9], "[]", "{}", good.replace("true", '"true"'), json.dumps(repeated)):
        path.write_text(bad, encoding="utf-8")
        with pytest.raises(ValueError, match=r"from-a-friend\.json"):
            tally.read(path)


def test_five_of_fifteen_is_enough() -> None:
    assert tally.verdict(4, 14) == "answers still needed: 1"
    assert tally.verdict(4, 15) == "does not pass"
    assert tally.verdict(5, 15) == "passes"
