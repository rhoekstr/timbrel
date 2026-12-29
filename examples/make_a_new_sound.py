"""A sound that does not come with Timbrel: a radiator that hisses, and clanks now and then."""

import json

from timbrel import Engine

RADIATOR = {
    "format": "timbrel-sound/0.1",
    "name": "radiator",
    "about": "An old steam radiator: a soft hiss that comes and goes, and a clank now and then.",
    "settings": {
        "hiss": {"from": 0, "to": 1, "usual": 0.5, "about": "How much it hisses."},
        "clank": {"from": 0, "to": 1, "usual": 0.4, "about": "From never to 2 a second."},
    },
    # Once, at the beginning: numbers to remember, and streams of random numbers
    "start": ["air = stream()", "wander = stream()"],
    # Many times a second, for what changes slowly
    "update": [
        "ebb = 0.6 + 0.4 * drift(9, wander)",
        "clanking = 2 * clank * clank / samples",
    ],
    # For each sample, which is 48,000 times a second
    "play": [
        "out = 0.1 * hiss * glide(ebb) * band(noise(air), 1500, 7000)",
        "out += knock",  # All the knocks together, always on a line of its own
    ],
    "often": {"chance": "clanking", "do": ["start knock from stream()"]},
    "voices": {
        "knock": {
            "room": 4,
            "start": [
                "hertz = between(180, 420)",
                "loud = between(0.05, 0.12)",
                "fade = fading(0.25)",
                "life = 0.8 * samples",
            ],
            "play": [
                "low = phase(hertz / samples)",
                "high = phase(2.76 * hertz / samples)",
                "out = leak(0, fade, 1) * loud * (sine(low) + 0.5 * sine(high))",
            ],
        }
    },
}

engine = Engine(seed=7)
engine.add_sound(json.dumps(RADIATOR))
engine.start(0, "radiator", hiss=0.6, level=0.8)
engine.start(1, "rain", intensity=0.2, level=0.4)
engine.render(seconds=20).save("radiator.wav")
