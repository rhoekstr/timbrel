//! Stands in for the echo in an engine that is built without one. Silence in, silence out.

pub(crate) struct Echo;

impl Echo {
    pub(crate) const fn new(_space: f32) -> Self {
        Self
    }

    pub(crate) fn start_over(&mut self, _space: f32) {}

    pub(crate) fn set_space(&mut self, _space: f32) {}

    pub(crate) fn is_over(&self) -> bool {
        true
    }

    pub(crate) fn next(&mut self, _frame: [f32; 2]) -> [f32; 2] {
        [0.0; 2]
    }
}
