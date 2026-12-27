//! Applies commands on time and mixes the layers.

use crate::command::{Command, CommandError};
use crate::echo::Echo;
use crate::glide::Glide;
use crate::harmony::Harmony;
use crate::layer::{LEVEL_FRAMES, Layer, add};
use crate::limiter::Limiter;
use crate::random::Random;
use crate::{BLOCK_FRAMES, MAX_LAYERS, MAX_PENDING_COMMANDS};

#[derive(Clone, Copy)]
struct Pending {
    at: u64,
    command: Command,
}

/// Turns commands into sound, one block at a time.
///
/// All of its memory is inside it from the start. It is about 280 kilobytes, so mind small stacks.
/// Making one takes about a megabyte of stack in a build that is not optimized, which is all that
/// a Windows program starts with, and a third of that in one that is.
pub struct Engine {
    seed: u64,
    position: u64,
    layers: [Option<Layer>; MAX_LAYERS],
    /// The first `pending_count` entries are filled, the next to apply last.
    pending: [Option<Pending>; MAX_PENDING_COMMANDS],
    pending_count: usize,
    refused: u32,
    broken: u32,

    harmony: Harmony,
    echo: Echo,
    volume: Glide,
    limiter: Limiter,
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
            broken: 0,
            harmony: Harmony { key: 0.0, scale: 0.0 },
            echo: Echo::new(0.5),
            volume: Glide::at(1.0),
            limiter: Limiter::new(),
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

    /// How many layers were silenced because they made something that is not a number.
    /// Anything but 0 is a bug in Timbrel.
    pub fn broken_layers(&self) -> u32 {
        self.broken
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
    ///
    /// No sample goes past 0.891, where 1 is full level. A mix that would is turned down
    /// at once, and comes back up by about 3 dB a second.
    pub fn render(&mut self, left: &mut [f32; BLOCK_FRAMES], right: &mut [f32; BLOCK_FRAMES]) {
        let [mut mix, mut sent] = [[[0.0; 2]; BLOCK_FRAMES]; 2];
        // Split the block wherever a command falls, so each lands on its exact frame.
        let mut start = 0;
        while start < BLOCK_FRAMES {
            self.apply_due_commands(self.position + start as u64);
            let end = self.next_split();
            self.mix_layers(&mut mix[start..end], &mut sent[start..end]);
            start = end;
        }
        for ((left, right), frame) in left.iter_mut().zip(right).zip(mix) {
            [*left, *right] = self.limiter.next(frame).map(keep_safe);
        }
        self.position += BLOCK_FRAMES as u64;
    }

    /// Adds up the layers, their echo and the volume. `mix`, and what is `sent` to the
    /// echo, both start silent.
    fn mix_layers(&mut self, mix: &mut [[f32; 2]], sent: &mut [[f32; 2]]) {
        // Made once for all the layers, because clearing it takes longer than filling a
        // short stretch between two commands.
        let mut frames = [[0.0; 2]; BLOCK_FRAMES];
        let frames = &mut frames[..mix.len()];
        for slot in &mut self.layers {
            if let Some(layer) = slot {
                let is_sound = layer.mix_into(mix, sent, frames);
                self.broken = self.broken.saturating_add(u32::from(!is_sound));
                if !is_sound || layer.has_ended() {
                    *slot = None;
                }
            }
        }
        for (mix, sent) in mix.iter_mut().zip(sent) {
            if !self.echo.is_over() || *sent != [0.0; 2] {
                add(mix, self.echo.next(*sent));
            }
            let volume = self.volume.next();
            *mix = mix.map(|sample| sample * volume);
        }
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
                    *empty = Some(Layer::start(sound, level, self.harmony, random));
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
            Command::SetVolume { volume } => self.volume.go_to(volume, LEVEL_FRAMES),
            Command::SetSpace { space } => self.echo.set_space(space),
            Command::SetKey { key } => self.set_harmony(Harmony { key, ..self.harmony }),
            Command::SetScale { scale } => self.set_harmony(Harmony { scale, ..self.harmony }),
        }
    }

    fn set_harmony(&mut self, harmony: Harmony) {
        self.harmony = harmony;
        for layer in self.layers.iter_mut().flatten() {
            layer.set_harmony(harmony);
        }
    }
}

/// Keeps a sample between -1 and 1, and turns NaN into silence.
///
/// The layers and the limiter already see to both. This is here in case they are ever wrong.
fn keep_safe(sample: f32) -> f32 {
    if sample.is_nan() { 0.0 } else { sample.clamp(-1.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::{Engine, keep_safe};
    use crate::{BLOCK_FRAMES, Command, Setting, Sound};

    #[test]
    fn nothing_dangerous_gets_out() {
        let unsafe_samples = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 8.0, -8.0, 0.5];
        assert_eq!(unsafe_samples.map(keep_safe), [0.0, 1.0, -1.0, 1.0, -1.0, 0.5]);
    }

    #[test]
    fn a_broken_layer_is_silenced_and_counted_and_the_others_play_on() {
        let [mut broken, mut alone] = [Engine::new(7), Engine::new(7)];
        let [mut heard, mut expected] = [[[0.0; BLOCK_FRAMES]; 2]; 2];
        for engine in [&mut broken, &mut alone] {
            let sound = Sound::Noise;
            engine.schedule(0, Command::Start { layer: 0, sound, level: 0.5 }).unwrap();
        }
        let sound = Sound::Tone { hertz: 440.0 };
        broken.schedule(0, Command::Start { layer: 1, sound, level: 0.5 }).unwrap();
        // The echo would remember a bad sample forever.
        broken.schedule(0, Command::Set { layer: 1, setting: Setting::Echo, value: 1.0 }).unwrap();
        broken.layers[1].as_mut().unwrap().break_it();
        for _ in 0..1_000 {
            let [left, right] = &mut heard;
            broken.render(left, right);
            let [left, right] = &mut expected;
            alone.render(left, right);
            assert_eq!(heard, expected);
        }
        assert_eq!((broken.broken_layers(), alone.broken_layers()), (1, 0));
    }
}
