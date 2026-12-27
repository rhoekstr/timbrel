//! Many short sounds at once: drops, bubbles, crackles.

/// A sound that ends by itself.
pub(crate) trait ShortSound {
    /// The next left and right sample.
    fn next(&mut self) -> (f32, f32);
    fn is_over(&self) -> bool;
}

/// Room for `ROOM` sounds. When it is full, one more would not be heard among the others, so
/// it is left out.
pub(crate) struct Pool<S, const ROOM: usize> {
    /// The first `count` are sounding.
    sounds: [Option<S>; ROOM],
    count: usize,
}

impl<S: ShortSound, const ROOM: usize> Pool<S, ROOM> {
    pub(crate) const fn new() -> Self {
        Self { sounds: [const { None }; ROOM], count: 0 }
    }

    pub(crate) fn has_room(&self) -> bool {
        self.count < ROOM
    }

    pub(crate) fn add(&mut self, sound: S) {
        if let Some(slot) = self.sounds.get_mut(self.count) {
            *slot = Some(sound);
            self.count += 1;
        }
    }

    /// Adds the next sample of every sound to `left` and `right`.
    pub(crate) fn add_to(&mut self, left: &mut f32, right: &mut f32) {
        let mut index = 0;
        while index < self.count {
            let Some(sound) = &mut self.sounds[index] else { return };
            let sample = sound.next();
            *left += sample.0;
            *right += sample.1;
            if sound.is_over() {
                self.count -= 1;
                self.sounds.swap(index, self.count);
            } else {
                index += 1;
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.count
    }
}
