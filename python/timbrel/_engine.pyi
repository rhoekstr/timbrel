from typing import Literal

SAMPLE_RATE: int
BLOCK_FRAMES: int

class Engine:
    def __new__(cls, seed: int) -> Engine: ...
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
        self,
        layer: int,
        *,
        key: float,
        warmth: float,
        movement: float,
        level: float,
        at: int = 0,
    ) -> None: ...
    def start_chimes(
        self,
        layer: int,
        *,
        pace: float,
        size: float,
        scale: float,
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
            "key",
            "warmth",
            "movement",
            "pace",
            "scale",
            "pan",
            "echo",
        ],
        value: float,
        *,
        at: int = 0,
    ) -> None: ...
    def set_level(self, layer: int, level: float, *, at: int = 0) -> None: ...
    def set_volume(self, volume: float, *, at: int = 0) -> None: ...
    def set_space(self, space: float, *, at: int = 0) -> None: ...
    def stop(self, layer: int, *, at: int = 0) -> None: ...
    def render_blocks(self, blocks: int) -> bytes: ...
