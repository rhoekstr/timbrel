"""Adds up the results that listeners sent back.

python listening/tally.py recordings/results/*.json
"""

from __future__ import annotations

import json
import sys
from collections import Counter
from pathlib import Path
from typing import Any

# A sound passes if at least 5 of 15 answers take Timbrel for the recording.
ANSWERS_NEEDED = 15
SHARE_TO_PASS = 1 / 3


def read(path: Path) -> dict[str, Any]:
    """One listener's results. Raises ValueError, naming the file, if they are damaged."""
    try:
        result: dict[str, Any] = json.loads(path.read_text(encoding="utf-8-sig"))
        answers = result["answers"]
        whole = (
            isinstance(result["test"], str)
            and isinstance(result["listener"], str)
            and all(isinstance(answer["found_real"], bool) for answer in answers)
            and len({(answer["sound"], answer["pair"]) for answer in answers}) == len(answers)
        )
    except (ValueError, KeyError, TypeError) as error:
        raise ValueError(f"{path} is not a whole file of results") from error
    if not whole:
        raise ValueError(f"{path} is not as the page saved it")
    return result


def tally(results: list[dict[str, Any]]) -> dict[str, tuple[int, int]]:
    """For each sound, how often Timbrel was taken for the recording, and out of how many.

    A file that was sent twice counts once.
    """
    if len({result["test"] for result in results}) > 1:
        raise ValueError("these results come from different tests, so they do not add up")
    listeners = {result["listener"]: result for result in results}
    if any(result != listeners[result["listener"]] for result in results):
        raise ValueError("one listener sent two files with different answers")
    fooled: Counter[str] = Counter()
    asked: Counter[str] = Counter()
    for result in listeners.values():
        for answer in result["answers"]:
            asked[answer["sound"]] += 1
            fooled[answer["sound"]] += not answer["found_real"]
    return {sound: (fooled[sound], asked[sound]) for sound in asked}


def verdict(fooled: int, asked: int) -> str:
    """Whether a sound passes, once enough people have answered."""
    if asked < ANSWERS_NEEDED:
        return f"answers still needed: {ANSWERS_NEEDED - asked}"
    return "passes" if fooled >= asked * SHARE_TO_PASS else "does not pass"


def main() -> None:
    """Print a line for each sound."""
    if len(sys.argv) < 2:
        sys.exit("Give the files that listeners sent back.")
    try:
        counts = tally([read(Path(name)) for name in sys.argv[1:]])
    except ValueError as error:
        sys.exit(str(error))
    for sound, (fooled, asked) in sorted(counts.items()):
        print(f"{sound:9} taken for real {fooled:2} of {asked:2}  {verdict(fooled, asked)}")


if __name__ == "__main__":
    main()
