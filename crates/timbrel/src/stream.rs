//! A stream: bubbles that ring as the water tumbles, over the hush of everything too small
//! or too far to pick out.
//!
//! Nearly all the sound of running water is bubbles. A small one rings high and briefly, a
//! big one low and longer, and many rise in pitch as they near the surface. The numbers for
//! that come from Kees van den Doel's "Physically based models for liquid sounds" (2005).

use core::array::from_fn;
use core::f32::consts::LOG2_E;

use crate::SAMPLE_RATE;
use crate::drift::Drift;
use crate::filter::Band;
use crate::glide::Glide;
use crate::layer::{SETTING_UPDATES, UPDATE_FRAMES, UPDATES_PER_SECOND};
use crate::math::{QUARTER_TURN, TURN, cosine, exp2, sine};
use crate::pool::{Pool, ShortSound};
use crate::random::Random;

/// Bubbles that can sound at once.
const MAX_BUBBLES: usize = 64;

/// Places where the water falls over a stone.
const SPILLS: usize = 5;

pub(crate) struct Stream {
    flow: Glide,
    spills: [Spill; SPILLS],
    bubbles: Pool<Bubble, MAX_BUBBLES>,
    bubble_gain: f32,
    timing: Random,
    hush_noise: Random,
    /// The hush of the whole stream, one for each ear.
    hush: [Band; 2],
    hush_gain: [Glide; 2],
    /// The hush is never even either.
    swirl: [Drift; 2],
    frames_to_update: u32,
}

impl Stream {
    pub(crate) fn new(flow: f32, mut random: Random) -> Self {
        let mut drift = |seconds| Drift::new(random.split(), seconds * UPDATES_PER_SECOND as f32);
        let swirl = [drift(0.5), drift(0.5)];
        Self {
            flow: Glide::at(flow),
            spills: from_fn(|index| Spill::new(index, &mut random)),
            bubbles: Pool::new(),
            bubble_gain: 0.0,
            timing: random.split(),
            hush_noise: random.split(),
            hush: [const { Band::new() }; 2],
            // The layer fades in, so nobody hears where these start.
            hush_gain: [Glide::at(0.0), Glide::at(0.0)],
            swirl,
            frames_to_update: 0,
        }
    }

    pub(crate) fn set_flow(&mut self, flow: f32) {
        self.flow.go_to(flow, SETTING_UPDATES);
    }

    /// The next left and right sample.
    pub(crate) fn next(&mut self) -> (f32, f32) {
        if self.frames_to_update == 0 {
            self.frames_to_update = UPDATE_FRAMES;
            self.update();
        }
        self.frames_to_update -= 1;

        // One draw decides both whether a bubble forms on this frame, and at which spill.
        let mut luck = self.timing.between(0.0, 1.0);
        for spill in &mut self.spills {
            if luck < spill.chance {
                if self.bubbles.has_room() {
                    self.bubbles.add(spill.bubble(self.bubble_gain));
                }
                break;
            }
            luck -= spill.chance;
        }

        let noise = self.hush_noise.next_pair();
        let mut left = self.hush[0].next(noise.0) * self.hush_gain[0].next();
        let mut right = self.hush[1].next(noise.1) * self.hush_gain[1].next();
        self.bubbles.add_to(&mut left, &mut right);
        (left, right)
    }

    fn update(&mut self) {
        let flow = self.flow.next();
        // From about 40 bubbles a second in a trickle to 400.
        let bubbles_per_second = 40.0 * exp2(3.3 * flow);
        for spill in &mut self.spills {
            spill.update(bubbles_per_second / SPILLS as f32, flow);
        }
        // More of them add up, so each is a little softer.
        self.bubble_gain = 0.24 * exp2(-0.9 * flow);
        let gain = 0.3 * exp2(-3.6 * (1.0 - flow));
        for ((hush, swirl), hush_gain) in
            self.hush.iter_mut().zip(&mut self.swirl).zip(&mut self.hush_gain)
        {
            let swirl = swirl.next();
            hush.set(600.0 - 350.0 * flow, 2_600.0 + 800.0 * flow + 400.0 * swirl);
            hush_gain.go_to(gain * (1.0 + 0.25 * swirl), UPDATE_FRAMES);
        }
    }
}

/// One place where water falls, with a pitch and a rhythm of its own.
struct Spill {
    random: Random,
    direction: f32,
    /// How far its usual pitch is above that of the whole stream, in octaves.
    octaves: f32,
    /// Quick changes, which are what makes water babble.
    babble: Drift,
    /// Slower ones, over several seconds.
    surge: Drift,
    usual_octaves: f32,
    /// The chance that a bubble forms on any one frame.
    chance: f32,
}

impl Spill {
    fn new(index: usize, random: &mut Random) -> Self {
        let mut drift = |seconds| Drift::new(random.split(), seconds * UPDATES_PER_SECOND as f32);
        // Different speeds, so that no two babble together.
        let (babble, surge) = (drift(0.11 + 0.04 * index as f32), drift(4.0));
        Self {
            // Spread from one side to the other, though never all the way.
            direction: 0.1 + 0.2 * (index as f32 + random.between(0.0, 1.0) * 0.99).min(4.0),
            octaves: random.between(-0.5, 0.5),
            babble,
            surge,
            usual_octaves: 0.0,
            chance: 0.0,
            random: random.split(),
        }
    }

    fn update(&mut self, bubbles_per_second: f32, flow: f32) {
        let busy = (1.0 + 0.95 * self.babble.next()) * (1.0 + 0.5 * self.surge.next());
        self.chance = bubbles_per_second * busy / SAMPLE_RATE as f32;
        // More water traps bigger bubbles, which ring lower.
        self.usual_octaves = self.octaves + 1.2 - 1.1 * flow;
    }

    fn bubble(&mut self, gain: f32) -> Bubble {
        let mut random = self.random.split();
        // Two draws, so that most are near the usual pitch and a few are far from it.
        let spread = random.between(-1.0, 1.0) + random.between(-1.0, 1.0);
        let octaves = self.usual_octaves + spread;
        // Most are faint, and bigger ones louder.
        let luck = random.between(0.0, 1.0);
        let loudness = gain * (0.12 + 0.88 * luck * luck * luck) * exp2(-0.4 * octaves);
        // One in three is close enough to the surface to rise in pitch as it rings.
        let rise = (random.between(-0.2, 0.1)).max(0.0);
        let direction = (self.direction + random.between(-0.1, 0.1)).clamp(0.0, 1.0);
        Bubble::new(octaves, rise, loudness, direction)
    }
}

/// One bubble: a pure tone that dies away.
struct Bubble {
    /// The full range of `u32` is one turn.
    phase: u32,
    /// How far the phase moves each frame, and how much that grows.
    step: f32,
    step_growth: f32,
    loudness: f32,
    fade: f32,
    left: f32,
    right: f32,
    frames_left: u32,
}

impl Bubble {
    /// `octaves` is its pitch above 1,000 Hz.
    fn new(octaves: f32, rise: f32, loudness: f32, direction: f32) -> Self {
        let hertz = 1_000.0 * exp2(octaves);
        // How much of it is lost each second, to heat and to the sound itself.
        let loss = 43.0 * exp2(octaves) + 44.0 * exp2(1.5 * octaves);
        let step = hertz * (TURN / SAMPLE_RATE as f32);
        let direction = (direction * QUARTER_TURN as f32) as u32;
        Self {
            phase: 0,
            step,
            step_growth: step * rise * loss / SAMPLE_RATE as f32,
            loudness,
            fade: exp2(-LOG2_E * loss / SAMPLE_RATE as f32),
            left: cosine(direction),
            right: sine(direction),
            // By then a hundredth is left.
            frames_left: (4.6 / loss * SAMPLE_RATE as f32) as u32 + 1,
        }
    }
}

impl ShortSound for Bubble {
    fn next(&mut self) -> (f32, f32) {
        self.frames_left -= 1;
        self.phase = self.phase.wrapping_add(self.step as u32);
        self.step += self.step_growth;
        self.loudness *= self.fade;
        let sample = sine(self.phase) * self.loudness;
        (sample * self.left, sample * self.right)
    }

    fn is_over(&self) -> bool {
        self.frames_left == 0
    }
}
