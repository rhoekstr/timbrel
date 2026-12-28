//! Moves through the text of a formula, word by word.

use super::Result;
use crate::file::Problem;
use crate::json::unescaped;

/// Moves through the letters of a formula.
#[derive(Clone, Copy)]
pub(super) struct Reader<'t> {
    text: &'t str,
    at: usize,
}

impl<'t> Reader<'t> {
    pub(super) const fn new(text: &'t str) -> Self {
        Self { text, at: 0 }
    }

    /// The letter at `at`, and how long it is as it was written. Some programs write a sign in
    /// JSON as `\u003c`. Anything outside plain ASCII is no part of a formula.
    fn letter(&self, at: usize) -> Option<(u8, usize)> {
        let rest = &self.text.as_bytes()[at..];
        let length = match rest {
            [b'\\', b'u', ..] => 6,
            [b'\\', ..] => 2,
            [letter, ..] => return Some((*letter, 1)),
            [] => return None,
        };
        let letter = unescaped(self.text.get(at..at + length)?).next()?;
        Some((u8::try_from(letter).unwrap_or(u8::MAX), length))
    }

    fn skip_space(&mut self) {
        while let Some((b' ' | b'\t' | b'\n' | b'\r', length)) = self.letter(self.at) {
            self.at += length;
        }
    }

    pub(super) fn peek(&mut self) -> Option<u8> {
        self.skip_space();
        self.letter(self.at).map(|(letter, _)| letter)
    }

    /// Steps over `sign` if it is next.
    pub(super) fn eat(&mut self, sign: &str) -> bool {
        self.skip_space();
        let mut at = self.at;
        for sign in sign.bytes() {
            match self.letter(at) {
                Some((letter, length)) if letter == sign => at += length,
                _ => return false,
            }
        }
        self.at = at;
        true
    }

    pub(super) fn expect(&mut self, sign: &'static str) -> Result<()> {
        if self.eat(sign) { Ok(()) } else { Err(Problem::Expected(sign)) }
    }

    pub(super) fn eat_word(&mut self, word: &str) -> bool {
        let before = self.at;
        let is_next = self.name() == Some(word);
        if !is_next {
            self.at = before;
        }
        is_next
    }

    pub(super) fn expect_word(&mut self, word: &'static str) -> Result<()> {
        if self.eat_word(word) { Ok(()) } else { Err(Problem::Expected(word)) }
    }

    fn take_while(&mut self, is_part: impl Fn(u8) -> bool) -> &'t str {
        let from = self.at;
        while self.text.as_bytes().get(self.at).is_some_and(|letter| is_part(*letter)) {
            self.at += 1;
        }
        &self.text[from..self.at]
    }

    pub(super) fn name(&mut self) -> Option<&'t str> {
        if !self.peek()?.is_ascii_lowercase() {
            return None;
        }
        Some(self.take_while(|letter| {
            letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'_'
        }))
    }

    /// Like `12` or `0.05`.
    pub(super) fn number(&mut self) -> Result<Option<f32>> {
        if !self.peek().is_some_and(|letter| letter.is_ascii_digit()) {
            return Ok(None);
        }
        let digits = self.take_while(|letter| letter.is_ascii_digit() || letter == b'.');
        let number: f64 = digits.parse().map_err(|_| Problem::Expected("a number"))?;
        let number = number as f32;
        if number.is_finite() {
            Ok(Some(number))
        } else {
            Err(Problem::Expected("a smaller number"))
        }
    }

    /// Steps over a pair of brackets and all that is between them, if they are next.
    pub(super) fn skip_brackets(&mut self) -> Result<()> {
        if self.peek() != Some(b'(') {
            return Ok(());
        }
        let mut open = 0;
        while let Some((letter, length)) = self.letter(self.at) {
            self.at += length;
            match letter {
                b'(' => open += 1,
                b')' => open -= 1,
                _ => {}
            }
            if open == 0 {
                return Ok(());
            }
        }
        Err(Problem::Expected(")"))
    }
}
