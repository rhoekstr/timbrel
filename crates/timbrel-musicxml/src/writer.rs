//! Writes sheet music.
//!
//! A song says nothing of measures or keys, so the sheet has four beats to a measure and no key.

use std::fmt::Write;

use timbrel_notes::{Loudness, Note, Part, Song, SongError};

use crate::instruments::{Drum, Kit, kit_of, program_of};
use crate::left_out::LeftOut;
use crate::tones::Tone;

/// This many to a beat. Halves down to sixteenths, thirds, fifths, sevenths and hundredths come out
/// exact. For the sake of older programs, the format asks for no more than 16,383.
const DIVISIONS: i64 = 8_400;

/// Programs that read such files stop far below this.
const MOST_VOICES: usize = 64;

const MEASURE: i64 = 4 * DIVISIONS;

/// A song as sheet music.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenScore {
    /// The file, as MusicXML 4.0.
    pub xml: String,
    /// What the song says that the sheet does not, one thing to a line.
    pub left_out: Vec<String>,
}

/// One chord of a part, or a single note, with its times in divisions.
struct Chord<'a> {
    start: i64,
    end: i64,
    tones: Vec<Tone>,
    note: &'a Note,
    loudness: Loudness,
    starts_slur: bool,
    ends_slur: bool,
    is_tenuto: bool,
}

/// Turns a song into sheet music.
///
/// # Errors
///
/// If something in the song is wrong.
pub fn write(song: &Song) -> Result<WrittenScore, SongError> {
    song.check()?;
    let mut left_out = LeftOut::default();
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \
         \"http://www.musicxml.org/dtds/partwise.dtd\">\n\
         <score-partwise version=\"4.0\">\n",
    );
    if !song.title.is_empty() {
        line(
            &mut xml,
            format_args!("<work><work-title>{}</work-title></work>", escaped(&song.title)),
        );
    }
    line(&mut xml, format_args!("<part-list>"));
    for (index, part) in song.parts.iter().enumerate() {
        list_part(&mut xml, index, part, &mut left_out);
    }
    line(&mut xml, format_args!("</part-list>"));
    for (index, part) in song.parts.iter().enumerate() {
        write_part(&mut xml, index, part, song, &mut left_out);
    }
    xml.push_str("</score-partwise>\n");
    Ok(WrittenScore { xml, left_out: left_out.into_lines() })
}

fn line(xml: &mut String, text: std::fmt::Arguments<'_>) {
    // Writing into a string never fails.
    let _ = writeln!(xml, "{text}");
}

fn escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            // No others below a space may be in such a file at all.
            '\n' | '\t' => escaped.push(letter),
            _ if letter.is_control() || matches!(letter, '\u{fffe}' | '\u{ffff}') => {}
            _ => escaped.push(letter),
        }
    }
    escaped
}

/// Says who plays a part.
fn list_part(xml: &mut String, index: usize, part: &Part, left_out: &mut LeftOut) {
    let id = index + 1;
    let sound = escaped(&part.sound);
    let name = sound.replace('_', " ");
    let program = program_of(&part.sound);
    line(xml, format_args!("<score-part id=\"P{id}\"><part-name>{name}</part-name>"));
    let mut place = format!("<volume>{}</volume>", hundredths(f64::from(part.level) * 100.0));
    for (setting, value) in &part.settings {
        if setting == "pan" {
            let _ = write!(place, "<pan>{}</pan>", hundredths(f64::from(*value) * 90.0));
        } else {
            left_out.remark(format!("part {id}: the setting {setting}"));
        }
    }
    if let Some(kit) = kit_of(&part.sound) {
        list_drums(xml, id, kit, &place);
        line(xml, format_args!("</score-part>"));
        return;
    }
    let own = match program {
        Some(_) => String::new(),
        None => format!(
            "<virtual-instrument><virtual-library>timbrel</virtual-library><virtual-name>{sound}</virtual-name></virtual-instrument>"
        ),
    };
    line(
        xml,
        format_args!(
            "<score-instrument id=\"P{id}-I1\"><instrument-name>{name}</instrument-name>{own}</score-instrument>"
        ),
    );
    // The tenth channel is for drums, so the others take turns on the rest.
    let channel = [1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16][index % 15];
    let program = program.map(|program| format!("<midi-program>{program}</midi-program>"));
    let program = program.unwrap_or_default();
    line(
        xml,
        format_args!(
            "<midi-instrument id=\"P{id}-I1\"><midi-channel>{channel}</midi-channel>{program}{place}</midi-instrument></score-part>"
        ),
    );
}

/// Lists each drum of the kit as an instrument of its own.
fn list_drums(xml: &mut String, id: usize, kit: &Kit, place: &str) {
    for (number, Drum { name, .. }) in (1..).zip(&kit.drums) {
        line(
            xml,
            format_args!(
                "<score-instrument id=\"P{id}-I{number}\"><instrument-name>{name}</instrument-name></score-instrument>"
            ),
        );
    }
    for (number, drum) in (1..).zip(&kit.drums) {
        // MusicXML counts these from 1.
        let key = drum.number + 1;
        line(
            xml,
            format_args!(
                "<midi-instrument id=\"P{id}-I{number}\"><midi-channel>10</midi-channel><midi-unpitched>{key}</midi-unpitched>{place}</midi-instrument>"
            ),
        );
    }
}

fn hundredths(number: f64) -> f64 {
    (number * 100.0).round() / 100.0
}

fn divisions(beats: f64) -> i64 {
    (beats * DIVISIONS as f64).round() as i64
}

/// The notes of a part in voices, in each of which only one thing sounds at a time.
fn voices_of<'a>(index: usize, part: &'a Part, left_out: &mut LeftOut) -> Vec<Vec<Chord<'a>>> {
    let mut chords = Vec::new();
    let mut loudness = Loudness::Mf;
    for (number, (start, end, note)) in part.timed().enumerate() {
        let place = || format!("part {}, note {}", index + 1, number + 1);
        loudness = note.loudness.unwrap_or(loudness);
        if note.phrase {
            left_out.add("where a phrase starts", place);
        }
        if note.is_rest() {
            if !note.word.is_empty() {
                left_out.add("a word on a rest", place);
            }
            continue;
        }
        let tones = note.pitch.split_whitespace().filter_map(Tone::of_song);
        let (tones, odd): (Vec<_>, Vec<_>) = tones.partition(|tone| (0..=9).contains(&tone.octave));
        if !odd.is_empty() {
            left_out.add("a pitch below C0 or above B9", place);
        }
        let (start, end) = (divisions(start), divisions(end));
        if start == end {
            left_out.add("a note too short to write", place);
        } else if !tones.is_empty() {
            let exact = [note.beats, note.at.unwrap_or(0.0)];
            if exact
                .iter()
                .any(|exact| (exact - divisions(*exact) as f64 / DIVISIONS as f64).abs() > 1e-9)
            {
                left_out.add(
                    "the exact time, which is off by a ten-thousandth of a beat at most",
                    place,
                );
            }
            let [starts_slur, ends_slur, is_tenuto] = [false; 3];
            chords.push(Chord {
                start,
                end,
                tones,
                note,
                loudness,
                starts_slur,
                ends_slur,
                is_tenuto,
            });
        }
    }

    // Each goes on in the voice of the one before it in the list if it can, or in the first that
    // is free.
    let mut voices: Vec<Vec<Chord<'a>>> = Vec::new();
    let mut last = 0;
    for chord in chords {
        let is_free =
            |voice: &Vec<Chord<'_>>| voice.last().is_none_or(|before| before.end <= chord.start);
        let voice = match voices.get(last).is_some_and(is_free) {
            true => last,
            false => voices.iter().position(is_free).unwrap_or(voices.len()),
        };
        if voice == MOST_VOICES {
            left_out.add("a note under 64 others", || format!("part {}", index + 1));
            continue;
        }
        if voice == voices.len() {
            voices.push(Vec::new());
        }
        voices[voice].push(chord);
        last = voice;
    }
    for voice in &mut voices {
        let mut is_open = false;
        for at in 0..voice.len() {
            let has_next = at + 1 < voice.len();
            let is_slurred = voice[at].note.slur && has_next;
            // A slur has to lead somewhere. This holds the last note just as long.
            voice[at].is_tenuto = voice[at].note.tenuto || (voice[at].note.slur && !has_next);
            voice[at].starts_slur = is_slurred && !is_open;
            voice[at].ends_slur = !is_slurred && is_open;
            is_open = is_slurred;
        }
    }
    voices
}

fn write_part(xml: &mut String, index: usize, part: &Part, song: &Song, left_out: &mut LeftOut) {
    let voices = voices_of(index, part, left_out);
    let drums = kit_of(&part.sound).map(|kit| (index + 1, kit));
    let tempos: Vec<(i64, f64)> = if index == 0 {
        let changes = song.tempo_changes.iter().map(|change| (divisions(change.at), change.tempo));
        std::iter::once((0, song.tempo)).chain(changes).collect()
    } else {
        Vec::new()
    };
    let ends = voices.iter().flatten().map(|chord| chord.end);
    let end = ends.chain(tempos.iter().map(|(at, _)| at + 1)).max().unwrap_or(1);

    line(xml, format_args!("<part id=\"P{}\">", index + 1));
    // Where each voice is by now, and how loud.
    let mut places = vec![(0, Loudness::Mf); voices.len()];
    let mut tempos = tempos.into_iter().peekable();
    for (number, start) in (0..end).step_by(MEASURE as usize).enumerate() {
        line(xml, format_args!("<measure number=\"{}\">", number + 1));
        if number == 0 {
            line(
                xml,
                format_args!(
                    "<attributes><divisions>{DIVISIONS}</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time></attributes>"
                ),
            );
        }
        let mut now = start;
        while let Some((at, tempo)) = tempos.next_if(|(at, _)| *at < start + MEASURE) {
            move_to(xml, &mut now, at);
            line(
                xml,
                format_args!(
                    "<direction placement=\"above\"><direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>{tempo}</per-minute></metronome></direction-type><sound tempo=\"{tempo}\"/></direction>"
                ),
            );
        }
        for (voice, (chords, (next, loudness))) in voices.iter().zip(&mut places).enumerate() {
            // The first voice fills every measure. The others come and go.
            let has_none = chords.get(*next).is_none_or(|chord| chord.start >= start + MEASURE);
            if voice > 0 && has_none {
                continue;
            }
            move_to(xml, &mut now, start);
            // One that began in an earlier measure can go on into this one.
            while let Some(chord) = chords.get(*next).filter(|chord| chord.start < start + MEASURE)
            {
                let from = chord.start.max(start);
                let to = chord.end.min(start + MEASURE);
                rest_until(xml, &mut now, from, voice + 1);
                if *loudness != chord.loudness {
                    *loudness = chord.loudness;
                    write_loudness(xml, chord.loudness, (voices.len() > 1).then_some(voice + 1));
                }
                write_chord(xml, chord, (from, to), voice + 1, drums);
                now = to;
                if chord.end > to {
                    break;
                }
                *next += 1;
                if to == start + MEASURE {
                    break;
                }
            }
            rest_until(xml, &mut now, start + MEASURE, voice + 1);
        }
        if voices.is_empty() {
            rest_until(xml, &mut now, start + MEASURE, 1);
        }
        line(xml, format_args!("</measure>"));
    }
    line(xml, format_args!("</part>"));
}

/// Goes forward or back without a note.
fn move_to(xml: &mut String, now: &mut i64, at: i64) {
    if at < *now {
        line(xml, format_args!("<backup><duration>{}</duration></backup>", *now - at));
    } else if at > *now {
        line(xml, format_args!("<forward><duration>{}</duration></forward>", at - *now));
    }
    *now = at;
}

fn rest_until(xml: &mut String, now: &mut i64, at: i64, voice: usize) {
    if at > *now {
        let length = at - *now;
        let kind = kind_of(length);
        line(
            xml,
            format_args!(
                "<note><rest/><duration>{length}</duration><voice>{voice}</voice>{kind}</note>"
            ),
        );
        *now = at;
    }
}

fn write_loudness(xml: &mut String, loudness: Loudness, voice: Option<usize>) {
    let mark = match loudness {
        Loudness::Ppp => "ppp",
        Loudness::Pp => "pp",
        Loudness::P => "p",
        Loudness::Mp => "mp",
        Loudness::Mf => "mf",
        Loudness::F => "f",
        Loudness::Ff => "ff",
        Loudness::Fff => "fff",
    };
    let voice = voice.map(|voice| format!("<voice>{voice}</voice>")).unwrap_or_default();
    line(
        xml,
        format_args!(
            "<direction placement=\"below\"><direction-type><dynamics><{mark}/></dynamics></direction-type>{voice}</direction>"
        ),
    );
}

/// Writes the part of a chord that is in one measure, tied to the rest of it.
///
/// `drums` is the number of the part and its kit, if drums play it. They have a place on the sheet,
/// but no pitch.
fn write_chord(
    xml: &mut String,
    chord: &Chord<'_>,
    (from, to): (i64, i64),
    voice: usize,
    drums: Option<(usize, &Kit)>,
) {
    let Chord { note, .. } = chord;
    let (is_first, is_last) = (from == chord.start, to == chord.end);
    let mut ties = String::new();
    let mut notations = String::new();
    for (is_tied, kind) in [(!is_first, "stop"), (!is_last, "start")] {
        if is_tied {
            let _ = write!(ties, "<tie type=\"{kind}\"/>");
            let _ = write!(notations, "<tied type=\"{kind}\"/>");
        }
    }
    let mut once = String::new();
    if is_first && chord.ends_slur {
        once.push_str("<slur type=\"stop\" number=\"1\"/>");
    }
    if is_first && chord.starts_slur {
        once.push_str("<slur type=\"start\" number=\"1\"/>");
    }
    if is_first && (note.accent || note.staccato || chord.is_tenuto) {
        once.push_str("<articulations>");
        for (is_marked, mark) in
            [(note.accent, "accent"), (note.staccato, "staccato"), (chord.is_tenuto, "tenuto")]
        {
            if is_marked {
                let _ = write!(once, "<{mark}/>");
            }
        }
        once.push_str("</articulations>");
    }
    let kind = kind_of(to - from);
    for (index, tone) in chord.tones.iter().enumerate() {
        let joined = if index > 0 { "<chord/>" } else { "" };
        let (pitch, instrument) = match drums {
            Some((part, kit)) => (
                place_of(&kit.drums[tone.drum()]),
                format!("<instrument id=\"P{part}-I{}\"/>", tone.drum() + 1),
            ),
            None => (pitch_of(*tone), String::new()),
        };
        let once = if index == 0 { once.as_str() } else { "" };
        let word = match note.word.as_str() {
            word if index > 0 || !is_first || word.is_empty() => String::new(),
            word => {
                let (text, syllabic) = match word.strip_suffix('-') {
                    Some(text) => (text, "begin"),
                    None => (word, "single"),
                };
                format!(
                    "<lyric><syllabic>{syllabic}</syllabic><text>{}</text></lyric>",
                    escaped(text)
                )
            }
        };
        let notations = match (notations.as_str(), once) {
            ("", "") => String::new(),
            (tied, once) => format!("<notations>{tied}{once}</notations>"),
        };
        line(
            xml,
            format_args!(
                "<note>{joined}{pitch}<duration>{}</duration>{ties}{instrument}<voice>{voice}</voice>{kind}{notations}{word}</note>",
                to - from,
            ),
        );
    }
}

fn place_of(drum: &Drum) -> String {
    let (letter, octave) = drum.place;
    format!(
        "<unpitched><display-step>{letter}</display-step><display-octave>{octave}</display-octave></unpitched>"
    )
}

fn pitch_of(tone: Tone) -> String {
    let alter = match tone.alter {
        0.0 => String::new(),
        alter => format!("<alter>{}</alter>", (alter * 1e6).round() / 1e6),
    };
    let (letter, octave) = (tone.letter(), tone.octave);
    format!("<pitch><step>{letter}</step>{alter}<octave>{octave}</octave></pitch>")
}

/// How a length is drawn, if one note with up to two dots is enough.
fn kind_of(length: i64) -> String {
    const KINDS: [(&str, i64); 7] = [
        ("whole", 4 * DIVISIONS),
        ("half", 2 * DIVISIONS),
        ("quarter", DIVISIONS),
        ("eighth", DIVISIONS / 2),
        ("16th", DIVISIONS / 4),
        ("32nd", DIVISIONS / 8),
        ("64th", DIVISIONS / 16),
    ];
    for (name, whole) in KINDS {
        for (dots, more) in
            [("", 0), ("<dot/>", whole / 2), ("<dot/><dot/>", whole / 2 + whole / 4)]
        {
            if length == whole + more {
                return format!("<type>{name}</type>{dots}");
            }
        }
    }
    String::new()
}
