"""Rain that swells up slowly, thunder far off and a piano over it, in one file."""

from timbrel import SAMPLE_RATE, Engine

# The same seed always gives the same samples. Another seed gives another take.
engine = Engine(seed=7)

# Each sound has a layer of its own, from 0 to 63. A level goes from 0 to 1.
engine.start(0, "rain", intensity=0.45, level=0)
engine.start(1, "thunder", nearness=0.3, level=0.8)
engine.set(1, "pan", -0.5)  # -1 is left and 1 is right

# A slow swell is many small steps. `at` counts frames, 48,000 to a second. Up to 64 commands
# can wait.
for step in range(1, 21):
    engine.set_level(0, 0.8 * step / 20, at=int(step * 0.5 * SAMPLE_RATE))

# An instrument waits for notes. Each has a pitch in hertz and a length in seconds.
engine.start(2, "piano", level=0.7)
engine.set(2, "echo", 0.4)
for index, hertz in enumerate([261.63, 329.63, 392.0, 523.25]):
    engine.play_note(2, hertz, seconds=1.5, at=int((12 + 2 * index) * SAMPLE_RATE))

# `stop` fades a layer out over 1.5 seconds.
for layer in range(3):
    engine.stop(layer, at=28 * SAMPLE_RATE)

engine.render(seconds=30).save("rain.wav")
