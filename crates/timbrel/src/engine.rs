//! Applies commands on time and mixes the layers.

use crate::command::{Command, CommandError};
use crate::layer::Layer;
use crate::random::Random;
use crate::{BLOCK_FRAMES, MAX_LAYERS, MAX_PENDING_COMMANDS};

#[derive(Clone, Copy)]
struct Pending {
    at: u64,
    command: Command,
}

/// Turns commands into sound, one block at a time.
///
/// All of its memory is inside it from the start. It is about 50 kilobytes, so mind small stacks.
pub struct Engine {
    seed: u64,
    position: u64,
    layers: [Option<Layer>; MAX_LAYERS],
    /// The first `pending_count` entries are filled, the next to apply last.
    pending: [Option<Pending>; MAX_PENDING_COMMANDS],
    pending_count: usize,
    refused: u32,
}

impl Engine {
    /// A silent engine. The same seed always gives the same sound.
    pub const fn new(seed: u64) -> Self {
        Self {
            seed,
            position: 0,
            layers: [const { None }; MAX_LAYERS],
            pending: [None; MAX_PENDING_COMMANDS],
            pending_count: 0,
            refused: 0,
        }
    }

    /// How many frames have been rendered.
    pub fn position(&self) -> u64 {
        self.position
    }

    /// How many `Start` commands found their layer busy with a different sound
    /// and were ignored. Stop the layer and let it fade out first.
    pub fn refused_starts(&self) -> u32 {
        self.refused
    }

    /// Queues a command for the frame `at`, counted from the first one rendered.
    ///
    /// A frame that has already been rendered means "now", so 0 always does.
    /// Commands for the same frame apply in the order they were given.
    ///
    /// # Errors
    ///
    /// Refuses numbers out of range, and commands for later when too many are
    /// waiting. A command for now never waits, so a sound can always be stopped.
    pub fn schedule(&mut self, at: u64, command: Command) -> Result<(), CommandError> {
        command.check()?;
        if at <= self.position {
            self.apply_due_commands(self.position);
            self.apply(command, self.position);
            return Ok(());
        }
        if self.pending_count == MAX_PENDING_COMMANDS {
            return Err(CommandError::TooManyPending);
        }
        let waiting = &self.pending[..self.pending_count];
        let slot = waiting.partition_point(|other| other.is_some_and(|other| other.at > at));
        self.pending.copy_within(slot..self.pending_count, slot + 1);
        self.pending[slot] = Some(Pending { at, command });
        self.pending_count += 1;
        Ok(())
    }

    /// Renders the next block, replacing what is in `left` and `right`.
    pub fn render(&mut self, left: &mut [f32; BLOCK_FRAMES], right: &mut [f32; BLOCK_FRAMES]) {
        left.fill(0.0);
        right.fill(0.0);
        // Split the block wherever a command falls, so each lands on its exact frame.
        let mut start = 0;
        while start < BLOCK_FRAMES {
            self.apply_due_commands(self.position + start as u64);
            let end = self.next_split();
            for slot in &mut self.layers {
                if let Some(layer) = slot {
                    layer.mix_into(&mut left[start..end], &mut right[start..end]);
                    if layer.has_ended() {
                        *slot = None;
                    }
                }
            }
            start = end;
        }
        for sample in left.iter_mut().chain(right) {
            *sample = keep_safe(*sample);
        }
        self.position += BLOCK_FRAMES as u64;
    }

    fn next_pending(&self) -> Option<Pending> {
        self.pending[..self.pending_count].last().copied().flatten()
    }

    fn next_split(&self) -> usize {
        let frames_away = self.next_pending().map_or(u64::MAX, |next| next.at - self.position);
        frames_away.min(BLOCK_FRAMES as u64) as usize
    }

    fn apply_due_commands(&mut self, now: u64) {
        while let Some(next) = self.next_pending().filter(|next| next.at <= now) {
            self.pending_count -= 1;
            self.apply(next.command, now);
        }
    }

    fn apply(&mut self, command: Command, now: u64) {
        match command {
            Command::Start { layer: index, sound, level } => match &mut self.layers[index] {
                Some(layer) => {
                    if !layer.resume(sound, level) {
                        self.refused = self.refused.saturating_add(1);
                    }
                }
                empty => {
                    let random = Random::for_part(self.seed, [index as u64, now]);
                    *empty = Some(Layer::start(sound, level, random));
                }
            },
            Command::SetLevel { layer, level } => {
                if let Some(layer) = &mut self.layers[layer] {
                    layer.set_level(level);
                }
            }
            Command::Set { layer, setting, value } => {
                if let Some(layer) = &mut self.layers[layer] {
                    layer.set(setting, value);
                }
            }
            Command::Stop { layer } => {
                if let Some(layer) = &mut self.layers[layer] {
                    layer.stop();
                }
            }
        }
    }
}

/// Keeps a sample between -1 and 1, and turns NaN into silence.
///
/// This is a safety net until phase 1 adds a proper limiter.
fn keep_safe(sample: f32) -> f32 {
    if sample.is_nan() { 0.0 } else { sample.clamp(-1.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::keep_safe;

    #[test]
    fn nothing_dangerous_gets_out() {
        let unsafe_samples = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 8.0, -8.0, 0.5];
        assert_eq!(unsafe_samples.map(keep_safe), [0.0, 1.0, -1.0, 1.0, -1.0, 0.5]);
    }
}
