//! What scene files and sound files have in common: how to look inside one, and how to say
//! what is wrong with it.

use core::fmt;
use core::str::from_utf8;

use crate::MAX_FILE_BYTES;
use crate::json::{self, Value};
use crate::name::Name;
#[cfg(feature = "scenes")]
use crate::scene::SceneProblem;

/// Why a file could not be read, and on which line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FileError {
    line: usize,
    problem: Problem,
}

impl FileError {
    /// For a problem with the file as a whole.
    pub(crate) const fn at_first_line(problem: Problem) -> Self {
        Self { line: 1, problem }
    }

    /// Whether it would fit into an emptier engine.
    pub(crate) fn is_no_room(&self) -> bool {
        self.problem == Problem::NoRoom
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Problem {
    TooBig,
    NotText,
    /// What the file needs at this place.
    Expected(&'static str),
    /// The format it says it has, and the one that can be read.
    WrongFormat(Name, &'static str),
    Missing(Name),
    Repeated(Name),
    Unknown(Name),
    /// The name of a value, and what it has to be.
    NotA(Name, &'static str),
    /// The name of a value that must be a whole number, and the lowest and highest it can be.
    NotWhole(&'static str, u64, u64),
    /// What only a scene can have wrong with it.
    #[cfg(feature = "scenes")]
    Scene(SceneProblem),
    /// Something that is not allowed, and why.
    Wrong(Name, &'static str),
    /// What there is too much of.
    TooMany(&'static str),
    /// The other sounds take up all there is.
    NoRoom,
}

impl fmt::Display for FileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: ", self.line)?;
        match self.problem {
            Problem::TooBig => write!(formatter, "a file has at most {MAX_FILE_BYTES} bytes"),
            Problem::NotText => formatter.write_str("this is not a text file in UTF-8"),
            Problem::Expected(what) => write!(formatter, "expected {what}"),
            Problem::WrongFormat(found, format) => {
                write!(formatter, "format is \"{found}\", and only \"{format}\" can be read")
            }
            Problem::Missing(name) => write!(formatter, "{name} is missing"),
            Problem::Repeated(name) => write!(formatter, "{name} is here twice"),
            Problem::Unknown(name) => write!(formatter, "nothing here is called \"{name}\""),
            Problem::NotA(name, kind) => write!(formatter, "{name} must be {kind}"),
            Problem::NotWhole(name, lowest, highest) => {
                write!(formatter, "{name} must be a whole number from {lowest} to {highest}")
            }
            #[cfg(feature = "scenes")]
            Problem::Scene(problem) => problem.fmt(formatter),
            Problem::Wrong(name, why) => write!(formatter, "{name} {why}"),
            Problem::NoRoom => formatter.write_str("there is not enough room for this sound"),
            Problem::TooMany(things) => write!(formatter, "there are too many {things}"),
        }
    }
}

impl core::error::Error for FileError {}

/// Finds the JSON in the bytes of a file.
pub(crate) fn root_of(file: &[u8]) -> Result<Value<'_>, FileError> {
    if file.len() > MAX_FILE_BYTES {
        return Err(FileError::at_first_line(Problem::TooBig));
    }
    let text = from_utf8(file).map_err(|error| FileError {
        line: json::line_at(file, error.valid_up_to()),
        problem: Problem::NotText,
    })?;
    // Some Windows programs begin a file with this mark.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    json::read(text).map_err(|mistake| FileError {
        line: json::line_at(text.as_bytes(), mistake.at),
        problem: Problem::Expected(mistake.expected),
    })
}

/// Comes first, because a file in a newer format may have names that are not known here.
pub(crate) fn check_format(
    root: Value<'_>,
    what: &'static str,
    known: &'static str,
) -> Result<(), FileError> {
    let mut members = root.members().ok_or_else(|| not_an_object(root, what))?;
    let format = members.find(|(name, _)| name.says("format")).map(|(_, value)| value);
    let format = required(format, root, "format")?;
    if format.says(known) {
        return Ok(());
    }
    let found = name(format, "format")?;
    Err(fault(format, Problem::WrongFormat(found, known)))
}

/// The value of each of `names` in this object, which can have no others.
pub(crate) fn values_of<'a, const COUNT: usize>(
    object: Value<'a>,
    what: &'static str,
    names: [&'static str; COUNT],
) -> Result<[Option<Value<'a>>; COUNT], FileError> {
    let mut values = [None; COUNT];
    put_values(object, what, &names, &mut values)?;
    Ok(values)
}

/// Finds them. It is apart from [`values_of`] so that there is one of it, not one for each `COUNT`.
fn put_values<'a>(
    object: Value<'a>,
    what: &'static str,
    names: &[&'static str],
    values: &mut [Option<Value<'a>>],
) -> Result<(), FileError> {
    for (name, value) in object.members().ok_or_else(|| not_an_object(object, what))? {
        let written = name.letters().map_or(Name::NONE, Name::from_letters);
        let Some(index) = names.iter().position(|known| name.says(known)) else {
            return Err(fault(name, Problem::Unknown(written)));
        };
        if values[index].replace(value).is_some() {
            return Err(fault(name, Problem::Repeated(written)));
        }
    }
    Ok(())
}

pub(crate) fn required<'a>(
    value: Option<Value<'a>>,
    object: Value<'a>,
    name: &'static str,
) -> Result<Value<'a>, FileError> {
    value.ok_or_else(|| fault(object, Problem::Missing(Name::of(name))))
}

/// What a string says, or as much of it as a name can hold.
pub(crate) fn name(value: Value<'_>, what: &'static str) -> Result<Name, FileError> {
    string(value, what)?;
    Ok(value.letters().map_or(Name::NONE, Name::from_letters))
}

/// The text between the quotes, as it was written.
pub(crate) fn string<'a>(value: Value<'a>, name: &'static str) -> Result<&'a str, FileError> {
    value.string().ok_or_else(|| fault(value, Problem::NotA(Name::of(name), "in double quotes")))
}

/// Rounds in two steps, as Python and JavaScript do, so that all of them agree.
pub(crate) fn number(value: Value<'_>, name: &str) -> Result<f32, FileError> {
    let number = value.number().map(|number| number as f32).filter(|number| number.is_finite());
    number.ok_or_else(|| fault(value, Problem::NotA(Name::of(name), "a number")))
}

pub(crate) fn whole_number(
    value: Value<'_>,
    name: &'static str,
    lowest: u64,
    highest: u64,
) -> Result<u64, FileError> {
    value
        .number()
        .filter(|number| {
            (lowest as f64..=highest as f64).contains(number) && *number as u64 as f64 == *number
        })
        .map(|number| number as u64)
        .ok_or_else(|| fault(value, Problem::NotWhole(name, lowest, highest)))
}

pub(crate) fn list<'a>(
    value: Value<'a>,
    name: &'static str,
) -> Result<impl Iterator<Item = Value<'a>>, FileError> {
    value
        .items()
        .ok_or_else(|| fault(value, Problem::NotA(Name::of(name), "a list in square brackets")))
}

pub(crate) fn not_an_object(value: Value<'_>, what: &'static str) -> FileError {
    fault(value, Problem::NotA(Name::of(what), "in braces, like { this }"))
}

pub(crate) fn fault(value: Value<'_>, problem: Problem) -> FileError {
    FileError { line: value.line(), problem }
}
