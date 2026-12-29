"""The examples run, and the tables of the built-in sounds say what the engine does."""

import json
import re
import shutil
from pathlib import Path

import numpy as np
import pytest
from timbrel import BUILT_IN_SOUNDS, Engine

PROGRAMS = sorted(Path("examples").glob("*.py"))
README = Path("README.md").read_text(encoding="utf-8")
TABLES = Path("docs/BUILT_IN.md").read_text(encoding="utf-8")
ROWS = re.findall(r"^\| `(\w+)` \| (.*?) \| (-\d+) \|$", TABLES, re.MULTILINE)


@pytest.mark.parametrize("program", PROGRAMS, ids=lambda program: program.stem)
def test_every_example_runs(program: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    code = program.read_text(encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    exec(code, {})


def test_the_python_in_the_readme_runs(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    for folder in ["scenes", "crates/timbrel-notes/songs"]:
        shutil.copytree(folder, tmp_path / folder)
    monkeypatch.chdir(tmp_path)
    for code in re.findall(r"```python\n(.*?)```", README, re.DOTALL):
        exec(code, {})


def test_the_links_in_the_readme_work_outside_the_repository() -> None:
    links = re.findall(r"\]\(([^)#]+)", README)
    assert [link for link in links if not link.startswith("https://")] == []
    here = "https://github.com/rhoekstr/timbrel/blob/main/"
    files = [link.removeprefix(here) for link in links if link.startswith(here)]
    assert files
    assert [file for file in files if not Path(file).exists()] == []


def test_the_tables_have_every_sound_and_setting() -> None:
    assert [name for name, _, _ in ROWS] == list(BUILT_IN_SOUNDS)
    for name, settings, _ in ROWS:
        file = json.loads(BUILT_IN_SOUNDS[name]).get("settings", {})
        written = re.findall(r"`(\w+)` ([\d.,]+)\u2013([\d.,]+) \(([\d.]+)\)", settings)
        numbers = [
            (setting, *(float(number.replace(",", "")) for number in range_))
            for setting, *range_ in written
        ]
        expected = [(key, one["from"], one["to"], one["usual"]) for key, one in file.items()]
        assert numbers == expected, name


@pytest.mark.parametrize(("name", "settings", "loudness"), ROWS)
def test_each_sound_is_as_loud_as_the_tables_say(name: str, settings: str, loudness: str) -> None:
    engine = Engine(seed=7)
    engine.start(0, name, level=0.5)
    if json.loads(BUILT_IN_SOUNDS[name]).get("note"):
        for second in range(8):
            engine.play_note(0, 261.63, seconds=0.9, at=48_000 * second + 4_800)
        heard = engine.render(8)
    else:
        engine.render(3)
        heard = engine.render(60)
    average = 20 * np.log10(np.sqrt((heard.numpy() ** 2).mean()))
    assert round(float(average)) == int(loudness)
