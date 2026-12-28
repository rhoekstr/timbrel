//! What changes on every frame, and the filters and tones that remember something from one
//! frame to the next.
//!
//! A filter works in place: its input is copied to where its result goes, and then replaced.
//! `LANES` voices are worked out side by side, because each frame of a filter has to wait for
//! the one before, and a processor can do several of those at once.

use core::array::from_fn;

use crate::arithmetic::{Input, evaluate_all, place};
use crate::filter::{self, Quad, Ring, Touch};
use crate::glide::Glide;
use crate::layer::UPDATE_FRAMES;
use crate::math::TURN;
use crate::program::{Code, MAX_RINGS, MAX_SIGNALS, MAX_VOICE_SIGNALS};
use crate::random::Random;
use crate::tone::Tone;

/// The most frames that are worked out at once.
pub(crate) const RUN: usize = UPDATE_FRAMES as usize;

/// One number for each frame and lane.
pub(crate) type Signal<const LANES: usize> = [[f32; LANES]; RUN];

/// How many voices are worked out side by side.
pub(crate) const VOICE_LANES: usize = 4;

/// Room for every signal of one sound and of its voices. Nothing in it is remembered, so all
/// layers can take turns with the same one.
pub(crate) struct Signals {
    pub(crate) sound: [Signal<1>; MAX_SIGNALS],
    pub(crate) voices: [Signal<VOICE_LANES>; MAX_VOICE_SIGNALS],
}

impl Signals {
    pub(crate) const fn new() -> Self {
        Self { sound: [[[0.0; _]; _]; _], voices: [[[0.0; _]; _]; _] }
    }
}

/// The room for the signals of voices, for this many of them side by side.
pub(crate) fn side_by_side<const LANES: usize>(
    voices: &mut [Signal<VOICE_LANES>],
) -> &mut [Signal<LANES>] {
    let numbers = voices.as_flattened_mut().as_flattened_mut();
    numbers.as_chunks_mut::<LANES>().0.as_chunks_mut::<RUN>().0
}

/// Which frames of a run to work out.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Stretch {
    pub(crate) from: usize,
    pub(crate) to: usize,
    /// Whether an update came just before.
    pub(crate) is_updated: bool,
    /// Whether one comes right after.
    pub(crate) ends_at_update: bool,
}

/// What a step gets for each frame.
#[derive(Clone, Copy)]
pub(crate) enum Source<const LANES: usize> {
    /// Numbers that hold still.
    Still([f32; LANES]),
    /// One of the signals that these steps work out.
    Own(usize),
    /// A signal of the sound, for all of its voices.
    Shared(usize),
}

/// One step for some frames of a signal.
#[derive(Clone, Copy)]
pub(crate) struct Work<const LANES: usize> {
    pub(crate) code: Code,
    /// The first signal of the result, and how many ears it is for.
    pub(crate) to: usize,
    pub(crate) ears: usize,
    /// For each ear, what the step works on.
    pub(crate) sources: [[Source<LANES>; 3]; 2],
    /// Where in the words each lane keeps what the step remembers.
    pub(crate) states: [usize; LANES],
    /// Which lanes are in use. The others repeat one that is, and remember nothing.
    pub(crate) in_use: [bool; LANES],
    pub(crate) stretch: Stretch,
}

impl<const LANES: usize> Work<LANES> {
    /// The lanes that are in use, and where in the words each keeps what it remembers.
    fn lanes(&self) -> impl Iterator<Item = (usize, usize)> + use<LANES> {
        let Self { states, in_use, .. } = *self;
        states.into_iter().enumerate().filter(move |(lane, _)| in_use[*lane])
    }
}

/// The signals that some steps work out, and those that they can only read.
pub(crate) struct Desk<'a, const LANES: usize> {
    pub(crate) own: &'a mut [Signal<LANES>],
    pub(crate) shared: &'a [Signal<1>],
}

impl<const LANES: usize> Desk<'_, LANES> {
    /// Does one step. Whatever it remembers is in `words`.
    pub(crate) fn work(&mut self, work: Work<LANES>, words: &mut [u32]) {
        let Work { code, to, ears, sources, stretch, .. } = work;
        match code {
            Code::Pair => {
                self.evaluate(Code::Copy, to, [sources[0][0]; 3], stretch);
                self.evaluate(Code::Copy, to + 1, [sources[0][1]; 3], stretch);
            }
            Code::Swap => {
                self.evaluate(Code::Copy, to, [sources[1][0]; 3], stretch);
                self.evaluate(Code::Copy, to + 1, [sources[0][0]; 3], stretch);
            }
            Code::Place => {
                self.evaluate(Code::Copy, to, [sources[0][0]; 3], stretch);
                self.in_place([to, to + 1], stretch, |[direction, _]| place(direction));
            }
            Code::AddTo => {
                for (ear, [source, ..]) in sources.into_iter().enumerate().take(ears) {
                    self.add(to + ear, source, stretch);
                }
            }
            Code::Noise => self.noise(work, words),
            code if code.has_memory() => {
                for (ear, [input, ..]) in sources.into_iter().enumerate().take(ears) {
                    self.evaluate(Code::Copy, to + ear, [input; 3], stretch);
                }
                if ears == 2 {
                    self.remember::<2>(work, words);
                } else {
                    self.remember::<1>(work, words);
                }
            }
            _ => {
                for (ear, sources) in sources.into_iter().enumerate().take(ears) {
                    self.evaluate(code, to + ear, sources, stretch);
                }
            }
        }
    }

    fn evaluate(&mut self, code: Code, to: usize, sources: [Source<LANES>; 3], stretch: Stretch) {
        let Stretch { from, to: end, .. } = stretch;
        if code == Code::Copy && matches!(sources[0], Source::Own(index) if index == to) {
            return;
        }
        // A signal of the sound is first repeated for every lane.
        let spread = |source| match source {
            Source::Shared(index) => Some(&self.shared[index]),
            _ => None,
        };
        let [first, second, third] = sources.map(spread);
        let (first_room, second_room, third_room);
        let mut shared = [&[][..]; 3];
        if let Some(signal) = first {
            first_room = repeat_for_lanes(signal);
            shared[0] = &first_room[from..end];
        }
        if let Some(signal) = second {
            second_room = repeat_for_lanes(signal);
            shared[1] = &second_room[from..end];
        }
        if let Some(signal) = third {
            third_room = repeat_for_lanes(signal);
            shared[2] = &third_room[from..end];
        }
        let (before, rest) = self.own.split_at_mut(to);
        let (results, after) = rest.split_at_mut(1);
        let inputs = from_fn(|which| match sources[which] {
            Source::Still(numbers) => Input::Still(numbers),
            Source::Shared(_) => Input::Changing(shared[which]),
            Source::Own(index) if index < to => Input::Changing(&before[index][from..end]),
            Source::Own(index) => Input::Changing(&after[index - to - 1][from..end]),
        });
        evaluate_all(code, &mut results[0][from..end], inputs);
    }

    fn add(&mut self, to: usize, source: Source<LANES>, stretch: Stretch) {
        let range = stretch.from..stretch.to;
        match source {
            Source::Own(index) if index != to => {
                let Ok([sums, numbers]) = self.own.get_disjoint_mut([to, index]) else { return };
                let sums = sums[range.clone()].as_flattened_mut();
                for (sum, number) in sums.iter_mut().zip(numbers[range].as_flattened()) {
                    *sum += number;
                }
            }
            Source::Own(_) => self.in_place([to], stretch, |[sum]| [sum.map(|sum| sum + sum)]),
            Source::Still(numbers) => {
                self.in_place([to], stretch, |[sum]| [from_fn(|lane| sum[lane] + numbers[lane])])
            }
            Source::Shared(index) => {
                let numbers = &self.shared[index][range.clone()];
                for (sum, [number]) in self.own[to][range].iter_mut().zip(numbers) {
                    *sum = sum.map(|sum| sum + number);
                }
            }
        }
    }

    /// Replaces each frame of these signals, all of them at once.
    #[inline(always)]
    fn in_place<const COUNT: usize>(
        &mut self,
        signals: [usize; COUNT],
        Stretch { from, to, .. }: Stretch,
        mut next: impl FnMut([[f32; LANES]; COUNT]) -> [[f32; LANES]; COUNT],
    ) {
        let Ok(signals) = self.own.get_disjoint_mut(signals) else { return };
        for frame in from..to {
            let results = next(from_fn(|index| signals[index][frame]));
            for index in 0..COUNT {
                signals[index][frame] = results[index];
            }
        }
    }

    /// White noise, for each ear and lane its own.
    fn noise(&mut self, work: Work<LANES>, words: &mut [u32]) {
        let Work { to, stretch, .. } = work;
        for (lane, at) in work.lanes() {
            let mut random = Random::read(&words[at..]);
            let Ok([left, right]) = self.own.get_disjoint_mut([to, to + 1]) else { return };
            for frame in stretch.from..stretch.to {
                (left[frame][lane], right[frame][lane]) = random.next_pair();
            }
            random.write(&mut words[at..]);
        }
    }

    fn remember<const EARS: usize>(&mut self, work: Work<LANES>, words: &mut [u32]) {
        let Work { to, sources, states, stretch, .. } = work;
        let signals: [usize; EARS] = from_fn(|ear| to + ear);
        // Only inputs after the first have to hold still.
        let still = |which: usize| -> [[f32; LANES]; EARS] {
            from_fn(|ear| match sources[ear][which] {
                Source::Still(numbers) => numbers,
                _ => [0.0; LANES],
            })
        };
        match work.code {
            Code::Smooth => {
                let amount = still(1).map(|hertz| hertz.map(filter::smoothing));
                let mut memory = Memory::<LANES, EARS, 1>::read(words, states);
                self.in_place(signals, stretch, |input| memory.smooth(0, amount, input));
                memory.write(words, work);
            }
            Code::Band1 => self.band::<EARS, 2>(signals, still(1), still(2), work, words),
            Code::Band2 => self.band::<EARS, 3>(signals, still(1), still(2), work, words),
            Code::Ring => {
                let (hertz, seconds) = (still(1), still(2));
                let rings: [Ring<LANES>; EARS] = from_fn(|ear| Ring::new(hertz[ear], seconds[ear]));
                let mut memory = Memory::<LANES, EARS, 2>::read(words, states);
                self.in_place(signals, stretch, |input| {
                    let [first, second] = &mut memory.0;
                    from_fn(|ear| rings[ear].next(input[ear], &mut first[ear], &mut second[ear]))
                });
                memory.write(words, work);
            }
            Code::Leak => {
                let keep = still(1)[0].map(|keep| keep.clamp(-1.0, 1.0));
                let mut memory = Memory::<LANES, EARS, 1>::read(words, states);
                self.in_place(signals, stretch, |input| {
                    let [value] = &mut memory.0;
                    *value = from_fn(|ear| {
                        from_fn(|lane| value[ear][lane] * keep[lane] + input[ear][lane])
                    });
                    *value
                });
                memory.write(words, work);
            }
            Code::Line => {
                let step = still(0);
                let mut memory = Memory::<LANES, EARS, 1>::read(words, states);
                self.in_place(signals, stretch, |_| {
                    let [value] = &mut memory.0;
                    let now = *value;
                    *value = from_fn(|ear| from_fn(|lane| now[ear][lane] + step[ear][lane]));
                    now
                });
                memory.write(words, work);
            }
            Code::Phase => {
                let mut phases: [[u32; LANES]; EARS] =
                    from_fn(|ear| states.map(|at| words[at + ear]));
                self.in_place(signals, stretch, |turns| {
                    // A whole number wraps exactly, so a tone keeps its pitch all night.
                    phases = from_fn(|ear| {
                        from_fn(|lane| {
                            phases[ear][lane].wrapping_add((turns[ear][lane] * TURN) as u32)
                        })
                    });
                    phases.map(|phase| phase.map(f32::from_bits))
                });
                for (lane, at) in work.lanes() {
                    for (ear, phase) in phases.iter().enumerate() {
                        words[at + ear] = phase[lane];
                    }
                }
            }
            _ => {
                for (lane, at) in work.lanes() {
                    for (ear, numbers) in still(0).into_iter().enumerate() {
                        let words = &mut words[at..];
                        self.lane(work.code, to + ear, ear, lane, numbers[lane], stretch, words);
                    }
                }
            }
        }
    }

    /// The steps that gain nothing from being worked out side by side.
    #[expect(clippy::too_many_arguments, reason = "all of them say where to work")]
    fn lane(
        &mut self,
        code: Code,
        to: usize,
        ear: usize,
        lane: usize,
        number: f32,
        stretch: Stretch,
        words: &mut [u32],
    ) {
        let samples = self.own[to][stretch.from..stretch.to].iter_mut();
        let samples = samples.map(|lanes| &mut lanes[lane]);
        match code {
            Code::Glide => {
                let words = &mut words[Glide::WORDS * ear..];
                let mut glide = Glide::read(words);
                if stretch.is_updated {
                    glide.go_to(number, UPDATE_FRAMES);
                }
                glide.fill(samples);
                glide.write(words);
            }
            Code::Touch => {
                let mut touch = Touch::lasting(number);
                touch.age = words[0];
                samples.for_each(|sample| *sample = touch.next());
                words[0] = touch.age;
            }
            Code::Tone => {
                // It would go on from where it was, and hide that something is wrong.
                if number.is_nan() {
                    return samples.for_each(|sample| *sample = number);
                }
                let mut tone = Tone::read(words);
                tone.head_for(filter::playable(number));
                samples.for_each(|sample| *sample = tone.next());
                tone.write(words);
            }
            // Counts down the frames until something is struck. The word is one more than that
            // at the start of the run, or 0 if nothing is.
            Code::Due => {
                let mut due = words[0].saturating_sub(stretch.from as u32);
                samples.for_each(|sample| {
                    due = due.saturating_sub(1);
                    *sample = due as f32;
                });
            }
            _ => {}
        }
    }

    fn band<const EARS: usize, const STEPS: usize>(
        &mut self,
        signals: [usize; EARS],
        lowest: [[f32; LANES]; EARS],
        highest: [[f32; LANES]; EARS],
        work: Work<LANES>,
        words: &mut [u32],
    ) {
        let [lowest, highest] =
            [lowest, highest].map(|ears| ears.map(|hertz| hertz.map(filter::smoothing)));
        let mut memory = Memory::<LANES, EARS, STEPS>::read(words, work.states);
        self.in_place(signals, work.stretch, |input| {
            let mut high = input;
            for step in 1..STEPS {
                high = memory.smooth(step, highest, high);
            }
            let low = memory.smooth(0, lowest, high);
            from_fn(|ear| from_fn(|lane| high[ear][lane] - low[ear][lane]))
        });
        memory.write(words, work);
    }

    /// Pushes all the `count` rings of each voice, and adds them up.
    pub(crate) fn rings(&mut self, work: Work<LANES>, count: usize, words: &mut [u32]) {
        let Work { to, sources, stretch, .. } = work;
        self.evaluate(Code::Copy, to, [sources[0][0]; 3], stretch);
        let quad_count = count.div_ceil(4);
        let mut voices = [const { [const { Quad::silent() }; MAX_RINGS / 4] }; LANES];
        for (lane, at) in work.lanes() {
            let (words, _) = words[at..].as_chunks::<{ Quad::WORDS }>();
            for (quad, words) in voices[lane][..quad_count].iter_mut().zip(words) {
                *quad = Quad::read(words);
            }
        }
        // Frame by frame, a processor can go on with one voice while it waits for another.
        for lanes in &mut self.own[to][stretch.from..stretch.to] {
            for (lane, quads) in voices.iter_mut().enumerate() {
                if work.in_use[lane] {
                    lanes[lane] = Quad::next_of_all(&mut quads[..quad_count], lanes[lane]);
                }
            }
        }
        for (lane, at) in work.lanes() {
            let (words, _) = words[at..].as_chunks_mut::<{ Quad::WORDS }>();
            for (quad, words) in voices[lane][..quad_count].iter_mut().zip(words) {
                if stretch.ends_at_update {
                    quad.settle();
                }
                quad.write(words);
            }
        }
    }
}

fn repeat_for_lanes<const LANES: usize>(signal: &Signal<1>) -> Signal<LANES> {
    signal.map(|[number]| [number; LANES])
}

/// What a filter remembers in each of its steps, for every ear and lane.
struct Memory<const LANES: usize, const EARS: usize, const STEPS: usize>(
    [[[f32; LANES]; EARS]; STEPS],
);

impl<const LANES: usize, const EARS: usize, const STEPS: usize> Memory<LANES, EARS, STEPS> {
    fn read(words: &[u32], states: [usize; LANES]) -> Self {
        Self(from_fn(|step| {
            from_fn(|ear| states.map(|at| f32::from_bits(words[at + step * EARS + ear])))
        }))
    }

    /// Before an update, this also ends what is far too soft to hear. Its numbers would get so
    /// small that some processors slow down.
    fn write(&self, words: &mut [u32], work: Work<LANES>) {
        for (lane, at) in work.lanes() {
            for (word, lanes) in words[at..].iter_mut().zip(self.0.as_flattened()) {
                let is_over = work.stretch.ends_at_update && lanes[lane].abs() < 1e-20;
                *word = if is_over { 0 } else { lanes[lane].to_bits() };
            }
        }
    }

    #[inline(always)]
    fn smooth(
        &mut self,
        step: usize,
        amount: [[f32; LANES]; EARS],
        input: [[f32; LANES]; EARS],
    ) -> [[f32; LANES]; EARS] {
        let value = &mut self.0[step];
        for ear in 0..EARS {
            for lane in 0..LANES {
                value[ear][lane] += amount[ear][lane] * (input[ear][lane] - value[ear][lane]);
            }
        }
        *value
    }
}
