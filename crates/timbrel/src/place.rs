//! Where a layer is: left or right, near or far, and how much of it echoes.

use crate::filter::Smoother;
use crate::glide::Glide;
use crate::layer::{SETTING_UPDATES, UPDATE_FRAMES};
use crate::math::{QUARTER_TURN, cosine, exp2, sine};

/// A layer starts close, in the middle and without echo, and is then passed on untouched.
pub(crate) struct Place {
    /// From -1, left, to 1, right.
    pan: Glide,
    distance: Glide,
    echo: Glide,
    frames_to_update: u32,

    /// How much stays in the ear that the sound moves away from, and how much moves over.
    stays: Glide,
    moves: Glide,
    /// Whether the sound moves to the right.
    is_right: bool,
    /// Two for each ear, one after the other: air takes the highs out of a far sound.
    air: [[Smoother; 2]; 2],
    /// How much of the sound has been through the air.
    haze: Glide,
    /// How much of the sound is heard directly, and how much goes to the echo.
    direct: Glide,
    sent: Glide,
}

impl Place {
    pub(crate) fn new() -> Self {
        Self {
            pan: Glide::at(0.0),
            distance: Glide::at(0.0),
            echo: Glide::at(0.0),
            frames_to_update: 0,
            stays: Glide::at(1.0),
            moves: Glide::at(0.0),
            is_right: false,
            air: [const { [const { Smoother::new() }; 2] }; 2],
            haze: Glide::at(0.0),
            direct: Glide::at(1.0),
            sent: Glide::at(0.0),
        }
    }

    pub(crate) fn set_pan(&mut self, pan: f32) {
        self.pan.go_to(pan, SETTING_UPDATES);
    }

    pub(crate) fn set_distance(&mut self, distance: f32) {
        self.distance.go_to(distance, SETTING_UPDATES);
    }

    pub(crate) fn set_echo(&mut self, echo: f32) {
        self.echo.go_to(echo, SETTING_UPDATES);
    }

    /// Whether `next` would pass the sound on unchanged and send nothing to the echo.
    pub(crate) fn is_neutral(&self) -> bool {
        [&self.pan, &self.distance, &self.echo, &self.moves, &self.haze, &self.sent]
            .iter()
            .all(|glide| glide.is_resting_at(0.0))
    }

    /// Moves one frame to its place. Returns what is heard directly, and what the echo gets.
    pub(crate) fn next(&mut self, frame: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        if self.frames_to_update == 0 {
            self.frames_to_update = UPDATE_FRAMES;
            self.update();
        }
        self.frames_to_update -= 1;

        let haze = self.haze.next();
        let [left, right] = [0, 1].map(|ear| {
            let [first, second] = &mut self.air[ear];
            let far = second.next(first.next(frame[ear]));
            frame[ear] + (far - frame[ear]) * haze
        });
        let (stays, moves) = (self.stays.next(), self.moves.next());
        let placed = if self.is_right {
            [left * stays, right + left * moves]
        } else {
            [left + right * moves, right * stays]
        };
        let (direct, sent) = (self.direct.next(), self.sent.next());
        (placed.map(|sample| sample * direct), placed.map(|sample| sample * sent))
    }

    fn update(&mut self) {
        // Turning one ear's sound toward the other keeps the loudness, and loses nothing
        // that only one ear had. On the way from one side to the other, the pan passes
        // close to the middle, where the two rules nearly agree.
        let pan = self.pan.next();
        // The sides change over only once nothing is moving, so there is no jump.
        if self.moves.is_resting_at(0.0) {
            self.is_right = pan > 0.0;
        }
        let toward = if self.is_right { pan } else { -pan };
        let turn = (toward.max(0.0) * QUARTER_TURN as f32) as u32;
        self.stays.go_to(cosine(turn), UPDATE_FRAMES);
        self.moves.go_to(sine(turn), UPDATE_FRAMES);

        let distance = self.distance.next();
        // From 9,000 Hz down to 1,100.
        let cutoff = 9_000.0 * exp2(-3.0 * distance);
        for smoother in self.air.iter_mut().flatten() {
            smoother.set_cutoff(cutoff);
            smoother.settle();
        }
        // A quarter of the way out, all of the sound has been through the air.
        self.haze.go_to((4.0 * distance).min(1.0), UPDATE_FRAMES);
        // Far away, the direct sound is 15 dB softer. What the echo gets is duller too, but
        // it grows, by up to 0.3.
        self.direct.go_to(exp2(-2.5 * distance), UPDATE_FRAMES);
        self.sent.go_to((self.echo.next() + 0.3 * distance).min(1.0), UPDATE_FRAMES);
    }
}
