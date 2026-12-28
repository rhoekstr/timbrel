//! Names of sounds and settings, which can come from a file.

use core::fmt;
use core::str::from_utf8;

/// The most characters that are kept.
const MOST: usize = 32;

/// The name of a sound or a setting, or as much of it as fits: the first 32 characters. Safe to
/// show, because anything outside plain ASCII has become a question mark.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Name {
    /// Filled up with zeros.
    letters: [u8; MOST],
}

/// One that fits can be told from every other.
const _: () = assert!(crate::MAX_NAME_LETTERS <= MOST);

impl Name {
    pub(crate) const NONE: Self = Self { letters: [0; MOST] };

    pub(crate) fn of(text: &str) -> Self {
        Self::from_letters(text.chars())
    }

    pub(crate) fn from_letters(letters: impl Iterator<Item = char>) -> Self {
        let mut name = Self::NONE;
        for (place, letter) in name.letters.iter_mut().zip(letters) {
            *place = if matches!(letter, ' '..='~') { letter as u8 } else { b'?' };
        }
        name
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        from_utf8(&self.letters).unwrap_or_default().trim_end_matches('\0')
    }
}

impl fmt::Display for Name {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(formatter)
    }
}
