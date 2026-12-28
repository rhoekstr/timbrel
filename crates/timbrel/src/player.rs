//! Plays a sound that was read from a file.
//!
//! The frames between two updates are worked out in one go, or in a few if something is struck
//! in between. Everything lands on its exact frame, and it makes no difference to the samples
//! where a block ends or a command falls.

use core::array::from_fn;

use crate::arithmetic::evaluate;
use crate::command::Note;
use crate::filter::Quad;
use crate::glide::Glide;
use crate::harmony::Harmony;
use crate::layer::{SETTING_FRAMES, SETTING_UPDATES, UPDATE_FRAMES};
use crate::math::ease;
use crate::memory::{Share, Shares};
use crate::program::{
    At, Code, MAX_BRIEF, MAX_TEMPORARIES, MAX_VOICES, Movement, Often, Op, Program, SETTING_WORDS,
    Steps, Store, Voice, header,
};
use crate::random::Random;
use crate::signals::{Desk, Signals, Source, Stretch, VOICE_LANES, Work, side_by_side};

/// No sound can be louder than this. It is far above what any needs, and keeps one that is
/// written badly from holding down the whole mix for minutes.
const LOUDEST: f32 = 4.0;

/// The highest chance that something happens on any one frame, to the sound or to one voice:
/// about 1,500 times a second.
const HIGHEST_CHANCE: f32 = 1.0 / FEWEST_FRAMES as f32;

/// On average, there are at least this many frames from one thing that happens to the next.
pub(crate) const FEWEST_FRAMES: u32 = 32;

/// Counted from 1, how each voice plays. 0 is one that is off.
const ON: u32 = 1;
/// One that was started by this update, and is first updated by the next.
const NEW: u32 = 2;

/// A playing sound. Nearly all that it remembers is in its share of the [`Memory`].
///
/// [`Memory`]: crate::memory::Memory
pub(crate) struct Player {
    pub(crate) share: Share,
    /// Which voice of each kind is the next to start, if it is free by then.
    next: [u8; MAX_VOICES],
    frames_to_update: u32,
}

/// The same, with its words at hand.
pub(crate) struct Playing<'a> {
    words: &'a mut [u32],
    next: &'a mut [u8; MAX_VOICES],
    frames_to_update: &'a mut u32,
}

/// Where the numbers of steps are kept while they run.
struct Run<'a> {
    program: Program<'a>,
    player: Playing<'a>,
    harmony: Harmony,
    is_updating: bool,
    /// Whether a strike is under way. What that sets to be struck, itself or a voice that it
    /// starts, has to wait for the length of a run. Two that strike each other in the same moment
    /// would never move on.
    is_striking: bool,
    /// How many frames of this run pass before the voices that are being started.
    late: u32,
}

/// Something that happens by chance: to which kind of voice, and to which one.
#[derive(Clone, Copy)]
struct Happening {
    kind: usize,
    base: usize,
}

/// Which voices some steps are about, as the places of their first words.
#[derive(Clone, Copy)]
struct Who {
    voice: usize,
    /// The one that is being started or struck.
    other: usize,
}

impl Who {
    const fn is(voice: usize) -> Self {
        Self { voice, other: 0 }
    }
}

impl Player {
    /// Starts from the beginning, with these settings, if there is room in the memory.
    pub(crate) fn start(
        shares: &mut Shares<'_>,
        program: Program<'_>,
        settings: &[f32],
        harmony: Harmony,
        random: &Random,
    ) -> Option<Self> {
        let share = shares.take(program.word_count as usize)?;
        let mut player = Self { share, next: [0; _], frames_to_update: 0 };
        player.with(shares).start(program, settings, harmony, random);
        Some(player)
    }

    pub(crate) fn with<'a>(&'a mut self, shares: &'a mut Shares<'_>) -> Playing<'a> {
        let Self { share, next, frames_to_update } = self;
        Playing { words: shares.words(*share), next, frames_to_update }
    }
}

impl Playing<'_> {
    fn start(mut self, program: Program<'_>, settings: &[f32], harmony: Harmony, random: &Random) {
        // The numbers in the file come first. Steps find both kinds in the same way.
        for (word, number) in self.words.iter_mut().zip(program.numbers) {
            *word = number.to_bits();
        }
        let sound = &program.sound;
        let base = sound.base as usize;
        self.words[base + header::STATE] = ON;
        self.set_stream(base + header::STREAM, random);
        for (index, setting) in settings[..program.settings().len()].iter().enumerate() {
            let at = setting_at(program, index);
            self.set_number(at, *setting);
            self.set_glide(at + 1, &Glide::at(*setting));
        }
        let mut run = Run::new(program, self, harmony);
        for steps in [sound.start, sound.begin_once, sound.begin] {
            run.run(steps, Who::is(base));
        }
    }

    /// Moves a setting to a new value, in the way that suits it.
    pub(crate) fn set(mut self, program: Program<'_>, index: usize, value: f32) {
        let at = setting_at(program, index);
        let steps = match program.settings[index].movement {
            Movement::AtOnce => return self.set_number(at, value),
            Movement::Slowly => SETTING_UPDATES,
            Movement::Smoothly(_) => SETTING_FRAMES,
        };
        let mut glide = self.glide(at + 1);
        glide.go_to(value, steps);
        self.set_glide(at + 1, &glide);
    }

    /// Runs the list for a note, if there is one.
    pub(crate) fn play_note(mut self, program: Program<'_>, harmony: Harmony, note: Note) {
        let Some(steps) = program.note else { return };
        for (index, number) in note.into_iter().enumerate() {
            self.set_number(note_at(program) + index, number);
        }
        Run::new(program, self, harmony).run(steps, Who::is(program.sound.base as usize));
    }

    /// Replaces `frames` with the next ones.
    pub(crate) fn fill(
        self,
        program: Program<'_>,
        harmony: Harmony,
        signals: &mut Signals,
        frames: &mut [[f32; 2]],
    ) {
        Run::new(program, self, harmony).fill(signals, frames);
    }

    fn number(&self, at: usize) -> f32 {
        f32::from_bits(self.words[at])
    }

    fn set_number(&mut self, at: usize, number: f32) {
        self.words[at] = number.to_bits();
    }

    fn stream(&self, at: usize) -> Random {
        Random::read(&self.words[at..])
    }

    fn set_stream(&mut self, at: usize, random: &Random) {
        random.write(&mut self.words[at..]);
    }

    fn glide(&self, at: usize) -> Glide {
        Glide::read(&self.words[at..])
    }

    fn set_glide(&mut self, at: usize, glide: &Glide) {
        glide.write(&mut self.words[at..]);
    }
}

/// Where the words of a setting are: what it is now, and then its glide.
fn setting_at(program: Program<'_>, index: usize) -> usize {
    program.sound.base as usize + header::SIZE + SETTING_WORDS * index
}

/// Where the numbers of a note are: right after the settings.
fn note_at(program: Program<'_>) -> usize {
    setting_at(program, program.setting_count as usize)
}

impl<'a> Run<'a> {
    const fn new(program: Program<'a>, player: Playing<'a>, harmony: Harmony) -> Self {
        Self { program, player, harmony, is_updating: false, is_striking: false, late: 0 }
    }

    fn fill(&mut self, signals: &mut Signals, frames: &mut [[f32; 2]]) {
        let mut done = 0;
        let mut is_updated = false;
        // Each kind of voice, and the sound itself last, has at most one thing that can happen
        // on any frame. This is whether it was already decided for the next one.
        let mut is_decided = [false; MAX_VOICES + 1];
        while done < frames.len() {
            if *self.player.frames_to_update == 0 {
                *self.player.frames_to_update = UPDATE_FRAMES;
                self.update();
                is_updated = true;
            }
            self.strike_those_due();
            let most = (frames.len() - done).min(self.frames_to_change() as usize);
            let (count, happening) = self.happen(most, &mut is_decided);
            if count > 0 {
                self.play(signals, &mut frames[done..done + count], is_updated);
                is_updated = false;
                self.pass(count as u32);
                done += count;
            }
            if let Some(happening) = happening {
                self.run(self.often(happening.kind).steps, Who::is(happening.base));
            }
        }
    }

    /// Lets everything happen by chance that does in the next `most` frames. Returns how many
    /// frames can be worked out in one go, and what has to happen after those, if anything.
    ///
    /// Most of what happens starts one voice and changes nothing else. That needs no cut: the
    /// voice is only told how late it starts.
    fn happen(
        &mut self,
        most: usize,
        is_decided: &mut [bool; MAX_VOICES + 1],
    ) -> (usize, Option<Happening>) {
        let mut count = 0;
        while let (passed, Some(happening)) = self.look_ahead(count, most - count, is_decided) {
            count += passed;
            is_decided[happening.kind] = true;
            let often = self.often(happening.kind);
            let needs_cut = match often.only_starts {
                None => true,
                // It would replace a voice that has frames of this run left to sound.
                Some(kind) => {
                    self.next_free(kind as usize, count as u32).is_some_and(|base| self.is_on(base))
                }
            };
            if needs_cut {
                return (count, Some(happening));
            }
            self.late = count as u32;
            self.run(often.steps, Who::is(happening.base));
            self.late = 0;
        }
        (most, None)
    }

    /// What can happen by chance to a kind of voice. The kind after the last is the sound.
    fn often(&self, kind: usize) -> Often {
        self.program.voices.get(kind).unwrap_or(&self.program.sound).often
    }

    fn is_on(&self, base: usize) -> bool {
        self.player.words[base + header::STATE] != 0
    }

    fn update(&mut self) {
        for (index, setting) in self.program.settings().iter().enumerate() {
            if setting.movement == Movement::AtOnce {
                continue;
            }
            let at = setting_at(self.program, index);
            let mut glide = self.player.glide(at + 1);
            self.player.set_number(at, glide.next());
            // Otherwise the first frame after this one moves it on.
            if setting.movement == Movement::Slowly {
                self.player.set_glide(at + 1, &glide);
            }
        }

        self.is_updating = true;
        let program = self.program;
        self.run(program.sound.update, Who::is(program.sound.base as usize));
        for voice in program.voices() {
            for base in voice.places() {
                let on = &mut self.player.words[base + header::STATE];
                match *on {
                    0 => {}
                    NEW => *on = ON,
                    _ => self.run(voice.update, Who::is(base)),
                }
            }
        }
        self.is_updating = false;
    }

    /// The sound itself, and then each kind of voice, but only those that can be struck.
    fn struck_kinds(&self) -> impl Iterator<Item = &'a Voice> + use<'a> {
        let head = self.program.head;
        let kinds = [&head.sound].into_iter().chain(head.voices());
        kinds.filter(|voice| voice.can_be_struck)
    }

    /// Strikes the sound, and then its voices, if this is the frame for it.
    fn strike_those_due(&mut self) {
        for voice in self.struck_kinds() {
            for base in voice.places() {
                if self.is_on(base) && self.player.words[base + header::DUE] == 1 {
                    self.player.words[base + header::DUE] = 0;
                    self.strike(voice, Who::is(base));
                }
            }
        }
    }

    fn strike(&mut self, voice: &Voice, who: Who) {
        let before = core::mem::replace(&mut self.is_striking, true);
        self.run(voice.struck, who);
        self.is_striking = before;
        self.run(voice.begin, who);
    }

    /// How many frames pass until the next update, or until something is struck.
    fn frames_to_change(&self) -> u32 {
        let mut frames = *self.player.frames_to_update;
        for voice in self.struck_kinds() {
            for base in voice.places().filter(|base| self.is_on(*base)) {
                let due = self.player.words[base + header::DUE];
                // It is 0 if nothing is due, which this turns into the highest number.
                frames = frames.min(due.wrapping_sub(1));
            }
        }
        frames
    }

    /// Lets this many frames go by for everything that waits.
    fn pass(&mut self, count: u32) {
        *self.player.frames_to_update -= count;
        for voice in self.struck_kinds() {
            for base in voice.places() {
                let due = &mut self.player.words[base + header::DUE];
                *due = due.saturating_sub(count);
            }
        }
    }

    /// Finds the next frame, of the `most` that come after the `passed` ones, on which something
    /// happens by chance. Returns how many pass before that, and what happens.
    fn look_ahead(
        &mut self,
        passed: usize,
        most: usize,
        is_decided: &mut [bool; MAX_VOICES + 1],
    ) -> (usize, Option<Happening>) {
        let mut count = most;
        let mut happening = None;
        let mut drawn = [0; MAX_VOICES + 1];
        let program = self.program;
        let kinds = || (0..).zip(program.voices.iter().chain([&program.sound]));
        for (kind, voice) in kinds().filter(|(_, voice)| voice.often.can_happen()) {
            let at = voice.often.stream.index();
            let mut random = self.player.stream(at);
            let first = usize::from(is_decided[kind]);
            let first_lucky = (first..count).find_map(|frame| {
                let luck = random.between(0.0, 1.0);
                drawn[kind] += 1;
                let lucky = self.lucky_one(voice, luck, passed + frame);
                lucky.map(|base| (frame, Happening { kind, base }))
            });
            if let Some((frame, lucky)) = first_lucky {
                (count, happening) = (frame, Some(lucky));
            }
            self.player.set_stream(at, &random);
        }
        // Those that looked further than where the first thing happens go back.
        for (kind, voice) in kinds().filter(|(_, voice)| voice.often.can_happen()) {
            let first = usize::from(is_decided[kind]);
            let is_happening = happening.is_some_and(|happening| happening.kind == kind);
            let kept = count.saturating_sub(first) + usize::from(is_happening);
            if drawn[kind] > kept {
                let at = voice.often.stream.index();
                let mut random = self.player.stream(at);
                random.go_back(drawn[kind] - kept);
                self.player.set_stream(at, &random);
            }
            is_decided[kind] &= count == 0;
        }
        (count, happening)
    }

    /// The first of a kind of voice whose chance this is, on this frame of the run. They share
    /// one draw, each with its own part of what there is from 0 to 1.
    fn lucky_one(&self, voice: &Voice, mut luck: f32, frame: usize) -> Option<usize> {
        voice.places().find(|&base| {
            if !self.is_on(base) || self.is_over_after(voice, base, frame as u32) {
                return false;
            }
            let chance = self.player.number(word_at(voice.often.chance, Who::is(base)));
            let chance = chance.min(HIGHEST_CHANCE);
            let is_lucky = luck < chance;
            luck -= chance;
            is_lucky
        })
    }

    /// Replaces `frames`, a run at most, with the next ones.
    fn play(&mut self, signals: &mut Signals, frames: &mut [[f32; 2]], is_updated: bool) {
        let ends_at_update = *self.player.frames_to_update as usize == frames.len();
        let stretch = Stretch { from: 0, to: frames.len(), is_updated, ends_at_update };
        for (index, setting) in self.program.settings().iter().enumerate() {
            if let Movement::Smoothly(signal) = setting.movement {
                let at = setting_at(self.program, index) + 1;
                let mut glide = self.player.glide(at);
                let signal = &mut signals.sound[signal as usize][..frames.len()];
                glide.fill(signal.as_flattened_mut().iter_mut());
                self.player.set_glide(at, &glide);
            }
        }
        self.play_sound(signals, stretch);
        let [left, right] = [0, 1].map(|ear| &signals.sound[self.program.sound.out as usize + ear]);
        for (frame, ([left], [right])) in frames.iter_mut().zip(left.iter().zip(right)) {
            *frame = [*left, *right].map(hold_down);
        }
    }

    fn play_sound(&mut self, signals: &mut Signals, stretch: Stretch) {
        let program = self.program;
        let sound = [program.sound.base as usize];
        let mut temporaries = [[0.0]; MAX_TEMPORARIES];
        let mut next = program.sound.play.from as usize;
        while next < program.sound.play.to as usize {
            let op = program.ops[next];
            next += 1;
            match op.code {
                Code::AddVoices => {
                    let voice = &program.voices[op.state.index()];
                    self.add_voices(signals, voice, op.to.index(), stretch);
                }
                Code::Skip => next += op.b.index(),
                Code::SkipUnless => {
                    let [is_true] = self.read(op.a, sound, &temporaries);
                    next += if is_true == 0.0 { op.b.index() } else { 0 };
                }
                _ if op.to.is_signal() => {
                    let desk = Desk { own: &mut signals.sound, shared: &[] };
                    self.signal(desk, op, sound, [true], &temporaries, stretch);
                }
                _ => self.still(op, sound, &mut temporaries),
            }
        }
    }

    /// Adds every voice of a kind to the sound's signal `sum`.
    ///
    /// Each place for a voice always has the same lane, and a lane that is silent adds 0. So the
    /// sum is the same to the last bit however the time is cut up.
    fn add_voices(&mut self, signals: &mut Signals, voice: &Voice, sum: usize, stretch: Stretch) {
        let (room, size) = (voice.room as usize, voice.size as usize);
        for first in (0..room).step_by(VOICE_LANES) {
            let lanes = VOICE_LANES.min(room - first);
            let base = voice.base as usize + first * size;
            let mut parts = [None; VOICE_LANES];
            for (lane, part) in parts.iter_mut().enumerate().take(lanes) {
                *part = self.live_through(voice, base + lane * size, stretch);
            }
            // Where one starts or ends, the others go on in another part.
            let mut from = 0;
            while from < stretch.to {
                let edges = parts.iter().flatten().flat_map(|(from, to)| [*from, *to]);
                let to = edges.filter(|edge| *edge > from).min().unwrap_or(stretch.to);
                let in_use = parts
                    .map(|part| part.is_some_and(|(first, last)| first <= from && from < last));
                if let Some(some) = in_use.iter().position(|in_use| *in_use) {
                    let voices =
                        from_fn(|lane| base + if in_use[lane] { lane } else { some } * size);
                    let is_alone = in_use.iter().filter(|in_use| **in_use).count() == 1;
                    let part = Stretch {
                        from,
                        to,
                        is_updated: stretch.is_updated && from == 0,
                        ends_at_update: stretch.ends_at_update && to == stretch.to,
                    };
                    if is_alone {
                        self.play_voices(signals, voice, [voices[some]], [true], part);
                    } else {
                        self.play_voices(signals, voice, voices, in_use, part);
                    }
                    for ear in 0..2 {
                        let out = voice.out as usize + ear;
                        let sums = &mut signals.sound[sum + ear][from..to];
                        if is_alone {
                            let alone = &side_by_side(&mut signals.voices)[out][from..to];
                            for ([sum], [sample]) in sums.iter_mut().zip(alone) {
                                // As below, where the silent lanes add 0.
                                *sum += sample + 0.0;
                            }
                            continue;
                        }
                        let lanes = &signals.voices[out][from..to];
                        for ([sum], lanes) in sums.iter_mut().zip(lanes) {
                            let [a, b, c, d]: [f32; VOICE_LANES] =
                                from_fn(|lane| if in_use[lane] { lanes[lane] } else { 0.0 });
                            *sum += (a + b) + (c + d);
                        }
                    }
                }
                from = to;
            }
        }
    }

    /// From where to where in this run a voice sounds, if it does at all. Lets that much of its
    /// life go by.
    fn live_through(
        &mut self,
        voice: &Voice,
        base: usize,
        stretch: Stretch,
    ) -> Option<(usize, usize)> {
        if !self.is_on(base) {
            return None;
        }
        let words = &mut self.player.words[base..];
        let from = core::mem::take(&mut words[header::LATE]) as usize;
        if !voice.has_life {
            return Some((from, stretch.to));
        }
        let to = stretch.to.min(from.saturating_add(words[header::LIFE] as usize));
        words[header::LIFE] -= (to - from) as u32;
        // One that can be struck again only falls silent.
        if words[header::LIFE] == 0 && !voice.can_be_struck {
            words[header::STATE] = 0;
        }
        (from < to).then_some((from, to))
    }

    fn play_voices<const LANES: usize>(
        &mut self,
        signals: &mut Signals,
        voice: &Voice,
        voices: [usize; LANES],
        in_use: [bool; LANES],
        stretch: Stretch,
    ) {
        let mut temporaries = [[0.0; LANES]; MAX_TEMPORARIES];
        let program = self.program;
        for op in &program.ops[voice.play.from as usize..voice.play.to as usize] {
            if op.to.is_signal() {
                let desk = Desk { own: side_by_side(&mut signals.voices), shared: &signals.sound };
                self.signal(desk, *op, voices, in_use, &temporaries, stretch);
            } else {
                self.still(*op, voices, &mut temporaries);
            }
        }
    }

    /// Runs one step that works out a signal. `voices` is where the words of each lane begin.
    fn signal<const LANES: usize>(
        &mut self,
        mut desk: Desk<'_, LANES>,
        op: Op,
        voices: [usize; LANES],
        in_use: [bool; LANES],
        temporaries: &[[f32; LANES]; MAX_TEMPORARIES],
        stretch: Stretch,
    ) {
        let source = |at: At| match at.store() {
            Store::VoiceSignal => Source::Own(at.index()),
            // Only voices have signals to share.
            Store::Signal if desk.shared.is_empty() => Source::Own(at.index()),
            Store::Signal => Source::Shared(at.index()),
            _ => Source::Still(self.read(at, voices, temporaries)),
        };
        let work = Work {
            code: op.code,
            to: op.to.index(),
            ears: op.ears(),
            sources: from_fn(|ear| from_fn(|which| source(op.input(which, ear)))),
            states: voices.map(|base| word_at(op.state, Who::is(base))),
            in_use,
            stretch,
        };
        if op.code == Code::Rings {
            desk.rings(work, op.b.index(), self.player.words);
        } else {
            desk.work(work, self.player.words);
        }
    }

    /// Works out numbers that hold still while signals play.
    fn still<const LANES: usize>(
        &self,
        op: Op,
        voices: [usize; LANES],
        temporaries: &mut [[f32; LANES]; MAX_TEMPORARIES],
    ) {
        let inputs =
            from_fn(|ear| from_fn(|which| self.read(op.input(which, ear), voices, temporaries)));
        let results = if op.code.is_arithmetic() {
            evaluate(op.code, inputs, op.ears())
        } else {
            let [a, b, c] = inputs[0];
            [from_fn(|lane| self.look_up(op, Who::is(voices[lane]), a[lane], b[lane], c[lane])); 2]
        };
        temporaries[op.to.index()..][..op.ears()].copy_from_slice(&results[..op.ears()]);
    }

    fn read<const LANES: usize>(
        &self,
        at: At,
        voices: [usize; LANES],
        temporaries: &[[f32; LANES]; MAX_TEMPORARIES],
    ) -> [f32; LANES] {
        match at.store() {
            Store::Temporary => temporaries[at.index()],
            _ => voices.map(|base| self.player.number(word_at(at, Who::is(base)))),
        }
    }

    /// The number that a step finds in the key, the scale or a row.
    fn look_up(&self, op: Op, who: Who, a: f32, b: f32, c: f32) -> f32 {
        match op.code {
            Code::Key => self.harmony.key,
            Code::Scale => self.harmony.scale,
            Code::Note => self.harmony.hertz(a, note(b)),
            Code::Neighbor => self.harmony.neighbor(note(a), note(b), c) as f32,
            Code::Get => {
                let index = (a as usize).min(b as usize - 1);
                self.player.number(word_at(op.state.plus(index), who))
            }
            _ => 0.0,
        }
    }

    // Single numbers.

    fn number(&self, at: At, who: Who, temporaries: &[f32; MAX_BRIEF]) -> f32 {
        match at.store() {
            Store::Temporary => temporaries[at.index()],
            _ => self.player.number(word_at(at, who)),
        }
    }

    fn write(&mut self, at: At, who: Who, temporaries: &mut [f32; MAX_BRIEF], number: f32) {
        match at.store() {
            Store::Temporary => temporaries[at.index()] = number,
            _ => self.player.set_number(word_at(at, who), number),
        }
    }

    /// Runs steps in order. None of them has anything to do with signals.
    fn run(&mut self, steps: Steps, mut who: Who) {
        let mut temporaries = [0.0; MAX_BRIEF];
        let mut next = steps.from as usize;
        while next < steps.to as usize {
            let op = self.program.ops[next];
            next += 1;
            if op.code.is_arithmetic() {
                let inputs = from_fn(|ear| {
                    from_fn(|which| [self.number(op.input(which, ear), who, &temporaries)])
                });
                let results = evaluate(op.code, inputs, op.ears()).into_iter().enumerate();
                for (ear, [result]) in results.take(op.ears()) {
                    self.write(op.to.plus(ear), who, &mut temporaries, result);
                }
                continue;
            }
            let [a, b, c] = [op.a, op.b, op.c].map(|at| self.number(at, who, &temporaries));
            let result = match op.code {
                Code::Key | Code::Scale | Code::Note | Code::Neighbor | Code::Get => {
                    self.look_up(op, who, a, b, c)
                }
                Code::Between => {
                    let at = word_at(op.state, who);
                    let mut random = self.player.stream(at);
                    let result = random.between(a, b);
                    self.player.set_stream(at, &random);
                    result
                }
                Code::Repeatable => {
                    let seed = self.player.stream(word_at(op.state, who)).seed();
                    Random::for_part(seed, [a as u64, b as u64]).next_pair().0
                }
                Code::Drift => self.drift(word_at(op.state, who), word_at(op.b, who), a),
                Code::SkipUnless => {
                    if a == 0.0 {
                        next += op.b.index();
                    }
                    continue;
                }
                Code::Skip => {
                    next += op.b.index();
                    continue;
                }
                Code::Again => {
                    let count = self.number(op.to, who, &temporaries) + 1.0;
                    self.write(op.to, who, &mut temporaries, count);
                    if count < a {
                        next -= op.b.index();
                    }
                    continue;
                }
                Code::ChooseIdle | Code::ChooseAt | Code::ChoosePlaying => {
                    match self.choose(op.code, op.state.index(), a) {
                        Some(base) => who.other = base,
                        None => next += op.b.index(),
                    }
                    continue;
                }
                _ => {
                    self.act(op, who, [a, b, c]);
                    continue;
                }
            };
            self.write(op.to, who, &mut temporaries, result);
        }
    }

    /// Runs one step that changes something other than one number.
    fn act(&mut self, op: Op, who: Who, [a, b, c]: [f32; 3]) {
        let state = || word_at(op.state, who);
        match op.code {
            Code::Put => {
                let index = (a as usize).min(b as usize - 1);
                self.player.set_number(word_at(op.state.plus(index), who), c);
            }
            Code::Split => {
                let mut random = self.player.stream(state());
                let new = random.split();
                self.player.set_stream(state(), &random);
                self.player.set_stream(word_at(op.to, who), &new);
            }
            Code::CopyStream => {
                let random = self.player.stream(state());
                self.player.set_stream(word_at(op.to, who), &random);
            }
            Code::Start => self.start(op.state.index(), who.other),
            Code::Strike => {
                let voice = self.program.voices[op.state.index()];
                self.player.words[who.other + header::DUE] = 0;
                self.strike(&voice, Who::is(who.other));
            }
            Code::StrikeAfter => {
                let is_own = op.state.store() != Store::Other;
                let least = if is_own && self.is_striking { UPDATE_FRAMES } else { 0 };
                self.player.words[state()] = (a as u32).max(least).saturating_add(1);
            }
            Code::SetLife => self.player.words[state()] = (a as u32).max(1),
            Code::End => self.player.words[state()] = 0,
            Code::Tune => self.change_ring(op, who, a, |quad, index| quad.set(index, b, c)),
            Code::Force => self.change_ring(op, who, a, |quad, index| quad.force[index] = b),
            Code::StopRings => {
                let words = &mut self.player.words[state()..];
                let (quads, _) = words.as_chunks_mut::<{ Quad::WORDS }>();
                for words in &mut quads[..op.b.index().div_ceil(4)] {
                    let mut quad = Quad::read(words);
                    quad.still();
                    quad.write(words);
                }
            }
            // The others are for signals.
            _ => {}
        }
    }

    fn start(&mut self, kind: usize, base: usize) {
        let voice = &self.program.voices[kind];
        let words = &mut self.player.words[base..base + voice.size as usize];
        words[header::STATE] = if self.is_updating { NEW } else { ON };
        words[header::LIFE] = 0;
        words[header::LATE] = self.late;
        words[header::DUE] = 0;
        // What it is started with is already there.
        words[header::SIZE + voice.inputs as usize..].fill(0);
        let index = (base - voice.base as usize) / voice.size as usize;
        self.player.set_number(base + header::INDEX, index as f32);
        self.player.next[kind] = ((index + 1) % voice.room as usize) as u8;
        for steps in [voice.start, voice.begin_once, voice.begin] {
            self.run(steps, Who::is(base));
        }
    }

    /// Finds a voice to start or strike.
    fn choose(&self, code: Code, kind: usize, pick: f32) -> Option<usize> {
        let mut places = self.program.voices[kind].places();
        match code {
            Code::ChooseIdle => self.next_free(kind, self.late),
            Code::ChooseAt => places.nth(pick as usize),
            _ => places.nth(pick as usize).filter(|base| self.is_on(*base)),
        }
    }

    /// The next voice that is free after this many frames. If none is, there are so many that
    /// one more would hardly be heard.
    fn next_free(&self, kind: usize, frames: u32) -> Option<usize> {
        let voice = &self.program.voices[kind];
        let next = self.player.next[kind] as usize;
        let places = voice.places().skip(next).chain(voice.places().take(next));
        places
            .into_iter()
            .find(|base| !self.is_on(*base) || self.is_over_after(voice, *base, frames))
    }

    /// Whether a voice that is on will have switched itself off after this many frames of the run.
    fn is_over_after(&self, voice: &Voice, base: usize, frames: u32) -> bool {
        let words = &self.player.words[base..];
        voice.has_life
            && !voice.can_be_struck
            && words[header::LATE].saturating_add(words[header::LIFE]) <= frames
    }

    /// The next value of something that wanders between -1 and 1.
    fn drift(&mut self, at: usize, stream: usize, seconds: f32) -> f32 {
        let [mut from, mut to, mut progress, mut step] =
            from_fn(|index| self.player.number(at + index));
        if progress >= 1.0 {
            let mut random = self.player.stream(stream);
            from = to;
            to = random.between(-1.0, 1.0);
            let updates_per_move = seconds * crate::layer::UPDATES_PER_SECOND as f32;
            step = 1.0 / (updates_per_move * random.between(0.5, 1.5)).max(1.0);
            progress = 0.0;
            self.player.set_stream(stream, &random);
        }
        progress += step;
        for (index, number) in [from, to, progress, step].into_iter().enumerate() {
            self.player.set_number(at + index, number);
        }
        from + (to - from) * ease(progress)
    }

    /// Changes the ring that `which` says, if there is one.
    fn change_ring(&mut self, op: Op, who: Who, which: f32, change: impl FnOnce(&mut Quad, usize)) {
        let which = which as usize;
        if which < op.to.index() {
            let at = word_at(op.state, who) + which / 4 * Quad::WORDS;
            let words = &mut self.player.words[at..];
            let mut quad = Quad::read(words);
            change(&mut quad, which % 4);
            quad.write(words);
        }
    }
}

/// Keeps a sample from being far too loud. One that is infinite is a mistake in the file, so it
/// becomes NaN, for which the engine silences the layer.
fn hold_down(sample: f32) -> f32 {
    if sample.is_finite() { sample.clamp(-LOUDEST, LOUDEST) } else { f32::NAN }
}

/// Which note of the scale this is. Even the highest of them is far above what anyone can hear.
fn note(number: f32) -> usize {
    number.clamp(0.0, 100.0) as usize
}

/// Which word this is.
fn word_at(at: At, who: Who) -> usize {
    let base = match at.store() {
        Store::Voice => who.voice,
        Store::Other => who.other,
        _ => 0,
    };
    base + at.index()
}
