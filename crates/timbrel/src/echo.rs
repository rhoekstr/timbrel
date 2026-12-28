//! One echo that every layer shares, so they all seem to be in the same place.
//!
//! A delay line gives back what it was given a moment ago. Sixteen of them feed one
//! another. Each pass mixes them all, so a single clap grows
//! into thousands of echoes too close together to tell apart. The mix neither adds nor
//! loses loudness, and every line gives back a little less than it got, so it always dies
//! away.

use crate::SAMPLE_RATE;
use crate::glide::Glide;
use crate::layer::{SETTING_UPDATES, UPDATE_FRAMES, is_update_due};
use crate::math::exp2;

const LINES: usize = 16;

/// How long each line is, in frames: 21 to 73 ms. They are primes, evenly spread by ratio,
/// so their echoes rarely line up.
const LENGTHS: [usize; LINES] = [
    1_009, 1_097, 1_193, 1_297, 1_409, 1_531, 1_663, 1_811, 1_973, 2_129, 2_333, 2_521, 2_729,
    2_969, 3_221, 3_499,
];

const MEMORY: usize = {
    let (mut sum, mut line) = (0, 0);
    while line < LINES {
        sum += LENGTHS[line];
        line += 1;
    }
    sum
};

/// Below this an echo is over. It is 140 dB under full level.
const SILENCE: f32 = 1e-7;

pub(crate) struct Echo {
    /// All the lines, one after another.
    memory: [f32; MEMORY],
    /// Where each line reads next and then writes, from its own start.
    positions: [usize; LINES],
    /// How much each line gives back.
    returns: [f32; LINES],
    /// What each line gave back last, less its highs. Air and leaves soak those up first.
    softened: [f32; LINES],
    /// The lowest part of the sound in each ear. It is taken out of what the echo gets,
    /// because it would boom.
    lows: [f32; 2],
    /// From 0, a room, to 1, a valley.
    space: Glide,
    input_gain: Glide,
    frames_to_update: u32,
    /// How many frames have passed since anything could be heard in it.
    quiet_frames: usize,
}

impl Echo {
    pub(crate) const fn new(space: f32) -> Self {
        Self {
            memory: [0.0; MEMORY],
            positions: [0; LINES],
            returns: [0.0; LINES],
            softened: [0.0; LINES],
            lows: [0.0; 2],
            space: Glide::at(space),
            input_gain: Glide::at(0.0),
            frames_to_update: 0,
            quiet_frames: LENGTHS[LINES - 1],
        }
    }

    /// Becomes a new one, in place. Another beside it may not fit on the stack.
    pub(crate) fn start_over(&mut self, space: f32) {
        self.memory.fill(0.0);
        (self.positions, self.lows) = ([0; LINES], [0.0; 2]);
        (self.returns, self.softened) = ([0.0; LINES], [0.0; LINES]);
        (self.space, self.input_gain) = (Glide::at(space), Glide::at(0.0));
        (self.frames_to_update, self.quiet_frames) = (0, LENGTHS[LINES - 1]);
    }

    pub(crate) fn set_space(&mut self, space: f32) {
        self.space.go_to(space, SETTING_UPDATES);
    }

    /// Whether all the lines are empty, so that silence in means silence out.
    pub(crate) fn is_over(&self) -> bool {
        self.quiet_frames >= LENGTHS[LINES - 1]
    }

    /// Takes one frame in, and returns the echo of those before it.
    pub(crate) fn next(&mut self, frame: [f32; 2]) -> [f32; 2] {
        if is_update_due(&mut self.frames_to_update) {
            self.update();
        }

        let gain = self.input_gain.next();
        let input = [0, 1].map(|ear| {
            // Follows what is below about 120 Hz.
            self.lows[ear] += 0.0156 * (frame[ear] - self.lows[ear]);
            (frame[ear] - self.lows[ear]) * gain
        });

        let mut lines = [0.0; LINES];
        let mut start = 0;
        for line in 0..LINES {
            let heard = self.memory[start + self.positions[line]] * self.returns[line];
            // Softens what is above about 9,000 Hz, on every pass.
            self.softened[line] += 0.7 * (heard - self.softened[line]);
            lines[line] = self.softened[line];
            start += LENGTHS[line];
        }
        // Each ear hears its own half of the lines, so the echo is wide.
        let output = [0, 1].map(|ear| lines.iter().skip(ear).step_by(2).sum::<f32>());

        let loudest = lines.iter().chain(&input).fold(0.0_f32, |most, part| most.max(part.abs()));
        if loudest > SILENCE {
            self.quiet_frames = 0;
        } else if self.is_over() {
            // Too quiet to wake it.
            return [0.0; 2];
        } else {
            self.quiet_frames += 1;
            if self.is_over() {
                self.memory.fill(0.0);
                self.softened.fill(0.0);
            }
        }

        mix(&mut lines);
        let mut start = 0;
        for line in 0..LINES {
            let position = &mut self.positions[line];
            // The signs alternate, so the first echoes do not all push the same way.
            let sign = if line % 4 < 2 { 1.0 } else { -1.0 };
            self.memory[start + *position] = lines[line] + input[line % 2] * sign;
            *position = if *position + 1 == LENGTHS[line] { 0 } else { *position + 1 };
            start += LENGTHS[line];
        }
        output
    }

    fn update(&mut self) {
        let space = self.space.next();
        // How long the echo takes to fall by 60 dB: from 0.4 seconds to 6.
        let doublings = 3.9 * space;
        let seconds = 0.4 * exp2(doublings);
        for (returns, length) in self.returns.iter_mut().zip(LENGTHS) {
            // 60 dB is a factor of 1,000, or 2 to the power of 9.966.
            *returns = exp2(-9.966 * length as f32 / (seconds * SAMPLE_RATE as f32));
        }
        // A long echo piles up on itself. With these two numbers, the
        // echo of steady noise measures 4.5 to 6 dB under the noise in every space.
        self.input_gain.go_to(0.44 * exp2(-0.42 * doublings), UPDATE_FRAMES);
    }
}

/// Mixes every line into every other, keeping the loudness of them all together the same.
/// This is a Hadamard matrix, worked out in four rounds of sums and differences.
fn mix(lines: &mut [f32; LINES]) {
    let mut apart = 1;
    while apart < LINES {
        for pair in lines.chunks_exact_mut(2 * apart) {
            let (first, second) = pair.split_at_mut(apart);
            for (a, b) in first.iter_mut().zip(second) {
                (*a, *b) = (*a + *b, *a - *b);
            }
        }
        apart *= 2;
    }
    for line in lines {
        *line *= 0.25;
    }
}
