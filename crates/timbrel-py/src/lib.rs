//! The Python side of Timbrel. It passes commands in and samples out.

use pyo3::exceptions::{PyMemoryError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use timbrel::{BLOCK_FRAMES, Command, SAMPLE_RATE, Sound};

/// Left and right, four bytes each.
const BYTES_PER_FRAME: usize = 8;

#[pyclass(subclass, module = "timbrel._engine")]
struct Engine(timbrel::Engine);

impl Engine {
    fn schedule(&mut self, at: u64, command: Command) -> PyResult<()> {
        self.0.schedule(at, command).map_err(|error| PyValueError::new_err(error.to_string()))
    }
}

#[pymethods]
impl Engine {
    #[new]
    fn new(seed: u64) -> Self {
        Self(timbrel::Engine::new(seed))
    }

    #[getter]
    fn position(&self) -> u64 {
        self.0.position()
    }

    #[getter]
    fn refused_starts(&self) -> u32 {
        self.0.refused_starts()
    }

    #[pyo3(signature = (layer, *, hertz, level, at = 0))]
    fn start_tone(&mut self, layer: usize, hertz: f32, level: f32, at: u64) -> PyResult<()> {
        self.schedule(at, Command::Start { layer, sound: Sound::Tone { hertz }, level })
    }

    #[pyo3(signature = (layer, *, level, at = 0))]
    fn start_noise(&mut self, layer: usize, level: f32, at: u64) -> PyResult<()> {
        self.schedule(at, Command::Start { layer, sound: Sound::Noise, level })
    }

    #[pyo3(signature = (layer, level, *, at = 0))]
    fn set_level(&mut self, layer: usize, level: f32, at: u64) -> PyResult<()> {
        self.schedule(at, Command::SetLevel { layer, level })
    }

    #[pyo3(signature = (layer, *, at = 0))]
    fn stop(&mut self, layer: usize, at: u64) -> PyResult<()> {
        self.schedule(at, Command::Stop { layer })
    }

    /// Renders whole blocks as little-endian 32-bit floats, left then right.
    fn render_blocks<'py>(
        &mut self,
        py: Python<'py>,
        blocks: usize,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let size = blocks
            .checked_mul(BLOCK_FRAMES * BYTES_PER_FRAME)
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
    module.add_class::<Engine>()
}
