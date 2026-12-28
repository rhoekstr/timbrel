//! Reads scene files, which say what sounds play together. `docs/FORMAT.md` describes them.

use core::fmt;
use core::mem::replace;

use crate::command::{Action, Change, Command, CommandError, Placing, check_level, check_mix};
use crate::file::{
    FileError, Problem, check_format, fault, list, name, not_an_object, number, required, root_of,
    string, values_of, whole_number,
};
use crate::json::Value;
use crate::library::Slots;
use crate::name::Name;
use crate::{Engine, MAX_SETTINGS};

/// The one format that can be read, and so the one to write.
const FORMAT: &str = "timbrel-scene/0.1";

/// Something about the whole mix: its name, and the command that sets it.
type MixSetting = (&'static str, fn(f32) -> Command<'static>);

/// Everything that a scene can say about the whole mix.
const MIX: [MixSetting; 4] = [
    ("volume", |volume| Command::SetVolume { volume }),
    ("space", |space| Command::SetSpace { space }),
    ("key", |key| Command::SetKey { key }),
    ("scale", |scale| Command::SetScale { scale }),
];

/// The biggest whole number that JavaScript can hold exactly.
const HIGHEST_SEED: u64 = (1 << 53) - 1;

impl<const LAYERS: usize, const SOUNDS: usize> Engine<LAYERS, SOUNDS> {
    /// Starts over with a scene file, which has a seed, the sounds that play together, and
    /// their settings. It replaces whatever was playing at once, so let that fade out first.
    ///
    /// The same file gives the same samples as the commands it stands for, on every platform.
    /// It can play sounds from [`Engine::add_sound`], which have to be added before it is opened.
    /// What plays until then keeps its place while the file is read, so an engine with little room
    /// needs enough for the sounds of both.
    ///
    /// ```
    /// let file = br#"{
    ///   "format": "timbrel-scene/0.1",
    ///   "seed": 7,
    ///   "sounds": [{ "sound": "rain", "intensity": 0.45, "distance": 0.1, "level": 0.8 }]
    /// }"#;
    /// let mut engine = Box::new(const { timbrel::Engine::new(0) });
    /// engine.open_scene(file)?;
    /// # Ok::<(), timbrel::FileError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Refuses a file with anything missing, misspelled, given twice or out of range. The engine
    /// then carries on as it was.
    pub fn open_scene(&mut self, file: &[u8]) -> Result<(), FileError> {
        let root = root_of(file)?;
        check_format(root, "a scene", FORMAT)?;
        // Once to see that all of it is right, and once to play it. A second engine to try it on
        // would be too large for the stack of a Windows program.
        let mut scene = Scene { engine: self, wanted: 0, is_playing: false };
        let seed = scene.read(root)?;
        scene.engine.start_over(seed);
        scene.is_playing = true;
        scene.read(root)?;
        Ok(())
    }
}

/// What only a scene can have wrong with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SceneProblem {
    /// How many there can be.
    TooManySounds(usize),
    LayerTaken(usize),
    Refused(CommandError),
}

impl fmt::Display for SceneProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManySounds(most) => write!(formatter, "a scene has at most {most} sounds"),
            Self::LayerTaken(layer) => write!(formatter, "layer {layer} already has a sound"),
            Self::Refused(error) => error.fmt(formatter),
        }
    }
}

impl From<SceneProblem> for Problem {
    fn from(problem: SceneProblem) -> Self {
        Self::Scene(problem)
    }
}

/// A scene on its way into the engine.
struct Scene<'a, const LAYERS: usize, const SOUNDS: usize> {
    engine: &'a mut Engine<LAYERS, SOUNDS>,
    /// The sounds that it needs, which stay in the library until it plays.
    wanted: Slots,
    /// Whether what it says is done, and not only checked.
    is_playing: bool,
}

impl<const LAYERS: usize, const SOUNDS: usize> Scene<'_, LAYERS, SOUNDS> {
    /// Does all that a scene says, and returns its seed.
    fn read(&mut self, root: Value<'_>) -> Result<u64, FileError> {
        let names = ["format", "about", "app", "seed", "mix", "sounds"];
        let [_, about, _, seed, mix, sounds] = values_of(root, "a scene", names)?;
        about.map(|about| string(about, "about")).transpose()?;
        let seed = required(seed, root, "seed")?;
        let seed = whole_number(seed, "seed", 0, HIGHEST_SEED)?;

        if let Some(mix) = mix {
            let values = values_of(mix, "mix", MIX.map(|(name, _)| name))?;
            for ((name, command), value) in MIX.into_iter().zip(values) {
                let Some(value) = value else { continue };
                let command = command(number(value, name)?);
                if let Some(action) = check_mix(&command).map_err(refused(value))? {
                    self.act(action);
                }
            }
        }

        let sounds = required(sounds, root, "sounds")?;
        let mut is_taken = [false; LAYERS];
        for (index, object) in list(sounds, "sounds")?.enumerate() {
            if index == LAYERS {
                return Err(fault(object, SceneProblem::TooManySounds(LAYERS).into()));
            }
            self.start_sound(object, index, &mut is_taken)?;
        }
        Ok(seed)
    }

    fn act(&mut self, action: Action) {
        if self.is_playing {
            self.engine.apply(action, 0);
        }
    }

    /// Starts one sound and puts it in its place. `index` is where it stands in the list.
    fn start_sound(
        &mut self,
        object: Value<'_>,
        index: usize,
        is_taken: &mut [bool; LAYERS],
    ) -> Result<(), FileError> {
        let members = || object.members().ok_or_else(|| not_an_object(object, "a sound"));
        // Comes first, because it says what else there has to be.
        let sound = members()?.find(|(name, _)| name.says("sound")).map(|(_, value)| value);
        let name_at = required(sound, object, "sound")?;
        let slot = self.engine.sound_called(name(name_at, "sound")?.as_str(), self.wanted);
        let slot = slot.map_err(refused(name_at))?;
        self.wanted |= 1 << slot;
        let sound = *self.engine.library.program(slot).head;

        let [mut found, mut layer, mut level] = [None; 3];
        let mut settings = [None; MAX_SETTINGS];
        let mut placings = [None; Placing::ALL.len()];
        for (name_at, value) in members()? {
            let written = name(name_at, "a name")?;
            let place = match written.as_str() {
                "sound" => &mut found,
                "layer" => &mut layer,
                "level" => &mut level,
                written => {
                    let number = number(value, written)?;
                    let change = self.engine.find_change(slot, written, number);
                    let change = change.map_err(refused(name_at))?;
                    let place = match change {
                        Change::Own(index, _) => &mut settings[index],
                        Change::Placing(placing, _) => &mut placings[placing as usize],
                    };
                    if place.replace(number).is_some() {
                        return Err(fault(name_at, Problem::Repeated(Name::of(written))));
                    }
                    continue;
                }
            };
            if place.replace(value).is_some() {
                return Err(fault(name_at, Problem::Repeated(written)));
            }
        }

        let layer = match layer {
            Some(layer) => whole_number(layer, "layer", 0, LAYERS as u64 - 1)? as usize,
            None => index,
        };
        if replace(&mut is_taken[layer], true) {
            return Err(fault(object, SceneProblem::LayerTaken(layer).into()));
        }
        // A sound could get another usual value one day, and the scene would change with it.
        for (setting, value) in sound.settings().iter().zip(settings) {
            if value.is_none() {
                return Err(fault(object, Problem::Missing(setting.name)));
            }
        }
        let level_at = required(level, object, "level")?;
        let level = check_level(number(level_at, "level")?).map_err(refused(level_at))?;
        self.act(Action::Start { layer, slot, settings, level });

        for ((placing, _), value) in Placing::ALL.into_iter().zip(placings) {
            // A new layer has them all at 0. To set one again would start a glide, and round its
            // first samples a little differently from a file that leaves it out.
            if let Some(value) = value.filter(|value| *value != 0.0) {
                self.act(Action::Set { layer, slot, change: Change::Placing(placing, value) });
            }
        }
        Ok(())
    }
}

/// Puts the line of `value` in front of the reason that something was refused.
fn refused(value: Value<'_>) -> impl Fn(CommandError) -> FileError {
    move |error| fault(value, SceneProblem::Refused(error).into())
}
