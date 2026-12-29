//! Songs written as sheet music and read back, and sheet music from elsewhere.

use timbrel_musicxml::{read, write};
use timbrel_notes::{Player, Song};

const SONGS: [&str; 3] = [
    include_str!("../../timbrel-notes/songs/frere_jacques.json"),
    include_str!("../../timbrel-notes/songs/ode_to_joy.json"),
    include_str!("../../timbrel-notes/songs/the_saints.json"),
];

/// Has all that sheet music can say, and notes that overlap and cross bar lines.
const ALL: &str = r#"{
    "format": "timbrel-song/0.1",
    "title": "Fish & <Chips>",
    "tempo": 132.5,
    "tempo_changes": [{ "at": 2.5, "tempo": 90 }, { "at": 9, "tempo": 61 }],
    "parts": [
        { "sound": "clarinet", "settings": { "pan": -0.5 }, "level": 0.35, "notes": [
            { "pitch": "Bb4", "beats": 0.75, "loudness": "ff", "slur": true, "word": "Sing-" },
            { "pitch": "C##5", "beats": 0.25, "slur": true, "word": "ing" },
            { "pitch": "E5 G5 432.5", "beats": 9.5, "accent": true, "tenuto": true },
            { "beats": 0.5 },
            { "pitch": "Cb5", "beats": 0.3333333333333333, "staccato": true, "loudness": "ppp" },
            { "pitch": "D5", "beats": 0.3333333333333333, "staccato": true, "slur": true },
            { "pitch": "E5", "beats": 0.3333333333333333 },
            { "pitch": "C3", "beats": 3, "at": 1, "loudness": "p" },
            { "pitch": "C3", "beats": 1, "slur": true },
            { "pitch": "C3", "beats": 1 }
        ] },
        { "sound": "drums", "level": 1, "notes": [
            { "beats": 5 }, { "pitch": "D4", "beats": 0.5 }, { "pitch": "C4", "beats": 0.5 }
        ] },
        { "sound": "my_kazoo", "notes": [{ "pitch": "A4", "beats": 0.0625 }] }
    ]
}"#;

/// All that a song sends the engine, in an order that does not depend on that of its voices.
fn played(song: &Song) -> Vec<String> {
    let player = Player::new(song, 0, 0.0, 0).unwrap();
    let mut commands: Vec<_> =
        player.commands().map(|(at, command)| format!("{at:09} {command:?}")).collect();
    commands.sort();
    commands
}

#[test]
fn a_song_plays_the_same_after_a_round_trip() {
    for file in SONGS.into_iter().chain([ALL]) {
        let song: Song = file.parse().unwrap();
        let sheet = write(&song).unwrap();
        let back = read(&sheet.xml).unwrap();
        assert_eq!(back.song.title, song.title);
        let (now, before) = (played(&back.song), played(&song));
        let differs = now.iter().zip(&before).find(|(now, before)| now != before);
        assert_eq!((differs, now.len()), (None, before.len()), "{}", song.title);
        for (before, after) in song.parts.iter().zip(&back.song.parts) {
            assert_eq!((&before.sound, before.level), (&after.sound, after.level));
            assert_eq!(before.settings.get("pan"), after.settings.get("pan"));
            let words = |notes: &[timbrel_notes::Note]| {
                notes.iter().map(|note| note.word.clone()).collect::<String>()
            };
            assert_eq!(words(&before.notes), words(&after.notes));
        }
        // The song that comes out is a file like any other.
        assert_eq!(back.song.to_string().parse::<Song>().unwrap(), back.song);
    }
}

#[test]
fn what_a_sheet_cannot_say_is_listed() {
    let sheet = write(&SONGS[0].parse().unwrap()).unwrap();
    assert!(sheet.left_out.iter().any(|line| line.contains("where a phrase starts, and")));
    let song = r#"{ "format": "timbrel-song/0.1", "tempo": 60, "parts": [{ "sound": "piano",
        "settings": { "brightness": 1, "pan": 0.5 },
        "notes": [{ "pitch": "9" }, { "beats": 1, "word": "ah" }, { "pitch": "C4", "beats": 0.123456 },
            { "pitch": "C4", "beats": 0.00001 }, { "pitch": "C4", "slur": true }] }] }"#;
    let sheet = write(&song.parse().unwrap()).unwrap();
    assert_eq!(
        sheet.left_out,
        [
            "part 1: the setting brightness",
            "part 1, note 4: a note too short to write",
            "part 1, note 1: a pitch below C0 or above B9",
            "part 1, note 2: a word on a rest",
            "part 1, note 3: the exact time, which is off by a ten-thousandth of a beat at most",
        ]
    );
}

/// A sheet with these measures, for one part of this name.
fn sheet(name: &str, measures: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<!DOCTYPE score-partwise PUBLIC "-//Recordare//DTD MusicXML 4.0 Partwise//EN" "http://www.musicxml.org/dtds/partwise.dtd">
<score-partwise version="4.0"><movement-title>Test</movement-title>
<part-list><score-part id="P1"><part-name>{name}</part-name></score-part></part-list>
<part id="P1">{measures}</part></score-partwise>"#
    )
}

/// A note of one beat, with anything else that is inside it.
fn note(step: &str, more: &str) -> String {
    format!(
        "<note><pitch><step>{step}</step><octave>4</octave></pitch><duration>2</duration>{more}</note>"
    )
}

const START: &str = "<attributes><divisions>2</divisions></attributes>";

/// The pitches in order, with their lengths unless those are 1.
fn heard(xml: &str) -> String {
    let song = read(xml).unwrap().song;
    let notes = song.parts[0].notes.iter().map(|note| {
        let pitch = if note.is_rest() { "-" } else { &note.pitch };
        if note.beats == 1.0 { pitch.into() } else { format!("{pitch}*{}", note.beats) }
    });
    notes.collect::<Vec<_>>().join(", ")
}

#[test]
fn repeats_are_played_with_their_endings() {
    let ending = |number, more: &str| {
        format!(
            r#"<barline location="left"><ending number="{number}" type="start"/></barline>{}<barline location="right"><ending number="{number}" type="stop"/>{more}</barline>"#,
            note(["C", "D", "E"][number], "")
        )
    };
    let measures = [
        format!("{START}{}", note("C", "")),
        ending(1, r#"<repeat direction="backward"/>"#),
        ending(2, ""),
        note("F", ""),
    ];
    let measures = measures.map(|inside| format!("<measure>{inside}</measure>")).concat();
    assert_eq!(heard(&sheet("Flute", &measures)), "C4, D4, C4, E4, F4");
}

#[test]
fn ties_are_one_note_and_chords_and_voices_keep_their_places() {
    let measures = format!(
        "<measure>{START}{}{}{}</measure><measure>{}{}<backup><duration>4</duration></backup>{}</measure>",
        note("C", "<tie type=\"start\"/><voice>1</voice>"),
        note("E", "<voice>1</voice>").replace("<note>", "<note><chord/>"),
        "<forward><duration>0</duration></forward>",
        note("C", "<tie type=\"stop\"/><voice>1</voice>"),
        note("D", "<voice>1</voice>"),
        note("G", "<voice>2</voice>"),
    );
    let song = read(&sheet("Piano", &measures)).unwrap().song;
    let notes: Vec<_> = song.parts[0]
        .timed()
        .filter(|(_, _, note)| !note.is_rest())
        .map(|(start, end, note)| format!("{} {start} {end}", note.pitch))
        .collect();
    assert_eq!(notes, ["C4 0 2", "E4 0 1", "D4 2 3", "G4 1 2"]);
}

#[test]
fn a_tie_can_lead_to_another_voice() {
    let voice = |voice: u8, tie: &str| format!("<tie type=\"{tie}\"/><voice>{voice}</voice>");
    let measures = format!(
        "<measure>{START}{}{}<backup><duration>2</duration></backup>{}</measure>",
        note("G", &voice(1, "start")),
        note("A", "<voice>1</voice>"),
        note("G", &voice(2, "stop")),
    );
    assert_eq!(heard(&sheet("Piano", &measures)), "G4*2, A4");
}

#[test]
fn an_instrument_sounds_as_it_does_and_not_as_it_is_written() {
    let measures = format!(
        "<measure><attributes><divisions>2</divisions><transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose></attributes>{}</measure>",
        note("C", "")
    );
    let score = read(&sheet("Clarinet in B&#9837;", &measures)).unwrap();
    assert_eq!(score.song.parts[0].notes[0].pitch, "Bb3");
    assert_eq!(score.song.parts[0].sound, "clarinet");
}

#[test]
fn drums_have_a_place_on_the_sheet_and_no_pitch() {
    let song = r#"{ "format": "timbrel-song/0.1", "tempo": 60, "parts": [{ "sound": "drums",
        "notes": [{ "pitch": "C4 E4" }, { "pitch": "D#4" }, { "pitch": "C6" }] }] }"#;
    let sheet = write(&song.parse().unwrap()).unwrap().xml;
    assert!(!sheet.contains("<pitch>"));
    // The snare is number 38, counted from 0.
    assert!(sheet.contains("<midi-unpitched>39</midi-unpitched>"));
    let song = read(&sheet).unwrap().song;
    assert_eq!(song.parts[0].sound, "drums");
    let pitches: Vec<_> = song.parts[0].notes.iter().map(|note| note.pitch.as_str()).collect();
    assert_eq!(pitches, ["C4 E4", "D4", "C5"]);
}

/// The same key is another drum in each kit, so the name has to come back too.
#[test]
fn marching_drums_come_back_as_themselves() {
    let song = r#"{ "format": "timbrel-song/0.1", "tempo": 60, "parts": [{ "sound": "marching_drums",
        "notes": [{ "pitch": "C4" }, { "pitch": "D4" }, { "pitch": "E4" }, { "pitch": "F#4" },
                  { "pitch": "G#4" }, { "pitch": "A#4" }, { "pitch": "C5" }] }] }"#;
    let song: Song = song.parse().unwrap();
    let sheet = write(&song).unwrap().xml;
    assert!(!sheet.contains("<pitch>"));
    let back = read(&sheet).unwrap().song;
    assert_eq!(back.parts[0].sound, "marching_drums");
    let pitches =
        |song: &Song| song.parts[0].notes.iter().map(|note| note.pitch.clone()).collect::<Vec<_>>();
    assert_eq!(pitches(&back), pitches(&song));
}

#[test]
fn each_instrument_gets_the_closest_sound() {
    for (name, sound) in [
        ("Violoncello", "cello"),
        ("Viola", "violin"),
        ("Alto Saxophone", "saxophone"),
        ("Horn in F", "french_horn"),
        ("Bass Trombone", "trombone"),
        ("Bass Guitar", "bass"),
        ("Contrabassoon", "clarinet"),
        ("Bass Drum", "drums"),
        ("Soprano", "clarinet"),
        ("Double Bass", "double_bass"),
        ("String Bass", "double_bass"),
        ("Flute 1", "flute"),
        ("Lute", "guitar"),
        ("Basset Horn", "clarinet"),
        ("Kettle Drums", "timpani"),
        ("Bass Clarinet", "clarinet"),
        ("Electric Piano", "electric_piano"),
        ("Celesta", "piano"),
    ] {
        let measures = format!("<measure>{START}{}</measure>", note("C", ""));
        assert_eq!(read(&sheet(name, &measures)).unwrap().song.parts[0].sound, sound, "{name}");
    }
}

#[test]
fn what_a_song_cannot_say_is_listed_with_its_place() {
    let measures = format!(
        r#"<measure number="1">{START}<direction><direction-type><wedge type="crescendo"/></direction-type></direction>
        {}{}{}</measure><measure number="2">{}{}</measure>"#,
        note("A", "").replace("<note>", "<note><grace/>").replace("<duration>2</duration>", ""),
        note("C", "<notations><ornaments><trill-mark/></ornaments></notations>"),
        note("D", "<notations><fermata/><dynamics><sfz/></dynamics></notations>"),
        note("E", "<notations><ornaments><trill-mark/></ornaments></notations>"),
        "<harmony/><sound dacapo=\"yes\"/>",
    );
    let score = read(&sheet("Viola in C", &measures)).unwrap();
    assert_eq!(
        score.left_out,
        [
            "part 1: violin plays \"Viola in C\", because it is the closest",
            "how the page looks, such as stems, clefs, keys, bar lines, brackets and pictures",
            "the sheet names no tempo to begin with, so it is 120 beats in a minute",
            "part 1, measure 1: a fermata",
            "part 1, measure 1: a grace note",
            "part 1, measure 2: a jump to a segno or a coda",
            "part 1, measure 1: a trill mark, and 1 more",
            "part 1, measure 1: getting louder or softer little by little",
            "part 1, measure 2: the name of a chord",
        ]
    );
    assert_eq!(
        score.song.parts[0].notes.iter().map(|note| note.accent).collect::<Vec<_>>(),
        [false, true, false]
    );
}

#[test]
fn a_tempo_can_be_written_as_a_dotted_note() {
    let measures = format!(
        "<measure>{START}<direction><direction-type><metronome><beat-unit>quarter</beat-unit><beat-unit-dot/><per-minute>60</per-minute></metronome></direction-type></direction>{}</measure>",
        note("C", "")
    );
    assert_eq!(read(&sheet("Bell", &measures)).unwrap().song.tempo, 90.0);
}

#[test]
fn what_is_no_score_says_why() {
    let refusal = |xml: &str| read(xml).unwrap_err().to_string();
    assert_eq!(
        refusal("PK\u{3}\u{4}"),
        "this is a compressed file. Save it as uncompressed MusicXML"
    );
    assert_eq!(refusal("<html></html>"), "this is \"html\", and not a score in MusicXML");
    assert_eq!(refusal(&sheet("Piano", "")), "there are no notes to play");
    assert!(refusal("<score-timewise/>").starts_with("the parts are inside the measures"));
    assert!(refusal("<score-partwise>").contains("never closed"));
}

/// Wrong numbers and bombs. It may refuse them or not, but it always comes back.
#[test]
fn nothing_in_a_file_can_hold_it_up() {
    let huge = note("C", "").replace(">2<", ">1e300<");
    let odd = note("C", "").replace(">4<", ">-1e9<");
    let forever = r#"<barline><repeat direction="backward" times="99999999999"/></barline>"#;
    for inside in [
        format!("<attributes><divisions>1e-300</divisions></attributes>{huge}{huge}"),
        format!("<attributes><divisions>-1</divisions></attributes>{odd}"),
        format!("{START}{}{forever}", note("C", "")),
        format!(
            "{START}<backup><duration>99</duration></backup>{}",
            note("C", "<tie type=\"stop\"/>")
        ),
        "<note/>".repeat(1_000),
    ] {
        if let Ok(score) = read(&sheet("Piano", &format!("<measure>{inside}</measure>"))) {
            score.song.check().unwrap();
            write(&score.song).unwrap();
        }
    }
    let deep = "<a>".repeat(200_000);
    assert!(read(&deep).is_err());
    let bomb = r#"<!DOCTYPE a [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;"><!ENTITY c "&b;&b;&b;&b;&b;&b;&b;&b;"><!ENTITY d "&c;&c;&c;&c;&c;&c;&c;&c;"><!ENTITY e "&d;&d;&d;&d;&d;&d;&d;&d;"><!ENTITY f "&e;&e;&e;&e;&e;&e;&e;&e;"><!ENTITY g "&f;&f;&f;&f;&f;&f;&f;&f;">]><a>&g;&g;&g;&g;&g;&g;&g;&g;</a>"#;
    assert!(read(bomb).is_err());
}

/// A score of one part from its measures.
fn score_of(measures: &str) -> String {
    format!(
        "<score-partwise><part-list><score-part id=\"P1\"><part-name>piano</part-name>\
         </score-part></part-list><part id=\"P1\">{measures}</part></score-partwise>"
    )
}

const NOTE: &str = "<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>\
                    <lyric><text>la</text></lyric></note>";

const AGAIN: &str = "<barline><repeat direction=\"backward\" times=\"100000\"/></barline>";

#[test]
fn a_small_file_cannot_ask_for_a_huge_song() {
    let marks = "<direction><direction-type><dynamics><p/></dynamics></direction-type></direction>";
    let measure = format!("<measure>{NOTE}{}{AGAIN}</measure>", marks.repeat(1_000));
    let brackets = format!(
        "<measure><barline><ending type=\"start\" number=\"{}\"/></barline></measure>{}",
        "9,".repeat(10_000),
        "<measure/>".repeat(20_001),
    );
    let parts = format!("<score-partwise>{}</score-partwise>", "<part/>".repeat(65));
    let entity = "<!DOCTYPE s [<!ENTITY a \"b\">]><score-partwise/>";
    for (file, why) in [
        (score_of(&measure), "longer than a song can be"),
        (score_of(&brackets), "there are no notes to play"),
        (parts, "more than 64 parts"),
        (entity.into(), "entities"),
    ] {
        let error = read(&file).unwrap_err().to_string();
        assert!(error.contains(why), "{error}");
    }

    // Words come again with every repeat.
    let long = NOTE.replace("la", &"a".repeat(100_000));
    let sheet = read(&score_of(&format!("<measure>{long}</measure>"))).unwrap();
    assert_eq!(sheet.song.parts[0].notes[0].word.len(), 200);
    assert!(sheet.left_out.iter().any(|line| line.ends_with("the end of a very long word")));
}

#[test]
fn numbers_out_of_all_bounds_do_no_harm() {
    let deep = NOTE.replace(">4<", ">-3000000000<");
    let far = "<direction><offset>100000000</offset><sound tempo=\"90\"/></direction>";
    let sheet = read(&score_of(&format!("<measure>{far}{deep}{NOTE}</measure>"))).unwrap();
    assert_eq!(sheet.song.parts[0].notes.iter().filter(|note| !note.is_rest()).count(), 1);
    assert!(sheet.song.tempo_changes.is_empty());
}

#[test]
fn a_song_with_much_at_once_makes_a_short_sheet() {
    let mut song: Song = SONGS[0].parse().unwrap();
    song.parts.truncate(1);
    let mut note = song.parts[0].notes[0].clone();
    note.at = Some(0.0);
    song.parts[0].notes = vec![note.clone(); 2_000];
    song.parts[0].notes.push(timbrel_notes::Note { at: Some(20_000.0), ..note });
    let sheet = write(&song).unwrap();
    assert!(sheet.xml.len() < 1_000_000, "{} bytes", sheet.xml.len());
    assert!(sheet.left_out.iter().any(|line| line.contains("a note under 64 others")));
}

#[test]
fn a_part_that_ends_early_comes_back_with_the_repeat() {
    let measure = |step: &str, barline: &str| {
        let note = NOTE.replace(">C<", &format!(">{step}<"));
        format!("<measure>{note}{barline}</measure>")
    };
    let again = "<barline><repeat direction=\"backward\"/></barline>";
    let long = [measure("C", ""), measure("D", ""), measure("E", again)].concat();
    let short = [measure("G", ""), measure("A", "")].concat();
    let file =
        score_of(&long).replace("</part>", &format!("</part><part id=\"P2\">{short}</part>"));
    let song = read(&file).unwrap().song;
    let pitches: Vec<_> = song.parts[1].notes.iter().map(|note| note.pitch.as_str()).collect();
    assert_eq!(pitches, ["G4", "A4", "", "G4", "A4"]);
}

#[test]
fn only_one_word_of_a_chord_is_kept() {
    let word = |word: &str| NOTE.replace("<note>", "<note><chord/>").replace("la", word);
    let silent = word("").replace("<lyric><text></text></lyric>", "");
    let chord = format!("<measure>{NOTE}{silent}{}</measure>", word("lo"));
    let sheet = read(&score_of(&chord)).unwrap();
    assert_eq!(sheet.song.parts[0].notes[0].word, "la");
    assert!(sheet.left_out.iter().any(|line| line.ends_with("a second word on a chord")));
}
