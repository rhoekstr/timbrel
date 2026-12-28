//! What all the playing sounds remember, in one place.
//!
//! Most sounds need far less than the largest, and a sound that loops needs twice as much while
//! one round fades into the next. So each takes a share that is as long as it needs.

use core::mem::take;

use crate::layer::Layer;
use crate::program::MAX_WORDS;

/// How many words there are for each layer. One round of any sound fits on every layer. While it
/// fades into the next round, a loop needs a second share, from what the others leave.
const WORDS_PER_LAYER: usize = 1_600;

/// Where the words of one playing sound are.
#[derive(Clone, Copy)]
pub(crate) struct Share {
    from: usize,
    count: usize,
}

/// The room for all of them.
pub(crate) struct Memory<const LAYERS: usize> {
    words: [[u32; WORDS_PER_LAYER]; LAYERS],
    used: usize,
    has_gaps: bool,
}

/// The same for any number of layers.
pub(crate) struct Shares<'a> {
    words: &'a mut [u32],
    used: &'a mut usize,
    has_gaps: &'a mut bool,
}

impl<const LAYERS: usize> Memory<LAYERS> {
    /// Whether a sound that needs so many words can ever loop.
    pub(crate) const fn has_room_to_loop(word_count: u16) -> bool {
        2 * word_count as usize <= WORDS_PER_LAYER * LAYERS
    }

    pub(crate) const fn new() -> Self {
        const { assert!(MAX_WORDS <= WORDS_PER_LAYER) };
        Self { words: [[0; _]; _], used: 0, has_gaps: false }
    }

    /// Whether a share of so many words is free now.
    pub(crate) const fn has_room(&self, word_count: u16) -> bool {
        self.used + word_count as usize <= WORDS_PER_LAYER * LAYERS
    }

    /// Forgets everything.
    pub(crate) fn clear(&mut self) {
        (self.used, self.has_gaps) = (0, false);
    }

    pub(crate) fn shares(&mut self) -> Shares<'_> {
        let Self { words, used, has_gaps } = self;
        Shares { words: words.as_flattened_mut(), used, has_gaps }
    }
}

impl Shares<'_> {
    /// Takes a share that is empty, if there is room for it.
    pub(crate) fn take(&mut self, count: usize) -> Option<Share> {
        let share = Share { from: *self.used, count };
        self.words.get_mut(share.from..share.from + count)?.fill(0);
        *self.used += count;
        Some(share)
    }

    pub(crate) fn words(&mut self, share: Share) -> &mut [u32] {
        &mut self.words[share.from..][..share.count]
    }

    /// Says that a share is no longer needed. Its room is free once the gaps are closed.
    pub(crate) fn leave_gap(&mut self) {
        *self.has_gaps = true;
    }

    /// Moves what the layers still need together, if anything between was left.
    pub(crate) fn close_gaps(&mut self, layers: &mut [Option<Layer>]) {
        if !take(self.has_gaps) {
            return;
        }
        let (mut seen, mut kept) = (0, 0);
        // In the order in which they lie, so none is written over before it has moved.
        while let Some(share) = layers
            .iter_mut()
            .flatten()
            .flat_map(Layer::shares)
            .filter(|share| share.from >= seen)
            .min_by_key(|share| share.from)
        {
            seen = share.from + share.count;
            self.words.copy_within(share.from..seen, kept);
            share.from = kept;
            kept += share.count;
        }
        *self.used = kept;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_gives_what_there_is_and_always_empty() {
        let mut memory = Memory::<1>::new();
        let mut shares = memory.shares();
        let share = shares.take(WORDS_PER_LAYER - 10).unwrap();
        shares.words(share).fill(7);
        assert!(shares.take(11).is_none());
        assert_eq!(shares.words.len() - *shares.used, 10);
        memory.clear();
        let mut shares = memory.shares();
        let share = shares.take(WORDS_PER_LAYER).unwrap();
        assert!(shares.words(share).iter().all(|word| *word == 0));
        assert!(shares.take(1).is_none());
    }
}
