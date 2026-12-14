#![allow(dead_code)]
//! A tiny expression evaluator for the two demo IDEs.
//!
//! This is not a C++ or C# parser. It reads the small expression language a 2002 debugger's
//! Evaluate/Modify and QuickWatch windows offered for simple values: integer and boolean
//! literals, quoted strings, `+ - * / %`, `== != < > && || !`, parentheses, member access on
//! the demo's objects (`Edit1->Text`, `this.button1.Text`) and a single assignment for
//! Modify. Symbols come from the debug script's locals; objects come from an app-supplied
//! catalogue so a row can expand into its data, methods and properties.
//!
//! Both examples include this file (`#[path = "../../shared/eval.rs"] mod eval;`), so the two
//! debugger windows share the same rules and error messages. The module has no UI code and no
//! dependencies beyond `std`.

use std::fmt;

/// Which language's type names and null literal the display uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// C++Builder: `AnsiString`, `(nil)`, C++-style type names.
    Cpp,
    /// Visual Studio .NET: `string`, `null`, .NET type names.
    CSharp,
}

/// One evaluated value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A decimal integer literal or computed integer.
    Int(i64),
    /// A pointer/address, kept in hex so the debug windows show the script's text.
    Address(u32),
    Bool(bool),
    /// A quoted string, held without its quotes.
    Str(String),
    /// C++Builder's `(nil)` or C#'s `null`.
    Nil,
    /// An object. `display` is what the value column shows; `type_name` labels the inspector.
    Object {
        type_name: String,
        display: String,
    },
    /// A method, type or other identifier the demo does not evaluate.
    Ident(String),
}

impl Value {
    pub fn int(value: i64) -> Self {
        Value::Int(value)
    }

    pub fn text(text: impl Into<String>) -> Self {
        Value::Str(text.into())
    }

    pub fn ident(text: impl Into<String>) -> Self {
        Value::Ident(text.into())
    }

    pub fn object(type_name: impl Into<String>, display: impl Into<String>) -> Self {
        Value::Object {
            type_name: type_name.into(),
            display: display.into(),
        }
    }

    /// Reads a debug-script value: a decimal or `0x` integer, `true`/`false`, a quoted string,
    /// `(nil)`/`null`, `{Type}`, or any other text as an identifier.
    pub fn parse(text: &str) -> Self {
        let text = text.trim();
        if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
            return Value::Str(unescape(&text[1..text.len() - 1]));
        }
        if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"))
            && let Ok(value) = u32::from_str_radix(hex, 16)
        {
            return Value::Address(value);
        }
        if let Ok(value) = text.parse::<i64>() {
            return Value::Int(value);
        }
        match text {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            "(nil)" | "null" => Value::Nil,
            _ => {
                if let Some(inner) = text
                    .strip_prefix('{')
                    .and_then(|text| text.strip_suffix('}'))
                    && !inner.contains('=')
                    && !inner.contains(',')
                {
                    Value::object(inner, text)
                } else {
                    Value::Ident(text.to_owned())
                }
            }
        }
    }

    /// The text the Result memo, Watch cells and data tips show.
    pub fn display(&self, dialect: Dialect) -> String {
        match self {
            Value::Int(value) => value.to_string(),
            Value::Address(value) => format!("0x{value:08X}"),
            Value::Bool(value) => value.to_string(),
            Value::Str(text) => format!("\"{}\"", escape(text)),
            Value::Nil => match dialect {
                Dialect::Cpp => "(nil)".to_owned(),
                Dialect::CSharp => "null".to_owned(),
            },
            Value::Object { display, .. } => display.clone(),
            Value::Ident(text) => text.clone(),
        }
    }

    /// The type column's text. The names follow each dialect's 2002 conventions where the
    /// value itself carries no richer type.
    pub fn type_name(&self, dialect: Dialect) -> String {
        match self {
            Value::Int(_) => "int".to_owned(),
            Value::Address(_) => "unsigned int".to_owned(),
            Value::Bool(_) => "bool".to_owned(),
            Value::Str(_) => match dialect {
                Dialect::Cpp => "AnsiString".to_owned(),
                Dialect::CSharp => "string".to_owned(),
            },
            Value::Nil => match dialect {
                Dialect::Cpp => "void *".to_owned(),
                Dialect::CSharp => "object".to_owned(),
            },
            Value::Object { type_name, .. } => type_name.clone(),
            Value::Ident(_) => match dialect {
                Dialect::Cpp => "TMethod".to_owned(),
                Dialect::CSharp => "object".to_owned(),
            },
        }
    }

    fn truth(self) -> Result<bool, EvalError> {
        match self {
            Value::Bool(value) => Ok(value),
            Value::Int(value) => Ok(value != 0),
            _ => Err(EvalError::syntax()),
        }
    }
}

/// Which tab an object member belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberKind {
    Data,
    Method,
    Property,
}

/// One member of an object the demo can inspect.
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    pub name: String,
    pub value: Value,
    pub kind: MemberKind,
}

impl Member {
    pub fn data(name: impl Into<String>, value: Value) -> Self {
        Self {
            name: name.into(),
            value,
            kind: MemberKind::Data,
        }
    }

    pub fn method(name: impl Into<String>, value: Value) -> Self {
        Self {
            name: name.into(),
            value,
            kind: MemberKind::Method,
        }
    }

    pub fn property(name: impl Into<String>, value: Value) -> Self {
        Self {
            name: name.into(),
            value,
            kind: MemberKind::Property,
        }
    }
}

/// One object in the demo's catalogue, with its path in the debugger's naming.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectInfo {
    /// The path, e.g. `Edit1` or `this.button1`; `->` and `.` are equivalent.
    pub path: String,
    pub type_name: String,
    pub members: Vec<Member>,
}

impl ObjectInfo {
    pub fn new(
        path: impl Into<String>,
        type_name: impl Into<String>,
        members: Vec<Member>,
    ) -> Self {
        Self {
            path: path.into(),
            type_name: type_name.into(),
            members,
        }
    }

    fn member(&self, name: &str) -> Option<&Member> {
        self.members
            .iter()
            .find(|member| member.name.eq_ignore_ascii_case(name))
    }
}

/// A failed evaluation: the debug windows show the message verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalError {
    pub message: String,
}

impl EvalError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    fn syntax() -> Self {
        Self::new("Expression syntax")
    }

    fn undefined(name: &str) -> Self {
        Self::new(format!("Undefined symbol '{name}'"))
    }
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// The symbols and objects one evaluation can see.
#[derive(Debug, Clone)]
pub struct EvalContext {
    dialect: Dialect,
    symbols: Vec<(String, Value)>,
    objects: Vec<ObjectInfo>,
}

impl EvalContext {
    /// Builds a context from display-valued symbols (`name`, script text) and the app's object
    /// catalogue. Object members whose full path appears in the symbols take the script's
    /// current value, so Modify and the object views agree.
    pub fn new<N, V>(
        dialect: Dialect,
        symbols: impl IntoIterator<Item = (N, V)>,
        mut objects: Vec<ObjectInfo>,
    ) -> Self
    where
        N: Into<String>,
        V: Into<String>,
    {
        let symbols: Vec<(String, Value)> = symbols
            .into_iter()
            .map(|(name, value)| (canonical(&name.into()), Value::parse(&value.into())))
            .collect();
        for object in &mut objects {
            object.path = canonical(&object.path);
            for member in &mut object.members {
                let path = canonical(&format!("{}.{}", object.path, member.name));
                if let Some((_, value)) = symbols.iter().find(|(name, _)| *name == path) {
                    member.value = value.clone();
                }
            }
        }
        Self {
            dialect,
            symbols,
            objects,
        }
    }

    pub fn dialect(&self) -> Dialect {
        self.dialect
    }

    pub fn symbols(&self) -> &[(String, Value)] {
        &self.symbols
    }

    /// The current value of `name`, or `None`.
    pub fn value(&self, name: &str) -> Option<&Value> {
        let name = canonical(name);
        self.symbols
            .iter()
            .find(|(symbol, _)| *symbol == name)
            .map(|(_, value)| value)
    }

    /// The object at `path`, when the stopped program actually has it in scope.
    pub fn object(&self, path: &str) -> Option<&ObjectInfo> {
        let path = canonical(path);
        let object = self.objects.iter().find(|object| object.path == path)?;
        self.reachable(object).then_some(object)
    }

    /// Evaluates one expression. A top-level assignment computes its right side; use
    /// [`assign`](Self::assign) to find out which symbol a Modify would change.
    pub fn evaluate(&self, expression: &str) -> Result<Value, EvalError> {
        let tokens = tokenize(expression)?;
        if tokens.is_empty() {
            return Err(EvalError::syntax());
        }
        let mut parser = Parser {
            context: self,
            tokens,
            at: 0,
        };
        let value = parser.expression()?;
        if parser.at != parser.tokens.len() {
            return Err(EvalError::syntax());
        }
        Ok(value)
    }

    /// Evaluates an assignment `target = rhs` and returns the canonical target and new value.
    /// The target must resolve to a symbol or a member of an object in scope.
    pub fn assign(&self, target: &str, rhs: &str) -> Result<(String, Value), EvalError> {
        let target = canonical(&parse_path(target)?);
        self.resolve(&target)?;
        let value = self.evaluate(rhs)?;
        Ok((target, value))
    }

    /// Like [`assign`](Self::assign), but a right side the expression language cannot read is
    /// taken as literal text and stored as a string. The dialogs' New value fields use this
    /// so typing `Hello` modifies a string property, while `6 * 7` still computes 42.
    pub fn assign_text(&self, target: &str, rhs: &str) -> Result<(String, Value), EvalError> {
        let target = canonical(&parse_path(target)?);
        self.resolve(&target)?;
        match self.evaluate(rhs) {
            Ok(value) => Ok((target, value)),
            Err(_) => Ok((target, Value::text(rhs.trim()))),
        }
    }

    /// Resolves a path to its value, through the symbols first and then the object catalogue.
    fn resolve(&self, path: &str) -> Result<Value, EvalError> {
        let path = canonical(path);
        if let Some((_, value)) = self.symbols.iter().find(|(name, _)| *name == path) {
            return Ok(value.clone());
        }
        // A direct member of an object in scope.
        for object in &self.objects {
            if let Some(member) = path
                .strip_prefix(&object.path)
                .and_then(|rest| rest.strip_prefix('.'))
                .filter(|rest| !rest.contains('.'))
                .and_then(|name| object.member(name))
                && self.reachable(object)
            {
                return Ok(member.value.clone());
            }
        }
        // The object itself.
        if let Some(object) = self.objects.iter().find(|object| object.path == path)
            && self.reachable(object)
        {
            let display = match self.dialect {
                Dialect::Cpp => format!("<{}>", object.type_name),
                Dialect::CSharp => format!("{{{}}}", object.type_name),
            };
            return Ok(Value::Object {
                type_name: object.type_name.clone(),
                display,
            });
        }
        Err(EvalError::undefined(last_segment(&path)))
    }

    /// Whether a stopped program has `object`: it is a local, some local is its member, or
    /// its parent object is itself in scope and has the member.
    fn reachable(&self, object: &ObjectInfo) -> bool {
        let prefix = format!("{}.", object.path);
        if self
            .symbols
            .iter()
            .any(|(name, _)| *name == object.path || name.starts_with(&prefix))
        {
            return true;
        }
        let Some((parent, name)) = object.path.rsplit_once('.') else {
            return false;
        };
        self.objects
            .iter()
            .find(|object| object.path == parent)
            .filter(|parent| self.reachable(parent))
            .and_then(|parent| parent.member(name))
            .is_some_and(|member| matches!(member.value, Value::Object { .. }))
    }
}

fn canonical(path: &str) -> String {
    path.replace("->", ".")
}

fn last_segment(path: &str) -> &str {
    path.rsplit(['.', ':', '>']).next().unwrap_or(path)
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Parses a bare member path (`Edit1->Text`, `this.button1.Text`).
fn parse_path(text: &str) -> Result<String, EvalError> {
    let tokens = tokenize(text)?;
    let mut at = 0;
    let path = path_tokens(&tokens, &mut at)?;
    if at != tokens.len() {
        return Err(EvalError::syntax());
    }
    Ok(path)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Path(String),
    Int(i64),
    Str(String),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eq,
    EqEq,
    NotEq,
    Less,
    Greater,
    LessEq,
    GreaterEq,
    AndAnd,
    OrOr,
    Not,
    Open,
    Close,
}

fn tokenize(text: &str) -> Result<Vec<Token>, EvalError> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_whitespace() {
            at += 1;
            continue;
        }
        if c.is_ascii_digit() {
            let start = at;
            if c == '0' && matches!(chars.get(at + 1), Some('x' | 'X')) {
                at += 2;
                let digits = at;
                while at < chars.len() && chars[at].is_ascii_hexdigit() {
                    at += 1;
                }
                let text: String = chars[digits..at].iter().collect();
                let value = u32::from_str_radix(&text, 16).map_err(|_| EvalError::syntax())?;
                tokens.push(Token::Int(i64::from(value)));
                continue;
            }
            while at < chars.len() && chars[at].is_ascii_digit() {
                at += 1;
            }
            let text: String = chars[start..at].iter().collect();
            let value = text.parse::<i64>().map_err(|_| EvalError::syntax())?;
            tokens.push(Token::Int(value));
            continue;
        }
        if c == '"' {
            at += 1;
            let mut value = String::new();
            let mut closed = false;
            while at < chars.len() {
                let c = chars[at];
                at += 1;
                if c == '\\' {
                    if let Some(next) = chars.get(at) {
                        value.push(*next);
                        at += 1;
                    }
                } else if c == '"' {
                    closed = true;
                    break;
                } else {
                    value.push(c);
                }
            }
            if !closed {
                return Err(EvalError::syntax());
            }
            tokens.push(Token::Str(value));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = at;
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            let mut path: String = chars[start..at].iter().collect();
            loop {
                let arrow = at + 1 < chars.len() && chars[at] == '-' && chars[at + 1] == '>';
                let dot = at < chars.len() && chars[at] == '.';
                if !arrow && !dot {
                    break;
                }
                let separator = if arrow {
                    at += 2;
                    "->"
                } else {
                    at += 1;
                    "."
                };
                if at >= chars.len() || !(chars[at].is_alphabetic() || chars[at] == '_') {
                    return Err(EvalError::syntax());
                }
                let start = at;
                while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                    at += 1;
                }
                path.push_str(separator);
                path.extend(chars[start..at].iter());
            }
            tokens.push(Token::Path(path));
            continue;
        }
        let two = chars.get(at + 1).copied();
        match (c, two) {
            ('=', Some('=')) => {
                tokens.push(Token::EqEq);
                at += 2;
            }
            ('!', Some('=')) => {
                tokens.push(Token::NotEq);
                at += 2;
            }
            ('<', Some('=')) => {
                tokens.push(Token::LessEq);
                at += 2;
            }
            ('>', Some('=')) => {
                tokens.push(Token::GreaterEq);
                at += 2;
            }
            ('&', Some('&')) => {
                tokens.push(Token::AndAnd);
                at += 2;
            }
            ('|', Some('|')) => {
                tokens.push(Token::OrOr);
                at += 2;
            }
            ('+', _) => {
                tokens.push(Token::Plus);
                at += 1;
            }
            ('-', _) => {
                tokens.push(Token::Minus);
                at += 1;
            }
            ('*', _) => {
                tokens.push(Token::Star);
                at += 1;
            }
            ('/', _) => {
                tokens.push(Token::Slash);
                at += 1;
            }
            ('%', _) => {
                tokens.push(Token::Percent);
                at += 1;
            }
            ('=', _) => {
                tokens.push(Token::Eq);
                at += 1;
            }
            ('<', _) => {
                tokens.push(Token::Less);
                at += 1;
            }
            ('>', _) => {
                tokens.push(Token::Greater);
                at += 1;
            }
            ('!', _) => {
                tokens.push(Token::Not);
                at += 1;
            }
            ('(', _) => {
                tokens.push(Token::Open);
                at += 1;
            }
            (')', _) => {
                tokens.push(Token::Close);
                at += 1;
            }
            _ => return Err(EvalError::syntax()),
        }
    }
    Ok(tokens)
}

fn path_tokens(tokens: &[Token], at: &mut usize) -> Result<String, EvalError> {
    let Some(Token::Path(path)) = tokens.get(*at) else {
        return Err(EvalError::syntax());
    };
    *at += 1;
    Ok(path.clone())
}

struct Parser<'a> {
    context: &'a EvalContext,
    tokens: Vec<Token>,
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn eat(&mut self, token: &Token) -> bool {
        if self.peek() == Some(token) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expression(&mut self) -> Result<Value, EvalError> {
        self.or()
    }

    fn or(&mut self) -> Result<Value, EvalError> {
        let mut left = self.and()?;
        while self.eat(&Token::OrOr) {
            let right = self.and()?;
            let value = left.truth()? || right.truth()?;
            left = Value::Bool(value);
        }
        Ok(left)
    }

    fn and(&mut self) -> Result<Value, EvalError> {
        let mut left = self.equality()?;
        while self.eat(&Token::AndAnd) {
            let right = self.equality()?;
            let value = left.truth()? && right.truth()?;
            left = Value::Bool(value);
        }
        Ok(left)
    }

    fn equality(&mut self) -> Result<Value, EvalError> {
        let mut left = self.relational()?;
        loop {
            let op = match self.peek() {
                Some(Token::EqEq) => true,
                Some(Token::NotEq) => false,
                _ => break,
            };
            self.at += 1;
            let right = self.relational()?;
            let equal = left == right;
            left = Value::Bool(if op { equal } else { !equal });
        }
        Ok(left)
    }

    fn relational(&mut self) -> Result<Value, EvalError> {
        let mut left = self.additive()?;
        while let Some(op) = self.peek().cloned() {
            let compare = match op {
                Token::Less => |a: i64, b: i64| a < b,
                Token::Greater => |a: i64, b: i64| a > b,
                Token::LessEq => |a: i64, b: i64| a <= b,
                Token::GreaterEq => |a: i64, b: i64| a >= b,
                _ => break,
            };
            self.at += 1;
            let right = self.additive()?;
            let (Value::Int(a), Value::Int(b)) = (left, right) else {
                return Err(EvalError::syntax());
            };
            left = Value::Bool(compare(a, b));
        }
        Ok(left)
    }

    fn additive(&mut self) -> Result<Value, EvalError> {
        let mut left = self.multiplicative()?;
        while let Some(op) = self.peek().cloned() {
            if op != Token::Plus && op != Token::Minus {
                break;
            }
            self.at += 1;
            let right = self.multiplicative()?;
            left = match (op, left, right) {
                (Token::Plus, Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_add(b)),
                (Token::Minus, Value::Int(a), Value::Int(b)) => Value::Int(a.wrapping_sub(b)),
                (Token::Plus, Value::Str(a), Value::Str(b)) => Value::Str(a + &b),
                _ => return Err(EvalError::syntax()),
            };
        }
        Ok(left)
    }

    fn multiplicative(&mut self) -> Result<Value, EvalError> {
        let mut left = self.unary()?;
        while let Some(op) = self.peek().cloned() {
            if op != Token::Star && op != Token::Slash && op != Token::Percent {
                break;
            }
            self.at += 1;
            let right = self.unary()?;
            let (Value::Int(a), Value::Int(b)) = (left, right) else {
                return Err(EvalError::syntax());
            };
            left = match op {
                Token::Star => Value::Int(a.wrapping_mul(b)),
                Token::Slash if b == 0 => return Err(EvalError::new("Division by zero")),
                Token::Slash => Value::Int(a / b),
                Token::Percent if b == 0 => return Err(EvalError::new("Division by zero")),
                Token::Percent => Value::Int(a % b),
                _ => unreachable!(),
            };
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Value, EvalError> {
        if self.eat(&Token::Not) {
            return Ok(Value::Bool(!self.unary()?.truth()?));
        }
        if self.eat(&Token::Minus) {
            return match self.unary()? {
                Value::Int(value) => Ok(Value::Int(-value)),
                _ => Err(EvalError::syntax()),
            };
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Value, EvalError> {
        match self.peek().cloned() {
            Some(Token::Int(value)) => {
                self.at += 1;
                Ok(Value::Int(value))
            }
            Some(Token::Str(text)) => {
                self.at += 1;
                Ok(Value::Str(text))
            }
            Some(Token::Path(path)) => {
                self.at += 1;
                // A top-level assignment is evaluated for its right side. Modify uses
                // `assign` so it also learns the target.
                if self.eat(&Token::Eq) {
                    let value = self.expression()?;
                    return Ok(value);
                }
                match path.as_str() {
                    "true" => Ok(Value::Bool(true)),
                    "false" => Ok(Value::Bool(false)),
                    "nil" | "null" => Ok(Value::Nil),
                    _ => self.context.resolve(&path),
                }
            }
            Some(Token::Open) => {
                self.at += 1;
                let value = self.expression()?;
                if !self.eat(&Token::Close) {
                    return Err(EvalError::syntax());
                }
                Ok(value)
            }
            _ => Err(EvalError::syntax()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> EvalContext {
        EvalContext::new(
            Dialect::Cpp,
            [
                ("this", "0x0012FF50"),
                ("Caption", "\"Form1\""),
                ("Edit1->Text", "\"Design me\""),
                ("Button1->Caption", "\"OK\""),
                ("Button1->Enabled", "true"),
                ("count", "6"),
                ("ratio", "0"),
            ],
            vec![
                ObjectInfo::new(
                    "this",
                    "TForm1 *",
                    vec![
                        Member::property("Caption", Value::text("Form1")),
                        Member::data("button1", Value::object("Button", "0x00A41B30")),
                        Member::data("textBox1", Value::object("TextBox", "0x00A41D10")),
                    ],
                ),
                ObjectInfo::new(
                    "this.button1",
                    "Button",
                    vec![
                        Member::property("Text", Value::text("button1")),
                        Member::property("Name", Value::text("button1")),
                    ],
                ),
                ObjectInfo::new(
                    "this.textBox1",
                    "TextBox",
                    vec![Member::property("Text", Value::text("textBox1"))],
                ),
                ObjectInfo::new(
                    "Edit1",
                    "TEdit *",
                    vec![
                        Member::property("Text", Value::text("Design me")),
                        Member::property("Name", Value::text("Edit1")),
                    ],
                ),
                ObjectInfo::new(
                    "Button1",
                    "TButton *",
                    vec![
                        Member::property("Caption", Value::text("OK")),
                        Member::property("Enabled", Value::Bool(true)),
                    ],
                ),
            ],
        )
    }

    #[test]
    fn literals_arithmetic_and_precedence() {
        let context = context();
        assert_eq!(context.evaluate("1 + 2 * 3").unwrap(), Value::Int(7));
        assert_eq!(context.evaluate("(1 + 2) * 3").unwrap(), Value::Int(9));
        assert_eq!(context.evaluate("10 / 3").unwrap(), Value::Int(3));
        assert_eq!(context.evaluate("10 % 3").unwrap(), Value::Int(1));
        assert_eq!(context.evaluate("-5 + 2").unwrap(), Value::Int(-3));
        assert_eq!(
            context.evaluate("\"a\" + \"b\"").unwrap(),
            Value::text("ab")
        );
        assert_eq!(context.evaluate("0x10").unwrap(), Value::Int(16));
    }

    #[test]
    fn comparisons_and_logic_short_circuit_through_values() {
        let context = context();
        assert_eq!(context.evaluate("3 < 4").unwrap(), Value::Bool(true));
        assert_eq!(context.evaluate("3 >= 4").unwrap(), Value::Bool(false));
        assert_eq!(context.evaluate("!false").unwrap(), Value::Bool(true));
        assert_eq!(
            context.evaluate("true && 2 > 1 || false").unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            context.evaluate("\"OK\" == Button1->Caption").unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            context.evaluate("1 == 1 && 2 != 3").unwrap(),
            Value::Bool(true)
        );
    }

    #[test]
    fn symbols_members_and_nested_objects_resolve() {
        let context = context();
        assert_eq!(
            context.evaluate("Edit1->Text").unwrap(),
            Value::text("Design me")
        );
        assert_eq!(
            context.evaluate("Button1->Caption").unwrap(),
            Value::text("OK")
        );
        assert_eq!(
            context.evaluate("this.textBox1.Text").unwrap(),
            Value::text("textBox1")
        );
        assert_eq!(
            context.evaluate("this->button1->Name").unwrap(),
            Value::text("button1")
        );
        assert!(context.object("this").is_some());
        assert!(context.object("this.button1").is_some());
        assert!(context.object("Button1").is_some());
    }

    #[test]
    fn assignment_changes_the_target_the_app_applies() {
        let context = context();
        let (target, value) = context.assign("Edit1->Text", "\"Changed\"").unwrap();
        assert_eq!(target, "Edit1.Text");
        assert_eq!(value, Value::text("Changed"));
        let (_, value) = context.assign_text("Edit1->Text", "Bare text").unwrap();
        assert_eq!(value, Value::text("Bare text"));
        let (_, value) = context.assign_text("count", "6 * 7").unwrap();
        assert_eq!(value, Value::Int(42));
        assert!(context.assign("Missing", "1").is_err());
    }

    #[test]
    fn unknown_names_and_bad_syntax_have_the_2002_messages() {
        let context = context();
        assert_eq!(
            context.evaluate("Missing").unwrap_err().message,
            "Undefined symbol 'Missing'"
        );
        assert_eq!(
            context.evaluate("Edit1->Missing").unwrap_err().message,
            "Undefined symbol 'Missing'"
        );
        assert_eq!(
            context.evaluate("1 +").unwrap_err().message,
            "Expression syntax"
        );
        assert_eq!(
            context.evaluate("\"unterminated").unwrap_err().message,
            "Expression syntax"
        );
        assert_eq!(
            context.evaluate("1 / 0").unwrap_err().message,
            "Division by zero"
        );
    }

    #[test]
    fn values_parse_and_display_in_both_dialects() {
        assert_eq!(Value::parse("\"a \\\"b\\\"\""), Value::text("a \"b\""));
        assert_eq!(Value::parse("0x10").display(Dialect::Cpp), "0x00000010");
        assert_eq!(Value::parse("(nil)").display(Dialect::CSharp), "null");
        assert_eq!(Value::parse("true").type_name(Dialect::Cpp), "bool");
        assert_eq!(Value::parse("\"x\"").type_name(Dialect::CSharp), "string");
        assert_eq!(
            Value::parse("{Button}").display(Dialect::CSharp),
            "{Button}"
        );
    }
}
