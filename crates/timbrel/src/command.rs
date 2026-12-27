//! What a host can ask the engine to do.

use core::fmt;

use crate::crickets::MAX_CRICKETS;
use crate::harmony::LAST_SCALE;
use crate::layer::LONGEST_LOOP;
use crate::strings::LAST_TUNE;
use crate::{MAX_LAYERS, MAX_PENDING_COMMANDS};

/// B, in half steps above C.
const HIGHEST_KEY: f32 = 11.0;

/// Something a layer can play.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Sound {
    /// A steady sine tone, the same on the left and right.
    Tone {
        /// Pitch, from 20 to 20,000 Hz.
        hertz: f32,
    },
    /// White noise, different on the left and right.
    Noise,
    /// Rain that never repeats, unless you loop it. It grows and eases by itself over minutes, by up to
    /// 0.16 either side of `intensity`. Both settings run from 0 to 1.
    Rain {
        /// From a drizzle, about 25 close drops a second, to a downpour, about 650.
        intensity: f32,
        /// From all around you to far away: softer, duller, and no single drops.
        distance: f32,
    },
    /// Crickets at night, each with its own pitch, rhythm and place. They take a rest now
    /// and then, and the closest come first. From the fourth on, one in five purrs instead
    /// of chirping.
    Crickets {
        /// How many, from 1 to 24. A part of one is a softer cricket.
        count: f32,
        /// In degrees Celsius, from 10 to 35. Warm crickets chirp faster.
        temperature: f32,
    },
    /// Brown noise, a deep roar, steady or in waves, and different on the left and right.
    BrownNoise {
        /// From 0, true brown noise, to 1, with less of the deepest part and more hiss.
        brightness: f32,
        /// From 0, steady, to 1, waves that break every 7 to 13 seconds.
        swell: f32,
    },
    /// Wind, with gusts that come unevenly. Both settings run from 0 to 1.
    Wind {
        /// From a breeze to a gale: louder, brighter, and howling at the top.
        strength: f32,
        /// From a steady flow to gusts with lulls between them.
        gustiness: f32,
    },
    /// Waves breaking on a shore, one at a time, with a few bigger ones now and then.
    Surf {
        /// From small waves that break every 4 to 8 seconds, to big ones every 7 to 15.
        size: f32,
    },
    /// Water running over stones.
    Stream {
        /// From a trickle, about 40 bubbles a second, to a rush, about 400 and bigger.
        flow: f32,
    },
    /// A wood fire. Both settings run from 0 to 1.
    Fire {
        /// From embers to a bonfire: louder and deeper.
        size: f32,
        /// From flames alone to wood that never stops snapping.
        crackle: f32,
    },
    /// An electric fan.
    Fan {
        /// From low to high, 0 to 1. The blades take a few seconds to follow a change.
        speed: f32,
    },
    /// A held chord of a root, its fifths and its octaves, in slow motion. The root is the
    /// key of the whole mix. See [`Command::SetKey`].
    Drone {
        /// From bright, 0, to mellow, 1.
        warmth: f32,
        /// From nearly still, 0, to notes that swell, fade and beat faster against each
        /// other, 1.
        movement: f32,
    },
    /// Chimes in a breeze. When they are big they are bowls, mostly struck one at a time.
    Chimes {
        /// From a gust about every 14 seconds, 0, to more than one a second, 1.
        pace: f32,
        /// From small and high, 0, to big, deep and long, 1.
        size: f32,
    },
    /// Plucked strings that play a short tune over and over, in the key and scale of the whole
    /// mix. With `melody`, `touch` and `timing` at 0, each time round is exactly the same.
    Strings {
        /// Which tune: 0, 1, 2 or 3. Anything between is rounded.
        tune: f32,
        /// In beats a minute, from 40 to 200. A tune is eight beats long.
        tempo: f32,
        /// How many notes are swapped for others from the same chord, from 0 to 1. Those on
        /// the main beats stay longest, and the tune comes back as written every fourth time.
        melody: f32,
        /// How much the notes differ in loudness and brightness, from 0 to 1.
        touch: f32,
        /// How far the notes stray from the beat, from 0 to 1: at most 30 milliseconds. One
        /// that is late is mostly followed by others that are. The beat itself never moves.
        timing: f32,
    },
}

/// The most settings that one sound has.
const MOST_SETTINGS: usize = 5;

impl Sound {
    /// Every sound there is, with each of its settings at 0.
    pub(crate) const ALL: [Self; 13] = [
        Self::Tone { hertz: 0.0 },
        Self::Noise,
        Self::Rain { intensity: 0.0, distance: 0.0 },
        Self::Crickets { count: 0.0, temperature: 0.0 },
        Self::BrownNoise { brightness: 0.0, swell: 0.0 },
        Self::Wind { strength: 0.0, gustiness: 0.0 },
        Self::Surf { size: 0.0 },
        Self::Stream { flow: 0.0 },
        Self::Fire { size: 0.0, crackle: 0.0 },
        Self::Fan { speed: 0.0 },
        Self::Drone { warmth: 0.0, movement: 0.0 },
        Self::Chimes { pace: 0.0, size: 0.0 },
        Self::Strings { tune: 0.0, tempo: 0.0, melody: 0.0, touch: 0.0, timing: 0.0 },
    ];

    /// What the sound is called in a file. Python and JavaScript put `start_` before it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Tone { .. } => "tone",
            Self::Noise => "noise",
            Self::Rain { .. } => "rain",
            Self::Crickets { .. } => "crickets",
            Self::BrownNoise { .. } => "brown_noise",
            Self::Wind { .. } => "wind",
            Self::Surf { .. } => "surf",
            Self::Stream { .. } => "stream",
            Self::Fire { .. } => "fire",
            Self::Fan { .. } => "fan",
            Self::Drone { .. } => "drone",
            Self::Chimes { .. } => "chimes",
            Self::Strings { .. } => "strings",
        }
    }

    /// Whether `setting` is one that places or loops any sound, and this sound allows it. A
    /// tone does not loop, because it repeats already.
    pub(crate) fn can_be_placed_by(self, setting: Setting) -> bool {
        match setting {
            Setting::Pan | Setting::Distance | Setting::Echo => true,
            Setting::Loop => !matches!(self, Self::Tone { .. }),
            _ => false,
        }
    }

    /// Each setting it starts with, and its value.
    pub(crate) fn settings(mut self) -> impl Iterator<Item = (Setting, f32)> {
        self.settings_mut()
            .map(|place| place.map(|(setting, value)| (setting, *value)))
            .into_iter()
            .flatten()
    }

    /// Changes one of its settings. Does nothing if it has no such setting.
    pub(crate) fn set(&mut self, setting: Setting, value: f32) {
        for (own, place) in self.settings_mut().into_iter().flatten() {
            if own == setting {
                *place = value;
            }
        }
    }

    /// Each of its settings, and where the value is kept.
    fn settings_mut(&mut self) -> [Option<(Setting, &mut f32)>; MOST_SETTINGS] {
        use Setting::*;
        match self {
            Self::Noise => list([]),
            Self::Tone { hertz } => list([(Hertz, hertz)]),
            Self::Rain { intensity, distance } => {
                list([(Intensity, intensity), (Distance, distance)])
            }
            Self::Crickets { count, temperature } => {
                list([(Count, count), (Temperature, temperature)])
            }
            Self::BrownNoise { brightness, swell } => {
                list([(Brightness, brightness), (Swell, swell)])
            }
            Self::Wind { strength, gustiness } => {
                list([(Strength, strength), (Gustiness, gustiness)])
            }
            Self::Surf { size } => list([(Size, size)]),
            Self::Stream { flow } => list([(Flow, flow)]),
            Self::Fire { size, crackle } => list([(Size, size), (Crackle, crackle)]),
            Self::Fan { speed } => list([(Speed, speed)]),
            Self::Drone { warmth, movement } => list([(Warmth, warmth), (Movement, movement)]),
            Self::Chimes { pace, size } => list([(Pace, pace), (Size, size)]),
            Self::Strings { tune, tempo, melody, touch, timing } => list([
                (Tune, tune),
                (Tempo, tempo),
                (Melody, melody),
                (Touch, touch),
                (Timing, timing),
            ]),
        }
    }
}

fn list<const COUNT: usize>(
    settings: [(Setting, &mut f32); COUNT],
) -> [Option<(Setting, &mut f32)>; MOST_SETTINGS] {
    const { assert!(COUNT <= MOST_SETTINGS, "or the last ones would be lost") };
    let mut settings = settings.into_iter();
    core::array::from_fn(|_| settings.next())
}

/// Something about a sound that can change while it plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Setting {
    /// The pitch of a tone, from 20 to 20,000 Hz.
    Hertz,
    /// How hard rain falls, from 0 to 1.
    Intensity,
    /// How far away the sound is, from 0 to 1. Far sounds are softer, duller and echo more.
    /// Rain has its own kind of distance, described at [`Sound::Rain`], which adds no echo.
    Distance,
    /// How many crickets there are, from 1 to 24.
    Count,
    /// How warm the crickets' night is, from 10 to 35 degrees Celsius.
    Temperature,
    /// How bright brown noise is, from 0 to 1.
    Brightness,
    /// How much brown noise rises and falls in waves, from 0 to 1.
    Swell,
    /// How hard the wind blows, from 0 to 1.
    Strength,
    /// How much the wind comes in gusts, from 0 to 1.
    Gustiness,
    /// How big the waves, the fire or the chimes are, from 0 to 1.
    Size,
    /// How much water runs in the stream, from 0 to 1.
    Flow,
    /// How much the fire crackles, from 0 to 1.
    Crackle,
    /// How fast the fan is, from 0 to 1.
    Speed,
    /// How mellow the drone is, from 0 to 1.
    Warmth,
    /// How much the drone changes by itself, from 0 to 1.
    Movement,
    /// How often the chimes are struck, from 0 to 1.
    Pace,
    /// Which tune the strings play, from 0 to 3.
    Tune,
    /// How fast the strings play, from 40 to 200 beats a minute.
    Tempo,
    /// How many notes of a tune are swapped for others that fit, from 0 to 1.
    Melody,
    /// How much the notes of a tune differ in loudness and brightness, from 0 to 1.
    Touch,
    /// How far the notes of a tune stray from the beat, from 0 to 1.
    Timing,
    /// Where any sound is, from -1, all on the left, to 1, all on the right.
    Pan,
    /// How much of any sound goes to the echo they share, from 0 to 1.
    Echo,
    /// How many seconds pass before any sound but a tone starts over, from 1 to 600. Under 1, it
    /// never does, and that is how every sound starts. Each time round after the first has the
    /// very same samples, before any echo, until a setting changes.
    ///
    /// The end of each time round is blended into the next over 2 seconds, or half the loop if
    /// that is shorter. The first time round begins when this is set, unless the sound has been
    /// playing for less than one loop.
    Loop,
}

/// One instruction for the engine.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Command {
    /// Fades a sound in on a layer over 1.5 seconds.
    ///
    /// If the layer is already playing this kind of sound, even while fading out,
    /// it carries on. Its level glides to the new one over 1.5 seconds, and the
    /// settings in `sound` over a quarter of a second. Everything else, such as its pan
    /// and echo, stays as it is. If it is playing a different kind, the start is ignored
    /// and counted in [`Engine::refused_starts`](crate::Engine::refused_starts).
    ///
    /// On a silent layer, a sound starts in the middle, close and without echo. To place
    /// it, send [`Command::Set`] after the start.
    Start {
        /// Which layer, counting from 0.
        layer: usize,
        /// What to play.
        sound: Sound,
        /// Loudness, from 0 to 1.
        level: f32,
    },
    /// Glides a playing layer to a new level over 50 ms, or over what is left of
    /// its fade-in. Does nothing to a silent or stopping layer.
    SetLevel {
        /// Which layer, counting from 0.
        layer: usize,
        /// Loudness, from 0 to 1.
        level: f32,
    },
    /// Glides one setting of a playing sound to a new value over a quarter of a
    /// second, with a few exceptions. Each cricket takes up a new temperature at its next
    /// chirp, and each chime a new size when it is struck next. Strings take up a change with
    /// their next note. The blades of a fan take a few seconds. Waves already rolling in keep
    /// their size, so in big surf the next wave of a new size can take 14 seconds to start.
    /// Does nothing to a silent layer, or if the layer's sound has no such setting.
    Set {
        /// Which layer, counting from 0.
        layer: usize,
        /// What to change.
        setting: Setting,
        /// The new value, in the range that the setting allows.
        value: f32,
    },
    /// Fades a layer out over 1.5 seconds, then frees it. Its echo dies away by itself.
    Stop {
        /// Which layer, counting from 0.
        layer: usize,
    },
    /// Glides the volume of the whole mix to a new value over 50 ms. It starts at 1.
    SetVolume {
        /// Loudness, from 0 to 1.
        volume: f32,
    },
    /// Glides the place that the echo comes from to a new size over a quarter of a
    /// second. It starts at 0.5. Only sounds that send something to the echo change.
    SetSpace {
        /// From 0, a room whose echo lasts 0.4 seconds, to 1, a valley where it lasts 6.
        /// High pitches die away sooner.
        space: f32,
    },
    /// Moves every sound that plays notes to a new key. It starts at 0. Each note takes it up
    /// in its own time: the drone fades from one chord into the next, and chimes and strings
    /// change with their next note. For those two, G to B are the ones below C.
    SetKey {
        /// In half steps above C, from 0 to 11.
        key: f32,
    },
    /// Gives chimes and strings another set of five notes, from their next note on. It starts
    /// at 0. The drone has no third, so it fits them all.
    SetScale {
        /// 0 for major, 1 for minor, 2 for hirajoshi, from Japan, or 3 for slendro, from Java.
        /// Anything between is rounded.
        scale: f32,
    },
}

/// Why the engine turned a command down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandError {
    /// The layer number is too high.
    NoSuchLayer,
    /// The level is not between 0 and 1.
    LevelOutOfRange,
    /// The volume is not between 0 and 1.
    VolumeOutOfRange,
    /// The space is not between 0 and 1.
    SpaceOutOfRange,
    /// The key is not between 0 and 11.
    KeyOutOfRange,
    /// The scale is not between 0 and 3.
    ScaleOutOfRange,
    /// A setting is outside the range it allows.
    SettingOutOfRange(Setting),
    /// Too many commands are already waiting.
    TooManyPending,
}

/// Every range is in whole numbers, so that a message can print it as it is.
const _: () = {
    let mut index = 0;
    while index < Setting::ALL.len() {
        let (lowest, highest) = Setting::ALL[index].range();
        assert!(lowest as i32 as f32 == lowest && highest as i32 as f32 == highest);
        index += 1;
    }
};

impl fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchLayer => write!(formatter, "layer must be from 0 to {}", MAX_LAYERS - 1),
            Self::LevelOutOfRange => formatter.write_str("level must be from 0 to 1"),
            Self::VolumeOutOfRange => formatter.write_str("volume must be from 0 to 1"),
            Self::SpaceOutOfRange => formatter.write_str("space must be from 0 to 1"),
            Self::KeyOutOfRange => {
                write!(formatter, "key must be from 0 to {}", HIGHEST_KEY as i32)
            }
            Self::ScaleOutOfRange => {
                write!(formatter, "scale must be from 0 to {}", LAST_SCALE as i32)
            }
            Self::SettingOutOfRange(setting) => {
                // They are all whole. Printing decimals would add 20 kilobytes to a page.
                let (lowest, highest) = setting.range();
                let (lowest, highest) = (lowest as i32, highest as i32);
                write!(formatter, "{} must be from {lowest} to {highest}", setting.name())
            }
            Self::TooManyPending => {
                write!(formatter, "no more than {MAX_PENDING_COMMANDS} commands can wait at once")
            }
        }
    }
}

impl core::error::Error for CommandError {}

impl Command {
    /// Checks every number, so nothing after this has to.
    pub(crate) fn check(&self) -> Result<(), CommandError> {
        if let Self::Start { layer, .. }
        | Self::SetLevel { layer, .. }
        | Self::Set { layer, .. }
        | Self::Stop { layer } = *self
            && layer >= MAX_LAYERS
        {
            return Err(CommandError::NoSuchLayer);
        }
        match *self {
            Self::Start { sound, level, .. } => {
                check(level, CommandError::LevelOutOfRange)?;
                sound.settings().try_for_each(|(setting, value)| setting.check(value))
            }
            Self::SetLevel { level, .. } => check(level, CommandError::LevelOutOfRange),
            Self::SetVolume { volume } => check(volume, CommandError::VolumeOutOfRange),
            Self::SetSpace { space } => check(space, CommandError::SpaceOutOfRange),
            Self::SetKey { key } => check(key / HIGHEST_KEY, CommandError::KeyOutOfRange),
            Self::SetScale { scale } => check(scale / LAST_SCALE, CommandError::ScaleOutOfRange),
            Self::Set { setting, value, .. } => setting.check(value),
            Self::Stop { .. } => Ok(()),
        }
    }
}

impl Setting {
    /// Every setting there is.
    pub const ALL: [Self; 24] = [
        Self::Hertz,
        Self::Intensity,
        Self::Distance,
        Self::Count,
        Self::Temperature,
        Self::Brightness,
        Self::Swell,
        Self::Strength,
        Self::Gustiness,
        Self::Size,
        Self::Flow,
        Self::Crackle,
        Self::Speed,
        Self::Warmth,
        Self::Movement,
        Self::Pace,
        Self::Tune,
        Self::Tempo,
        Self::Melody,
        Self::Touch,
        Self::Timing,
        Self::Pan,
        Self::Echo,
        Self::Loop,
    ];

    /// What the setting is called in Python, JavaScript and files.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hertz => "hertz",
            Self::Intensity => "intensity",
            Self::Distance => "distance",
            Self::Count => "count",
            Self::Temperature => "temperature",
            Self::Brightness => "brightness",
            Self::Swell => "swell",
            Self::Strength => "strength",
            Self::Gustiness => "gustiness",
            Self::Size => "size",
            Self::Flow => "flow",
            Self::Crackle => "crackle",
            Self::Speed => "speed",
            Self::Warmth => "warmth",
            Self::Movement => "movement",
            Self::Pace => "pace",
            Self::Tune => "tune",
            Self::Tempo => "tempo",
            Self::Melody => "melody",
            Self::Touch => "touch",
            Self::Timing => "timing",
            Self::Pan => "pan",
            Self::Echo => "echo",
            Self::Loop => "loop",
        }
    }

    const fn range(self) -> (f32, f32) {
        match self {
            Self::Hertz => (20.0, 20_000.0),
            Self::Pan => (-1.0, 1.0),
            Self::Count => (1.0, MAX_CRICKETS as f32),
            Self::Temperature => (10.0, 35.0),
            Self::Tune => (0.0, LAST_TUNE),
            Self::Tempo => (40.0, 200.0),
            Self::Loop => (0.0, LONGEST_LOOP),
            _ => (0.0, 1.0),
        }
    }

    fn check(self, value: f32) -> Result<(), CommandError> {
        let (lowest, highest) = self.range();
        // NaN is in no range.
        if (lowest..=highest).contains(&value) {
            Ok(())
        } else {
            Err(CommandError::SettingOutOfRange(self))
        }
    }
}

/// Refuses anything that is not from 0 to 1, and so NaN too.
fn check(value: f32, error: CommandError) -> Result<(), CommandError> {
    if (0.0..=1.0).contains(&value) { Ok(()) } else { Err(error) }
}
