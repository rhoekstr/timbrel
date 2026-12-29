//! The Python side of Timbrel. It passes commands in and samples out.

use pyo3::exceptions::{PyMemoryError, PyValueError};
use pyo3::prelude::*;
use pyo3::pybacked::{PyBackedBytes, PyBackedStr};
use pyo3::types::{PyBytes, PyDict, PyType};
use timbrel::{BLOCK_FRAMES, BUILT_IN_SOUNDS, Command, MAX_FILE_BYTES, SAMPLE_RATE};
use timbrel_musicxml::{ReadScore, WrittenScore};
use timbrel_notes::{Player, Song, SongError};

/// Left and right, four bytes each.
const BYTES_PER_FRAME: usize = 8;

#[pyclass(subclass, module = "timbrel._engine")]
struct Engine {
    engine: Box<timbrel::Engine>,
    /// The songs that it is playing.
    songs: Vec<Player>,
}

/// Every one of these is about what the caller gave.
fn value_error(error: impl std::error::Error) -> PyErr {
    PyValueError::new_err(error.to_string())
}

impl Engine {
    fn schedule(&mut self, at: i64, command: Command<'_>) -> PyResult<()> {
        let at = u64::try_from(at).map_err(|_| PyValueError::new_err("at must be zero or more"))?;
        self.engine.schedule(at, command).map_err(value_error)
    }
}

/// What a file holds.
#[derive(FromPyObject)]
enum Contents {
    Text(PyBackedStr),
    Bytes(PyBackedBytes),
}

impl Contents {
    fn bytes(&self) -> &[u8] {
        match self {
            Self::Text(text) => text.as_bytes(),
            Self::Bytes(bytes) => bytes,
        }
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
        // Made by the compiler, because the stack may be too small for it.
        let mut engine = Box::new(const { timbrel::Engine::new(0) });
        engine.start_over(seed);
        Self { engine, songs: Vec::new() }
    }

    /// An engine that plays a scene from the start. `contents` is what a scene file holds, as
    /// bytes or as text, and `sounds` what is in the sound files that it needs, if any. Raises
    /// `ValueError`, naming the line, if anything in them is wrong.
    #[classmethod]
    #[pyo3(signature = (contents, *, sounds = Vec::new()))]
    fn from_scene<'py>(
        cls: &Bound<'py, PyType>,
        contents: Contents,
        sounds: Vec<Contents>,
    ) -> PyResult<Bound<'py, PyAny>> {
        // Any seed will do, because the scene has its own.
        let engine = cls.call1((0,))?;
        for sound in sounds {
            engine.cast::<Self>()?.borrow_mut().add_sound(sound)?;
        }
        let opened = engine.cast::<Self>()?.borrow_mut().engine.open_scene(contents.bytes());
        opened.map_err(value_error)?;
        Ok(engine)
    }

    /// How many frames have been rendered.
    #[getter]
    fn position(&self) -> u64 {
        self.engine.position()
    }

    /// How many starts were ignored because their layer was busy with another sound, or there was
    /// no room.
    #[getter]
    fn refused_starts(&self) -> u32 {
        self.engine.refused_starts()
    }

    /// How many layers were silenced because they made something that is not a number. Only a
    /// sound file that is written badly can cause that. If all of them came with Timbrel, anything
    /// but 0 is a bug.
    #[getter]
    fn broken_layers(&self) -> u32 {
        self.engine.broken_layers()
    }

    /// Fade in a sound over 1.5 seconds, or what ``set_fade`` says, or 5 milliseconds if it takes
    /// notes. `sound` is the name
    /// of one that comes with Timbrel, or of one that was added with `add_sound`.
    ///
    /// >>> engine.start(0, "rain", intensity=0.45, level=0.8)
    ///
    /// `layer` goes from 0 to 63, and each plays one sound. `level` goes from 0 to 1. `at` is the
    /// frame on which it happens, 48,000 to a second from the first one rendered, and now if you
    /// leave it out. All commands take it.
    ///
    /// Its file says which settings it has: `timbrel.BUILT_IN_SOUNDS["rain"]` is the one for
    /// rain. Give those that you want by name, as in `intensity=0.4`. The others start at their
    /// usual value.
    ///
    /// If the layer is already playing this sound, it carries on and only the settings that are
    /// given move, over a quarter of a second.
    #[pyo3(signature = (layer, sound, *, level, at = 0, **settings))]
    fn start(
        &mut self,
        layer: i64,
        sound: &str,
        level: f32,
        at: i64,
        settings: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<()> {
        let settings: Vec<(String, f32)> =
            settings.map(PyDictMethods::items).map_or(Ok(Vec::new()), |items| items.extract())?;
        let settings: Vec<_> = settings.iter().map(|(name, value)| (&**name, *value)).collect();
        let layer = layer_index(layer);
        self.schedule(at, Command::Start { layer, sound, settings: &settings, level })
    }

    /// Read a sound file, so that `start` can play the sound by its name. `contents` is what the
    /// file holds, as bytes or as text. Raises `ValueError`, naming the line, if anything in it
    /// is wrong.
    ///
    /// It takes the place of any sound with the same name, though a layer that is playing that
    /// one carries on with it. docs/SOUNDS.md in the repository describes these files.
    fn add_sound(&mut self, contents: Contents) -> PyResult<()> {
        self.engine.add_sound(contents.bytes()).map_err(value_error)
    }

    /// Move one setting of the sound that a layer plays to a new value, over a quarter of a
    /// second.
    ///
    /// >>> engine.set(0, "pan", -0.5)
    ///
    /// Its file says which settings it has, and which of them wait for something: strings,
    /// for example, take up a change with their next note. For loudness, use `set_level`.
    ///
    /// Every sound also has a "pan", from -1 on the left to 1 on the right, an "echo" from
    /// 0 to 1, and a "distance" from 0 to 1. Far sounds are softer, duller and echo more. Rain has
    /// a distance of its own, which adds no echo. All three are 0 when a sound starts on a silent
    /// layer, except the distance of rain.
    ///
    /// And every sound but a tone, or one that takes notes, has a "loop": how many seconds pass before it starts over,
    /// from 1 to 600. It goes back to how it began, not to what you hear when you set it, and
    /// at once if it has already played for longer. The end of each round blends into the
    /// next over 2 seconds, or half the loop if that is shorter. Every round after the first
    /// has the very same samples, until you change a setting, and before any echo. So to save
    /// a file that loops, leave out the first round, which fades in. It is 0 when a sound
    /// starts, and 0 ends the looping. A drone can swell a little at each join.
    ///
    /// Start the sound first. This does nothing to a silent layer. It raises `ValueError` if the
    /// sound has no such setting.
    #[pyo3(signature = (layer, setting, value, *, at = 0))]
    fn set(&mut self, layer: i64, setting: &str, value: f32, at: i64) -> PyResult<()> {
        self.schedule(at, Command::Set { layer: layer_index(layer), setting, value })
    }

    /// Glide a playing layer to a new level, from 0 to 1, over 50 ms or over what is left of
    /// its fade-in.
    #[pyo3(signature = (layer, level, *, at = 0))]
    fn set_level(&mut self, layer: i64, level: f32, at: i64) -> PyResult<()> {
        self.schedule(at, Command::SetLevel { layer: layer_index(layer), level })
    }

    /// Play one note on a sound that takes them, which its file says with a list called "note".
    ///
    /// >>> engine.start(1, "piano", level=0.7)
    /// >>> engine.play_note(1, 261.63, seconds=1.5, at=2 * SAMPLE_RATE)
    ///
    /// `hertz` is its pitch, from 8 to 20,000, where the A that orchestras tune to is 440.
    /// `force` is how hard it is played, from 0 to 1, and `seconds` how long it is held, up to
    /// 600. What is struck may ring on, or be over sooner. The key and the scale do not
    /// move this pitch, though the formulas of the sound may use them.
    ///
    /// Start the sound first, at the same `at` or before. This does nothing to a silent layer,
    /// and raises `ValueError` if the sound takes no notes. Up to 64 commands can wait for a later
    /// `at`, so send a long tune in parts, and render in between.
    #[pyo3(signature = (layer, hertz, *, force = 0.7, seconds = 0.5, at = 0))]
    fn play_note(
        &mut self,
        layer: i64,
        hertz: f32,
        force: f32,
        seconds: f32,
        at: i64,
    ) -> PyResult<()> {
        self.schedule(at, Command::PlayNote { layer: layer_index(layer), hertz, force, seconds })
    }

    /// Change how long sounds take to fade in and out, from 0 seconds to 60. It starts at 1.5.
    /// The next ``start`` or ``stop`` is the first to use it. A sound that takes notes always
    /// starts at once.
    #[pyo3(signature = (seconds, *, at = 0))]
    fn set_fade(&mut self, seconds: f32, at: i64) -> PyResult<()> {
        self.schedule(at, Command::SetFade { seconds })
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

    /// Fade a layer out over 1.5 seconds, or what ``set_fade`` says, as in
    /// `engine.stop(0, at=30 * SAMPLE_RATE)`. Its echo dies away by itself.
    #[pyo3(signature = (layer, *, at = 0))]
    fn stop(&mut self, layer: i64, at: i64) -> PyResult<()> {
        self.schedule(at, Command::Stop { layer: layer_index(layer) })
    }

    /// Play a song file from now on, and return how many seconds it lasts, with a few for the last
    /// notes to ring out. `contents` is what the file holds, as text. docs/SONGS.md in the
    /// repository describes these files.
    ///
    /// >>> engine.render(engine.play_song(Path("song.json").read_text())).save("song.wav")
    ///
    /// `expression` is how much the player adds that is not written, from 0 to 2. With 1, it leans
    /// into each phrase, slows down at the end, and strays a little in time and loudness, as
    /// people do. With 0, every note comes exactly as it is written.
    ///
    /// Each part plays on a layer of its own, from `layer` on. They are the song's until it ends,
    /// and then it stops them. Raises `ValueError`, and plays nothing, if anything in the file is
    /// wrong, if one of those layers is busy, or if a sound is not there or takes no notes.
    #[pyo3(signature = (contents, *, layer = 0, expression = 1.0))]
    fn play_song(&mut self, contents: &str, layer: i64, expression: f64) -> PyResult<f64> {
        let song: Song = contents.parse().map_err(|error: SongError| value_error(error))?;
        let player = Player::start(&song, layer_index(layer), expression, &mut self.engine)
            .map_err(value_error)?;
        let frames = player.end() - self.engine.position();
        self.songs.push(player);
        Ok(frames as f64 / f64::from(SAMPLE_RATE))
    }

    /// End every song that is playing. Their layers fade out as after ``stop``.
    fn stop_songs(&mut self) {
        for mut player in self.songs.drain(..) {
            player.stop(&mut self.engine);
        }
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
            py.detach(|| self.render_into(bytes));
            Ok(())
        })
    }
}

impl Engine {
    fn render_into(&mut self, bytes: &mut [u8]) {
        let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
        let (frames, _) = bytes.as_chunks_mut::<BYTES_PER_FRAME>();
        let (blocks, _) = frames.as_chunks_mut::<BLOCK_FRAMES>();
        for block in blocks {
            for song in &mut self.songs {
                song.send(&mut self.engine);
            }
            self.songs.retain(|song| !song.is_done());
            self.engine.render(&mut left, &mut right);
            for ((frame, left), right) in block.iter_mut().zip(left).zip(right) {
                frame[..4].copy_from_slice(&left.to_le_bytes());
                frame[4..].copy_from_slice(&right.to_le_bytes());
            }
        }
    }
}

/// Turn sheet music in MusicXML into a song. `contents` is what the file holds, as text.
///
/// Returns the song file, for `play_song`, and a list of what the sheet says that a song cannot.
/// docs/SONGS.md in the source describes both. Raises `ValueError` if it cannot be read.
#[pyfunction]
fn read_score(contents: &str) -> PyResult<(String, Vec<String>)> {
    let ReadScore { song, left_out } = timbrel_musicxml::read(contents).map_err(value_error)?;
    Ok((song.to_string(), left_out))
}

/// Turn a song into sheet music. `song` is what a song file holds, as text.
///
/// Returns the sheet as MusicXML, and a list of what the song says that the sheet does not.
/// Raises `ValueError` if something in the song is wrong.
#[pyfunction]
fn write_score(song: &str) -> PyResult<(String, Vec<String>)> {
    let song: Song = song.parse().map_err(|error: SongError| value_error(error))?;
    let WrittenScore { xml, left_out } = timbrel_musicxml::write(&song).map_err(value_error)?;
    Ok((xml, left_out))
}

#[pymodule]
fn _engine(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("SAMPLE_RATE", SAMPLE_RATE)?;
    module.add("BLOCK_FRAMES", BLOCK_FRAMES)?;
    module.add("MAX_FILE_BYTES", MAX_FILE_BYTES)?;
    let sounds = PyDict::new(module.py());
    for (name, file) in BUILT_IN_SOUNDS {
        sounds.set_item(name, file)?;
    }
    module.add("BUILT_IN_SOUNDS", sounds)?;
    module.add_function(wrap_pyfunction!(read_score, module)?)?;
    module.add_function(wrap_pyfunction!(write_score, module)?)?;
    module.add_class::<Engine>()
}
