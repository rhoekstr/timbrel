"""The sound is the same on every platform, down to the last bit."""

import hashlib
import json
from pathlib import Path
from typing import Any

import pytest
from timbrel import Engine

GOLDENS: dict[str, dict[str, Any]] = {
    path.stem: json.loads(path.read_text(encoding="utf-8"))
    for path in sorted((Path(__file__).parent / "golden").glob("*.json"))
}
CASES = [
    (name, int(blocks), expected)
    for name, golden in GOLDENS.items()
    for blocks, expected in golden["blocks_to_sha256"].items()
]
BLOCKS_AT_ONCE = 37_500  # 100 seconds, to keep memory small.


def fingerprint(golden: dict[str, Any], blocks: int) -> str:
    """Play the golden commands and hash every sample."""
    engine = Engine(golden["seed"])
    for sound in golden.get("sounds", []):
        engine.add_sound(json.dumps(sound))
    for command in golden["commands"]:
        settings = {name: value for name, value in command.items() if name != "do"}
        getattr(engine, command["do"])(**settings)
    digest = hashlib.sha256()
    for start in range(0, blocks, BLOCKS_AT_ONCE):
        digest.update(engine.render_blocks(min(BLOCKS_AT_ONCE, blocks - start)))
    return digest.hexdigest()


@pytest.mark.parametrize(("name", "blocks", "expected"), CASES)
def test_matches_the_golden_fingerprint(name: str, blocks: int, expected: str) -> None:
    assert fingerprint(GOLDENS[name], blocks) == expected
