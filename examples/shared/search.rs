#![allow(dead_code)]
//! The Find in Files matcher shared by the two demo IDEs.
//!
//! Two 2002 tools iterate over a project's text and report one row per matching line. This
//! module owns the matching rules so the C++Builder-style and VS.NET-style demos agree:
//! literal text (with case and whole-word options) and a deliberately small regular-expression
//! subset. It is not a regex engine: `.` matches one character, `*` repeats the previous atom
//! (including zero times), `^` and `$` anchor to the line, `[abc]`, `[a-z]` and `[^...]` are
//! character classes, and `\` makes the next character literal. Every other character,
//! including `+ ? ( ) | { }`, is a literal. That is the subset the demos' Find in Files pages
//! advertise; both dialogs note that the full 2002 engines are out of scope.
//!
//! Matching works one line at a time, as both tools' result panes do: each hit carries its
//! one-based line, zero-based character column, length, the line's text and absolute
//! character offsets into the whole document (so a result can select the text and move the
//! caret without another scan).

/// The Find in Files option check boxes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// Compare characters exactly instead of using Unicode's simple lowercase mapping.
    pub match_case: bool,
    /// Reject a hit with a letter, digit or underscore on either side.
    pub whole_word: bool,
    /// Treat the pattern as the small regular-expression subset described above.
    pub regex: bool,
}

impl Options {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn match_case(mut self, match_case: bool) -> Self {
        self.match_case = match_case;
        self
    }

    pub fn whole_word(mut self, whole_word: bool) -> Self {
        self.whole_word = whole_word;
        self
    }

    pub fn regex(mut self, regex: bool) -> Self {
        self.regex = regex;
        self
    }
}

/// One match, in document and line coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Character offset of the first matched character in the whole text.
    pub start: usize,
    /// Character offset one past the last matched character.
    pub end: usize,
    /// One-based line number.
    pub line: usize,
    /// Zero-based character column in `text`.
    pub column: usize,
    /// Matched length in characters.
    pub length: usize,
    /// The line's text, without its `\r` or `\n`.
    pub text: String,
}

/// Why a pattern could not be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternError {
    /// There is nothing to look for.
    Empty,
    /// A `[` class has no closing `]`.
    UnterminatedClass,
}

impl PatternError {
    pub fn text(self) -> &'static str {
        match self {
            PatternError::Empty => "Enter text to find.",
            PatternError::UnterminatedClass => "Unterminated character class.",
        }
    }
}

/// Every match of `pattern` in `text`, in document order. Matches do not overlap.
pub fn find_all(text: &str, pattern: &str, options: Options) -> Result<Vec<Hit>, PatternError> {
    if pattern.is_empty() {
        return Err(PatternError::Empty);
    }
    let pattern = if options.regex {
        Compiled::Regex(parse(pattern)?)
    } else {
        Compiled::Literal(pattern.chars().collect())
    };
    let mut hits = Vec::new();
    let mut base = 0;
    for (index, line) in text.split('\n').enumerate() {
        let raw_len = line.chars().count();
        let line = line.strip_suffix('\r').unwrap_or(line);
        let chars: Vec<char> = line.chars().collect();
        let mut start = 0;
        while start <= chars.len() {
            let Some(end) = pattern.end_at(&chars, start, options.match_case) else {
                start += 1;
                continue;
            };
            if end <= start {
                // A `*` pattern can match nothing; the tools never report empty hits.
                start += 1;
                continue;
            }
            if options.whole_word
                && (start
                    .checked_sub(1)
                    .and_then(|before| chars.get(before))
                    .is_some_and(|character| is_word(*character))
                    || chars.get(end).is_some_and(|character| is_word(*character)))
            {
                start += 1;
                continue;
            }
            hits.push(Hit {
                start: base + start,
                end: base + end,
                line: index + 1,
                column: start,
                length: end - start,
                text: line.to_owned(),
            });
            start = end;
        }
        // The line's `\r` (when present) and the `\n` that separated it are characters too.
        base += raw_len + 1;
    }
    Ok(hits)
}

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// The character as it compares when case is ignored. Simple lowercase keeps one character
/// per character, so columns stay in step with the source.
fn fold(character: char, match_case: bool) -> char {
    if match_case {
        return character;
    }
    character.to_lowercase().next().unwrap_or(character)
}

enum Compiled {
    Literal(Vec<char>),
    Regex(Vec<Token>),
}

impl Compiled {
    /// The character offset one past a match starting at `at`, if any.
    fn end_at(&self, line: &[char], at: usize, match_case: bool) -> Option<usize> {
        match self {
            Compiled::Literal(needle) => {
                if at + needle.len() > line.len() {
                    return None;
                }
                for (offset, expected) in needle.iter().enumerate() {
                    if fold(line[at + offset], match_case) != fold(*expected, match_case) {
                        return None;
                    }
                }
                Some(at + needle.len())
            }
            Compiled::Regex(tokens) => match_here(tokens, 0, line, at, match_case),
        }
    }
}

/// A class character: a single character or an inclusive range.
#[derive(Debug, Clone, Copy)]
enum ClassItem {
    Single(char),
    Range(char, char),
}

#[derive(Debug, Clone)]
struct Class {
    negated: bool,
    items: Vec<ClassItem>,
}

impl Class {
    fn matches(&self, character: char, match_case: bool) -> bool {
        let character = fold(character, match_case);
        let found = self.items.iter().any(|item| match *item {
            ClassItem::Single(single) => fold(single, match_case) == character,
            ClassItem::Range(first, last) => {
                let (first, last) = (fold(first, match_case), fold(last, match_case));
                first <= character && character <= last
            }
        });
        found != self.negated
    }
}

#[derive(Debug, Clone)]
enum Atom {
    Literal(char),
    Any,
    Class(Class),
}

impl Atom {
    fn matches(&self, character: char, match_case: bool) -> bool {
        match self {
            Atom::Literal(expected) => fold(*expected, match_case) == fold(character, match_case),
            Atom::Any => true,
            Atom::Class(class) => class.matches(character, match_case),
        }
    }
}

#[derive(Debug, Clone)]
enum Token {
    Start,
    End,
    Atom(Atom),
    /// An atom followed by `*`: zero or more.
    Star(Atom),
}

fn parse(pattern: &str) -> Result<Vec<Token>, PatternError> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut tokens: Vec<Token> = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        match character {
            '^' => tokens.push(Token::Start),
            '$' => tokens.push(Token::End),
            '.' => tokens.push(Token::Atom(Atom::Any)),
            '*' => match tokens.pop() {
                Some(Token::Atom(atom)) => tokens.push(Token::Star(atom)),
                Some(other) => {
                    // A `*` after an anchor or another `*` has no atom to repeat.
                    tokens.push(other);
                    tokens.push(Token::Atom(Atom::Literal('*')));
                }
                None => tokens.push(Token::Atom(Atom::Literal('*'))),
            },
            '[' => {
                let (class, next) = parse_class(&chars, index + 1)?;
                tokens.push(Token::Atom(Atom::Class(class)));
                index = next;
                continue;
            }
            '\\' => {
                index += 1;
                let literal = chars.get(index).copied().unwrap_or('\\');
                tokens.push(Token::Atom(Atom::Literal(literal)));
            }
            other => tokens.push(Token::Atom(Atom::Literal(other))),
        }
        index += 1;
    }
    Ok(tokens)
}

/// Parses from just after `[`; returns the class and the index just after `]`.
fn parse_class(chars: &[char], mut index: usize) -> Result<(Class, usize), PatternError> {
    let mut negated = false;
    if chars.get(index) == Some(&'^') {
        negated = true;
        index += 1;
    }
    let mut items = Vec::new();
    let mut first = true;
    while index < chars.len() {
        let character = chars[index];
        if character == ']' && !first {
            return Ok((Class { negated, items }, index + 1));
        }
        first = false;
        // A `]` in the first position is a literal, as in the regex engines of the era.
        if character == '\\' && index + 1 < chars.len() {
            index += 1;
            items.push(ClassItem::Single(chars[index]));
            index += 1;
            continue;
        }
        if index + 2 < chars.len() && chars[index + 1] == '-' && chars[index + 2] != ']' {
            items.push(ClassItem::Range(character, chars[index + 2]));
            index += 3;
            continue;
        }
        items.push(ClassItem::Single(character));
        index += 1;
    }
    Err(PatternError::UnterminatedClass)
}

/// Matches the tokens from `at`; returns the end offset when they all match.
fn match_here(
    tokens: &[Token],
    token: usize,
    line: &[char],
    at: usize,
    match_case: bool,
) -> Option<usize> {
    let Some(current) = tokens.get(token) else {
        return Some(at);
    };
    match current {
        Token::Start => (at == 0).then(|| match_here(tokens, token + 1, line, at, match_case))?,
        Token::End => {
            (at == line.len()).then(|| match_here(tokens, token + 1, line, at, match_case))?
        }
        Token::Atom(atom) => {
            let character = *line.get(at)?;
            atom.matches(character, match_case)
                .then(|| match_here(tokens, token + 1, line, at + 1, match_case))?
        }
        Token::Star(atom) => {
            let mut end = at;
            while line
                .get(end)
                .is_some_and(|character| atom.matches(*character, match_case))
            {
                end += 1;
            }
            // Greedy, then give characters back until the rest of the pattern fits.
            for candidate in (at..=end).rev() {
                if let Some(found) = match_here(tokens, token + 1, line, candidate, match_case) {
                    return Some(found);
                }
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn literal() -> Options {
        Options::new()
    }

    fn hits(text: &str, pattern: &str, options: Options) -> Vec<Hit> {
        find_all(text, pattern, options).expect("the pattern is usable")
    }

    #[test]
    fn finds_every_literal_match_in_document_order() {
        let text = "one Button two\r\nbutton three\nno match here";
        let found = hits(
            text,
            "button",
            Options::new().match_case(true).whole_word(true),
        );
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].line, found[0].column), (2, 0));
        assert_eq!(found[0].text, "button three");
        assert_eq!(found[0].start, 16);
        assert_eq!(&text[found[0].start..found[0].end], "button");
    }

    #[test]
    fn case_is_ignored_unless_asked() {
        assert_eq!(hits("Button button", "button", literal()).len(), 2);
        assert_eq!(
            hits("Button button", "button", Options::new().match_case(true)).len(),
            1
        );
    }

    #[test]
    fn whole_words_reject_surrounding_word_characters() {
        let found = hits(
            "cat concatenate cat_ Cat",
            "cat",
            Options::new().whole_word(true).match_case(true),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].column, 0);
        let found = hits(
            "cat concatenate cat_",
            "cat",
            Options::new().whole_word(true).match_case(false),
        );
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn reports_line_and_column_for_each_line() {
        let found = hits("alpha\n  beta\ngamma", "a", literal());
        let places: Vec<(usize, usize)> = found.iter().map(|hit| (hit.line, hit.column)).collect();
        assert_eq!(places, [(1, 0), (1, 4), (2, 5), (3, 1), (3, 4)]);
    }

    #[test]
    fn regular_expressions_support_dot_and_star() {
        let found = hits("ab abc abbbc xabc", "ab*c", Options::new().regex(true));
        assert_eq!(
            found.iter().map(|hit| hit.length).collect::<Vec<_>>(),
            [3, 5, 3]
        );
        let found = hits("a.c abc", "a.c", Options::new().regex(true));
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn regular_expressions_anchor_to_the_line() {
        assert_eq!(
            hits(
                "void f();\n  void g();",
                "^void",
                Options::new().regex(true)
            )
            .len(),
            1
        );
        assert_eq!(
            hits("int a;\nint b;", ";$", Options::new().regex(true)).len(),
            2
        );
        // A dollar mid-pattern can only match at the line's end, so this finds nothing.
        assert!(
            hits("a;b", "$a", Options::new().regex(true)).is_empty(),
            "a mid-pattern anchor never matches"
        );
    }

    #[test]
    fn character_classes_cover_ranges_and_negation() {
        let found = hits("a1 b2 c3", "[0-9]", Options::new().regex(true));
        assert_eq!(found.len(), 3);
        let found = hits("a1 b2 c3", "[^0-9 ]", Options::new().regex(true));
        assert_eq!(found.len(), 3);
        let found = hits("x-y z", "[-x]+", Options::new().regex(true));
        assert!(found.is_empty(), "`+` is a literal in the subset");
        let found = hits("a-b", "a[-]b", Options::new().regex(true));
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn escaped_characters_are_literal() {
        let found = hits("a.b axb", r"a\.b", Options::new().regex(true));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].column, 0);
    }

    #[test]
    fn empty_and_malformed_patterns_are_errors() {
        assert_eq!(find_all("text", "", literal()), Err(PatternError::Empty));
        assert_eq!(
            find_all("text", "[abc", Options::new().regex(true)),
            Err(PatternError::UnterminatedClass)
        );
    }

    #[test]
    fn a_missing_match_is_an_empty_list() {
        assert!(hits("alpha beta", "gamma", literal()).is_empty());
        assert!(hits("alpha beta", "^gamma$", Options::new().regex(true)).is_empty());
    }

    #[test]
    fn overlapping_matches_are_reported_once() {
        let found = hits("aaaa", "aa", literal());
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].column, 0);
        assert_eq!(found[1].column, 2);
    }

    #[test]
    fn non_ascii_text_keeps_character_columns() {
        let found = hits("día día", "día", literal());
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].column, 4);
        assert_eq!(found[0].start, 0);
    }
}
