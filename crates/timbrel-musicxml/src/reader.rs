//! Reads sheet music.
//!
//! First each measure of each part is read as it is written, then the measures are put in the
//! order in which they are played, and then notes that are tied become one.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::rc::Rc;

use roxmltree::{Document, Node, ParsingOptions};
use timbrel_notes::{
    LONGEST_FILE, LONGEST_IN_BEATS, Loudness, MOST_NOTES, Note, Part, Song, TempoChange,
};

use crate::instruments::{Kit, closest, kit_for, named};
use crate::left_out::LeftOut;
use crate::repeats::{Signs, unfold};
use crate::tones::Tone;
use crate::{TICKS, beats};

/// More than in any score. A few signs can ask for a great many repeats.
const MOST_MEASURES: usize = 20_000;

/// How often a repeat with brackets can go around.
const MOST_ROUNDS: usize = 100;

/// Each part plays on a layer of its own, and no engine has more of those.
const MOST_PARTS: usize = 64;

/// How many letters there can be in a word, or in the name of a voice or a slur.
const LONGEST_NAME: usize = 200;

const MOST_TICKS: i64 = LONGEST_IN_BEATS as i64 * TICKS;

/// Beats in a minute, if the sheet does not say.
const USUAL_TEMPO: f64 = 120.0;

/// A song from sheet music.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadScore {
    /// What a [`Player`](timbrel_notes::Player) can play.
    pub song: Song,
    /// What the sheet says that the song does not, one thing to a line.
    pub left_out: Vec<String>,
}

/// Why a file could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadError(String);

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ReadError {}

/// One note of one measure, with times in ticks from the start of the measure, and later from the
/// start of the song.
#[derive(Clone, Debug)]
struct Written {
    start: i64,
    length: i64,
    voice: String,
    pitch: String,
    /// Whether it is held into another note, and whether it holds one before it.
    ties: (bool, bool),
    slurs: Vec<(String, bool)>,
    staccato: bool,
    tenuto: bool,
    accent: bool,
    word: String,
}

/// A mark that holds for all that comes after it.
#[derive(Clone, Debug)]
struct Mark<T> {
    at: i64,
    /// The one that it is for, or all of them.
    voice: Option<String>,
    what: T,
}

#[derive(Clone, Default)]
struct Measure {
    length: i64,
    notes: Vec<Written>,
    loudness: Vec<Mark<Loudness>>,
    accents: Vec<i64>,
    tempos: Vec<(i64, f64)>,
    signs: Signs,
}

/// Turns a file of sheet music into a song.
///
/// # Errors
///
/// If the file is not MusicXML with its measures inside parts, or if there is nothing in it that
/// can be played.
pub fn read(xml: &str) -> Result<ReadScore, ReadError> {
    let fail = |why: &str| Err(ReadError(why.into()));
    if xml.len() > LONGEST_FILE {
        return fail("a file can have at most 16 megabytes");
    }
    if xml.starts_with("PK") {
        return fail("this is a compressed file. Save it as uncompressed MusicXML");
    }
    // A few of these can stand for gigabytes, and no sheet music needs them.
    if xml.contains("<!ENTITY") {
        return fail("it defines entities, which are not read. Save it again from a music program");
    }
    // Every such file names its type at the top, which counts as a DTD.
    let options = ParsingOptions { allow_dtd: true, ..ParsingOptions::default() };
    let document = Document::parse_with_options(xml.trim_start_matches('\u{feff}'), options)
        .map_err(|error| ReadError(error.to_string()))?;
    let score = document.root_element();
    match score.tag_name().name() {
        "score-partwise" => {}
        "score-timewise" => {
            return fail("the parts are inside the measures. Save it as score-partwise");
        }
        other => return Err(ReadError(format!("this is {other:?}, and not a score in MusicXML"))),
    }

    let mut left_out = LeftOut::default();
    if children(score, "part").nth(MOST_PARTS).is_some() {
        return fail("it has more than 64 parts");
    }
    let drums = drums_of(score);
    let parts: Vec<Vec<Measure>> = children(score, "part")
        .enumerate()
        .map(|(index, part)| {
            let kit = kit_for(&name_of(listed(score, part)));
            PartReader::new(index, kit, &drums, &mut left_out).read(part)
        })
        .collect();

    // A measure is as long as its longest part.
    let count = parts.iter().map(Vec::len).max().unwrap_or(0);
    let mut lengths = vec![0; count];
    let mut signs = vec![Signs::default(); count];
    for (index, measure) in parts.iter().flat_map(|part| part.iter().enumerate()) {
        lengths[index] = measure.length.max(lengths[index]);
        let Signs { starts_repeat, times, endings } = &mut signs[index];
        *starts_repeat |= measure.signs.starts_repeat;
        *times = (*times).max(measure.signs.times);
        if endings.is_none() {
            endings.clone_from(&measure.signs.endings);
        }
    }
    let too_long = "with its repeats, it is longer than a song can be, which is 100,000 notes and \
                    marks, 100,000 beats or 20,000 measures";
    let order = unfold(&signs, MOST_MEASURES + 1);
    if order.len() > MOST_MEASURES {
        return fail(too_long);
    }

    let mut tempos = Vec::new();
    let mut played = Vec::new();
    let mut count = 0;
    let end: i64 = order.iter().map(|which| lengths[*which]).fold(0, i64::saturating_add);
    if end > MOST_TICKS {
        return fail(too_long);
    }
    for (index, measures) in parts.iter().enumerate() {
        let (mut notes, mut marks, mut accents) = (Vec::new(), Vec::new(), BTreeSet::new());
        let mut start = 0;
        for &which in &order {
            // Some parts have fewer measures than others, and rest until a repeat goes back.
            let Some(measure) = measures.get(which) else {
                start += lengths[which];
                continue;
            };
            let marks_count = measure.loudness.len() + measure.accents.len() + measure.tempos.len();
            count += measure.notes.len() + marks_count;
            if count > MOST_NOTES {
                return fail(too_long);
            }
            notes.extend(
                measure
                    .notes
                    .iter()
                    .cloned()
                    .map(|note| Written { start: start + note.start, ..note }),
            );
            marks.extend(
                measure.loudness.iter().cloned().map(|mark| Mark { at: start + mark.at, ..mark }),
            );
            accents.extend(measure.accents.iter().map(|at| start + at));
            tempos.extend(measure.tempos.iter().map(|(at, tempo)| (start + at, *tempo)));
            start += lengths[which];
        }
        let notes = song_notes(notes, marks, &accents);
        if notes.is_empty() {
            left_out.remark(format!("part {}: it has no notes to play", index + 1));
            continue;
        }
        played.push(Part { notes, ..part_of(score, index, &mut left_out) });
    }
    if played.is_empty() {
        return fail("there are no notes to play");
    }
    left_out.remark(
        "how the page looks, such as stems, clefs, keys, bar lines, brackets and pictures".into(),
    );
    if child(score, "identification").is_some() || child(score, "credit").is_some() {
        left_out.remark("who wrote it, and what else is printed around the music".into());
    }

    tempos.retain(|(at, _)| *at < end);
    let (tempo, tempo_changes) = tempos_of(tempos, &mut left_out);
    let title = ["work", "movement-title"].iter().find_map(|name| child(score, name));
    let title = title.map(|title| text_of(child(title, "work-title").unwrap_or(title)));
    let song = Song {
        format: timbrel_notes::FORMAT.into(),
        title: title.unwrap_or_default(),
        tempo,
        tempo_changes,
        parts: played,
    };
    // Such as a note that goes on past the last beat that a song can have.
    song.check().map_err(|error| ReadError(error.to_string()))?;
    Ok(ReadScore { song, left_out: left_out.into_lines() })
}

/// The first tempo, and where it changes.
fn tempos_of(mut tempos: Vec<(i64, f64)>, left_out: &mut LeftOut) -> (f64, Vec<TempoChange>) {
    tempos.sort_by_key(|(at, _)| *at);
    let mut changes: Vec<TempoChange> = Vec::new();
    let mut tempo = None;
    for (at, new) in tempos {
        if at == 0 {
            tempo = Some(new);
        } else if changes.last().map(|last| last.tempo).or(tempo) != Some(new) {
            // Of two for the same beat, the last counts.
            if changes.last().is_some_and(|last| last.at == beats(at)) {
                changes.pop();
            }
            changes.push(TempoChange { at: beats(at), tempo: new });
        }
    }
    let tempo = tempo.unwrap_or_else(|| {
        left_out.remark(
            "the sheet names no tempo to begin with, so it is 120 beats in a minute".into(),
        );
        USUAL_TEMPO
    });
    (tempo, changes)
}

/// What the list of parts says about this one.
fn listed<'a>(score: Node<'a, 'a>, part: Node<'a, 'a>) -> Option<Node<'a, 'a>> {
    let id = part.attribute("id").unwrap_or_default();
    children(child(score, "part-list")?, "score-part")
        .find(|listed| listed.attribute("id") == Some(id))
}

fn name_of(listed: Option<Node<'_, '_>>) -> String {
    listed.and_then(|listed| descendant(listed, "part-name")).map(text_of).unwrap_or_default()
}

/// Which sound plays a part, how loud and from where. Its notes are still missing.
fn part_of(score: Node<'_, '_>, index: usize, left_out: &mut LeftOut) -> Part {
    let part = children(score, "part").nth(index);
    let listed = part.and_then(|part| listed(score, part));
    let find = |name: &str| listed.and_then(|listed| descendant(listed, name));
    let name = name_of(listed);
    let names = [Some(name.clone()), find("instrument-name").map(text_of)];
    let own = find("virtual-library").filter(|library| text_of(*library) == "timbrel");
    let own = own.and_then(|_| find("virtual-name")).map(text_of);
    let has_drums = part.is_some_and(|part| descendant(part, "unpitched").is_some());
    let program = find("midi-program").and_then(number_in).map(|program| program as usize);

    let sound = own.or_else(|| {
        if has_drums {
            return Some(kit_for(&name).sound.into());
        }
        let mut names = names.iter().flatten();
        let exact = names.clone().find_map(|name| named(name));
        exact.map(str::to_owned).or_else(|| {
            let sound = names.find_map(|name| closest(name, None)).or_else(|| closest("", program));
            left_out.remark(format!(
                "part {}: {} plays {name:?}, because it is the closest",
                index + 1,
                sound.unwrap_or("piano").replace('_', " "),
            ));
            sound.map(str::to_owned)
        })
    });

    let level = find("volume").and_then(number_in).map_or(0.8, |volume| volume / 100.0);
    let pan = find("pan").and_then(number_in).unwrap_or(0.0) / 90.0;
    let mut settings = BTreeMap::new();
    if pan != 0.0 {
        settings.insert("pan".into(), rounded(pan.clamp(-1.0, 1.0)));
    }
    Part {
        sound: sound.unwrap_or_else(|| "piano".into()),
        settings,
        level: rounded(level.clamp(0.0, 1.0)),
        notes: Vec::new(),
    }
}

fn rounded(number: f64) -> f32 {
    ((number * 1_000.0).round() / 1_000.0) as f32
}

/// Joins what is tied, and writes the notes one voice after the other.
fn song_notes(
    mut written: Vec<Written>,
    mut marks: Vec<Mark<Loudness>>,
    accents: &BTreeSet<i64>,
) -> Vec<Note> {
    marks.sort_by_key(|mark| mark.at);
    written.sort_by(|one, other| (&one.voice, one.start).cmp(&(&other.voice, other.start)));

    // Slurs that have begun, each with its voices, and how many each voice is under. A note is
    // slurred if one goes on after it.
    let mut open: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut slurs_over: BTreeMap<String, usize> = BTreeMap::new();
    let mut slurred: Vec<(Written, bool)> = Vec::new();
    let mut index = 0;
    while index < written.len() {
        // All that starts together in this voice is one chord.
        let first = &written[index];
        let chord = written[index..]
            .iter()
            .take_while(|note| note.voice == first.voice && note.start == first.start)
            .count();
        let chord = &written[index..index + chord];
        for (number, starts) in chord.iter().flat_map(|note| &note.slurs) {
            if !starts {
                for voice in open.remove(number).unwrap_or_default() {
                    slurs_over.entry(voice).and_modify(|count| *count -= 1);
                }
            }
        }
        for note in chord {
            for (number, _) in note.slurs.iter().filter(|(_, starts)| *starts) {
                if open.entry(number.clone()).or_default().insert(note.voice.clone()) {
                    *slurs_over.entry(note.voice.clone()).or_default() += 1;
                }
            }
        }
        let is_slurred = slurs_over.get(&first.voice).is_some_and(|count| *count > 0);
        slurred.extend(chord.iter().map(|note| (note.clone(), is_slurred)));
        index += chord.len();
    }

    // The marks for each voice, and those for all, by their number in the order of time.
    let mut marks_for: BTreeMap<Option<&str>, Vec<usize>> = BTreeMap::new();
    for (number, mark) in marks.iter().enumerate() {
        marks_for.entry(mark.voice.as_deref()).or_default().push(number);
    }
    let loudness_at = |note: &Written| {
        let last = |voice: Option<&str>| {
            let numbers = marks_for.get(&voice)?;
            let before = numbers.partition_point(|number| marks[*number].at <= note.start);
            numbers[..before].last().copied()
        };
        let number = last(None).max(last(Some(&note.voice)));
        number.map_or(Loudness::Mf, |number| marks[number].what)
    };

    let mut notes: Vec<Note> = Vec::new();
    // Where the note before this one started and ended, and how loud it was.
    let (mut started, mut end, mut loudness) = (-1, 0, Loudness::Mf);
    let mut voice = None;
    for (note, slur) in joined(slurred) {
        let is_same_voice = voice.as_ref() == Some(&note.voice);
        let now = loudness_at(&note);
        let next = Note {
            pitch: note.pitch,
            beats: beats(note.length),
            at: None,
            loudness: (now != loudness).then_some(now),
            slur,
            staccato: note.staccato,
            tenuto: note.tenuto,
            accent: note.accent || accents.contains(&note.start),
            phrase: false,
            word: note.word,
        };
        let is_chord = is_same_voice && note.start == started && note.start + note.length == end;
        if let Some(last) = notes.last_mut().filter(|_| is_chord) {
            last.pitch = format!("{} {}", last.pitch, next.pitch);
            last.staccato |= next.staccato;
            last.tenuto |= next.tenuto;
            last.accent |= next.accent;
            if last.word.is_empty() {
                last.word = next.word;
            }
            continue;
        }
        let mut next = next;
        if note.start > end {
            let rest = Note { beats: beats(note.start - end), ..Note::rest() };
            notes.push(rest);
        } else if note.start < end {
            next.at = Some(beats(note.start));
        }
        notes.push(next);
        (started, end, loudness) = (note.start, note.start + note.length, now);
        voice = Some(note.voice);
    }
    notes
}

/// Makes one note of those that are tied, and keeps the order. A tie can lead to another voice.
fn joined(mut notes: Vec<(Written, bool)>) -> Vec<(Written, bool)> {
    let mut in_time: Vec<usize> = (0..notes.len()).collect();
    in_time.sort_by_key(|at| notes[*at].0.start);
    // The notes that are held on, by their pitch and where they end.
    let mut held: BTreeMap<(String, i64), Vec<usize>> = BTreeMap::new();
    let mut is_joined = vec![false; notes.len()];
    for at in in_time {
        let (note, is_slurred) = notes[at].clone();
        let mut first = at;
        if note.ties.1
            && let Some(others) = held.get_mut(&(note.pitch.clone(), note.start))
        {
            // The one in its own voice, if there is one.
            let own = others.iter().position(|other| notes[*other].0.voice == note.voice);
            if !others.is_empty() {
                first = others.remove(own.unwrap_or(0));
                notes[first].0.length += note.length;
                notes[first].1 = is_slurred;
                is_joined[at] = true;
            }
        }
        if note.ties.0 {
            held.entry((note.pitch, note.start + note.length)).or_default().push(first);
        }
    }
    let mut is_joined = is_joined.into_iter();
    notes.retain(|_| !is_joined.next().unwrap_or(false));
    notes
}

/// The MIDI number of each instrument that has one, for drums.
fn drums_of(score: Node<'_, '_>) -> BTreeMap<String, usize> {
    let listed = child(score, "part-list").into_iter().flat_map(|list| list.descendants());
    let instruments = listed.filter(|node| node.has_tag_name("midi-instrument"));
    instruments
        .filter_map(|instrument| {
            let key = child(instrument, "midi-unpitched").and_then(number_in)?;
            Some((instrument.attribute("id")?.to_owned(), key as usize))
        })
        .collect()
}

/// Reads the measures of one part, as they are written.
struct PartReader<'a> {
    index: usize,
    left_out: &'a mut LeftOut,
    /// How many of the file's units make a beat.
    divisions: f64,
    /// How many letters and how many half steps higher it sounds than it is written.
    transposed: (i32, f64),
    /// What plays the notes without a pitch.
    kit: &'static Kit,
    /// The MIDI number of each instrument that has one, for drums.
    drums: &'a BTreeMap<String, usize>,
    /// The bracket that goes on into the next measure.
    endings: Option<Rc<BTreeSet<usize>>>,
    measure: String,
}

impl<'a> PartReader<'a> {
    fn new(
        index: usize,
        kit: &'static Kit,
        drums: &'a BTreeMap<String, usize>,
        left_out: &'a mut LeftOut,
    ) -> Self {
        Self {
            index,
            left_out,
            divisions: 1.0,
            transposed: (0, 0.0),
            kit,
            drums,
            endings: None,
            measure: String::new(),
        }
    }

    fn read(mut self, part: Node<'_, '_>) -> Vec<Measure> {
        children(part, "measure").map(|measure| self.read_measure(measure)).collect()
    }

    fn skip(&mut self, what: &str) {
        let (index, measure) = (self.index + 1, &self.measure);
        self.left_out.add(what, || format!("part {index}, measure {measure}"));
    }

    fn ticks(&self, node: Node<'_, '_>) -> i64 {
        let duration = child(node, "duration").and_then(number_in).unwrap_or(0.0).max(0.0);
        (duration / self.divisions * TICKS as f64).round().min(MOST_TICKS as f64) as i64
    }

    fn read_measure(&mut self, node: Node<'_, '_>) -> Measure {
        self.measure = node.attribute("number").unwrap_or("?").into();
        let mut measure = Measure::default();
        // Where the next note starts, and where the last one did, for the rest of its chord.
        let (mut now, mut before) = (0, 0);
        for item in elements(node) {
            match item.tag_name().name() {
                "note" => {
                    let is_chord = child(item, "chord").is_some();
                    let start = if is_chord { before } else { now };
                    if let Some(mut note) = self.read_note(item, start, &mut measure) {
                        let chord = measure.notes.iter().rev();
                        let mut chord = chord.take_while(|other| other.start == start);
                        let has_word =
                            chord.any(|other| other.voice == note.voice && !other.word.is_empty());
                        if is_chord && has_word && !note.word.is_empty() {
                            self.skip("a second word on a chord");
                            note.word.clear();
                        }
                        measure.notes.push(note);
                    }
                    let is_silent = child(item, "grace").is_some();
                    if !is_chord && !is_silent {
                        (before, now) = (now, now + self.ticks(item));
                    }
                }
                "backup" => now = (now - self.ticks(item)).max(0),
                "forward" => now += self.ticks(item),
                "attributes" => self.read_attributes(item),
                "direction" => self.read_direction(item, now, &mut measure),
                "sound" => self.read_sound(item, now, &mut measure),
                "barline" => self.read_barline(item, &mut measure.signs),
                "print" | "bookmark" | "link" => {}
                "harmony" => self.skip("the name of a chord"),
                "figured-bass" => self.skip("figured bass"),
                other => self.skip(&format!("{other:?}")),
            }
            now = now.min(MOST_TICKS);
            measure.length = measure.length.max(now);
        }
        if let Some(rounds) = &self.endings {
            measure.signs.endings = Some(rounds.clone());
        }
        let ends = |barline: Node<'_, '_>| {
            child(barline, "ending")
                .and_then(|ending| ending.attribute("type"))
                .is_some_and(|kind| kind != "start")
        };
        if children(node, "barline").any(ends) {
            self.endings = None;
        }
        measure
    }

    fn read_attributes(&mut self, node: Node<'_, '_>) {
        let divisions = child(node, "divisions").and_then(number_in);
        self.divisions = divisions.filter(|divisions| *divisions > 0.0).unwrap_or(self.divisions);
        for style in children(node, "measure-style").flat_map(elements) {
            let is_repeat = ["measure-repeat", "beat-repeat"].contains(&style.tag_name().name());
            if is_repeat && style.attribute("type") == Some("start") {
                self.skip("a sign to play the same again");
            }
        }
        if let Some(transpose) = child(node, "transpose") {
            let number = |name| child(transpose, name).and_then(number_in).unwrap_or(0.0);
            let octaves = number("octave-change").clamp(-9.0, 9.0);
            self.transposed = (
                number("diatonic").clamp(-99.0, 99.0) as i32 + 7 * octaves as i32,
                number("chromatic").clamp(-99.0, 99.0) + 12.0 * octaves,
            );
            if child(transpose, "double").is_some() {
                self.skip("the same notes an octave away");
            }
        }
    }

    fn read_barline(&mut self, node: Node<'_, '_>, signs: &mut Signs) {
        if let Some(ending) =
            child(node, "ending").filter(|it| it.attribute("type") == Some("start"))
        {
            let numbers = ending.attribute("number").unwrap_or("1");
            let numbers = numbers.split([',', ' ']).filter_map(|number| number.trim().parse().ok());
            let (numbers, odd): (BTreeSet<usize>, BTreeSet<usize>) =
                numbers.partition(|number| (1..=MOST_ROUNDS).contains(number));
            if !odd.is_empty() {
                self.skip("an ending for a time around that is not from 1 to 100");
            }
            self.endings = Some(Rc::new(numbers));
        }
        if let Some(repeat) = child(node, "repeat") {
            if repeat.attribute("direction") == Some("forward") {
                signs.starts_repeat = true;
            } else {
                let times = repeat.attribute("times").and_then(|times| times.parse().ok());
                signs.times = Some(times.unwrap_or(2));
            }
        }
        for name in ["segno", "coda"] {
            if child(node, name).is_some() {
                self.skip("a jump to a segno or a coda");
            }
        }
        if child(node, "fermata").is_some() {
            self.skip("a fermata");
        }
    }

    fn read_direction(&mut self, node: Node<'_, '_>, now: i64, measure: &mut Measure) {
        let offset = child(node, "offset").and_then(number_in).unwrap_or(0.0);
        let offset = (offset / self.divisions * TICKS as f64).clamp(-1e15, 1e15) as i64;
        let at = (now + offset).max(0);
        let voice = child(node, "voice").map(|voice| shortened(&text_of(voice)));
        let sound = child(node, "sound");
        let has_tempo = sound.is_some_and(|sound| sound.attribute("tempo").is_some());
        if let Some(sound) = sound {
            self.read_sound(sound, at, measure);
        }
        for kind in children(node, "direction-type").flat_map(elements) {
            match kind.tag_name().name() {
                "dynamics" => self.read_dynamics(kind, at, voice.clone(), measure),
                "metronome" if has_tempo => {}
                "metronome" => match tempo_of(kind) {
                    Some(tempo) => self.add_tempo(tempo, at, measure),
                    None => self.skip("a tempo that compares two notes"),
                },
                "words" => {
                    let words = text_of(kind);
                    if !words.is_empty() && !has_tempo {
                        self.skip(&format!("the words {words:?}"));
                    }
                }
                "wedge" if kind.attribute("type") == Some("stop") => {}
                "wedge" => self.skip("getting louder or softer little by little"),
                "pedal" if kind.attribute("type") != Some("start") => {}
                "pedal" => self.skip("a pedal"),
                "segno" | "coda" => self.skip("a jump to a segno or a coda"),
                "rehearsal" => self.skip("a rehearsal mark"),
                // The notes under it have the pitch that they sound at.
                "octave-shift" => {}
                "bracket" | "dashes" | "image" => {}
                other => self.skip(&other.replace('-', " ")),
            }
        }
    }

    fn read_sound(&mut self, node: Node<'_, '_>, at: i64, measure: &mut Measure) {
        if let Some(tempo) = node.attribute("tempo").and_then(|tempo| tempo.trim().parse().ok()) {
            self.add_tempo(tempo, at, measure);
        }
        let jumps = ["dacapo", "dalsegno", "tocoda", "fine"];
        if jumps.iter().any(|name| node.has_attribute(*name)) {
            self.skip("a jump to a segno or a coda");
        }
        if node.has_attribute("forward-repeat") {
            self.skip("a repeat without its sign");
        }
        if ["damper-pedal", "soft-pedal", "sostenuto-pedal"]
            .iter()
            .any(|it| node.has_attribute(*it))
        {
            self.skip("a pedal");
        }
        for (name, what) in [
            ("swing", "swing"),
            ("instrument-change", "a change of instrument"),
            ("midi-instrument", "a change of instrument"),
        ] {
            if child(node, name).is_some() {
                self.skip(what);
            }
        }
        if node.has_attribute("pizzicato") {
            self.skip("plucked strings");
        }
    }

    fn add_tempo(&mut self, tempo: f64, at: i64, measure: &mut Measure) {
        if (10.0..=1_000.0).contains(&tempo) {
            measure.tempos.push((at, tempo));
        } else {
            self.skip("a tempo that is not from 10 to 1,000");
        }
    }

    fn read_dynamics(
        &mut self,
        node: Node<'_, '_>,
        at: i64,
        voice: Option<String>,
        measure: &mut Measure,
    ) {
        for mark in elements(node) {
            let name = mark.tag_name().name();
            let loudness = match name {
                "ppp" | "pppp" | "ppppp" | "pppppp" => Loudness::Ppp,
                "pp" => Loudness::Pp,
                "p" => Loudness::P,
                "mp" => Loudness::Mp,
                "mf" => Loudness::Mf,
                "f" => Loudness::F,
                "ff" => Loudness::Ff,
                "fff" | "ffff" | "fffff" | "ffffff" => Loudness::Fff,
                "sf" | "sfz" | "sffz" | "fz" | "rf" | "rfz" => {
                    measure.accents.push(at);
                    continue;
                }
                other => {
                    self.skip(&format!("the mark {other:?}"));
                    continue;
                }
            };
            if name.len() > 3 {
                self.skip("a mark past ppp or fff, which is as far as it goes");
            }
            measure.loudness.push(Mark { at, voice: voice.clone(), what: loudness });
        }
    }

    fn read_note(
        &mut self,
        node: Node<'_, '_>,
        start: i64,
        measure: &mut Measure,
    ) -> Option<Written> {
        if child(node, "grace").is_some() {
            self.skip("a grace note");
            return None;
        }
        if child(node, "cue").is_some() {
            self.skip("a cue note");
            return None;
        }
        let voice =
            child(node, "voice").map(|voice| shortened(&text_of(voice))).unwrap_or_default();
        let mut note = Written {
            start,
            length: self.ticks(node),
            voice,
            pitch: String::new(),
            ties: (false, false),
            slurs: Vec::new(),
            staccato: false,
            tenuto: false,
            accent: false,
            word: String::new(),
        };
        // A rest can have some too, such as a fermata.
        for notation in children(node, "notations").flat_map(elements) {
            self.read_notation(notation, &mut note, measure);
        }
        if child(node, "rest").is_some() {
            if child(node, "lyric").is_some() {
                self.skip("a word on a rest");
            }
            return None;
        }
        note.pitch = self.pitch_of(node)?;
        if note.length == 0 {
            self.skip("a note with no length");
            return None;
        }
        for tie in children(node, "tie") {
            match tie.attribute("type") {
                Some("start") => note.ties.0 = true,
                _ => note.ties.1 = true,
            }
        }
        for (index, lyric) in children(node, "lyric").enumerate() {
            if index > 0 {
                self.skip("the words of another verse");
                continue;
            }
            let words: Vec<_> = children(lyric, "text").map(text_of).collect();
            let goes_on = matches!(
                children(lyric, "syllabic").last().map(text_of).as_deref(),
                Some("begin" | "middle")
            );
            let word = words.join(" ");
            note.word = shortened(&word);
            if note.word.len() < word.len() {
                self.skip("the end of a very long word");
            }
            if goes_on {
                note.word.push('-');
            }
        }
        Some(note)
    }

    fn pitch_of(&mut self, node: Node<'_, '_>) -> Option<String> {
        if child(node, "unpitched").is_some() {
            let id = child(node, "instrument").and_then(|instrument| instrument.attribute("id"));
            let number = id.and_then(|id| self.drums.get(id)).copied();
            // MusicXML counts these from 1.
            let (key, is_known) =
                self.kit.key_of(number.map_or(0, |number| number.saturating_sub(1)));
            if !is_known {
                self.skip("a drum that there is none like, so the snare plays it");
            }
            return Some(key.into());
        }
        let pitch = child(node, "pitch");
        let number = |name| pitch.and_then(|pitch| child(pitch, name)).and_then(number_in);
        let step = pitch.and_then(|pitch| child(pitch, "step")).map(text_of);
        let tone = step.zip(number("octave")).and_then(|(step, octave)| {
            Tone::new(&step, number("alter").unwrap_or(0.0), octave as i32)
        });
        let (letters, half_steps) = self.transposed;
        let pitch = tone.map(|tone| tone.transposed(letters, half_steps).to_song());
        let pitch = pitch.filter(|pitch| timbrel_notes::is_pitch(pitch));
        if pitch.is_none() {
            self.skip("a note whose pitch cannot be played");
        }
        pitch
    }

    fn read_notation(&mut self, node: Node<'_, '_>, note: &mut Written, measure: &mut Measure) {
        match node.tag_name().name() {
            "slur" => {
                let number = shortened(node.attribute("number").unwrap_or("1"));
                match node.attribute("type") {
                    Some("start") => note.slurs.push((number, true)),
                    Some("stop") => note.slurs.push((number, false)),
                    _ => {}
                }
            }
            "articulations" => {
                for mark in elements(node) {
                    match mark.tag_name().name() {
                        "staccato" | "staccatissimo" | "spiccato" => note.staccato = true,
                        "tenuto" => note.tenuto = true,
                        "detached-legato" => (note.staccato, note.tenuto) = (true, true),
                        "accent" | "strong-accent" | "stress" => note.accent = true,
                        other => self.skip(&with_article(other)),
                    }
                }
            }
            "dynamics" => self.read_dynamics(node, note.start, None, measure),
            "ornaments" | "technical" => {
                for mark in elements(node) {
                    self.skip(&with_article(mark.tag_name().name()));
                }
            }
            // The tie itself is beside the notations. These only draw.
            "tied" | "tuplet" | "footnote" | "level" => {}
            other => self.skip(&with_article(other)),
        }
    }
}

/// The first letters of a text, because it can come again with each repeat.
fn shortened(text: &str) -> String {
    text.chars().take(LONGEST_NAME).collect()
}

/// Such as `a trill mark`, from the name of an element.
fn with_article(name: &str) -> String {
    let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
    format!("{article} {}", name.replace('-', " "))
}

/// Beats in a minute, from a note and how many of it there are.
fn tempo_of(metronome: Node<'_, '_>) -> Option<f64> {
    let per_minute = child(metronome, "per-minute").and_then(number_in)?;
    let unit = match text_of(child(metronome, "beat-unit")?).as_str() {
        "whole" => 4.0,
        "half" => 2.0,
        "quarter" => 1.0,
        "eighth" => 0.5,
        "16th" => 0.25,
        _ => return None,
    };
    let dots = children(metronome, "beat-unit-dot").count().min(4) as i32;
    Some(per_minute * unit * (2.0 - 0.5_f64.powi(dots)))
}

fn elements<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(Node::is_element)
}

fn children<'a, 'i>(node: Node<'a, 'i>, name: &str) -> impl Iterator<Item = Node<'a, 'i>> {
    elements(node).filter(move |child| child.tag_name().name() == name)
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    elements(node).find(|child| child.tag_name().name() == name)
}

fn descendant<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.descendants().find(|child| child.tag_name().name() == name)
}

fn text_of(node: Node<'_, '_>) -> String {
    node.text().unwrap_or_default().trim().to_owned()
}

fn number_in(node: Node<'_, '_>) -> Option<f64> {
    text_of(node).parse().ok().filter(|number: &f64| number.is_finite())
}
