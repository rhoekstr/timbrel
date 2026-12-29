"""A short piece for guitar and bass, with quiet birds behind it that leave as it ends."""

import json

from timbrel import SAMPLE_RATE, Engine

SONG = {
    "format": "timbrel-song/0.1",
    "title": "Four bars",
    "tempo": 80,  # Beats in a minute
    "parts": [
        {
            "sound": "guitar",
            # Notes follow one another. Without "beats", one lasts a beat.
            "notes": [
                {"pitch": "E4", "loudness": "mf"},
                {"pitch": "G4"},
                {"pitch": "C5", "beats": 2},
                {"pitch": "B4", "beats": 1.5, "slur": True},
                {"pitch": "A4", "beats": 0.5},
                {"pitch": "G4", "beats": 2},
                {"pitch": "F4"},
                {"pitch": "A4"},
                {"beats": 1},  # A rest
                {"pitch": "G4"},
                {"pitch": "C4 E4 G4", "beats": 4},  # A chord
            ],
        },
        {
            "sound": "bass",
            "level": 0.6,
            # Each part adds up to the same number of beats, which is 16 here.
            "notes": [
                {"pitch": "C2", "beats": 4},
                {"pitch": "G2", "beats": 4},
                {"pitch": "F2", "beats": 4},
                {"pitch": "C2", "beats": 4},
            ],
        },
    ],
}

engine = Engine(seed=7)
# The parts take layers 0 and 1, and the birds one far from them.
seconds = engine.play_song(json.dumps(SONG), layer=0)
engine.start(10, "birds", count=3, pace=0.3, level=0.25)

# The last note ends 7.5 seconds before that, which leaves time for a piano to ring out.
engine.stop(10, at=int((seconds - 7.5) * SAMPLE_RATE))
engine.render(seconds).save("song.wav")
