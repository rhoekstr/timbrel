//! Reads sound files, which say how a sound is made. `docs/SOUNDS.md` describes them.

use crate::MAX_SETTINGS;
use crate::command::NUMBERS_OF_A_NOTE;
use crate::cost::is_quick_enough;
use crate::file::{
    FileError, Problem, check_format, fault, list, not_an_object, number, required, root_of,
    string, values_of, whole_number,
};
use crate::formula::{Builder, Section, check_name};
use crate::json::Value;
use crate::name::Name;
use crate::program::{At, Head, MAX_RINGS, Movement, Op, Program, Setting, Steps};

/// The one format that can be read, and so the one to write.
const FORMAT: &str = "timbrel-sound/0.1";

/// The most voices of one kind.
const MOST_ROOM: u64 = 64;

/// The most numbers that a voice can be started with.
const MOST_INPUTS: usize = 16;

/// The most times that something can be repeated.
const MOST_REPEATS: u64 = 64;

/// The most numbers that a row can have.
const MOST_IN_A_ROW: u64 = 64;

/// Names that settings cannot have. Commands put them beside words of their own, such as `level`,
/// and Python cannot use its own words as names.
const TAKEN: [&str; 38] = [
    "pan", "echo", "loop", "level", "layer", "sound", "at", "do", "as", "assert", "async", "await",
    "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for",
    "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "pass", "raise", "return",
    "try", "while", "with", "yield", "file",
];

/// Reads a sound file into `head`, and the beginning of `ops` and `numbers`. If this fails, what
/// is left there is of no use.
pub(crate) fn read_sound(
    file: &[u8],
    head: &mut Head,
    ops: &mut [Op],
    numbers: &mut [f32],
) -> Result<(), FileError> {
    let root = root_of(file)?;
    check_format(root, "a sound file", FORMAT)?;
    let mut builder = Builder::new(head, ops, numbers);
    let names = [
        "format", "name", "about", "app", "loop", "settings", "tables", "rows", "rings", "start",
        "struck", "update", "play", "often", "note", "voices",
    ];
    let [
        _,
        name,
        about,
        _,
        can_loop,
        settings,
        tables,
        rows,
        rings,
        start,
        struck,
        update,
        play,
        often,
        note,
        voices,
    ] = values_of(root, "a sound file", names)?;
    let name = required(name, root, "name")?;
    builder.head.name = name_in(name, "name")?;
    about.map(|about| string(about, "about")).transpose()?;

    // A loop would start over without the notes that were played.
    builder.head.can_loop = note.is_none();
    if let Some(value) = can_loop {
        let can_loop = truth(value, "loop")?;
        if can_loop && note.is_some() {
            return Err(fault(value, Problem::Wrong(Name::of("loop"), "does not go with note")));
        }
        builder.head.can_loop = can_loop;
    }

    for (name, setting) in members(settings, "settings")? {
        add_setting(&mut builder, name, setting)?;
    }
    // Right after the settings, where the player looks for them.
    let note_at = note.map(|note| builder.make_room_for_note().map_err(at(note))).transpose()?;
    for (name, table) in members(tables, "tables")? {
        let text = string(name, "a name")?;
        // Checked first, because the iterator below has no way to say what is wrong.
        for value in list(table, "a table")? {
            number(value, "what is in a table")?;
        }
        let numbers = list(table, "a table")?.filter_map(|value| number(value, "").ok());
        builder.add_table(text, numbers).map_err(at(name))?;
    }
    for (name, voice) in members(voices, "voices")? {
        introduce_voice(&mut builder, name, voice)?;
    }

    builder.head.sound.can_be_struck = struck.is_some();
    let note = note.zip(note_at);
    let lists = Lists { rows, rings, start, struck, update, play, often, note };
    read_lists(&mut builder, lists)?;
    let play = required(play, root, "play")?;
    builder.finish_play().map_err(at(play))?;
    builder.finish_owner().map_err(at(root))?;
    for (index, (_, voice)) in members(voices, "voices")?.enumerate() {
        read_voice(&mut builder, index, voice)?;
    }
    builder.finish().map_err(at(root))?;
    let (op_count, number_count) = (head.op_count as usize, head.number_count as usize);
    let program = Program { head, ops: &ops[..op_count], numbers: &numbers[..number_count] };
    if is_quick_enough(program) {
        Ok(())
    } else {
        Err(FileError::at_first_line(Problem::TooMany("steps to finish in time")))
    }
}

/// What a sound and each of its voices can have.
struct Lists<'a> {
    rows: Option<Value<'a>>,
    rings: Option<Value<'a>>,
    start: Option<Value<'a>>,
    struck: Option<Value<'a>>,
    update: Option<Value<'a>>,
    play: Option<Value<'a>>,
    often: Option<Value<'a>>,
    /// Only for the sound itself, with the place of the first number of a note.
    note: Option<(Value<'a>, At)>,
}

const VOICE_NAMES: [&str; 9] =
    ["room", "with", "rows", "rings", "start", "struck", "update", "play", "often"];

/// The names and values in an object, or none if there is no object.
fn members<'a>(
    object: Option<Value<'a>>,
    what: &'static str,
) -> Result<impl Iterator<Item = (Value<'a>, Value<'a>)>, FileError> {
    let members = match object {
        Some(object) => Some(object.members().ok_or_else(|| not_an_object(object, what))?),
        None => None,
    };
    Ok(members.into_iter().flatten())
}

/// Turns a problem into an error on the line of `value`.
fn at(value: Value<'_>) -> impl Fn(Problem) -> FileError {
    move |problem| fault(value, problem)
}

fn truth(value: Value<'_>, name: &'static str) -> Result<bool, FileError> {
    value.truth().ok_or_else(|| fault(value, Problem::NotA(Name::of(name), "true or false")))
}

fn name_in(value: Value<'_>, what: &'static str) -> Result<Name, FileError> {
    let text = string(value, what)?;
    check_name(text).map_err(at(value))?;
    Ok(Name::of(text))
}

fn add_setting<'t>(
    builder: &mut Builder<'t, '_>,
    name: Value<'t>,
    setting: Value<'t>,
) -> Result<(), FileError> {
    let text = string(name, "a name")?;
    let known_as = name_in(name, "a name")?;
    if TAKEN.contains(&text) {
        return Err(fault(name, Problem::Wrong(Name::of(text), "already means something")));
    }
    let names = ["from", "to", "usual", "at_once", "about"];
    let [from, to, usual, at_once, about] = values_of(setting, "a setting", names)?;
    about.map(|about| string(about, "about")).transpose()?;
    // Whole, so that a message can print the range as it is.
    let limit = |value, name| {
        let value = required(value, setting, name)?;
        let limit = number(value, name)?;
        let is_whole = limit.abs() <= 1_000_000.0 && limit as i32 as f32 == limit;
        if is_whole {
            Ok(limit)
        } else {
            Err(fault(value, Problem::NotA(Name::of(name), "a whole number, up to a million")))
        }
    };
    let (from, to) = (limit(from, "from")?, limit(to, "to")?);
    if from >= to {
        return Err(fault(setting, Problem::Expected("\"to\" to be more than \"from\"")));
    }
    let value = required(usual, setting, "usual")?;
    let usual = number(value, "usual")?;
    if !(from..=to).contains(&usual) {
        return Err(fault(value, Problem::NotA(Name::of("usual"), "between \"from\" and \"to\"")));
    }
    let is_at_once = at_once.map_or(Ok(false), |value| truth(value, "at_once"))?;
    let movement = if is_at_once { Movement::AtOnce } else { Movement::Slowly };
    let count = builder.head.setting_count as usize;
    if count == MAX_SETTINGS {
        return Err(fault(name, Problem::TooMany("settings")));
    }
    builder.head.settings[count] = Setting { name: known_as, from, to, usual, movement };
    builder.head.setting_count += 1;
    builder.add_setting(text).map_err(at(name))
}

/// Makes a kind of voice known, so that everything can refer to it.
fn introduce_voice<'t>(
    builder: &mut Builder<'t, '_>,
    name: Value<'t>,
    voice: Value<'t>,
) -> Result<(), FileError> {
    let text = string(name, "a name")?;
    let [room, with, _, _, _, struck, ..] = values_of(voice, "a voice", VOICE_NAMES)?;
    let room = match room {
        Some(room) => whole_number(room, "room", 1, MOST_ROOM)?,
        None => 1,
    };
    if let Some(with) = with {
        for (index, input) in list(with, "with")?.enumerate() {
            string(input, "each name in with")?;
            if index == MOST_INPUTS {
                return Err(fault(input, Problem::TooMany("names")));
            }
        }
    }
    let with = with.and_then(Value::items).into_iter().flatten().filter_map(Value::string);
    builder.add_voice(text, room as u16, struck.is_some(), with).map_err(at(name))
}

fn read_voice<'t>(
    builder: &mut Builder<'t, '_>,
    index: usize,
    voice: Value<'t>,
) -> Result<(), FileError> {
    let [_, _, rows, rings, start, struck, update, play, often] =
        values_of(voice, "a voice", VOICE_NAMES)?;
    let scope = builder.enter_voice(index);
    read_lists(builder, Lists { rows, rings, start, struck, update, play, often, note: None })?;
    if let Some(play) = play {
        builder.finish_play().map_err(at(play))?;
    }
    builder.finish_owner().map_err(at(voice))?;
    builder.leave_voice(scope);
    Ok(())
}

/// Reads all the lists of the sound or of one voice, in the order that their names become known.
fn read_lists<'t>(builder: &mut Builder<'t, '_>, lists: Lists<'t>) -> Result<(), FileError> {
    let Lists { rows, rings, start, struck, update, play, often, note } = lists;
    for (name, count) in members(rows, "rows")? {
        let count = whole_number(count, "how many numbers a row has", 1, MOST_IN_A_ROW)?;
        builder.add_row(string(name, "a name")?, count as u16).map_err(at(name))?;
    }
    if let Some(rings) = rings {
        let count = whole_number(rings, "rings", 1, MAX_RINGS as u64)?;
        builder.add_rings(count as u16).map_err(at(rings))?;
    }

    let start = section(builder, Section::Start, start)?;
    let struck = section(builder, Section::Struck, struck)?;
    let update = section(builder, Section::Update, update)?;
    if let Some(often) = often {
        let [chance, stream, steps] = values_of(often, "often", ["chance", "stream", "do"])?;
        let steps = section(builder, Section::Often, Some(required(steps, often, "do")?))?;
        let chance = string(required(chance, often, "chance")?, "chance")?;
        let stream = stream.map_or(Ok("main"), |stream| string(stream, "stream"))?;
        builder.often(chance, stream, steps).map_err(at(often))?;
    }
    // Before `play`, whose names mean nothing here.
    if let Some((note, first)) = note {
        builder.head.note = Some(read_note(builder, note, first)?);
    }
    let play = section(builder, Section::Play, play)?;
    let voice = builder.own_voice();
    (voice.start, voice.struck, voice.update, voice.play) = (start, struck, update, play);
    Ok(())
}

fn section<'t>(
    builder: &mut Builder<'t, '_>,
    section: Section,
    lines: Option<Value<'t>>,
) -> Result<Steps, FileError> {
    let Some(lines) = lines else { return Ok(Steps::NONE) };
    builder.section(section, |builder| read_lines(builder, lines))
}

/// Reads what the sound does with a note, whose numbers begin at `first`.
fn read_note<'t>(
    builder: &mut Builder<'t, '_>,
    note: Value<'t>,
    first: At,
) -> Result<Steps, FileError> {
    let [with, steps] = values_of(note, "note", ["with", "do"])?;
    let steps = required(steps, note, "do")?;
    builder.section(Section::Note, |builder| {
        for (index, name) in
            with.map(|with| list(with, "with")).transpose()?.into_iter().flatten().enumerate()
        {
            if index == NUMBERS_OF_A_NOTE {
                return Err(fault(name, Problem::TooMany("names for a note")));
            }
            let text = string(name, "each name in with")?;
            builder.add_note_name(text, first.plus(index)).map_err(at(name))?;
        }
        read_lines(builder, steps)
    })
}

/// Reads a list of formulas, and of the objects that hold more of them.
fn read_lines<'t>(builder: &mut Builder<'t, '_>, lines: Value<'t>) -> Result<(), FileError> {
    for line in list(lines, "each list of formulas")? {
        if let Some(text) = line.string() {
            builder.statement(text).map_err(at(line))?;
            continue;
        }
        let names = ["when", "do", "else", "repeat", "as"];
        let [when, steps, otherwise, repeat, name] = values_of(line, "a formula", names)?;
        let steps = required(steps, line, "do")?;
        if let Some(count) = repeat {
            if when.is_some() || otherwise.is_some() {
                return Err(fault(line, Problem::Expected("either when or repeat")));
            }
            let count = whole_number(count, "repeat", 1, MOST_REPEATS)?;
            let name = string(required(name, line, "as")?, "as")?;
            builder.repeat(at(line), count as u16, name, |builder| read_lines(builder, steps))?;
            continue;
        }
        let condition = string(required(when, line, "when")?, "when")?;
        let otherwise = otherwise.map(|lines| move |builder: &mut _| read_lines(builder, lines));
        builder.when(at(line), condition, |builder| read_lines(builder, steps), otherwise)?;
    }
    Ok(())
}
