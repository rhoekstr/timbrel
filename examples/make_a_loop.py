"""Surf with a tune on the piano, in a file that a game or a page can play over and over."""

from timbrel import SAMPLE_RATE, Engine

SECONDS = 32  # A whole number, from 2 up
TUNE = [261.63, 329.63, 392.0, 523.25]

engine = Engine(seed=7)

# A sound that plays by itself has a loop. It is set after the start, and has to be the same for
# every sound in the file.
engine.start(0, "surf", size=0.4, level=0.8)
engine.set(0, "loop", SECONDS)

# An instrument has none, so send the same notes twice, one round after the other.
engine.start(1, "piano", level=0.7)
for beginning in [0, SECONDS]:
    for index in range(SECONDS // 2):
        at = (beginning + 2 * index) * SAMPLE_RATE
        engine.play_note(1, TUNE[index % 4], seconds=1.9, at=at)
    audio = engine.render(seconds=SECONDS)

# The first round fades in from silence, so only the second is saved. It begins with what still
# rings on from the first, and that is how its own end goes on. A pad plays each note a little
# differently, so there, end the last note 4 seconds before the round does.
audio.save("loop.wav")
