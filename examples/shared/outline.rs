#![allow(dead_code)]
//! A small, honest outline scanner for the two demo IDEs.
//!
//! This is deliberately not a parser. It recognises the shapes a 2002 code browser needs
//! from the demo sources — includes/usings, namespaces, classes, methods, fields, properties
//! and events, with their access and line — by looking at one line at a time and following
//! brace depth. The demo sources are simple and consistent enough for that, and a real
//! compiler front end is out of scope (and would be a new dependency).
//!
//! Both examples include this file (`#[path = "../../shared/outline.rs"] mod outline;`) so
//! Bevel Studio and the Workbench browse the same model. The module has no UI code and no
//! dependencies beyond `std`.

/// Which language the text is written in. The two demos only need C++ and C#.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Cpp,
    CSharp,
}

/// A member's declared access.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Access {
    Public,
    Protected,
    Private,
    Published,
}

impl Access {
    pub fn name(self) -> &'static str {
        match self {
            Access::Public => "Public",
            Access::Protected => "Protected",
            Access::Private => "Private",
            Access::Published => "Published",
        }
    }
}

/// What a member or type is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Class,
    Method,
    Field,
    Property,
    Event,
    Namespace,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Class => "Class",
            Kind::Method => "Method",
            Kind::Field => "Field",
            Kind::Property => "Property",
            Kind::Event => "Event",
            Kind::Namespace => "Namespace",
        }
    }
}

/// One `#include` or `using`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Include {
    /// The trimmed source line, e.g. `#include "studio.h"` or `using System;`.
    pub text: String,
    /// One-based line in the scanned text.
    pub line: usize,
}

/// One declaration the browser can show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub kind: Kind,
    pub access: Access,
    /// The declared type: a return type for a method, a field/property type, or the owner
    /// for a definition out of line.
    pub type_name: String,
    /// The class a `.cpp` definition belongs to, if any.
    pub owner: Option<String>,
    /// One-based first line.
    pub line: usize,
    /// One-based last line (the closing brace of a body, or the declaration line).
    pub end_line: usize,
    /// Zero-based character column of the name in `line`.
    pub column: usize,
    /// The source line(s), trimmed and joined for a one-line description.
    pub signature: String,
}

/// A class, struct or interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type {
    pub name: String,
    pub kind: Kind,
    /// The first base class/interface, with access specifiers removed.
    pub base: Option<String>,
    pub access: Access,
    pub namespace: Option<String>,
    pub line: usize,
    pub end_line: usize,
    pub column: usize,
    pub members: Vec<Member>,
}

/// Everything one file declares.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outline {
    pub includes: Vec<Include>,
    pub namespaces: Vec<String>,
    pub types: Vec<Type>,
    /// Out-of-line C++ definitions (with an owner) and free functions (without one).
    pub functions: Vec<Member>,
}

impl Outline {
    /// The type with `name`, if the file declares it.
    pub fn type_named(&self, name: &str) -> Option<&Type> {
        self.types.iter().find(|item| item.name == name)
    }

    /// A member of `owner`, looking in the types and then the out-of-line definitions.
    pub fn member(&self, owner: &str, name: &str) -> Option<&Member> {
        self.types
            .iter()
            .filter(|item| item.name == owner)
            .flat_map(|item| item.members.iter())
            .find(|member| member.name == name)
            .or_else(|| {
                self.functions
                    .iter()
                    .find(|member| member.owner.as_deref() == Some(owner) && member.name == name)
            })
    }

    /// The member whose body or declaration contains `line` (one-based). A nested member
    /// wins over its type.
    pub fn member_at(&self, line: usize) -> Option<&Member> {
        self.types
            .iter()
            .flat_map(|item| item.members.iter())
            .chain(self.functions.iter())
            .filter(|member| member.line <= line && line <= member.end_line)
            .max_by_key(|member| member.line)
    }

    /// The type whose body contains `line`.
    pub fn type_at(&self, line: usize) -> Option<&Type> {
        self.types
            .iter()
            .filter(|item| item.line <= line && line <= item.end_line)
            .max_by_key(|item| item.line)
    }
}

/// Scans `text` in `language`.
pub fn scan(language: Language, text: &str) -> Outline {
    match language {
        Language::Cpp => scan_cpp(text),
        Language::CSharp => scan_csharp(text),
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The start of a `//` comment outside a string, or the line's end.
fn code_part(line: &str) -> &str {
    let mut quote = None;
    let mut previous = '\0';
    for (index, c) in line.char_indices() {
        if let Some(q) = quote {
            if c == q && previous != '\\' {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == '/' && previous == '/' {
            return &line[..index.saturating_sub(1)];
        }
        previous = c;
    }
    line
}

fn brace_delta(line: &str) -> i32 {
    let code = code_part(line);
    let mut delta = 0;
    let mut quote = None;
    let mut previous = '\0';
    for c in code.chars() {
        if let Some(q) = quote {
            if c == q && previous != '\\' {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == '{' {
            delta += 1;
        } else if c == '}' {
            delta -= 1;
        }
        previous = c;
    }
    delta
}

/// The one-based line where the brace pair starting on `start` (zero-based) closes.
fn body_end(lines: &[&str], start: usize) -> usize {
    let mut depth = 0;
    let mut opened = false;
    for (offset, line) in lines.iter().enumerate().skip(start) {
        let delta = brace_delta(line);
        if delta > 0 {
            opened = true;
        }
        depth += delta;
        if opened && depth <= 0 {
            return offset + 1;
        }
    }
    start + 1
}

fn last_word_before(text: &str, end: usize) -> Option<(String, usize)> {
    let end = end.min(text.len());
    let slice = text[..end].trim_end();
    let start = slice
        .char_indices()
        .rev()
        .find(|(_, c)| !is_word(*c))
        .map_or(0, |(index, c)| index + c.len_utf8());
    let word = &slice[start..];
    (!word.is_empty()).then(|| (word.to_owned(), slice[..start].chars().count()))
}

fn first_word_after(text: &str, from: usize) -> Option<&str> {
    let start = text[from.min(text.len())..]
        .char_indices()
        .find(|(_, c)| is_word(*c))
        .map(|(index, _)| from + index)?;
    let end = text[start..]
        .char_indices()
        .find(|(_, c)| !is_word(*c))
        .map_or(text.len(), |(index, _)| start + index);
    Some(&text[start..end])
}

fn word_column(text: &str, word: &str) -> usize {
    text.rfind(word)
        .map_or(0, |index| text[..index].chars().count())
}

fn clean_type(text: &str) -> String {
    text.trim()
        .trim_end_matches('*')
        .trim_end_matches('&')
        .trim()
        .to_owned()
}

fn access_from_word(word: &str) -> Option<Access> {
    match word {
        "public" => Some(Access::Public),
        "protected" => Some(Access::Protected),
        "private" => Some(Access::Private),
        _ => None,
    }
}

fn is_modifier(word: &str) -> bool {
    matches!(
        word,
        "public"
            | "private"
            | "protected"
            | "internal"
            | "static"
            | "readonly"
            | "const"
            | "volatile"
            | "virtual"
            | "override"
            | "abstract"
            | "sealed"
            | "new"
            | "extern"
            | "inline"
            | "explicit"
            | "constexpr"
            | "mutable"
            | "async"
            | "unsafe"
            | "partial"
            | "event"
    )
}

/// The access a C# member line declares, defaulting to private.
fn csharp_access(line: &str) -> Access {
    for word in line
        .split(|c: char| !is_word(c))
        .filter(|word| !word.is_empty())
    {
        if let Some(access) = access_from_word(word) {
            return access;
        }
        if !is_modifier(word) && !matches!(word, "class" | "struct" | "interface" | "enum") {
            break;
        }
    }
    Access::Private
}

/// Parses `class Name : public Base {` and friends. Returns the name, base and keyword.
fn cpp_type_decl(line: &str) -> Option<(String, Option<String>, Kind, usize)> {
    let trimmed = line.trim_start();
    let (keyword, kind) = if trimmed.starts_with("class ") {
        ("class", Kind::Class)
    } else if trimmed.starts_with("struct ") {
        ("struct", Kind::Class)
    } else {
        return None;
    };
    if trimmed.starts_with("enum") {
        return None;
    }
    let name = first_word_after(trimmed, keyword.len())?.to_owned();
    let base = trimmed.find(':').and_then(|at| {
        let tail = &trimmed[at + 1..];
        let tail = tail.split('{').next().unwrap_or(tail);
        let words = tail
            .split(|c: char| !is_word(c) && c != ':')
            .filter(|w| !w.is_empty());
        for word in words {
            if matches!(word, "public" | "private" | "protected" | "virtual") {
                continue;
            }
            return Some(word.to_owned());
        }
        None
    });
    Some((
        name,
        base,
        kind,
        word_column(line, first_word_after(line, keyword.len())?),
    ))
}

fn parse_cpp_member(line: &str, line_no: usize, access: Access) -> Option<Member> {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('#')
        || trimmed.starts_with("friend")
        || trimmed.starts_with("typedef")
        || trimmed.starts_with("using")
        || trimmed.starts_with("template")
        || trimmed.ends_with(':')
    {
        return None;
    }
    let (kind, end) = if trimmed.contains("__property") {
        (
            Kind::Property,
            trimmed.find('=').or_else(|| trimmed.find(';'))?,
        )
    } else if let Some(open) = trimmed.find('(') {
        (Kind::Method, open)
    } else {
        if !trimmed.ends_with(';') {
            return None;
        }
        (Kind::Field, trimmed.len() - 1)
    };
    let (name, _) = last_word_before(trimmed, end)?;
    let before = &trimmed[..end];
    let type_name = if kind == Kind::Method {
        before[..before.rfind(&name)?].trim().to_owned()
    } else {
        clean_type(&before[..before.rfind(&name)?])
    };
    Some(Member {
        name: name.clone(),
        kind,
        access,
        type_name,
        owner: None,
        line: line_no,
        end_line: line_no,
        column: word_column(line, &name),
        signature: trimmed.trim_end_matches(';').to_owned(),
    })
}

fn parse_cpp_definition(line: &str, line_no: usize, end_line: usize) -> Option<Member> {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('#')
        || trimmed.starts_with("//")
        || trimmed.starts_with('}')
        || trimmed.starts_with("return")
        || trimmed.starts_with("if")
        || trimmed.starts_with("for")
        || trimmed.starts_with("while")
        || trimmed.starts_with("switch")
        || trimmed.starts_with("else")
    {
        return None;
    }
    let open = trimmed.find('(')?;
    let before = trimmed[..open].trim_end();
    let token_start = before
        .rfind(char::is_whitespace)
        .map_or(0, |index| index + 1);
    let token = before[token_start..].trim_start_matches(['*', '&', '&']);
    if token.is_empty() || token.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let (owner, name) = match token.rsplit_once("::") {
        Some((owner, name)) => (Some(owner.trim_matches(':').to_owned()), name.to_owned()),
        None => (None, token.to_owned()),
    };
    if name.is_empty() {
        return None;
    }
    let type_name = before[..token_start]
        .trim()
        .trim_end_matches('*')
        .trim()
        .to_owned();
    Some(Member {
        name: name.clone(),
        kind: Kind::Method,
        access: Access::Public,
        type_name,
        owner,
        line: line_no,
        end_line,
        column: word_column(line, &name),
        signature: trimmed.trim_end_matches('{').trim_end().to_owned(),
    })
}

fn scan_cpp(text: &str) -> Outline {
    let lines: Vec<&str> = text.lines().collect();
    let mut outline = Outline::default();
    let mut depth = 0i32;
    let mut type_stack: Vec<Type> = Vec::new();
    let mut class_depth = 0i32;
    let mut type_opened = false;
    let mut access = Access::Private;
    let mut namespace_stack: Vec<(String, i32)> = Vec::new();
    let mut pending_namespace: Option<(String, i32)> = None;
    let mut block_comment = false;

    for (index, raw) in lines.iter().enumerate() {
        let mut code = code_part(raw);
        if block_comment {
            if let Some(end) = code.find("*/") {
                code = &code[end + 2..];
                block_comment = false;
            } else {
                depth += brace_delta(code);
                continue;
            }
        }
        if let Some(start) = code.find("/*") {
            if code[start + 2..].contains("*/") {
                code = &code[..start];
            } else {
                code = &code[..start];
                block_comment = true;
            }
        }
        let trimmed = code.trim();
        let line_no = index + 1;

        if trimmed.starts_with("#include") {
            outline.includes.push(Include {
                text: trimmed.to_owned(),
                line: line_no,
            });
        } else if type_stack.is_empty()
            && trimmed.starts_with("namespace ")
            && let Some(name) = first_word_after(trimmed, "namespace".len())
        {
            if !outline.namespaces.iter().any(|item| item == name) {
                outline.namespaces.push(name.to_owned());
            }
            pending_namespace = Some((name.to_owned(), depth));
        } else if type_stack.is_empty()
            && depth == 0
            && code.contains('(')
            && let Some(member) = parse_cpp_definition(code, line_no, body_end(&lines, index))
        {
            outline.functions.push(member);
        }

        if type_stack.is_empty() {
            if let Some((name, base, kind, column)) = cpp_type_decl(trimmed) {
                let namespace = namespace_stack.last().map(|(name, _)| name.clone());
                let own_access = if trimmed.starts_with("struct") {
                    Access::Public
                } else {
                    Access::Private
                };
                type_stack.push(Type {
                    name,
                    kind,
                    base,
                    access: own_access,
                    namespace,
                    line: line_no,
                    end_line: line_no,
                    column,
                    members: Vec::new(),
                });
                class_depth = depth + 1;
                type_opened = false;
                access = own_access;
            }
        } else if depth == class_depth {
            let label = trimmed.trim_end_matches(':').trim();
            if trimmed.ends_with(':') {
                access = match label {
                    "public" => Access::Public,
                    "protected" => Access::Protected,
                    "private" => Access::Private,
                    "__published" => Access::Published,
                    _ => access,
                };
            } else if let Some(member) = parse_cpp_member(code, line_no, access)
                && let Some(current) = type_stack.last_mut()
            {
                current.members.push(member);
            }
        }

        depth += brace_delta(code);
        if !type_stack.is_empty() && depth >= class_depth {
            type_opened = true;
        }
        if let Some((name, at)) = pending_namespace.take() {
            if depth > at {
                namespace_stack.push((name, at + 1));
            } else {
                pending_namespace = Some((name, at));
            }
        }
        while namespace_stack
            .last()
            .is_some_and(|(_, level)| depth < *level)
        {
            namespace_stack.pop();
        }
        while type_opened && type_stack.last().is_some_and(|_| depth < class_depth) {
            let mut finished = type_stack.pop().expect("a type was open");
            finished.end_line = line_no;
            if let Some(member) = finished
                .members
                .last_mut()
                .filter(|member| member.kind == Kind::Method && member.end_line < line_no)
            {
                member.end_line = line_no;
            }
            outline.types.push(finished);
            class_depth = 0;
            type_opened = false;
        }
    }
    while let Some(mut finished) = type_stack.pop() {
        finished.end_line = lines.len().max(1);
        outline.types.push(finished);
    }
    outline
}

fn csharp_type_decl(line: &str) -> Option<(String, Option<String>, Kind, Access, usize)> {
    let trimmed = line.trim_start();
    let mut kind = None;
    let mut keyword_len = 0;
    for (keyword, candidate) in [
        ("class", Kind::Class),
        ("struct", Kind::Class),
        ("interface", Kind::Class),
    ] {
        if let Some(at) = trimmed.find(&format!("{keyword} "))
            && trimmed[..at]
                .split(|c: char| !is_word(c))
                .filter(|word| !word.is_empty())
                .all(|word| is_modifier(word) || word == "public" || word == "internal")
        {
            kind = Some(candidate);
            keyword_len = at + keyword.len();
            break;
        }
    }
    let kind = kind?;
    let name = first_word_after(trimmed, keyword_len)?.to_owned();
    let base = trimmed.find(':').map(|at| {
        let tail = trimmed[at + 1..].split('{').next().unwrap_or("");
        tail.split(',').next().unwrap_or("").trim().to_owned()
    });
    let access = csharp_access(trimmed);
    let column = word_column(line, &name);
    Some((
        name,
        base.filter(|base| !base.is_empty()),
        kind,
        access,
        column,
    ))
}

fn parse_csharp_member(
    line: &str,
    line_no: usize,
    end_line: usize,
    access: Access,
) -> Option<Member> {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("//")
        || trimmed.starts_with('#')
        || trimmed.starts_with('[')
        || trimmed.starts_with('}')
        || trimmed.starts_with('{')
    {
        return None;
    }
    let words: Vec<&str> = trimmed
        .split(|c: char| !is_word(c))
        .filter(|word| !word.is_empty())
        .collect();
    let is_event = words.contains(&"event");
    let (kind, end) = if let Some(open) = trimmed.find('(') {
        (Kind::Method, open)
    } else if let Some(brace) = trimmed.find('{') {
        (
            if is_event {
                Kind::Event
            } else {
                Kind::Property
            },
            brace,
        )
    } else if trimmed.ends_with(';') {
        (
            if is_event { Kind::Event } else { Kind::Field },
            trimmed.len() - 1,
        )
    } else {
        return None;
    };
    let (name, _) = last_word_before(trimmed, end)?;
    if matches!(
        name.as_str(),
        "get" | "set" | "add" | "remove" | "new" | "return" | "if" | "for" | "foreach" | "while"
    ) {
        return None;
    }
    let start = trimmed[..end].rfind(&name)?;
    let before = &trimmed[..start];
    let type_name = if kind == Kind::Method {
        before
            .split_whitespace()
            .filter(|word| !is_modifier(word) && *word != "void" || *word == "void")
            .filter(|word| !matches!(*word, "public" | "private" | "protected" | "internal"))
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        before
            .split_whitespace()
            .filter(|word| !is_modifier(word))
            .collect::<Vec<_>>()
            .join(" ")
    };
    Some(Member {
        name: name.clone(),
        kind,
        access,
        type_name,
        owner: None,
        line: line_no,
        end_line,
        column: word_column(line, &name),
        signature: trimmed.trim_end_matches([';', '{']).trim().to_owned(),
    })
}

fn scan_csharp(text: &str) -> Outline {
    let lines: Vec<&str> = text.lines().collect();
    let mut outline = Outline::default();
    let mut depth = 0i32;
    let mut type_stack: Vec<Type> = Vec::new();
    let mut class_depth = 0i32;
    let mut type_opened = false;
    let mut namespace_stack: Vec<(String, i32)> = Vec::new();
    let mut pending_namespace: Option<(String, i32)> = None;

    for (index, raw) in lines.iter().enumerate() {
        let code = code_part(raw);
        let trimmed = code.trim();
        let line_no = index + 1;

        if trimmed.starts_with("using ") && trimmed.ends_with(';') {
            outline.includes.push(Include {
                text: trimmed.to_owned(),
                line: line_no,
            });
        } else if type_stack.is_empty()
            && trimmed.starts_with("namespace ")
            && let Some(name) = first_word_after(trimmed, "namespace".len())
        {
            if !outline.namespaces.iter().any(|item| item == name) {
                outline.namespaces.push(name.to_owned());
            }
            pending_namespace = Some((name.to_owned(), depth));
        }

        if type_stack.is_empty() {
            if let Some((name, base, kind, access, column)) = csharp_type_decl(trimmed) {
                let namespace = namespace_stack.last().map(|(name, _)| name.clone());
                type_stack.push(Type {
                    name,
                    kind,
                    base,
                    access,
                    namespace,
                    line: line_no,
                    end_line: line_no,
                    column,
                    members: Vec::new(),
                });
                class_depth = depth + 1;
                type_opened = false;
            }
        } else if depth == class_depth {
            let access = csharp_access(trimmed);
            if let Some(member) =
                parse_csharp_member(code, line_no, body_end(&lines, index), access)
                && let Some(current) = type_stack.last_mut()
            {
                current.members.push(member);
            }
        }

        depth += brace_delta(code);
        if !type_stack.is_empty() && depth >= class_depth {
            type_opened = true;
        }
        if let Some((name, at)) = pending_namespace.take() {
            if depth > at {
                namespace_stack.push((name, at + 1));
            } else {
                pending_namespace = Some((name, at));
            }
        }
        while namespace_stack
            .last()
            .is_some_and(|(_, level)| depth < *level)
        {
            namespace_stack.pop();
        }
        while type_opened && type_stack.last().is_some_and(|_| depth < class_depth) {
            let mut finished = type_stack.pop().expect("a type was open");
            finished.end_line = line_no;
            outline.types.push(finished);
            class_depth = 0;
            type_opened = false;
        }
    }
    while let Some(mut finished) = type_stack.pop() {
        finished.end_line = lines.len().max(1);
        outline.types.push(finished);
    }
    outline
}

/// Replaces `old` as a whole identifier in `text`. Only word characters count as part of
/// an identifier, so `Button1` does not match inside `Button10` or `MyButton1`.
pub fn rename_identifier(text: &str, old: &str, new: &str) -> String {
    if old.is_empty() || old == new {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let old_chars: Vec<char> = old.chars().collect();
    let mut out = String::with_capacity(text.len() + new.len());
    let mut index = 0;
    while index < chars.len() {
        let matches = index + old_chars.len() <= chars.len()
            && chars[index..index + old_chars.len()] == old_chars[..]
            && (index == 0 || !is_word(chars[index - 1]))
            && (index + old_chars.len() == chars.len() || !is_word(chars[index + old_chars.len()]));
        if matches {
            out.push_str(new);
            index += old_chars.len();
        } else {
            out.push(chars[index]);
            index += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CPP: &str = r#"// Unit1.cpp
#include "studio.h"

Form1::Form1(Widget* owner) : Form(owner) {
    Caption = "Form1";
}

void Form1::Button1Click() {
    Message("Hello");
}

void Form1::FormCreate() {
    Edit1->Text = "Design me";
}
"#;

    const H: &str = r#"class Form1 : public Form {
public:
    explicit Form1(Widget* owner);

__published:
    Button* Button1;
    Edit*   Edit1;

private:
    void Button1Click();
    void FormCreate();
};
"#;

    const CS: &str = r#"using System;
using System.Windows.Forms;

namespace BevelApp1
{
    public class Form1 : Form
    {
        private Button button1;
        public int Count { get; set; }
        public event EventHandler Changed;
        public Form1()
        {
            InitializeComponent();
        }
        private void button1_Click(object sender, EventArgs e)
        {
            button1.Text = "ok";
        }
    }
}
"#;

    #[test]
    fn cpp_header_keeps_access_and_lines() {
        let outline = scan(Language::Cpp, H);
        let form = outline.type_named("Form1").expect("the class is found");
        assert_eq!(form.base.as_deref(), Some("Form"));
        assert_eq!(form.line, 1);
        assert_eq!(form.end_line, 12);
        assert_eq!(form.members.len(), 5);
        let button = outline.member("Form1", "Button1").expect("the field");
        assert_eq!(
            (button.kind, button.access),
            (Kind::Field, Access::Published)
        );
        assert_eq!(button.line, 6);
        let click = outline.member("Form1", "Button1Click").expect("the method");
        assert_eq!((click.kind, click.access), (Kind::Method, Access::Private));
        assert_eq!(click.type_name, "void");
        assert_eq!(click.line, 10);
        assert_eq!(
            outline.member_at(10).map(|m| m.name.as_str()),
            Some("Button1Click")
        );
        assert_eq!(outline.member_at(8), None);
        assert_eq!(outline.type_at(8).map(|t| t.name.as_str()), Some("Form1"));
    }

    #[test]
    fn cpp_source_finds_includes_and_definitions() {
        let outline = scan(Language::Cpp, CPP);
        assert_eq!(outline.includes[0].text, "#include \"studio.h\"");
        assert_eq!(outline.includes[0].line, 2);
        assert_eq!(outline.functions.len(), 3);
        let click = outline
            .member("Form1", "Button1Click")
            .expect("the definition");
        assert_eq!(click.line, 8);
        assert_eq!(click.end_line, 10);
        assert_eq!(click.type_name, "void");
        assert_eq!(
            outline.member_at(9).map(|m| m.name.as_str()),
            Some("Button1Click")
        );
        let ctor = outline.member("Form1", "Form1").expect("the constructor");
        assert_eq!(ctor.line, 4);
    }

    #[test]
    fn csharp_finds_namespace_types_members_and_usings() {
        let outline = scan(Language::CSharp, CS);
        assert_eq!(outline.includes.len(), 2);
        assert_eq!(outline.namespaces, ["BevelApp1"]);
        let form = outline.type_named("Form1").expect("the class");
        assert_eq!(form.base.as_deref(), Some("Form"));
        assert_eq!(form.access, Access::Public);
        assert_eq!(form.namespace.as_deref(), Some("BevelApp1"));
        assert_eq!(form.members.len(), 5);
        let button = outline.member("Form1", "button1").expect("the field");
        assert_eq!((button.kind, button.access), (Kind::Field, Access::Private));
        assert_eq!(button.type_name, "Button");
        let count = outline.member("Form1", "Count").expect("the property");
        assert_eq!(count.kind, Kind::Property);
        assert_eq!(count.type_name, "int");
        let changed = outline.member("Form1", "Changed").expect("the event");
        assert_eq!(changed.kind, Kind::Event);
        let click = outline
            .member("Form1", "button1_Click")
            .expect("the method");
        assert_eq!(click.line, 15);
        assert_eq!(click.end_line, 18);
        assert_eq!(
            outline.member_at(16).map(|m| m.name.as_str()),
            Some("button1_Click")
        );
        assert_eq!(
            outline.member_at(14).map(|m| m.name.as_str()),
            Some("Form1")
        );
        assert_eq!(outline.type_at(12).map(|t| t.name.as_str()), Some("Form1"));
    }

    #[test]
    fn rename_replaces_whole_identifiers_only() {
        let text = "Button1->Caption = Button10 + MyButton1;\r\nvoid Form1::Button1Click() {}\r\n";
        let renamed = rename_identifier(text, "Button1", "OkButton");
        assert_eq!(
            renamed,
            "OkButton->Caption = Button10 + MyButton1;\r\nvoid Form1::Button1Click() {}\r\n"
        );
        assert_eq!(
            rename_identifier("void Form1::Button1Click() {}", "Button1Click", "Open"),
            "void Form1::Open() {}"
        );
        assert_eq!(rename_identifier("a", "a", "a"), "a");
        assert_eq!(rename_identifier("aa", "", "b"), "aa");
    }
}
