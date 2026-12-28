//! Reads JSON without copying any of it or claiming memory.
//!
//! [`read`] checks a whole text first. After that a [`Value`] is only a place in it, so
//! looking inside one cannot fail.

use core::iter::from_fn;

/// How many lists and objects can be inside each other. A scene needs three.
const DEEPEST: u32 = 16;

/// Where a text stops being JSON, and what it needs there.
#[derive(Debug, PartialEq)]
pub(crate) struct Mistake {
    pub(crate) at: usize,
    pub(crate) expected: &'static str,
}

/// One value in a text that has been checked.
#[derive(Clone, Copy)]
pub(crate) struct Value<'a> {
    /// The whole text up to the end of this value.
    text: &'a str,
    start: usize,
}

/// Checks that `text` is one JSON value, and returns it.
pub(crate) fn read(text: &str) -> Result<Value<'_>, Mistake> {
    let mut cursor = Cursor { text, at: 0 };
    let value = cursor.value(0)?;
    cursor.skip_space();
    if cursor.at < text.len() { Err(cursor.mistake("nothing more")) } else { Ok(value) }
}

/// The line that this byte is on, counted from 1.
pub(crate) fn line_at(file: &[u8], at: usize) -> usize {
    1 + file[..at].iter().filter(|byte| **byte == b'\n').count()
}

impl<'a> Value<'a> {
    /// The line that it starts on.
    pub(crate) fn line(self) -> usize {
        line_at(self.text.as_bytes(), self.start)
    }

    pub(crate) fn number(self) -> Option<f64> {
        // Rust also reads "inf" and "nan", but no JSON value looks like those.
        self.source().parse().ok()
    }

    pub(crate) fn truth(self) -> Option<bool> {
        self.source().parse().ok()
    }

    /// What is between the quotes, as it was written, if this is a string.
    pub(crate) fn string(self) -> Option<&'a str> {
        self.source().strip_prefix('"')?.strip_suffix('"')
    }

    /// The characters that it stands for, if this is a string.
    pub(crate) fn letters(self) -> Option<impl Iterator<Item = char>> {
        self.string().map(unescaped)
    }

    /// Whether this is a string that says `text`.
    pub(crate) fn says(self, text: &str) -> bool {
        self.letters().is_some_and(|letters| letters.eq(text.chars()))
    }

    /// Each name in this object and its value, or nothing if it is not an object.
    pub(crate) fn members(self) -> Option<impl Iterator<Item = (Self, Self)>> {
        let mut cursor = self.inside(b'{')?;
        Some(from_fn(move || {
            let name = cursor.next_part()?;
            cursor.skip_space();
            cursor.eat(b':');
            Some((name, cursor.value(0).ok()?))
        }))
    }

    /// Each value in this list, or nothing if it is not a list.
    pub(crate) fn items(self) -> Option<impl Iterator<Item = Self>> {
        let mut cursor = self.inside(b'[')?;
        Some(from_fn(move || cursor.next_part()))
    }

    fn source(self) -> &'a str {
        &self.text[self.start..]
    }

    fn inside(self, open: u8) -> Option<Cursor<'a>> {
        let mut cursor = Cursor { text: self.text, at: self.start };
        cursor.eat(open).then_some(cursor)
    }
}

/// The characters that a string stands for. Half of a surrogate pair becomes a mark for a
/// character that is not known.
pub(crate) fn unescaped(written: &str) -> impl Iterator<Item = char> {
    let mut letters = written.chars();
    from_fn(move || {
        let letter = letters.next()?;
        if letter != '\\' {
            return Some(letter);
        }
        Some(match letters.next()? {
            'b' => '\u{8}',
            'f' => '\u{c}',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'u' => {
                let digits = letters.by_ref().take(4).filter_map(|digit| digit.to_digit(16));
                let code = digits.fold(0, |code, digit| 16 * code + digit);
                char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
            }
            same => same,
        })
    })
}

/// Moves through a text. It only ever stops between two whole characters.
struct Cursor<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Cursor<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    /// Steps over `byte` if it is next.
    fn eat(&mut self, byte: u8) -> bool {
        let is_next = self.peek() == Some(byte);
        self.at += usize::from(is_next);
        is_next
    }

    fn mistake(&self, expected: &'static str) -> Mistake {
        Mistake { at: self.at, expected }
    }

    fn expect(&mut self, byte: u8, expected: &'static str) -> Result<(), Mistake> {
        if self.eat(byte) { Ok(()) } else { Err(self.mistake(expected)) }
    }

    fn skip_space(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.at += 1;
        }
    }

    /// In a list or object that has been checked, the next value or name, if any are left.
    fn next_part(&mut self) -> Option<Value<'a>> {
        self.skip_space();
        self.eat(b',');
        // Fails at the closing bracket, which starts no value.
        self.value(0).ok()
    }

    /// Checks the next value and steps over it.
    fn value(&mut self, depth: u32) -> Result<Value<'a>, Mistake> {
        self.skip_space();
        let start = self.at;
        match self.peek() {
            Some(b'{' | b'[') if depth == DEEPEST => {
                return Err(self.mistake("fewer brackets inside each other"));
            }
            Some(b'{') => self.object(depth + 1)?,
            Some(b'[') => self.list(depth + 1)?,
            Some(b'"') => self.quoted()?,
            Some(b'-' | b'0'..=b'9') => self.number()?,
            _ => {
                let rest = &self.text[start..];
                let word = ["true", "false", "null"].iter().find(|word| rest.starts_with(**word));
                self.at += word.ok_or_else(|| self.mistake("a value"))?.len();
            }
        }
        Ok(Value { text: &self.text[..self.at], start })
    }

    fn object(&mut self, depth: u32) -> Result<(), Mistake> {
        self.at += 1;
        self.skip_space();
        if self.eat(b'}') {
            return Ok(());
        }
        loop {
            self.skip_space();
            if self.peek() != Some(b'"') {
                return Err(self.mistake("a name in double quotes"));
            }
            self.quoted()?;
            self.skip_space();
            self.expect(b':', "a colon")?;
            self.value(depth)?;
            self.skip_space();
            if self.eat(b'}') {
                return Ok(());
            }
            self.expect(b',', "a comma or }")?;
        }
    }

    fn list(&mut self, depth: u32) -> Result<(), Mistake> {
        self.at += 1;
        self.skip_space();
        if self.eat(b']') {
            return Ok(());
        }
        loop {
            self.value(depth)?;
            self.skip_space();
            if self.eat(b']') {
                return Ok(());
            }
            self.expect(b',', "a comma or ]")?;
        }
    }

    fn quoted(&mut self) -> Result<(), Mistake> {
        self.at += 1;
        loop {
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(());
                }
                Some(b'\\') => {
                    self.at += 1;
                    self.escape()?;
                }
                None | Some(..b' ') => return Err(self.mistake("a closing quote")),
                Some(_) => self.at += 1,
            }
        }
    }

    fn escape(&mut self) -> Result<(), Mistake> {
        let digits = match self.peek() {
            Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => 0,
            Some(b'u') => 4,
            _ => return Err(self.mistake("a letter that can follow a backslash")),
        };
        self.at += 1;
        for _ in 0..digits {
            if !self.peek().is_some_and(|digit| digit.is_ascii_hexdigit()) {
                return Err(self.mistake("four digits from 0 to f"));
            }
            self.at += 1;
        }
        Ok(())
    }

    /// A number: `-1.5e3` has every part that one can have.
    fn number(&mut self) -> Result<(), Mistake> {
        self.eat(b'-');
        // JSON has no number that starts with a spare 0.
        if !self.eat(b'0') {
            self.digits()?;
        }
        if self.eat(b'.') {
            self.digits()?;
        }
        if self.eat(b'e') || self.eat(b'E') {
            let _ = self.eat(b'+') || self.eat(b'-');
            self.digits()?;
        }
        Ok(())
    }

    /// At least one.
    fn digits(&mut self) -> Result<(), Mistake> {
        let start = self.at;
        while let Some(b'0'..=b'9') = self.peek() {
            self.at += 1;
        }
        if self.at == start { Err(self.mistake("a digit")) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::string::String;
    use std::vec::Vec;

    use super::{DEEPEST, Mistake, read};

    #[test]
    fn it_accepts_what_json_allows() {
        for text in [
            "0",
            "-0",
            "1.5e3",
            "1E-2",
            " [ ] ",
            "{}",
            "[1,2 , 3]",
            r#""""#,
            r#""\"\\\/\b\f\n\r\t\u00e9\uD83C""#,
            "\"é 🌧\"",
            "true",
            "[false,null]",
            r#"{"a":{"b":[{}]},"a":1}"#,
        ] {
            assert!(read(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn it_refuses_the_rest_and_says_where() {
        for (text, at, expected) in [
            ("", 0, "a value"),
            ("[1,]", 3, "a value"),
            ("[1 2]", 3, "a comma or ]"),
            ("[1", 2, "a comma or ]"),
            ("{,}", 1, "a name in double quotes"),
            (r#"{"a":1,}"#, 7, "a name in double quotes"),
            (r#"{"a" 1}"#, 5, "a colon"),
            (r#"{"a":1"#, 6, "a comma or }"),
            ("1 1", 2, "nothing more"),
            ("01", 1, "nothing more"),
            ("+1", 0, "a value"),
            ("-", 1, "a digit"),
            ("1.", 2, "a digit"),
            (".5", 0, "a value"),
            ("1e", 2, "a digit"),
            ("NaN", 0, "a value"),
            ("-Infinity", 1, "a digit"),
            ("tru", 0, "a value"),
            ("'a'", 0, "a value"),
            ("\"a", 2, "a closing quote"),
            ("\"a\nb\"", 2, "a closing quote"),
            (r#""\x""#, 2, "a letter that can follow a backslash"),
            (r#""\u00g0""#, 5, "four digits from 0 to f"),
            ("// a\n1", 0, "a value"),
            ("é", 0, "a value"),
        ] {
            assert_eq!(read(text).err(), Some(Mistake { at, expected }), "{text}");
        }
    }

    #[test]
    fn a_hostile_pile_of_brackets_is_refused() {
        let pile = |depth: usize| "[".repeat(depth) + &"]".repeat(depth);
        assert!(read(&pile(DEEPEST as usize)).is_ok());
        assert!(read(&pile(DEEPEST as usize + 1)).is_err());
        assert!(read(&"[".repeat(1_000_000)).is_err());
        assert!(read(&r#"{"a":"#.repeat(1_000_000)).is_err());
    }

    #[test]
    fn it_finds_what_is_inside() {
        let text = r#" { "one" : 1.5 , "li\u0073t":[ "a\/b", {"x":{}} ,-2 ],"\ud800":null } "#;
        let object = read(text).unwrap();
        let members: Vec<_> = object.members().unwrap().collect();
        assert_eq!(members.len(), 3);
        assert!(members[0].0.says("one") && members[1].0.says("list"));
        assert_eq!(members[0].1.number(), Some(1.5));
        assert!(members[2].0.says("\u{fffd}"));
        let items: Vec<_> = members[1].1.items().unwrap().collect();
        assert_eq!(items.len(), 3);
        assert!(items[0].says("a/b") && !items[0].says("a/") && !items[0].says("a/bc"));
        assert_eq!(items[0].string(), Some(r"a\/b"));
        assert_eq!(items[1].members().unwrap().count(), 1);
        assert_eq!(items[2].number(), Some(-2.0));
        assert_eq!((items[0].number(), items[2].string()), (None, None));
        assert!(object.items().is_none() && items[2].members().is_none());
    }

    #[test]
    fn cutting_or_changing_any_byte_never_panics() {
        let text = String::from(r#"{"é":[1.5e-3,"a\u00e9\n",{"b":true}],"c":-0}"#);
        for at in 0..=text.len() {
            let Some(start) = text.get(..at) else { continue };
            assert_eq!(read(start).is_ok(), at == text.len());
            for swapped in ["", "\"", "\\", "{", "]", ",", "9", "\0"] {
                let mut changed = String::from(start);
                changed.push_str(swapped);
                changed.extend(text[at..].chars().skip(1));
                if let Ok(value) = read(&changed) {
                    let members = value.members().into_iter().flatten();
                    members.for_each(|(name, value)| {
                        name.says("c");
                        value.items().into_iter().flatten().for_each(|item| {
                            item.number();
                        });
                    });
                }
            }
        }
    }
}
