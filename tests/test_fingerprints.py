"""The sound is the same on every platform, down to the last bit."""

import hashlib
import json
from pathlib import Path
from typing import Any

import pytest
from timbrel import Engine

GOLDEN: dict[str, Any] = json.loads(
    (Path(__file__).parent / "golden" / "plumbing.json").read_text(encoding="utf-8")
)
BLOCKS_AT_ONCE = 37_500  # 100 seconds, to keep memory small.


def fingerprint(blocks: int) -> str:
    """Play the golden commands and hash every sample."""
    engine = Engine(GOLDEN["seed"])
    for command in GOLDEN["commands"]:
        settings = {name: value for name, value in command.items() if name != "do"}
        getattr(engine, command["do"])(**settings)
    digest = hashlib.sha256()
    for start in range(0, blocks, BLOCKS_AT_ONCE):
        digest.update(engine.render_blocks(min(BLOCKS_AT_ONCE, blocks - start)))
    return digest.hexdigest()


@pytest.mark.parametrize(("blocks", "expected"), GOLDEN["blocks_to_sha256"].items())
def test_matches_the_golden_fingerprint(blocks: str, expected: str) -> None:
    assert fingerprint(int(blocks)) == expected
