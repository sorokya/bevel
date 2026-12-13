//! Finding and replacing in a string: the model behind the Find and Replace dialogs.
//!
//! Matching is case-insensitive by comparing characters with Unicode's simple lowercase
//! mapping (one character in, one out, so indices map back to the original text). "Whole
//! word" accepts an alphanumeric or underscore on either side. The dialog itself never
//! changes the document; the app asks these functions and applies the result.

/// Which way the Find dialog searches from the caret or selection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum FindDirection {
    Up,
    #[default]
    Down,
}

/// What the user asked the Find or Replace dialog for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindRequest {
    pub what: String,
    pub replace: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub direction: FindDirection,
}

impl FindRequest {
    /// A request for `what`, searching down.
    pub fn new(what: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            ..Self::default()
        }
    }

    pub fn match_case(mut self, match_case: bool) -> Self {
        self.match_case = match_case;
        self
    }

    pub fn whole_word(mut self, whole_word: bool) -> Self {
        self.whole_word = whole_word;
        self
    }

    pub fn direction(mut self, direction: FindDirection) -> Self {
        self.direction = direction;
        self
    }

    pub fn replace(mut self, replace: impl Into<String>) -> Self {
        self.replace = replace.into();
        self
    }
}

/// One match in the text, as byte offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindMatch {
    pub start: usize,
    pub end: usize,
    /// The search passed the end (or the beginning, when searching up) and wrapped.
    pub wrapped: bool,
}

/// The next match at or after `from` (or before it, searching up). Searches wrap.
pub fn find_next(text: &str, from: usize, request: &FindRequest) -> Option<FindMatch> {
    let haystack = Chars::new(text);
    let needle = Chars::new(&request.what);
    if needle.chars.is_empty() {
        return None;
    }
    let from = from.min(text.len());
    let matches = |start_char: usize| -> Option<(usize, usize)> {
        haystack.match_at(start_char, &needle, request.match_case)
    };
    let boundary_ok = |start_char: usize, end_char: usize| -> bool {
        if !request.whole_word {
            return true;
        }
        let before = start_char
            .checked_sub(1)
            .and_then(|index| haystack.chars.get(index))
            .copied();
        let after = haystack.chars.get(end_char).copied();
        !before.is_some_and(is_word) && !after.is_some_and(is_word)
    };
    match request.direction {
        FindDirection::Down => {
            let start_char = haystack.char_at_or_after(from);
            let mut found = None;
            for start in start_char..haystack.len() {
                if let Some((start_byte, end_byte)) = matches(start)
                    && boundary_ok(start, start + needle.len())
                {
                    found = Some(FindMatch {
                        start: start_byte,
                        end: end_byte,
                        wrapped: false,
                    });
                    break;
                }
            }
            if found.is_none() && start_char > 0 {
                for start in 0..start_char {
                    if let Some((start_byte, end_byte)) = matches(start)
                        && boundary_ok(start, start + needle.len())
                    {
                        found = Some(FindMatch {
                            start: start_byte,
                            end: end_byte,
                            wrapped: true,
                        });
                        break;
                    }
                }
            }
            found
        }
        FindDirection::Up => {
            // Strictly before the caret, so finding up from a selection's start moves to the
            // previous match instead of returning the same one.
            let limit = haystack.char_at_or_before(from);
            let mut found = None;
            for start in (0..limit).rev() {
                if start + needle.len() > haystack.len() {
                    continue;
                }
                if let Some((start_byte, end_byte)) = matches(start)
                    && boundary_ok(start, start + needle.len())
                {
                    found = Some(FindMatch {
                        start: start_byte,
                        end: end_byte,
                        wrapped: false,
                    });
                    break;
                }
            }
            if found.is_none() {
                for start in (limit..=haystack.len()).rev() {
                    if start + needle.len() > haystack.len() {
                        continue;
                    }
                    if let Some((start_byte, end_byte)) = matches(start)
                        && boundary_ok(start, start + needle.len())
                    {
                        found = Some(FindMatch {
                            start: start_byte,
                            end: end_byte,
                            wrapped: true,
                        });
                        break;
                    }
                }
            }
            found
        }
    }
}

/// Replaces every match, returning the new text and how many were replaced.
pub fn replace_all(text: &str, request: &FindRequest) -> (String, usize) {
    let haystack = Chars::new(text);
    let needle = Chars::new(&request.what);
    if needle.chars.is_empty() {
        return (text.to_owned(), 0);
    }
    let mut result = String::with_capacity(text.len());
    let mut copied = 0;
    let mut count = 0;
    let mut start = 0;
    while start + needle.len() <= haystack.len() {
        let Some((start_byte, end_byte)) = haystack.match_at(start, &needle, request.match_case)
        else {
            start += 1;
            continue;
        };
        let whole_word_ok = if request.whole_word {
            let before = start
                .checked_sub(1)
                .and_then(|index| haystack.chars.get(index));
            let after = haystack.chars.get(start + needle.len());
            !before.is_some_and(|c| is_word(*c)) && !after.is_some_and(|c| is_word(*c))
        } else {
            true
        };
        if !whole_word_ok {
            start += 1;
            continue;
        }
        result.push_str(&text[copied..start_byte]);
        result.push_str(&request.replace);
        copied = end_byte;
        count += 1;
        start += needle.len();
    }
    result.push_str(&text[copied..]);
    (result, count)
}

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

struct Chars<'a> {
    text: &'a str,
    chars: Vec<char>,
    /// The byte offset of every character, plus the end of the text.
    bytes: Vec<usize>,
}

impl<'a> Chars<'a> {
    fn new(text: &'a str) -> Self {
        let mut chars = Vec::new();
        let mut bytes = Vec::new();
        for (offset, character) in text.char_indices() {
            chars.push(character);
            bytes.push(offset);
        }
        bytes.push(text.len());
        Self { text, chars, bytes }
    }

    fn len(&self) -> usize {
        self.chars.len()
    }

    /// The character index at or after byte `byte`.
    fn char_at_or_after(&self, byte: usize) -> usize {
        match self.bytes.binary_search(&byte) {
            Ok(index) => index.min(self.len()),
            Err(index) => index.min(self.len()),
        }
    }

    /// The character index at or before byte `byte`.
    fn char_at_or_before(&self, byte: usize) -> usize {
        match self.bytes.binary_search(&byte) {
            Ok(index) => index.min(self.len()),
            Err(index) => index.saturating_sub(1),
        }
    }

    fn same_case(&self, index: usize, other: char, match_case: bool) -> bool {
        let character = self.chars[index];
        if match_case {
            character == other
        } else {
            character.to_lowercase().eq(other.to_lowercase())
        }
    }

    fn match_at(
        &self,
        start: usize,
        needle: &Chars<'_>,
        match_case: bool,
    ) -> Option<(usize, usize)> {
        if start + needle.len() > self.len() {
            return None;
        }
        for (offset, other) in needle.chars.iter().enumerate() {
            if !self.same_case(start + offset, *other, match_case) {
                return None;
            }
        }
        Some((self.bytes[start], self.bytes[start + needle.len()]))
    }
}

impl std::ops::Deref for Chars<'_> {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.text
    }
}
