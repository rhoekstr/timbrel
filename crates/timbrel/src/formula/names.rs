//! What each name in a sound file stands for, and where its numbers are kept.

use super::reader::Reader;
use super::{Builder, Meaning, Name, Result, Scope};
use crate::file::Problem;
use crate::name::Name as Written;
use crate::program::{At, Code, MAX_BRIEF, MAX_TEMPORARIES, MAX_WORDS, Op, Steps, Store, header};

/// Names are small letters, digits and underscores, and begin with a letter.
pub(crate) fn check_name(text: &str) -> Result<()> {
    /// These begin a line, or mean something inside a formula.
    const TAKEN: &str = "start strike again after from all end set_ring stop_rings and or life main \
        index due samples updates key scale";
    let is_name = text.starts_with(|letter: char| letter.is_ascii_lowercase())
        && text.bytes().all(|letter| matches!(letter, b'a'..=b'z' | b'0'..=b'9' | b'_'));
    if !is_name || text.len() > crate::MAX_NAME_LETTERS {
        return Err(Problem::Wrong(
            Written::of(text),
            "is not a name. One has up to 20 small letters, digits and underscores",
        ));
    }
    if TAKEN.split(' ').any(|taken| taken == text) {
        return Err(Problem::Wrong(Written::of(text), "already means something"));
    }
    Ok(())
}

impl<'t, 'p> Builder<'t, 'p> {
    pub(super) fn own_store(&self) -> Store {
        if self.owner == 0 { Store::Sound } else { Store::Voice }
    }

    pub(super) fn new_words(&mut self, count: usize) -> Result<At> {
        let place = self.own_store();
        let words = if self.owner == 0 { &mut self.sound_words } else { &mut self.voice_words };
        let at = At::new(place, *words);
        *words += count;
        if *words > MAX_WORDS { Err(Problem::TooMany("numbers to remember")) } else { Ok(at) }
    }

    /// Words for a number that may be needed in this list only.
    pub(super) fn new_brief(&mut self, count: usize) -> Result<At> {
        let at = self.new_words(count)?;
        // If there is no room to note it, it is remembered like any other.
        if let Some(place) = self.briefs.iter_mut().find(|brief| brief.is_none()) {
            *place = Some((at, count));
        }
        Ok(at)
    }

    /// Turns names that only one list uses into temporary numbers, and closes the gaps. Many
    /// voices of a kind then need much less room.
    pub(super) fn forget_briefs(&mut self) {
        let own = self.own_store();
        let mut temporaries = MAX_TEMPORARIES;
        for index in 0..self.briefs.len() {
            let Some((at, count)) = self.briefs[index].filter(|(at, _)| at.store() == own) else {
                continue;
            };
            self.briefs[index] = None;
            if temporaries + count > MAX_BRIEF || !self.is_brief(at, count) {
                continue;
            }
            let words = at.index()..at.index() + count;
            let moved = |place: &mut At| {
                let index = place.index();
                if place.store() != own || index < words.start {
                } else if index < words.end {
                    *place = At::new(Store::Temporary, temporaries + index - words.start);
                } else {
                    *place = At::new(own, index - count);
                }
            };
            for op in &mut self.ops[self.own_ops_from..self.head.op_count as usize] {
                for place in [&mut op.to, &mut op.a, &mut op.b, &mut op.c, &mut op.state] {
                    moved(place);
                }
            }
            for (at, _) in self.briefs.iter_mut().flatten() {
                moved(at);
            }
            // Any voice can use what the sound remembers, but no voice what another does.
            let (is_sound, own) = (self.owner == 0, self.owner.wrapping_sub(1));
            let voices = self.head.voices.iter_mut().enumerate();
            let users = voices.filter(|(index, _)| is_sound || *index == own);
            for voice in users.map(|(_, voice)| voice).chain([&mut self.head.sound]) {
                moved(&mut voice.often.chance);
                moved(&mut voice.often.stream);
            }
            let voice = self.own_voice();
            if voice.rings > 0 && voice.rings_at as usize >= at.index() {
                voice.rings_at -= count as u16;
            }
            let own_words =
                if self.owner == 0 { &mut self.sound_words } else { &mut self.voice_words };
            *own_words -= count;
            temporaries += count;
        }
    }

    /// Whether these words are used in one list only, which runs from its start to its end
    /// without anything in between.
    fn is_brief(&self, at: At, count: usize) -> bool {
        let is_here = |other: At| {
            other.store() == at.store() && (at.index()..at.index() + count).contains(&other.index())
        };
        let is_used = |steps: Steps| {
            let ops = &self.ops[steps.from as usize..steps.to as usize];
            ops.iter().any(|op| [op.to, op.a, op.b, op.c, op.state].into_iter().any(is_here))
        };
        let mut uses = 0;
        for voice in self.head.voices().iter().chain([&self.head.sound]) {
            if self.owner > 0 && !core::ptr::eq(voice, &self.head.voices[self.owner - 1]) {
                continue;
            }
            if voice.often.can_happen() && is_here(voice.often.chance) {
                return false;
            }
            let brief = [voice.start, voice.struck, voice.update, voice.often.steps];
            let lasting = [voice.play, voice.begin, voice.begin_once];
            if lasting.into_iter().any(is_used) {
                return false;
            }
            uses += brief.into_iter().filter(|steps| is_used(*steps)).count();
        }
        uses += usize::from(self.owner == 0 && self.head.note.is_some_and(is_used));
        uses == 1
    }

    /// The name's meaning for this sound or voice. A voice also knows the names of its sound.
    pub(super) fn find(&self, text: &str) -> Option<Name<'t>> {
        let known = |owner| {
            let names = self.names[..self.name_count].iter().enumerate().rev();
            names
                .filter_map(|(index, name)| Some((index, name.as_ref()?)))
                .find(move |(_, name)| name.text == text && name.owner == owner)
        };
        if let Some((_, own)) = known(self.owner) {
            return Some(*own);
        }
        if self.owner == 0 {
            return None;
        }
        let heard_at = self.known[self.owner - 1].map_or(0, |voice| voice.heard_at);
        let (index, shared) = known(0)?;
        // The signals of the sound are worked out one after the other, and the voice only knows
        // those that come before it.
        let is_signal = matches!(shared.meaning, Meaning::Value(value) if value.at.is_signal());
        let is_later = index >= heard_at && is_signal;
        (!is_later).then_some(*shared)
    }

    pub(super) fn voice_called(&self, text: &str) -> Option<usize> {
        self.known.iter().position(|known| known.is_some_and(|known| known.text == text))
    }

    pub(super) fn add_name(&mut self, text: &'t str, meaning: Meaning) -> Result<()> {
        check_name(text)?;
        let is_taken = self.find(text).is_some_and(|name| name.owner == self.owner);
        if is_taken || self.voice_called(text).is_some() {
            return Err(Problem::Repeated(Written::of(text)));
        }
        let place = self.names.get_mut(self.name_count).ok_or(Problem::TooMany("names"))?;
        *place = Some(Name { text, owner: self.owner, meaning });
        self.name_count += 1;
        Ok(())
    }

    pub(crate) fn open_scope(&self) -> Scope {
        Scope { names: self.name_count, signals: self.signals }
    }

    /// Forgets the names that were new since `scope`.
    pub(crate) fn close_scope(&mut self, scope: Scope) {
        self.name_count = scope.names;
        self.signals = scope.signals;
    }

    /// The streams that decide what happens by chance.
    pub(super) fn streams_of_chance(&self) -> impl Iterator<Item = At> {
        let voices = self.head.voices().iter().chain([&self.head.sound]);
        voices.filter(|voice| voice.often.can_happen()).map(|voice| voice.often.stream)
    }

    /// Keeps a stream for one noise alone. If two things took turns with it on every frame, what
    /// each gets would depend on how many frames are worked out at once.
    pub(super) fn keep_for_noise(&mut self, stream: At) -> Result<()> {
        let owner = if stream.store() == Store::Voice { self.owner } else { 0 };
        let is_taken = self.noises.contains(&Some((owner, stream)))
            || self.streams_of_chance().any(|other| owner == 0 && other == stream)
            || (owner == 0 && self.owner > 0);
        if is_taken {
            return Err(Problem::Expected("a stream for this noise alone, as stream() makes"));
        }
        let place = self.noises.iter_mut().find(|noise| noise.is_none());
        *place.ok_or(Problem::TooMany("noises"))? = Some((owner, stream));
        Ok(())
    }

    /// The stream that draws come from if none is named.
    pub(super) fn usual_stream(&self) -> At {
        let known = self.owner.checked_sub(1).and_then(|index| self.known[index]);
        let has_own = known.is_some_and(|known| known.has_stream == Some(true));
        At::new(if has_own { Store::Voice } else { Store::Sound }, header::STREAM)
    }

    pub(super) fn stream_called(&self, text: &str) -> Result<At> {
        match self.find(text).map(|name| name.meaning) {
            Some(Meaning::Stream(at)) => Ok(at),
            _ if text == "main" => Ok(At::new(Store::Sound, header::STREAM)),
            _ => Err(Problem::Wrong(Written::of(text), "is not a stream")),
        }
    }

    /// `stream()` or `stream(another)`, as a step that has no place for its result yet. Returns
    /// nothing, and reads nothing, if this is an ordinary formula.
    pub(super) fn stream_expression(&mut self, words: &mut Reader<'t>) -> Result<Option<Op>> {
        let mut ahead = *words;
        if ahead.name() != Some("stream") || !ahead.eat("(") {
            return Ok(None);
        }
        let state = match ahead.name() {
            Some(name) => self.stream_called(name)?,
            None => self.usual_stream(),
        };
        ahead.expect(")")?;
        *words = ahead;
        Ok(Some(Op { state, ..Op::new(Code::Split) }))
    }

    /// The same, or the name of a stream, which is then used up.
    pub(super) fn stream_or_name(&mut self, words: &mut Reader<'t>) -> Result<Op> {
        if let Some(stream) = self.stream_expression(words)? {
            return Ok(stream);
        }
        let name = words.name().ok_or(Problem::Expected("a stream"))?;
        let state = self.stream_called(name)?;
        Ok(Op { state, ..Op::new(Code::CopyStream) })
    }
}
