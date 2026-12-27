//! Reads scene files, which say what sounds play together. `docs/FORMAT.md` describes them.

use core::array::from_fn;
use core::fmt;
use core::mem::replace;
use core::str::from_utf8;

use crate::command::{Command, CommandError, Setting, Sound};
use crate::json::{self, Value};
use crate::{Engine, MAX_LAYERS, MAX_SCENE_BYTES};

/// The one format that can be read, and so the one to write.
const FORMAT: &str = "timbrel-scene/0.1";

/// Something about the whole mix: its name, and the command that sets it.
type MixSetting = (&'static str, fn(f32) -> Command);

/// Everything that a scene can say about the whole mix.
const MIX: [MixSetting; 4] = [
    ("volume", |volume| Command::SetVolume { volume }),
    ("space", |space| Command::SetSpace { space }),
    ("key", |key| Command::SetKey { key }),
    ("scale", |scale| Command::SetScale { scale }),
];

/// The biggest whole number that JavaScript can hold exactly.
const HIGHEST_SEED: u64 = (1 << 53) - 1;

impl Engine {
    /// Starts over with a scene file, which has a seed, the sounds that play together, and
    /// their settings. It replaces whatever was playing at once, so let that fade out first.
    ///
    /// The same file gives the same samples as the commands it stands for, on every platform.
    ///
    /// ```
    /// let file = br#"{
    ///   "format": "timbrel-scene/0.1",
    ///   "seed": 7,
    ///   "sounds": [{ "sound": "rain", "intensity": 0.45, "distance": 0.1, "level": 0.8 }]
    /// }"#;
    /// let mut engine = timbrel::Engine::new(0);
    /// engine.open_scene(file)?;
    /// # Ok::<(), timbrel::SceneError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Refuses a file with anything missing, misspelled, given twice or out of range. The engine
    /// then carries on as it was.
    pub fn open_scene(&mut self, file: &[u8]) -> Result<(), SceneError> {
        if file.len() > MAX_SCENE_BYTES {
            return Err(SceneError { line: 1, problem: Problem::TooBig });
        }
        let text = from_utf8(file).map_err(|error| SceneError {
            line: json::line_at(file, error.valid_up_to()),
            problem: Problem::NotText,
        })?;
        // Some Windows programs begin a file with this mark.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let root = json::read(text).map_err(|mistake| SceneError {
            line: json::line_at(text.as_bytes(), mistake.at),
            problem: Problem::Expected(mistake.expected),
        })?;
        // Once to see that all of it is right, and once to play it. A second engine to try it on
        // would be too large for the stack of a Windows program.
        let seed = read_scene(root, &mut |command| command.check())?;
        *self = Self::new(seed);
        read_scene(root, &mut |command| self.schedule(0, command))?;
        Ok(())
    }
}

/// Takes one command, or says why not.
type Send<'a> = &'a mut dyn FnMut(Command) -> Result<(), CommandError>;

/// Why a scene file could not be read, and on which line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneError {
    line: usize,
    problem: Problem,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Problem {
    TooBig,
    NotText,
    /// What JSON needs at this place.
    Expected(&'static str),
    WrongFormat(Excerpt),
    Missing(&'static str),
    Repeated(&'static str),
    Unknown(Excerpt),
    /// The sound that lacks a setting, and the setting.
    NoSuchSetting(&'static str, &'static str),
    NoSuchSound(Excerpt),
    /// The name of a value, and what it has to be.
    NotA(&'static str, &'static str),
    /// The name of a value that must be a whole number, and the highest it can be.
    NotWhole(&'static str, u64),
    TooManySounds,
    LayerTaken(usize),
    Refused(CommandError),
}

impl fmt::Display for SceneError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: ", self.line)?;
        match self.problem {
            Problem::TooBig => {
                write!(formatter, "a scene file has at most {MAX_SCENE_BYTES} bytes")
            }
            Problem::NotText => formatter.write_str("this is not a text file in UTF-8"),
            Problem::Expected(what) => write!(formatter, "expected {what}"),
            Problem::WrongFormat(found) => {
                write!(formatter, "format is \"{found}\", and only \"{FORMAT}\" can be read")
            }
            Problem::Missing(name) => write!(formatter, "{name} is missing"),
            Problem::Repeated(name) => write!(formatter, "{name} is here twice"),
            Problem::Unknown(name) => write!(formatter, "nothing here is called \"{name}\""),
            Problem::NoSuchSetting(sound, setting) => write!(formatter, "{sound} has no {setting}"),
            Problem::NoSuchSound(name) => write!(formatter, "there is no sound called \"{name}\""),
            Problem::NotA(name, kind) => write!(formatter, "{name} must be {kind}"),
            Problem::NotWhole(name, highest) => {
                write!(formatter, "{name} must be a whole number from 0 to {highest}")
            }
            Problem::TooManySounds => write!(formatter, "a scene has at most {MAX_LAYERS} sounds"),
            Problem::LayerTaken(layer) => {
                write!(formatter, "layer {layer} already has a sound")
            }
            Problem::Refused(error) => error.fmt(formatter),
        }
    }
}

impl core::error::Error for SceneError {}

/// The first 32 characters of something in a file, safe to show: anything outside plain ASCII
/// becomes a question mark.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Excerpt {
    /// Filled up with zeros.
    letters: [u8; 32],
}

impl Excerpt {
    fn of(text: &str) -> Self {
        let mut letters = [0; 32];
        for (place, letter) in letters.iter_mut().zip(text.chars()) {
            *place = if matches!(letter, ' '..='~') { letter as u8 } else { b'?' };
        }
        Self { letters }
    }
}

impl fmt::Display for Excerpt {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let letters = from_utf8(&self.letters).unwrap_or_default();
        formatter.write_str(letters.trim_end_matches('\0'))
    }
}

/// Sends every command that a scene stands for, and returns its seed.
fn read_scene(root: Value<'_>, send: Send<'_>) -> Result<u64, SceneError> {
    check_format(root)?;
    let names = ["format", "about", "app", "seed", "mix", "sounds"];
    let [_, about, _, seed, mix, sounds] = values_of(root, "a scene", names)?;
    if let Some(about) = about {
        string(about, "about")?;
    }
    let seed = required(seed, root, "seed")?;
    let seed = whole_number(seed, "seed", HIGHEST_SEED)?;

    if let Some(mix) = mix {
        let values = values_of(mix, "mix", MIX.map(|(name, _)| name))?;
        for ((name, command), value) in MIX.into_iter().zip(values) {
            if let Some(value) = value {
                send(command(number(value, name)?)).map_err(refused(value))?;
            }
        }
    }

    let sounds = required(sounds, root, "sounds")?;
    let list = sounds
        .items()
        .ok_or_else(|| fault(sounds, Problem::NotA("sounds", "a list in square brackets")))?;
    let mut is_taken = [false; MAX_LAYERS];
    for (index, object) in list.enumerate() {
        if index == MAX_LAYERS {
            return Err(fault(object, Problem::TooManySounds));
        }
        start_sound(object, index, &mut is_taken, send)?;
    }
    Ok(seed)
}

/// Comes first, because a file in a newer format may have names that are not known here.
fn check_format(root: Value<'_>) -> Result<(), SceneError> {
    let mut members = root.members().ok_or_else(|| not_an_object(root, "a scene"))?;
    let format = members.find(|(name, _)| name.says("format")).map(|(_, value)| value);
    let format = required(format, root, "format")?;
    if format.says(FORMAT) {
        return Ok(());
    }
    let found = string(format, "format")?;
    Err(fault(format, Problem::WrongFormat(Excerpt::of(found))))
}

/// Starts one sound and puts it in its place. `index` is where it stands in the list.
fn start_sound(
    object: Value<'_>,
    index: usize,
    is_taken: &mut [bool; MAX_LAYERS],
    send: Send<'_>,
) -> Result<(), SceneError> {
    const OTHERS: [&str; 3] = ["sound", "layer", "level"];
    // One list of names for every sound. Which settings this one has comes after.
    const COUNT: usize = Setting::ALL.len() + OTHERS.len();
    let names: [&str; COUNT] = from_fn(|index| match Setting::ALL.get(index) {
        Some(setting) => setting.name(),
        None => OTHERS[index - Setting::ALL.len()],
    });
    let mut values = values_of(object, "a sound", names)?;
    let [.., name, layer, level] = values;

    let mut sound = sound_called(required(name, object, "sound")?)?;
    let layer = match layer {
        Some(layer) => whole_number(layer, "layer", MAX_LAYERS as u64 - 1)? as usize,
        None => index,
    };
    if replace(&mut is_taken[layer], true) {
        return Err(fault(object, Problem::LayerTaken(layer)));
    }

    for (setting, _) in sound.settings() {
        // Taken out, so that only settings for its place are left.
        let value = required(values[setting as usize].take(), object, setting.name())?;
        let number = number(value, setting.name())?;
        // Only to see if it is in range. It is set as the sound starts.
        Command::Set { layer, setting, value: number }.check().map_err(refused(value))?;
        sound.set(setting, number);
    }
    let level_at = required(level, object, "level")?;
    let level = number(level_at, "level")?;
    send(Command::Start { layer, sound, level }).map_err(refused(level_at))?;

    for (setting, value) in Setting::ALL.into_iter().zip(values) {
        let Some(value) = value else { continue };
        if !sound.can_be_placed_by(setting) {
            return Err(fault(value, Problem::NoSuchSetting(sound.name(), setting.name())));
        }
        let number = number(value, setting.name())?;
        // A new layer has them all at 0. To set one again would start a glide, and round its
        // first samples a little differently from a file that leaves it out.
        if number != 0.0 {
            send(Command::Set { layer, setting, value: number }).map_err(refused(value))?;
        }
    }
    Ok(())
}

/// The sound with this name, with each of its settings still at 0.
fn sound_called(name: Value<'_>) -> Result<Sound, SceneError> {
    let written = string(name, "sound")?;
    let mut sounds = Sound::ALL.into_iter();
    sounds
        .find(|sound| name.says(sound.name()))
        .ok_or_else(|| fault(name, Problem::NoSuchSound(Excerpt::of(written))))
}

/// The value of each of `names` in this object, which can have no others.
fn values_of<'a, const COUNT: usize>(
    object: Value<'a>,
    what: &'static str,
    names: [&'static str; COUNT],
) -> Result<[Option<Value<'a>>; COUNT], SceneError> {
    let mut values = [None; COUNT];
    for (name, value) in object.members().ok_or_else(|| not_an_object(object, what))? {
        let Some(index) = names.iter().position(|known| name.says(known)) else {
            let written = name.string().unwrap_or_default();
            return Err(fault(name, Problem::Unknown(Excerpt::of(written))));
        };
        if values[index].replace(value).is_some() {
            return Err(fault(name, Problem::Repeated(names[index])));
        }
    }
    Ok(values)
}

fn required<'a>(
    value: Option<Value<'a>>,
    object: Value<'a>,
    name: &'static str,
) -> Result<Value<'a>, SceneError> {
    value.ok_or_else(|| fault(object, Problem::Missing(name)))
}

/// The text between the quotes, as it was written.
fn string<'a>(value: Value<'a>, name: &'static str) -> Result<&'a str, SceneError> {
    value.string().ok_or_else(|| fault(value, Problem::NotA(name, "in double quotes")))
}

/// Rounds in two steps, as Python and JavaScript do, so that all of them agree.
fn number(value: Value<'_>, name: &'static str) -> Result<f32, SceneError> {
    let number = value.number();
    number.map(|number| number as f32).ok_or_else(|| fault(value, Problem::NotA(name, "a number")))
}

fn whole_number(value: Value<'_>, name: &'static str, highest: u64) -> Result<u64, SceneError> {
    value
        .number()
        .filter(|number| {
            (0.0..=highest as f64).contains(number) && *number as u64 as f64 == *number
        })
        .map(|number| number as u64)
        .ok_or_else(|| fault(value, Problem::NotWhole(name, highest)))
}

/// Puts the line of `value` in front of the reason that a command was refused.
fn refused(value: Value<'_>) -> impl Fn(CommandError) -> SceneError {
    move |error| fault(value, Problem::Refused(error))
}

fn not_an_object(value: Value<'_>, what: &'static str) -> SceneError {
    fault(value, Problem::NotA(what, "in braces, like { this }"))
}

fn fault(value: Value<'_>, problem: Problem) -> SceneError {
    SceneError { line: value.line(), problem }
}
