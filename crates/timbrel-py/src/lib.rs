//! The Python side of Timbrel. It passes commands in and samples out.

use pyo3::exceptions::{PyMemoryError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyType};
use timbrel::{BLOCK_FRAMES, Command, MAX_SCENE_BYTES, SAMPLE_RATE, Setting, Sound};

/// Left and right, four bytes each.
const BYTES_PER_FRAME: usize = 8;

#[pyclass(subclass, module = "timbrel._engine")]
struct Engine(timbrel::Engine);

impl Engine {
    fn schedule(&mut self, at: i64, command: Command) -> PyResult<()> {
        let at = u64::try_from(at).map_err(|_| PyValueError::new_err("at must be zero or more"))?;
        self.0.schedule(at, command).map_err(|error| PyValueError::new_err(error.to_string()))
    }

    fn start(&mut self, at: i64, layer: i64, sound: Sound, level: f32) -> PyResult<()> {
        self.schedule(at, Command::Start { layer: layer_index(layer), sound, level })
    }
}

/// Lets the engine explain a negative layer, as it does any other wrong one.
fn layer_index(layer: i64) -> usize {
    usize::try_from(layer).unwrap_or(usize::MAX)
}

#[pymethods]
impl Engine {
    #[new]
    fn new(seed: u64) -> Self {
        Self(timbrel::Engine::new(seed))
    }

    /// An engine that plays a scene from the start. `contents` is what a scene file holds, as
    /// bytes and not text. Raises `ValueError`, naming the line, if anything in it is wrong.
    #[classmethod]
    fn from_scene<'py>(cls: &Bound<'py, PyType>, contents: &[u8]) -> PyResult<Bound<'py, PyAny>> {
        let opened = timbrel::Engine::from_scene(contents)
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        // Any seed will do, because the engine that has it is replaced.
        let engine = cls.call1((0,))?;
        engine.cast::<Self>()?.borrow_mut().0 = opened;
        Ok(engine)
    }

    /// How many frames have been rendered.
    #[getter]
    fn position(&self) -> u64 {
        self.0.position()
    }

    /// How many starts were ignored because their layer was busy with another sound.
    #[getter]
    fn refused_starts(&self) -> u32 {
        self.0.refused_starts()
    }

    /// How many layers were silenced because they made something that is not a number.
    /// Anything but 0 is a bug in Timbrel.
    #[getter]
    fn broken_layers(&self) -> u32 {
        self.0.broken_layers()
    }

    /// Fade in a steady tone over 1.5 seconds. The pitch runs from 20 to 20,000 Hz.
    #[pyo3(signature = (layer, *, hertz, level, at = 0))]
    fn start_tone(&mut self, layer: i64, hertz: f32, level: f32, at: i64) -> PyResult<()> {
        self.start(at, layer, Sound::Tone { hertz }, level)
    }

    /// Fade in white noise over 1.5 seconds.
    #[pyo3(signature = (layer, *, level, at = 0))]
    fn start_noise(&mut self, layer: i64, level: f32, at: i64) -> PyResult<()> {
        self.start(at, layer, Sound::Noise, level)
    }

    /// Fade in rain over 1.5 seconds. Intensity runs from a drizzle at 0 to a
    /// downpour at 1, and distance from all around you at 0 to far away at 1.
    /// The rain grows and eases a little by itself.
    #[pyo3(signature = (layer, *, intensity, distance, level, at = 0))]
    fn start_rain(
        &mut self,
        layer: i64,
        intensity: f32,
        distance: f32,
        level: f32,
        at: i64,
    ) -> PyResult<()> {
        self.start(at, layer, Sound::Rain { intensity, distance }, level)
    }

    /// Fade in crickets over 1.5 seconds, from 1 to 24 of them. The temperature is in
    /// degrees Celsius, from 10 to 35, and warm crickets chirp faster.
    #[pyo3(signature = (layer, *, count, temperature, level, at = 0))]
    fn start_crickets(
        &mut self,
        layer: i64,
        count: f32,
        temperature: f32,
        level: f32,
        at: i64,
    ) -> PyResult<()> {
        self.start(at, layer, Sound::Crickets { count, temperature }, level)
    }

    /// Fade in brown noise over 1.5 seconds. Brightness runs from a deep roar at 0
    /// to one with more hiss at 1, and swell from steady at 0 to waves every 7 to 13
    /// seconds at 1.
    #[pyo3(signature = (layer, *, brightness, swell, level, at = 0))]
    fn start_brown_noise(
        &mut self,
        layer: i64,
        brightness: f32,
        swell: f32,
        level: f32,
        at: i64,
    ) -> PyResult<()> {
        self.start(at, layer, Sound::BrownNoise { brightness, swell }, level)
    }

    /// Fade in wind over 1.5 seconds. Strength runs from a breeze at 0 to a gale at 1,
    /// and gustiness from a steady flow at 0 to gusts with lulls between them at 1.
    #[pyo3(signature = (layer, *, strength, gustiness, level, at = 0))]
    fn start_wind(
        &mut self,
        layer: i64,
        strength: f32,
        gustiness: f32,
        level: f32,
        at: i64,
    ) -> PyResult<()> {
        self.start(at, layer, Sound::Wind { strength, gustiness }, level)
    }

    /// Fade in surf over 1.5 seconds. Size runs from small waves that break every 4 to 8
    /// seconds at 0 to big ones every 7 to 15 at 1.
    #[pyo3(signature = (layer, *, size, level, at = 0))]
    fn start_surf(&mut self, layer: i64, size: f32, level: f32, at: i64) -> PyResult<()> {
        self.start(at, layer, Sound::Surf { size }, level)
    }

    /// Fade in a stream over 1.5 seconds. Flow runs from a trickle at 0 to a rush at 1,
    /// which is louder and has more and deeper bubbles.
    #[pyo3(signature = (layer, *, flow, level, at = 0))]
    fn start_stream(&mut self, layer: i64, flow: f32, level: f32, at: i64) -> PyResult<()> {
        self.start(at, layer, Sound::Stream { flow }, level)
    }

    /// Fade in a wood fire over 1.5 seconds. Size runs from embers at 0 to a bonfire at 1,
    /// and crackle from flames alone at 0 to wood that never stops snapping at 1.
    #[pyo3(signature = (layer, *, size, crackle, level, at = 0))]
    fn start_fire(
        &mut self,
        layer: i64,
        size: f32,
        crackle: f32,
        level: f32,
        at: i64,
    ) -> PyResult<()> {
        self.start(at, layer, Sound::Fire { size, crackle }, level)
    }

    /// Fade in a fan over 1.5 seconds. Speed runs from low at 0 to high at 1. The blades
    /// take a few seconds to follow a change.
    #[pyo3(signature = (layer, *, speed, level, at = 0))]
    fn start_fan(&mut self, layer: i64, speed: f32, level: f32, at: i64) -> PyResult<()> {
        self.start(at, layer, Sound::Fan { speed }, level)
    }

    /// Fade in a drone over 1.5 seconds. Its root is the key of the whole mix, set with
    /// `set_key`. Warmth runs from bright at 0 to mellow at 1, and movement from nearly still
    /// at 0 to notes that swell, fade and beat faster against each other at 1.
    #[pyo3(signature = (layer, *, warmth, movement, level, at = 0))]
    fn start_drone(
        &mut self,
        layer: i64,
        warmth: f32,
        movement: f32,
        level: f32,
        at: i64,
    ) -> PyResult<()> {
        self.start(at, layer, Sound::Drone { warmth, movement }, level)
    }

    /// Fade in chimes over 1.5 seconds. Pace runs from a gust about every 14 seconds at 0 to
    /// more than one a second at 1, and size from small chimes at 0 to big, deep bowls at 1.
    /// Their notes come from `set_key` and `set_scale`.
    #[pyo3(signature = (layer, *, pace, size, level, at = 0))]
    fn start_chimes(
        &mut self,
        layer: i64,
        pace: f32,
        size: f32,
        level: f32,
        at: i64,
    ) -> PyResult<()> {
        self.start(at, layer, Sound::Chimes { pace, size }, level)
    }

    /// Fade in plucked strings that play a short tune over and over. The tune is 0, 1, 2 or 3,
    /// eight beats long, and the tempo runs from 40 to 200 beats a minute. Its notes come from
    /// `set_key` and `set_scale`.
    ///
    /// The first note comes after about a second. With melody, touch and timing at 0, each time
    /// round is exactly the same. Melody swaps more and more notes for others from the same
    /// chord, though every fourth time round, starting with the first, is as written. Touch
    /// makes them differ in loudness and brightness. Timing lets them stray from the beat by up
    /// to 30 milliseconds, the way a person's do: a late note is mostly followed by late ones.
    ///
    /// Strings need no "loop" when those three are at 0. Otherwise loop a whole number of
    /// rounds, or the beat will jump. A round lasts 480 / tempo seconds, so 4 at 120 beats a
    /// minute.
    #[pyo3(signature = (layer, *, tune, tempo, melody, touch, timing, level, at = 0))]
    #[expect(clippy::too_many_arguments, reason = "Python names each one")]
    fn start_strings(
        &mut self,
        layer: i64,
        tune: f32,
        tempo: f32,
        melody: f32,
        touch: f32,
        timing: f32,
        level: f32,
        at: i64,
    ) -> PyResult<()> {
        self.start(at, layer, Sound::Strings { tune, tempo, melody, touch, timing }, level)
    }

    /// Glide one setting of a playing sound to a new value: a tone's "hertz", rain's
    /// "intensity" or "distance", the "count" or "temperature" of crickets, the
    /// "brightness" or "swell" of brown noise, the "strength" or "gustiness" of wind, the
    /// "size" of surf, a fire or chimes, the "crackle" of a fire, the "flow" of a stream, the
    /// "speed" of a fan, the "warmth" or "movement" of a drone, the "pace" of chimes, or
    /// the "tune", "tempo", "melody", "touch" or "timing" of strings. For loudness, use
    /// `set_level`.
    ///
    /// It takes a quarter of a second, with a few exceptions. Each cricket takes up a new
    /// temperature at its next chirp, and each chime a new size when it is struck next. Strings
    /// take up a change with their next note. The blades of a fan take a few seconds. Waves
    /// already rolling in keep their size, so in big surf the next wave of a new size can take
    /// 14 seconds to start.
    ///
    /// Every sound also has a "pan", from -1 on the left to 1 on the right, an "echo" from
    /// 0 to 1, and a "distance" from 0 to 1. Far sounds are softer, duller and echo more,
    /// but far rain adds no echo. All three are 0 when a sound starts on a silent layer,
    /// except the distance that `start_rain` is given.
    ///
    /// And every sound but a tone has a "loop": how many seconds pass before it starts over,
    /// from 1 to 600. It goes back to how it began, not to what you hear when you set it, and
    /// at once if it has already played for longer. The end of each round blends into the
    /// next over 2 seconds, or half the loop if that is shorter. Every round after the first
    /// has the very same samples, until you change a setting, and before any echo. So to save
    /// a file that loops, leave out the first round, which fades in. It is 0 when a sound
    /// starts, and 0 ends the looping. A drone can swell a little at each join.
    ///
    /// Start the sound first. This does nothing to a silent layer, or if the layer's sound
    /// has no such setting.
    #[pyo3(signature = (layer, setting, value, *, at = 0))]
    fn set(&mut self, layer: i64, setting: &str, value: f32, at: i64) -> PyResult<()> {
        let setting =
            Setting::ALL.into_iter().find(|known| known.name() == setting).ok_or_else(|| {
                PyValueError::new_err(format!("there is no setting called {setting}"))
            })?;
        self.schedule(at, Command::Set { layer: layer_index(layer), setting, value })
    }

    /// Glide a playing layer to a new level, from 0 to 1, over 50 ms or over what is left of
    /// its fade-in.
    #[pyo3(signature = (layer, level, *, at = 0))]
    fn set_level(&mut self, layer: i64, level: f32, at: i64) -> PyResult<()> {
        self.schedule(at, Command::SetLevel { layer: layer_index(layer), level })
    }

    /// Glide the volume of the whole mix to a new value, from 0 to 1. It starts at 1.
    #[pyo3(signature = (volume, *, at = 0))]
    fn set_volume(&mut self, volume: f32, at: i64) -> PyResult<()> {
        self.schedule(at, Command::SetVolume { volume })
    }

    /// Glide the place that every echo comes from to a new size: from 0, a room whose echo
    /// lasts 0.4 seconds, to 1, a valley where it lasts 6. It starts at 0.5. Only sounds
    /// with some echo change.
    #[pyo3(signature = (space, *, at = 0))]
    fn set_space(&mut self, space: f32, at: i64) -> PyResult<()> {
        self.schedule(at, Command::SetSpace { space })
    }

    /// Move the drone, chimes and strings to a new key, in half steps from 0 for C to 11 for B.
    /// It starts at 0. The drone fades from one chord into the next, and chimes and strings
    /// change with their next note. For those two, G to B are the ones below C.
    #[pyo3(signature = (key, *, at = 0))]
    fn set_key(&mut self, key: f32, at: i64) -> PyResult<()> {
        self.schedule(at, Command::SetKey { key })
    }

    /// Give chimes and strings another set of five notes: 0 for major, 1 for minor, 2 for
    /// hirajoshi, from Japan, or 3 for slendro, from Java. Anything between is rounded. It starts
    /// at 0.
    #[pyo3(signature = (scale, *, at = 0))]
    fn set_scale(&mut self, scale: f32, at: i64) -> PyResult<()> {
        self.schedule(at, Command::SetScale { scale })
    }

    /// Fade a layer out over 1.5 seconds. Its echo dies away by itself.
    #[pyo3(signature = (layer, *, at = 0))]
    fn stop(&mut self, layer: i64, at: i64) -> PyResult<()> {
        self.schedule(at, Command::Stop { layer: layer_index(layer) })
    }

    /// Render whole blocks as little-endian 32-bit floats, left then right.
    fn render_blocks<'py>(
        &mut self,
        py: Python<'py>,
        blocks: usize,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let size = blocks
            .checked_mul(BLOCK_FRAMES * BYTES_PER_FRAME)
            .filter(|&size| size <= isize::MAX as usize)
            .ok_or_else(|| PyMemoryError::new_err("that is too much sound to hold at once"))?;
        PyBytes::new_with(py, size, |bytes| {
            // Other Python threads can run while this one renders.
            py.detach(|| render_into(&mut self.0, bytes));
            Ok(())
        })
    }
}

fn render_into(engine: &mut timbrel::Engine, bytes: &mut [u8]) {
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    let (frames, _) = bytes.as_chunks_mut::<BYTES_PER_FRAME>();
    let (blocks, _) = frames.as_chunks_mut::<BLOCK_FRAMES>();
    for block in blocks {
        engine.render(&mut left, &mut right);
        for ((frame, left), right) in block.iter_mut().zip(left).zip(right) {
            frame[..4].copy_from_slice(&left.to_le_bytes());
            frame[4..].copy_from_slice(&right.to_le_bytes());
        }
    }
}

#[pymodule]
fn _engine(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("SAMPLE_RATE", SAMPLE_RATE)?;
    module.add("BLOCK_FRAMES", BLOCK_FRAMES)?;
    module.add("MAX_SCENE_BYTES", MAX_SCENE_BYTES)?;
    module.add_class::<Engine>()
}
