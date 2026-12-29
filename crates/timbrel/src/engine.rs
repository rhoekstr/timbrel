//! Applies commands on time and mixes the layers.

use crate::command::{
    Action, Change, Command, CommandError, Placing, check_level, check_mix, check_note,
    check_placing, find_change, find_settings,
};
use crate::echo::Echo;
use crate::file::FileError;
use crate::glide::Glide;
use crate::harmony::Harmony;
use crate::layer::{LEVEL_FRAMES, Layer, SHORTEST_LOOP, Stage, USUAL_FADE_FRAMES, add};
use crate::library::{BUILT_IN_SOUNDS, Library, Origin, Slots};
use crate::limiter::Limiter;
use crate::memory::Memory;
use crate::name::Name;
use crate::random::Random;
use crate::signals::Signals;
use crate::{BLOCK_FRAMES, MAX_PENDING_COMMANDS, USUAL_LAYERS, USUAL_SOUNDS};

#[derive(Clone, Copy)]
struct Pending {
    at: u64,
    action: Action,
}

/// Turns commands into sound, one block at a time.
///
/// `LAYERS` is how many sounds can play at once. `SOUNDS` is how many can be ready, up to 32. They
/// share their room, and a long sound takes the share of two or three. So with fewer than 3, some
/// sounds do not fit at all, but room for as many as an app uses is enough for any of ours. The
/// layers share theirs too. Any sound fits, but rain, the strings and the stream can only loop if there are two or more.
///
/// All of its memory is inside it from the start: about 760 kilobytes, of which each layer takes
/// 8 and each sound 3. While a program makes one, two or three copies can be on the stack, even
/// on the way into a box, and a Windows program starts with a stack of only a megabyte. So let the
/// compiler make it, and put it straight into a box:
///
/// ```
/// use timbrel::Engine;
///
/// let mut engine = Box::new(const { Engine::new(0) });
/// // If the seed is only known by now:
/// let seed = std::process::id();
/// engine.start_over(seed.into());
/// ```
pub struct Engine<const LAYERS: usize = USUAL_LAYERS, const SOUNDS: usize = USUAL_SOUNDS> {
    seed: u64,
    position: u64,
    layers: [Option<Layer>; LAYERS],
    memory: Memory<LAYERS>,
    /// The first `pending_count` entries are filled, the next to apply last.
    pending: [Option<Pending>; MAX_PENDING_COMMANDS],
    pending_count: usize,
    refused: u32,
    broken: u32,

    pub(crate) library: Library<SOUNDS>,
    signals: Signals,
    harmony: Harmony,
    echo: Echo,
    volume: Glide,
    /// How many frames the next sound to start or stop takes to fade.
    fade: u32,
    limiter: Limiter,
}

impl Engine {
    /// A silent engine of the usual size. The same seed always gives the same sound. For another
    /// size, see [`with_seed`](Self::with_seed).
    pub const fn new(seed: u64) -> Self {
        Self::with_seed(seed)
    }
}

impl<const LAYERS: usize, const SOUNDS: usize> Engine<LAYERS, SOUNDS> {
    /// A silent engine with room for as much as its type says, as in `Engine::<4, 6>::with_seed(7)`.
    pub const fn with_seed(seed: u64) -> Self {
        const { assert!(LAYERS > 0 && SOUNDS > 0, "an engine needs a layer and a sound to play") };
        Self {
            seed,
            position: 0,
            layers: [const { None }; LAYERS],
            memory: Memory::new(),
            pending: [None; MAX_PENDING_COMMANDS],
            pending_count: 0,
            refused: 0,
            broken: 0,
            library: Library::new(),
            signals: Signals::new(),
            harmony: Harmony { key: 0.0, scale: 0.0 },
            echo: Echo::new(0.5),
            volume: Glide::at(1.0),
            fade: USUAL_FADE_FRAMES,
            limiter: Limiter::new(),
        }
    }

    /// How many frames have been rendered.
    pub fn position(&self) -> u64 {
        self.position
    }

    /// How many `Start` commands were ignored. Nearly always, their layer was busy with a different
    /// sound: stop it and let it fade out first. In an engine full of loops, one for
    /// a later frame can also find no room when it gets there, because a loop needs twice as much
    /// while one round fades into the next. One for now returns an error instead.
    pub fn refused_starts(&self) -> u32 {
        self.refused
    }

    /// How many layers were silenced because they made something that is not a number. Only a
    /// sound file that is written badly can cause that, for example by dividing by 0. If the
    /// sounds are all built in, anything but 0 is a bug in Timbrel.
    pub fn broken_layers(&self) -> u32 {
        self.broken
    }

    /// Reads a sound file, so that [`Command::Start`] can play the sound by its name.
    ///
    /// It takes the place of any sound with the same name, built in or not. A layer that is
    /// playing that one carries on with it until it stops. An engine keeps up to
    /// [`USUAL_SOUNDS`](crate::USUAL_SOUNDS), or as many as its type says, and fewer if they are long. While
    /// the new one takes the place of another, there has to be room for both.
    ///
    /// Reading a file takes much longer than any other command. Add sounds before they are
    /// needed, not in the middle of rendering.
    ///
    /// ```
    /// use timbrel::{Command, Engine};
    ///
    /// let hum = br#"{
    ///   "format": "timbrel-sound/0.1",
    ///   "name": "hum",
    ///   "settings": { "hertz": { "from": 40, "to": 400, "usual": 110 } },
    ///   "play": [
    ///     "turning = phase(hertz / samples)",
    ///     "out = 0.3 * sine(turning) + 0.1 * sine(turning, 2)"
    ///   ]
    /// }"#;
    /// let mut engine = Box::new(const { Engine::new(7) });
    /// engine.add_sound(hum)?;
    /// let settings = &[("hertz", 55.0)];
    /// engine.schedule(0, Command::Start { layer: 0, sound: "hum", settings, level: 0.8 })?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Refuses a file with a mistake in it, and says on which line. The engine then carries on as
    /// it was.
    pub fn add_sound(&mut self, file: &[u8]) -> Result<(), FileError> {
        self.library.add(file, Origin::Added, self.slots_in_use()).map(|_| ())
    }

    /// Makes sure that an instrument could start on a layer right now, and starts nothing.
    /// `settings` are its own, and those that [`Command::Set`] can change for any sound. So a song
    /// can check all of its parts before the first one starts.
    ///
    /// # Errors
    ///
    /// If the layer is not there, or not silent yet, if no sound has that name or it takes no
    /// notes, or if a setting or the level is wrong.
    pub fn check_instrument(
        &mut self,
        layer: usize,
        sound: &str,
        settings: &[(&str, f32)],
        level: f32,
    ) -> Result<(), CommandError> {
        if self.slot_on(Self::check_layer(layer)?, u64::MAX).is_some() {
            return Err(CommandError::BusyLayer(layer));
        }
        check_level(level)?;
        let slot = self.sound_called(sound, 0)?;
        let head = self.library.program(slot).head;
        if head.note.is_none() {
            return Err(CommandError::TakesNoNotes(head.name));
        }
        self.check_room(slot)?;
        settings
            .iter()
            .try_for_each(|(name, value)| self.find_change(slot, name, *value).map(|_| ()))
    }

    /// How many more commands can wait for a later frame.
    pub fn room(&self) -> usize {
        MAX_PENDING_COMMANDS - self.pending_count
    }

    /// Queues a command for the frame `at`, counted from the first one rendered.
    ///
    /// A frame that has already been rendered means "now", so 0 always does.
    /// Commands for the same frame apply in the order they were given.
    ///
    /// # Errors
    ///
    /// Refuses names it does not know, numbers out of range, and commands for later when too many
    /// are waiting. A command for now never waits, so a sound can always be stopped.
    pub fn schedule(&mut self, at: u64, command: Command<'_>) -> Result<(), CommandError> {
        let Some(action) = self.look_up(at, &command)? else { return Ok(()) };
        if at <= self.position {
            self.apply_due_actions(self.position);
            if let Action::Start { layer, slot, .. } = action
                && self.layers[layer].is_none()
            {
                self.check_room(slot)?;
            }
            self.apply(action, self.position);
            return Ok(());
        }
        if self.pending_count == MAX_PENDING_COMMANDS {
            return Err(CommandError::TooManyPending);
        }
        let waiting = &self.pending[..self.pending_count];
        let slot = waiting.partition_point(|other| other.is_some_and(|other| other.at > at));
        self.pending.copy_within(slot..self.pending_count, slot + 1);
        self.pending[slot] = Some(Pending { at, action });
        self.pending_count += 1;
        Ok(())
    }

    /// Finds everything that a command names, and checks its numbers, so that nothing after this
    /// has to. Returns nothing for a setting or a note of a layer that is silent.
    fn look_up(&mut self, at: u64, command: &Command<'_>) -> Result<Option<Action>, CommandError> {
        Ok(Some(match *command {
            Command::Start { layer, sound, settings, level } => {
                let (layer, level) = (Self::check_layer(layer)?, check_level(level)?);
                let slot = self.sound_called(sound, 0)?;
                let settings = find_settings(self.library.program(slot).head, settings)?;
                Action::Start { layer, slot, settings, level }
            }
            Command::SetLevel { layer, level } => {
                Action::SetLevel { layer: Self::check_layer(layer)?, level: check_level(level)? }
            }
            Command::Set { layer, setting, value } => {
                let layer = Self::check_layer(layer)?;
                let Some(slot) = self.slot_on(layer, at) else {
                    check_placing(setting, value)?;
                    return Ok(None);
                };
                let change = self.find_change(slot, setting, value)?;
                Action::Set { layer, slot, change }
            }
            Command::PlayNote { layer, hertz, force, seconds } => {
                let (layer, note) =
                    (Self::check_layer(layer)?, check_note([hertz, force, seconds])?);
                let Some(slot) = self.slot_on(layer, at) else { return Ok(None) };
                let sound = self.library.program(slot).head;
                if sound.note.is_none() {
                    return Err(CommandError::TakesNoNotes(sound.name));
                }
                Action::PlayNote { layer, slot, note }
            }
            Command::Stop { layer } => Action::Stop { layer: Self::check_layer(layer)? },
            _ => return check_mix(command),
        }))
    }

    /// Makes sure that a sound could start now, on a layer that is silent.
    fn check_room(&self, slot: usize) -> Result<(), CommandError> {
        let has_room = self.memory.has_room(self.library.program(slot).word_count);
        if has_room { Ok(()) } else { Err(CommandError::NoRoom) }
    }

    /// Finds what a setting of a sound changes.
    pub(crate) fn find_change(
        &self,
        slot: usize,
        name: &str,
        value: f32,
    ) -> Result<Change, CommandError> {
        let sound = self.library.program(slot).head;
        let change = find_change(sound, name, value)?;
        let loops =
            matches!(change, Change::Placing(Placing::Loop, seconds) if seconds >= SHORTEST_LOOP);
        if loops && !Memory::<LAYERS>::has_room_to_loop(sound.word_count) {
            return Err(CommandError::NoRoom);
        }
        Ok(change)
    }

    fn check_layer(layer: usize) -> Result<usize, CommandError> {
        let highest = LAYERS - 1;
        if layer <= highest { Ok(layer) } else { Err(CommandError::NoSuchLayer { highest }) }
    }

    /// Where in the library a sound is. One that is built in is added first if it has to be, and
    /// the sounds that are `wanted` stay there.
    pub(crate) fn sound_called(
        &mut self,
        name: &str,
        wanted: Slots,
    ) -> Result<usize, CommandError> {
        if let Some(slot) = self.library.find(name) {
            return Ok(slot);
        }
        let mut built_in = BUILT_IN_SOUNDS.iter();
        let (_, file) = built_in
            .find(|(known, _)| *known == name)
            .ok_or(CommandError::NoSuchSound(Name::of(name)))?;
        let in_use = self.slots_in_use() | wanted;
        // Each of these files can be read, as a test makes sure.
        self.library.add(file.as_bytes(), Origin::BuiltIn, in_use).map_err(|_| CommandError::NoRoom)
    }

    /// Which sound a layer plays at the frame `at`, as far as is known by now.
    fn slot_on(&self, layer: usize, at: u64) -> Option<usize> {
        let at = at.max(self.position);
        // The last to apply comes first.
        let waiting = self.pending[..self.pending_count].iter().flatten();
        let starts =
            waiting.filter(|pending| pending.at <= at).filter_map(|pending| match pending.action {
                Action::Start { layer: other, slot, .. } if other == layer => Some(slot),
                _ => None,
            });
        starts.chain(self.layers[layer].as_ref().map(Layer::slot)).next()
    }

    /// The sounds that a layer plays, or that a command is waiting for.
    fn slots_in_use(&self) -> Slots {
        let playing = self.layers.iter().flatten().map(Layer::slot);
        let waiting = self.pending[..self.pending_count].iter().flatten();
        let waiting = waiting.filter_map(|pending| match pending.action {
            Action::Start { slot, .. }
            | Action::Set { slot, .. }
            | Action::PlayNote { slot, .. } => Some(slot),
            _ => None,
        });
        playing.chain(waiting).fold(0, |slots, slot| slots | 1 << slot)
    }

    /// Goes back to the beginning with this seed, silent at once, as if the engine were new. Only
    /// the sounds that were added stay.
    pub fn start_over(&mut self, seed: u64) {
        self.seed = seed;
        self.position = 0;
        self.layers = [const { None }; LAYERS];
        self.memory.clear();
        self.pending_count = 0;
        (self.refused, self.broken) = (0, 0);
        self.harmony = Harmony { key: 0.0, scale: 0.0 };
        self.echo.start_over(0.5);
        self.volume = Glide::at(1.0);
        self.fade = USUAL_FADE_FRAMES;
        self.limiter = Limiter::new();
    }

    /// Renders the next block, replacing what is in `left` and `right`.
    ///
    /// No sample goes past 0.891, where 1 is full level. A mix that would is turned down
    /// at once, and comes back up by about 3 dB a second.
    pub fn render(&mut self, left: &mut [f32; BLOCK_FRAMES], right: &mut [f32; BLOCK_FRAMES]) {
        let [mut mix, mut sent] = [[[0.0; 2]; BLOCK_FRAMES]; 2];
        // Split the block wherever a command falls, so each lands on its exact frame.
        let mut start = 0;
        while start < BLOCK_FRAMES {
            self.apply_due_actions(self.position + start as u64);
            let end = self.next_split();
            self.make_layers(start);
            self.mix_layers(&mut mix[start..end], &mut sent[start..end]);
            self.memory.shares().close_gaps(&mut self.layers);
            start = end;
        }
        for ((left, right), frame) in left.iter_mut().zip(right).zip(mix) {
            [*left, *right] = self.limiter.next(frame).map(keep_safe);
        }
        self.position += BLOCK_FRAMES as u64;
    }

    /// Makes sure that each layer has its next frames, from `start` in this block. It works out
    /// as many as it can, because every cut costs time.
    fn make_layers(&mut self, start: usize) {
        let now = self.position + start as u64;
        for (index, layer) in self.layers.iter_mut().enumerate() {
            let Some(layer) = layer.as_mut().filter(|layer| layer.is_out()) else { continue };
            let mut waiting = self.pending[..self.pending_count].iter().rev().flatten();
            let change = waiting.find(|pending| pending.action.changes_sound_of(index));
            let away = change.map_or(u64::MAX, |pending| pending.at - now);
            let count = away.min((BLOCK_FRAMES - start) as u64) as usize;
            let program = self.library.program(layer.slot());
            let shares = self.memory.shares();
            layer.make(&mut Stage { program, signals: &mut self.signals, shares }, count);
        }
    }

    /// Adds up the layers, their echo and the volume. `mix`, and what is `sent` to the
    /// echo, both start silent.
    fn mix_layers(&mut self, mix: &mut [[f32; 2]], sent: &mut [[f32; 2]]) {
        for slot in &mut self.layers {
            if let Some(layer) = slot {
                let is_sound = layer.mix_into(mix, sent);
                self.broken = self.broken.saturating_add(u32::from(!is_sound));
                if !is_sound || layer.has_ended() {
                    *slot = None;
                    self.memory.shares().leave_gap();
                }
            }
        }
        for (mix, sent) in mix.iter_mut().zip(sent) {
            if !self.echo.is_over() || *sent != [0.0; 2] {
                add(mix, self.echo.next(*sent));
            }
            let volume = self.volume.next();
            *mix = mix.map(|sample| sample * volume);
        }
    }

    fn next_pending(&self) -> Option<Pending> {
        self.pending[..self.pending_count].last().copied().flatten()
    }

    fn next_split(&self) -> usize {
        let frames_away = self.next_pending().map_or(u64::MAX, |next| next.at - self.position);
        frames_away.min(BLOCK_FRAMES as u64) as usize
    }

    fn apply_due_actions(&mut self, now: u64) {
        while let Some(next) = self.next_pending().filter(|next| next.at <= now) {
            self.pending_count -= 1;
            self.apply(next.action, now);
        }
    }

    pub(crate) fn apply(&mut self, action: Action, now: u64) {
        let mut shares = self.memory.shares();
        match action {
            Action::Start { layer: index, slot, settings, level } => {
                let program = self.library.program(slot);
                match &mut self.layers[index] {
                    Some(layer) if layer.slot() == slot => {
                        layer.resume(&mut shares, program, &settings, level, self.fade);
                    }
                    Some(_) => self.refused = self.refused.saturating_add(1),
                    empty => {
                        let random = Random::for_part(self.seed, [index as u64, now]);
                        let harmony = self.harmony;
                        *empty =
                            Layer::start(&mut shares, program, slot, &settings, harmony, random);
                        if let Some(layer) = empty {
                            layer.fade_in(program, level, self.fade);
                        }
                        self.refused = self.refused.saturating_add(u32::from(empty.is_none()));
                    }
                }
            }
            Action::SetLevel { layer, level } => {
                if let Some(layer) = &mut self.layers[layer] {
                    layer.set_level(level);
                }
            }
            Action::Set { layer, slot, change } => {
                if let Some(layer) = playing(&mut self.layers[layer], slot) {
                    layer.set(&mut shares, self.library.program(slot), change);
                }
            }
            Action::PlayNote { layer, slot, note } => {
                if let Some(layer) = playing(&mut self.layers[layer], slot) {
                    layer.play_note(&mut shares, self.library.program(slot), note);
                }
            }
            Action::Stop { layer } => {
                if let Some(layer) = &mut self.layers[layer] {
                    layer.stop(self.fade);
                }
            }
            Action::SetFade(frames) => self.fade = frames,
            Action::SetVolume(volume) => self.volume.go_to(volume, LEVEL_FRAMES),
            Action::SetSpace(space) => self.echo.set_space(space),
            Action::SetKey(key) => self.set_harmony(Harmony { key, ..self.harmony }),
            Action::SetScale(scale) => self.set_harmony(Harmony { scale, ..self.harmony }),
        }
    }

    fn set_harmony(&mut self, harmony: Harmony) {
        self.harmony = harmony;
        for layer in self.layers.iter_mut().flatten() {
            layer.set_harmony(harmony);
        }
    }
}

/// The layer, if it plays the sound that is in this slot.
fn playing(layer: &mut Option<Layer>, slot: usize) -> Option<&mut Layer> {
    layer.as_mut().filter(|layer| layer.slot() == slot)
}

/// Keeps a sample between -1 and 1, and turns NaN into silence.
///
/// The layers and the limiter already see to both. This is here in case they are ever wrong.
fn keep_safe(sample: f32) -> f32 {
    if sample.is_nan() { 0.0 } else { sample.clamp(-1.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::{Engine, keep_safe};
    use crate::{BLOCK_FRAMES, Command};

    #[test]
    fn nothing_dangerous_gets_out() {
        let unsafe_samples = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 8.0, -8.0, 0.5];
        assert_eq!(unsafe_samples.map(keep_safe), [0.0, 1.0, -1.0, 1.0, -1.0, 0.5]);
    }

    #[test]
    fn a_broken_layer_is_silenced_and_counted_and_the_others_play_on() {
        let start = |layer, sound| Command::Start { layer, sound, settings: &[], level: 0.5 };
        let [mut broken, mut alone] = [Engine::new(7), Engine::new(7)];
        let [mut heard, mut expected] = [[[0.0; BLOCK_FRAMES]; 2]; 2];
        for engine in [&mut broken, &mut alone] {
            engine.schedule(0, start(0, "noise")).unwrap();
        }
        broken.schedule(0, start(1, "tone")).unwrap();
        // The echo would remember a bad sample forever.
        broken.schedule(0, Command::Set { layer: 1, setting: "echo", value: 1.0 }).unwrap();
        broken.layers[1].as_mut().unwrap().break_it();
        for _ in 0..1_000 {
            let [left, right] = &mut heard;
            broken.render(left, right);
            let [left, right] = &mut expected;
            alone.render(left, right);
            assert_eq!(heard, expected);
        }
        assert_eq!((broken.broken_layers(), alone.broken_layers()), (1, 0));
    }
}
