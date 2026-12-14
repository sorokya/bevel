#![allow(dead_code)]
//! The demo IDEs' simulated compiler.
//!
//! This is not a C++ or C# compiler. It runs a handful of honest, line-oriented checks over
//! the real text of the demo document, using the shared outline scanner for class membership:
//! calls to a method the class does not declare, statements missing their `;`, unbalanced
//! braces, and locals that are never used (the warning). It exists so the Messages pane, the
//! Task List, the error squiggles and the jump commands work on text the user can really edit.
//! Real diagnostics, macros and typing are out of scope.

use crate::outline::{self, Kind, Language, Outline};

/// Whether a diagnostic stops a build or only warns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

/// One diagnostic, in the editor's coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    /// The original compiler's code and wording (`E2451`, `CS0103`, …), not a copied table.
    pub code: &'static str,
    pub message: String,
    /// One-based line.
    pub line: usize,
    /// Zero-based character column of the marked text.
    pub column: usize,
    /// The marked text's length in characters (at least one).
    pub length: usize,
}

impl Diagnostic {
    /// `E2451 Undefined symbol 'Foo'` or `CS0103: The name 'Foo' ...`.
    pub fn text(&self) -> String {
        format!("{} {}", self.code, self.message)
    }
}

/// Free functions and runtime methods the demo uses without declaring them, in each language.
fn known(language: Language, name: &str) -> bool {
    match language {
        Language::Cpp => matches!(
            name,
            "Message"
                | "ShowMessage"
                | "Repaint"
                | "printf"
                | "assert"
                | "exit"
                | "free"
                | "OutputDebugString"
        ),
        Language::CSharp => matches!(
            name,
            "InitializeComponent"
                | "SuspendLayout"
                | "ResumeLayout"
                | "Show"
                | "Close"
                | "Dispose"
                | "Refresh"
                | "Activate"
                | "Focus"
                | "Update"
                | "Invalidate"
                | "PerformLayout"
                | "CreateGraphics"
                | "OnPaint"
                | "ToString"
                | "Equals"
                | "GetHashCode"
                | "GetType"
        ),
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The lines with comments and string/character contents replaced by spaces, keeping every
/// column where it was. Braces and calls inside them then cannot be mistaken for code.
fn mask(lines: &[&str]) -> Vec<Vec<char>> {
    let mut masked = Vec::with_capacity(lines.len());
    let mut block = false;
    for line in lines {
        let chars: Vec<char> = line.chars().collect();
        let mut out = vec![' '; chars.len()];
        let mut index = 0;
        let mut quote = None;
        while index < chars.len() {
            let c = chars[index];
            if block {
                if c == '*' && chars.get(index + 1) == Some(&'/') {
                    block = false;
                    index += 2;
                } else {
                    index += 1;
                }
                continue;
            }
            if let Some(q) = quote {
                if c == '\\' {
                    index += 2;
                    continue;
                }
                if c == q {
                    quote = None;
                }
                index += 1;
                continue;
            }
            if c == '/' && chars.get(index + 1) == Some(&'/') {
                break;
            }
            if c == '/' && chars.get(index + 1) == Some(&'*') {
                block = true;
                index += 2;
                continue;
            }
            if c == '"' || c == '\'' {
                quote = Some(c);
                index += 1;
                continue;
            }
            out[index] = c;
            index += 1;
        }
        masked.push(out);
    }
    masked
}

fn trimmed(masked: &[char]) -> String {
    masked.iter().collect::<String>().trim().to_owned()
}

/// The last word of a line and its character column, for a `; expected` mark.
fn last_word(line: &[char]) -> (usize, usize) {
    let text: String = line.iter().collect();
    let end = text.trim_end().chars().count();
    let chars: Vec<char> = text.chars().take(end).collect();
    let mut start = chars.len();
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    if start == chars.len() {
        start = chars.len().saturating_sub(1);
    }
    (start, chars.len().saturating_sub(start).max(1))
}

/// Whether a body line is a complete simple statement that needs a trailing `;`.
fn needs_semicolon(code: &str, next: Option<&str>) -> bool {
    if code.is_empty() {
        return false;
    }
    if code.starts_with('#') || code.starts_with('[') || code.starts_with("//") {
        return false;
    }
    let last = code.chars().last().unwrap_or(' ');
    if matches!(
        last,
        ';' | '{' | '}' | ':' | ',' | '(' | '[' | '=' | '+' | '-' | '*' | '/' | '&' | '|'
    ) {
        return false;
    }
    let first = code.split_whitespace().next().unwrap_or("");
    if matches!(
        first,
        "if" | "else"
            | "for"
            | "foreach"
            | "while"
            | "do"
            | "switch"
            | "case"
            | "default"
            | "try"
            | "catch"
            | "finally"
            | "lock"
            | "using"
            | "namespace"
            | "class"
            | "struct"
            | "interface"
            | "enum"
            | "public"
            | "private"
            | "protected"
            | "internal"
            | "static"
            | "abstract"
            | "virtual"
            | "override"
            | "sealed"
            | "unsafe"
            | "extern"
            | "return"
            | "break"
            | "continue"
            | "goto"
    ) {
        return false;
    }
    if code.starts_with("} else") || code.starts_with("else if") {
        return false;
    }
    // A signature or a control header whose block starts on the next line.
    if let Some(next) = next {
        let next = next.trim();
        if last == ')' && (next.starts_with('{') || next.starts_with(':')) {
            return false;
        }
        if next.starts_with('{') && code.contains('(') {
            return false;
        }
    }
    true
}

/// The method-like members that have a body, for the line-oriented checks.
fn bodies(outline: &Outline) -> Vec<&outline::Member> {
    outline
        .types
        .iter()
        .flat_map(|ty| ty.members.iter())
        .chain(outline.functions.iter())
        .filter(|member| member.end_line > member.line && member.kind == Kind::Method)
        .collect()
}

/// The class whose members a line belongs to, for out-of-line C++ definitions too.
fn owner_at(outline: &Outline, line: usize) -> Option<&str> {
    outline
        .member_at(line)
        .and_then(|member| member.owner.as_deref())
        .or_else(|| outline.type_at(line).map(|ty| ty.name.as_str()))
}

fn is_member(outline: &Outline, owner: &str, name: &str) -> bool {
    outline.member(owner, name).is_some()
}

/// The callee name at the `(` index, its start, and whether it has a `.`/`->`/`::` receiver.
fn call_at(line: &[char], open: usize) -> Option<(usize, String, Option<usize>)> {
    let mut start = open;
    while start > 0 && is_word(line[start - 1]) {
        start -= 1;
    }
    if start == open {
        return None;
    }
    let name: String = line[start..open].iter().collect();
    let mut before = start;
    while before > 0 && line[before - 1] == ' ' {
        before -= 1;
    }
    let receiver = if before >= 1 && line[before - 1] == '.' {
        Some(before - 1)
    } else if before >= 2
        && ((line[before - 1] == '>' && line[before - 2] == '-')
            || (line[before - 1] == ':' && line[before - 2] == ':'))
    {
        Some(before - 2)
    } else {
        None
    };
    Some((start, name, receiver))
}

/// The bare receiver word before a `.`/`->`/`::` at `receiver`.
fn receiver_word(line: &[char], receiver: usize) -> Option<String> {
    let mut end = receiver;
    while end > 0 && line[end - 1] == ' ' {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && is_word(line[start - 1]) {
        start -= 1;
    }
    (start < end).then(|| line[start..end].iter().collect())
}

/// The word before `start`, skipping spaces: `new`, `return`, `case`, …
fn word_before(line: &[char], start: usize) -> String {
    let mut end = start;
    while end > 0 && line[end - 1] == ' ' {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && is_word(line[start - 1]) {
        start -= 1;
    }
    line[start..end].iter().collect()
}

/// Calls to a method the enclosing class does not declare. Calls with `this`/the class name
/// are checked directly; a bare call is checked against every declared member and the small
/// runtime allowlist, as a 2002 IDE's error would be.
fn undeclared(outline: &Outline, language: Language, masked: &[Vec<char>]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for member in bodies(outline) {
        let owner = member
            .owner
            .clone()
            .or_else(|| owner_at(outline, member.line).map(str::to_owned));
        for line_no in member.line + 1..member.end_line {
            let Some(line) = masked.get(line_no - 1) else {
                continue;
            };
            for open in 1..line.len() {
                if line[open] != '(' {
                    continue;
                }
                let Some((start, name, receiver)) = call_at(line, open) else {
                    continue;
                };
                if matches!(
                    name.as_str(),
                    "if" | "for"
                        | "foreach"
                        | "while"
                        | "switch"
                        | "catch"
                        | "lock"
                        | "using"
                        | "sizeof"
                        | "typeof"
                        | "nameof"
                        | "default"
                        | "checked"
                        | "unchecked"
                        | "operator"
                        | "return"
                        | "new"
                        | "delete"
                        | "throw"
                ) {
                    continue;
                }
                let previous = word_before(line, start);
                if matches!(
                    previous.as_str(),
                    "new" | "delete" | "return" | "throw" | "case" | "typeof" | "sizeof"
                ) {
                    continue;
                }
                let member_call =
                    receiver
                        .and_then(|at| receiver_word(line, at))
                        .is_some_and(|word| {
                            word == "this" || owner.as_deref().is_some_and(|owner| owner == word)
                        });
                let bare_call = receiver.is_none();
                if !member_call && !bare_call {
                    continue;
                }
                if member_call
                    && owner
                        .as_deref()
                        .is_some_and(|owner| is_member(outline, owner, &name))
                {
                    continue;
                }
                if bare_call {
                    let declared = outline
                        .types
                        .iter()
                        .flat_map(|ty| ty.members.iter())
                        .any(|member| member.name == name)
                        || outline
                            .functions
                            .iter()
                            .any(|function| function.name == name);
                    if declared {
                        continue;
                    }
                }
                if known(language, &name) {
                    continue;
                }
                let (code, message) = match language {
                    Language::Cpp => ("E2451", format!("Undefined symbol '{name}'")),
                    Language::CSharp => (
                        "CS0103",
                        format!("The name '{name}' does not exist in the current context"),
                    ),
                };
                out.push(Diagnostic {
                    severity: Severity::Error,
                    code,
                    message,
                    line: line_no,
                    column: start,
                    length: name.chars().count(),
                });
            }
        }
    }
    out
}

/// A statement line in a body that does not end in `;`.
fn missing_semicolons(
    outline: &Outline,
    language: Language,
    masked: &[Vec<char>],
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for member in bodies(outline) {
        for line_no in member.line + 1..member.end_line {
            let Some(line) = masked.get(line_no - 1) else {
                continue;
            };
            let code = trimmed(line);
            let next = (line_no + 1..member.end_line)
                .filter_map(|next| masked.get(next - 1))
                .map(|line| trimmed(line))
                .find(|line| !line.is_empty());
            if !needs_semicolon(&code, next.as_deref()) {
                continue;
            }
            let (column, length) = last_word(line);
            let (code_text, message) = match language {
                Language::Cpp => ("E2379", "Statement missing ;".to_owned()),
                Language::CSharp => ("CS1002", "; expected".to_owned()),
            };
            out.push(Diagnostic {
                severity: Severity::Error,
                code: code_text,
                message,
                line: line_no,
                column,
                length,
            });
        }
    }
    out
}

/// Braces that do not pair up. An early `}` is reported on its line; an unclosed `{` is
/// reported at the last line, where the compiler would reach the end of the file.
fn unbalanced(language: Language, masked: &[Vec<char>], line_count: usize) -> Vec<Diagnostic> {
    let mut depth = 0i32;
    let mut out = Vec::new();
    let mut last_open = 0;
    for (index, line) in masked.iter().enumerate() {
        for (column, &c) in line.iter().enumerate() {
            match c {
                '{' => {
                    depth += 1;
                    last_open = index + 1;
                }
                '}' => {
                    depth -= 1;
                    if depth < 0 {
                        let (code, message) = match language {
                            Language::Cpp => ("E2193", "Too many '}' characters".to_owned()),
                            Language::CSharp => (
                                "CS1022",
                                "Type or namespace definition, or end-of-file expected".to_owned(),
                            ),
                        };
                        out.push(Diagnostic {
                            severity: Severity::Error,
                            code,
                            message,
                            line: index + 1,
                            column,
                            length: 1,
                        });
                        depth = 0;
                    }
                }
                _ => {}
            }
        }
    }
    if depth > 0 {
        let (code, message) = match language {
            Language::Cpp => ("E2181", "'}' expected".to_owned()),
            Language::CSharp => ("CS1513", "} expected".to_owned()),
        };
        out.push(Diagnostic {
            severity: Severity::Error,
            code,
            message,
            line: line_count.max(last_open),
            column: 0,
            length: 1,
        });
    }
    out
}

fn is_type_word(word: &str) -> bool {
    matches!(
        word,
        "int"
            | "uint"
            | "long"
            | "ulong"
            | "short"
            | "ushort"
            | "byte"
            | "sbyte"
            | "bool"
            | "char"
            | "float"
            | "double"
            | "decimal"
            | "string"
            | "object"
            | "var"
            | "String"
            | "AnsiString"
            | "TColor"
            | "auto"
    )
}

fn contains_word(line: &[char], word: &str) -> bool {
    let target: Vec<char> = word.chars().collect();
    let mut index = 0;
    while index + target.len() <= line.len() {
        if line[index..index + target.len()] == target[..]
            && (index == 0 || !is_word(line[index - 1]))
            && (index + target.len() == line.len() || !is_word(line[index + target.len()]))
        {
            return true;
        }
        index += 1;
    }
    false
}

/// Locals that are declared and never used after their declaration line.
fn unused_variables(
    outline: &Outline,
    language: Language,
    masked: &[Vec<char>],
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for member in bodies(outline) {
        for line_no in member.line + 1..member.end_line {
            let Some(line) = masked.get(line_no - 1) else {
                continue;
            };
            let code = trimmed(line);
            if !(code.ends_with(';') && code.contains('=')) || code.contains('(') {
                continue;
            }
            let words: Vec<&str> = code.split_whitespace().collect();
            if words.len() < 3 || !is_type_word(words[0]) {
                continue;
            }
            let name = words[1].trim_matches(|c: char| !is_word(c));
            if name.is_empty()
                || !name
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphabetic() || c == '_')
            {
                continue;
            }
            if words[1].contains(',') {
                continue;
            }
            let used = (line_no + 1..member.end_line)
                .filter_map(|next| masked.get(next - 1))
                .any(|line| contains_word(line, name));
            if used {
                continue;
            }
            let column = line
                .windows(name.chars().count())
                .position(|window| window.iter().collect::<String>() == name)
                .unwrap_or(0);
            let (code_text, message) = match language {
                Language::Cpp => (
                    "W8004",
                    format!("'{name}' is assigned a value that is never used"),
                ),
                Language::CSharp => (
                    "CS0219",
                    format!("The variable '{name}' is assigned but its value is never used"),
                ),
            };
            out.push(Diagnostic {
                severity: Severity::Warning,
                code: code_text,
                message,
                line: line_no,
                column,
                length: name.chars().count(),
            });
        }
    }
    out
}

/// Runs the simulated compiler's checks over `text` and returns diagnostics in source order.
pub fn check(language: Language, text: &str) -> Vec<Diagnostic> {
    let lines: Vec<&str> = text.split('\n').collect();
    let masked = mask(&lines);
    let outline = outline::scan(language, text);
    let mut out = Vec::new();
    out.extend(undeclared(&outline, language, &masked));
    out.extend(missing_semicolons(&outline, language, &masked));
    out.extend(unbalanced(language, &masked, lines.len()));
    out.extend(unused_variables(&outline, language, &masked));
    out.sort_by_key(|diagnostic| (diagnostic.line, diagnostic.column, diagnostic.severity));
    out.dedup_by(|left, right| {
        left.line == right.line && left.column == right.column && left.code == right.code
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CPP: &str = "\
// Unit1.cpp
#include \"studio.h\"

Form1::Form1(Widget* owner) : Form(owner) {
    Caption = \"Form1\";
    OnCreate = FormCreate;
    Button1 = new Button(this);
}

void Form1::Button1Click() {
    Message(\"Hello from Bevel Studio.\");
}

void Form1::FormResize() {
    Button1->Left = ClientWidth - Button1->Width - 8;
}
";

    const CS: &str = "\
// Form1.cs
using System;
using System.Windows.Forms;

namespace BevelApp1
{
    public class Form1 : Form
    {
        private Button button1;

        public Form1()
        {
            InitializeComponent();
        }

        private void InitializeComponent()
        {
            this.button1 = new Button();
            this.SuspendLayout();
            this.button1.Text = \"button1\";
            this.ResumeLayout(false);
        }

        private void button1_Click(object sender, EventArgs e)
        {
            MessageBox.Show(\"Hello from Bevel Workbench.\");
        }
    }
}
";

    #[test]
    fn the_demo_sources_are_clean() {
        assert!(
            check(Language::Cpp, CPP).is_empty(),
            "{:?}",
            check(Language::Cpp, CPP)
        );
        assert!(
            check(Language::CSharp, CS).is_empty(),
            "{:?}",
            check(Language::CSharp, CS)
        );
    }

    #[test]
    fn undefined_method_calls_are_errors() {
        let text = CPP.replace(
            "    Message(\"Hello from Bevel Studio.\");",
            "    Message(\"Hello from Bevel Studio.\");\n    this->MissingMethod();",
        );
        let found = check(Language::Cpp, &text);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].severity, Severity::Error);
        assert_eq!(found[0].code, "E2451");
        assert!(found[0].message.contains("MissingMethod"));

        let text = CS.replace(
            "            MessageBox.Show(\"Hello from Bevel Workbench.\");",
            "            MessageBox.Show(\"Hello from Bevel Workbench.\");\n            this.MissingMethod();",
        );
        let found = check(Language::CSharp, &text);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, "CS0103");
        assert!(found[0].message.contains("MissingMethod"));
    }

    #[test]
    fn a_statement_missing_its_semicolon_and_an_unused_local_are_reported() {
        let text = CPP.replace(
            "    Message(\"Hello from Bevel Studio.\");",
            "    int unused = 42;\n    Message(\"Hello from Bevel Studio.\")",
        );
        let found = check(Language::Cpp, &text);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().any(|item| item.code == "E2379"));
        assert!(found.iter().any(|item| item.code == "W8004"));
        assert!(found.iter().any(|item| item.severity == Severity::Warning));

        let text = CS.replace(
            "            MessageBox.Show(\"Hello from Bevel Workbench.\");",
            "            int unused = 42;\n            MessageBox.Show(\"Hello from Bevel Workbench.\")",
        );
        let found = check(Language::CSharp, &text);
        assert!(found.iter().any(|item| item.code == "CS1002"), "{found:?}");
        assert!(found.iter().any(|item| item.code == "CS0219"), "{found:?}");
    }

    #[test]
    fn unbalanced_braces_are_reported() {
        let text = CPP.replace(
            "void Form1::Button1Click() {",
            "void Form1::Button1Click() { {",
        );
        let found = check(Language::Cpp, &text);
        assert!(found.iter().any(|item| item.code == "E2181"), "{found:?}");

        let text = CS.replace(
            "        private void button1_Click(object sender, EventArgs e)\n        {",
            "        private void button1_Click(object sender, EventArgs e)\n        }\n        {",
        );
        let found = check(Language::CSharp, &text);
        assert!(found.iter().any(|item| item.code == "CS1022"), "{found:?}");
    }

    #[test]
    fn comments_and_strings_do_not_supply_calls_or_braces() {
        let text = CPP.replace(
            "    Message(\"Hello from Bevel Studio.\");",
            "    // this->AlsoMissing();\n    Message(\"Unmatched { brace\");",
        );
        assert!(check(Language::Cpp, &text).is_empty());
    }
}
