from typing import Literal, Self

SAMPLE_RATE: int
BLOCK_FRAMES: int
MAX_SCENE_BYTES: int

class Engine:
    def __new__(cls, seed: int) -> Self: ...
    @classmethod
    def from_scene(cls, contents: bytes) -> Self: ...
    @property
    def position(self) -> int: ...
    @property
    def refused_starts(self) -> int: ...
    @property
    def broken_layers(self) -> int: ...
    def start_tone(self, layer: int, *, hertz: float, level: float, at: int = 0) -> None: ...
    def start_noise(self, layer: int, *, level: float, at: int = 0) -> None: ...
    def start_rain(
        self, layer: int, *, intensity: float, distance: float, level: float, at: int = 0
    ) -> None: ...
    def start_crickets(
        self, layer: int, *, count: float, temperature: float, level: float, at: int = 0
    ) -> None: ...
    def start_brown_noise(
        self, layer: int, *, brightness: float, swell: float, level: float, at: int = 0
    ) -> None: ...
    def start_wind(
        self, layer: int, *, strength: float, gustiness: float, level: float, at: int = 0
    ) -> None: ...
    def start_surf(self, layer: int, *, size: float, level: float, at: int = 0) -> None: ...
    def start_stream(self, layer: int, *, flow: float, level: float, at: int = 0) -> None: ...
    def start_fire(
        self, layer: int, *, size: float, crackle: float, level: float, at: int = 0
    ) -> None: ...
    def start_fan(self, layer: int, *, speed: float, level: float, at: int = 0) -> None: ...
    def start_drone(
        self, layer: int, *, warmth: float, movement: float, level: float, at: int = 0
    ) -> None: ...
    def start_chimes(
        self, layer: int, *, pace: float, size: float, level: float, at: int = 0
    ) -> None: ...
    def start_strings(
        self,
        layer: int,
        *,
        tune: float,
        tempo: float,
        melody: float,
        touch: float,
        timing: float,
        level: float,
        at: int = 0,
    ) -> None: ...
    def set(
        self,
        layer: int,
        setting: Literal[
            "hertz",
            "intensity",
            "distance",
            "count",
            "temperature",
            "brightness",
            "swell",
            "strength",
            "gustiness",
            "size",
            "flow",
            "crackle",
            "speed",
            "warmth",
            "movement",
            "pace",
            "tune",
            "tempo",
            "melody",
            "touch",
            "timing",
            "pan",
            "echo",
            "loop",
        ],
        value: float,
        *,
        at: int = 0,
    ) -> None: ...
    def set_level(self, layer: int, level: float, *, at: int = 0) -> None: ...
    def set_volume(self, volume: float, *, at: int = 0) -> None: ...
    def set_space(self, space: float, *, at: int = 0) -> None: ...
    def set_key(self, key: float, *, at: int = 0) -> None: ...
    def set_scale(self, scale: float, *, at: int = 0) -> None: ...
    def stop(self, layer: int, *, at: int = 0) -> None: ...
    def render_blocks(self, blocks: int) -> bytes: ...
