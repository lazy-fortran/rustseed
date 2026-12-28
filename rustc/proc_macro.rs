//! The library `proc_macro` for macros that run as programs of their own: they read tokens as text and write tokens as text.
//! Every token knows its place, the number of the token of the input that it comes from, so that its names keep their scope.

use std::fmt;
use std::rc::Rc;
use std::str::FromStr;

/// 0 is the use of the macro, 1 the macro itself, and n + 2 the token n of the input
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Span(usize);

impl Span {
    pub fn call_site() -> Span {
        Span(0)
    }
    pub fn mixed_site() -> Span {
        Span(1)
    }
    pub fn def_site() -> Span {
        Span(1)
    }
    /// The scope counts, and the place itself is lost
    pub fn resolved_at(&self, other: Span) -> Span {
        other
    }
    pub fn located_at(&self, _other: Span) -> Span {
        *self
    }
    /// The places are lost: everything seems to be at the begin of one file
    pub fn join(&self, _other: Span) -> Option<Span> {
        Some(*self)
    }
    pub fn source(&self) -> Span {
        *self
    }
    pub fn byte_range(&self) -> std::ops::Range<usize> {
        0..0
    }
    pub fn start(&self) -> Span {
        *self
    }
    pub fn end(&self) -> Span {
        *self
    }
    pub fn line(&self) -> usize {
        1
    }
    pub fn column(&self) -> usize {
        1
    }
    pub fn file(&self) -> String {
        String::new()
    }
    pub fn local_file(&self) -> Option<std::path::PathBuf> {
        None
    }
    pub fn error<T: Into<String>>(self, message: T) -> Diagnostic {
        Diagnostic::spanned(self, Level::Error, message)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Delimiter {
    Parenthesis,
    Brace,
    Bracket,
    None,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Spacing {
    Joint,
    Alone,
}

#[derive(Clone, Debug)]
pub struct Group {
    delimiter: Delimiter,
    stream: TokenStream,
    open: Span,
    close: Span,
}

impl Group {
    pub fn new(delimiter: Delimiter, stream: TokenStream) -> Group {
        Group { delimiter, stream, open: Span(0), close: Span(0) }
    }
    pub fn delimiter(&self) -> Delimiter {
        self.delimiter
    }
    pub fn stream(&self) -> TokenStream {
        self.stream.clone()
    }
    pub fn span(&self) -> Span {
        self.open
    }
    pub fn span_open(&self) -> Span {
        self.open
    }
    pub fn span_close(&self) -> Span {
        self.close
    }
    pub fn set_span(&mut self, span: Span) {
        self.open = span;
        self.close = span;
    }
}

#[derive(Clone, Debug)]
pub struct Punct {
    character: char,
    spacing: Spacing,
    span: Span,
}

impl Punct {
    pub fn new(character: char, spacing: Spacing) -> Punct {
        if !is_operator(character) {
            panic!("unsupported character `{:?}`", character);
        }
        Punct { character, spacing, span: Span(0) }
    }
    pub fn as_char(&self) -> char {
        self.character
    }
    pub fn spacing(&self) -> Spacing {
        self.spacing
    }
    pub fn span(&self) -> Span {
        self.span
    }
    pub fn set_span(&mut self, span: Span) {
        self.span = span;
    }
}

#[derive(Clone, Debug)]
pub struct Ident {
    name: Rc<str>,
    span: Span,
}

impl Ident {
    pub fn new(name: &str, span: Span) -> Ident {
        let mut letters = name.chars();
        if !letters.next().map_or(false, is_first_letter) || !letters.all(is_letter) {
            panic!("`{:?}` is not a valid identifier", name);
        }
        Ident { name: name.into(), span }
    }
    pub fn new_raw(name: &str, span: Span) -> Ident {
        Ident { name: format!("r#{}", Ident::new(name, span).name).into(), span }
    }
    pub fn span(&self) -> Span {
        self.span
    }
    pub fn set_span(&mut self, span: Span) {
        self.span = span;
    }
}

#[derive(Clone, Debug)]
pub struct Literal {
    text: Rc<str>,
    span: Span,
}

macro_rules! numbers {
    ($($with:ident $without:ident $of:ident,)*) => {
        $(
            pub fn $with(n: $of) -> Literal {
                Literal::from_text(format!("{}{}", n, stringify!($of)))
            }
            pub fn $without(n: $of) -> Literal {
                Literal::from_text(n.to_string())
            }
        )*
    };
}

impl Literal {
    fn from_text(text: String) -> Literal {
        Literal { text: text.into(), span: Span(0) }
    }
    numbers! {
        u8_suffixed u8_unsuffixed u8,
        u16_suffixed u16_unsuffixed u16,
        u32_suffixed u32_unsuffixed u32,
        u64_suffixed u64_unsuffixed u64,
        u128_suffixed u128_unsuffixed u128,
        usize_suffixed usize_unsuffixed usize,
        i8_suffixed i8_unsuffixed i8,
        i16_suffixed i16_unsuffixed i16,
        i32_suffixed i32_unsuffixed i32,
        i64_suffixed i64_unsuffixed i64,
        i128_suffixed i128_unsuffixed i128,
        isize_suffixed isize_unsuffixed isize,
    }
    fn real(mut text: String, finite: bool, suffix: &str) -> Literal {
        if !finite {
            panic!("no literal for {}", text);
        }
        if suffix == "" && !text.contains('.') {
            text.push_str(".0");
        }
        Literal::from_text(text + suffix)
    }
    pub fn f32_suffixed(n: f32) -> Literal {
        Literal::real(n.to_string(), n.is_finite(), "f32")
    }
    pub fn f32_unsuffixed(n: f32) -> Literal {
        Literal::real(n.to_string(), n.is_finite(), "")
    }
    pub fn f64_suffixed(n: f64) -> Literal {
        Literal::real(n.to_string(), n.is_finite(), "f64")
    }
    pub fn f64_unsuffixed(n: f64) -> Literal {
        Literal::real(n.to_string(), n.is_finite(), "")
    }
    pub fn string(text: &str) -> Literal {
        Literal::from_text(format!("{:?}", text))
    }
    pub fn character(c: char) -> Literal {
        Literal::from_text(format!("{:?}", c))
    }
    pub fn byte_character(byte: u8) -> Literal {
        Literal::from_text(format!("b'{}'", std::ascii::escape_default(byte)))
    }
    pub fn c_string(text: &std::ffi::CStr) -> Literal {
        let escaped: String = text.to_bytes().iter().flat_map(|b| std::ascii::escape_default(*b)).map(char::from).collect();
        Literal::from_text(format!("c\"{}\"", escaped))
    }
    pub fn subspan<R: std::ops::RangeBounds<usize>>(&self, _part: R) -> Option<Span> {
        Some(self.span)
    }
    pub fn byte_string(bytes: &[u8]) -> Literal {
        let escaped: String = bytes.iter().flat_map(|b| std::ascii::escape_default(*b)).map(char::from).collect();
        Literal::from_text(format!("b\"{}\"", escaped))
    }
    pub fn span(&self) -> Span {
        self.span
    }
    pub fn set_span(&mut self, span: Span) {
        self.span = span;
    }
}

#[derive(Clone, Debug)]
pub enum TokenTree {
    Group(Group),
    Ident(Ident),
    Punct(Punct),
    Literal(Literal),
}

impl TokenTree {
    pub fn span(&self) -> Span {
        match self {
            TokenTree::Group(t) => t.span(),
            TokenTree::Ident(t) => t.span(),
            TokenTree::Punct(t) => t.span(),
            TokenTree::Literal(t) => t.span(),
        }
    }
    pub fn set_span(&mut self, span: Span) {
        match self {
            TokenTree::Group(t) => t.set_span(span),
            TokenTree::Ident(t) => t.set_span(span),
            TokenTree::Punct(t) => t.set_span(span),
            TokenTree::Literal(t) => t.set_span(span),
        }
    }
}

macro_rules! trees {
    ($($kind:ident)*) => {
        $(
            impl From<$kind> for TokenTree {
                fn from(t: $kind) -> TokenTree {
                    TokenTree::$kind(t)
                }
            }
        )*
    };
}

trees! { Group Ident Punct Literal }

#[derive(Clone, Debug, Default)]
pub struct TokenStream(Rc<Vec<TokenTree>>);

impl TokenStream {
    pub fn new() -> TokenStream {
        TokenStream::default()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<TokenTree> for TokenStream {
    fn from(tree: TokenTree) -> TokenStream {
        TokenStream(Rc::new(vec![tree]))
    }
}

impl std::iter::FromIterator<TokenTree> for TokenStream {
    fn from_iter<I: IntoIterator<Item = TokenTree>>(trees: I) -> TokenStream {
        TokenStream(Rc::new(trees.into_iter().collect()))
    }
}

impl std::iter::FromIterator<TokenStream> for TokenStream {
    fn from_iter<I: IntoIterator<Item = TokenStream>>(streams: I) -> TokenStream {
        let mut all = TokenStream::new();
        all.extend(streams);
        all
    }
}

impl Extend<TokenTree> for TokenStream {
    fn extend<I: IntoIterator<Item = TokenTree>>(&mut self, trees: I) {
        Rc::make_mut(&mut self.0).extend(trees);
    }
}

impl Extend<TokenStream> for TokenStream {
    fn extend<I: IntoIterator<Item = TokenStream>>(&mut self, streams: I) {
        let all = Rc::make_mut(&mut self.0);
        for stream in streams {
            all.extend(stream);
        }
    }
}

pub mod token_stream {
    pub use crate::TokenStream;
    use crate::*;

    #[derive(Clone)]
    pub struct IntoIter {
        trees: Rc<Vec<TokenTree>>,
        at: usize,
    }

    impl Iterator for IntoIter {
        type Item = TokenTree;
        fn next(&mut self) -> Option<TokenTree> {
            let tree = self.trees.get(self.at).cloned();
            self.at += 1;
            tree
        }
    }

    impl IntoIterator for TokenStream {
        type Item = TokenTree;
        type IntoIter = IntoIter;
        fn into_iter(self) -> IntoIter {
            IntoIter { trees: self.0, at: 0 }
        }
    }
}

// ------ Tokens as text

fn brackets(delimiter: Delimiter) -> (&'static str, &'static str) {
    match delimiter {
        Delimiter::Parenthesis => ("(", ")"),
        Delimiter::Bracket => ("[", "]"),
        Delimiter::Brace => ("{", "}"),
        Delimiter::None => ("", ""),
    }
}

impl fmt::Display for TokenStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut joint = true;
        for tree in self.0.iter() {
            if !joint {
                f.write_str(" ")?;
            }
            fmt::Display::fmt(tree, f)?;
            joint = matches!(tree, TokenTree::Punct(p) if p.spacing == Spacing::Joint);
        }
        Ok(())
    }
}

impl fmt::Display for TokenTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenTree::Group(t) => t.fmt(f),
            TokenTree::Ident(t) => t.fmt(f),
            TokenTree::Punct(t) => t.fmt(f),
            TokenTree::Literal(t) => t.fmt(f),
        }
    }
}

impl fmt::Display for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (open, close) = brackets(self.delimiter);
        write!(f, "{}{}{}", open, self.stream, close)
    }
}

impl fmt::Display for Ident {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

impl fmt::Display for Punct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.character)
    }
}

impl fmt::Display for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

// ------ Text to tokens

#[derive(Debug, Clone)]
pub struct LexError;

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("cannot parse string into token stream")
    }
}

impl std::error::Error for LexError {}

fn is_operator(c: char) -> bool {
    "=<>!~+-*/%^&|@.,;:#$?'".contains(c)
}

fn is_first_letter(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_letter(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    /// The character so many bytes ahead
    fn ahead(&self, n: usize) -> char {
        self.rest.get(n..).and_then(|s| s.chars().next()).unwrap_or('\0')
    }
    fn take(&mut self, length: usize) -> &'a str {
        let (text, rest) = self.rest.split_at(length);
        self.rest = rest;
        text
    }
    fn letters(&self, from: usize) -> usize {
        self.rest[from..].find(|c| !is_letter(c)).unwrap_or(self.rest.len() - from)
    }
    fn skip_comments(&mut self) -> Result<(), LexError> {
        loop {
            self.rest = self.rest.trim_start();
            if self.rest.starts_with("//") {
                self.take(self.rest.find('\n').unwrap_or(self.rest.len()));
            } else if self.rest.starts_with("/*") {
                let mut depth = 0;
                loop {
                    if self.rest.starts_with("/*") {
                        depth += 1;
                        self.take(2);
                    } else if self.rest.starts_with("*/") {
                        depth -= 1;
                        self.take(2);
                        if depth == 0 {
                            break;
                        }
                    } else if self.rest.is_empty() {
                        return Err(LexError);
                    } else {
                        self.take(self.ahead(0).len_utf8());
                    }
                }
            } else {
                return Ok(());
            }
        }
    }
    /// Length of a text whose opening quote is at the given place
    fn quoted(&self, from: usize) -> Result<usize, LexError> {
        let quote = self.ahead(from);
        let mut at = from + 1;
        while self.ahead(at) != quote {
            if at >= self.rest.len() {
                return Err(LexError);
            }
            if self.ahead(at) == '\\' {
                at += 1;
            }
            at += self.ahead(at).len_utf8();
        }
        Ok(at + 1)
    }
    /// Length of a text without escapes, with the signs # from the given place on
    fn raw(&self, from: usize) -> Result<usize, LexError> {
        let mut hashes = 0;
        while self.ahead(from + hashes) == '#' {
            hashes += 1;
        }
        let end = format!("\"{}", "#".repeat(hashes));
        let start = from + hashes + 1;
        self.rest[start..].find(&end).map(|n| start + n + end.len()).ok_or(LexError)
    }
    fn number(&self) -> usize {
        let mut length = self.letters(0);
        let decimal = !self.rest.starts_with("0x") && !self.rest.starts_with("0b") && !self.rest.starts_with("0o");
        if decimal && self.ahead(length) == '.' && self.ahead(length + 1) != '.' && !is_first_letter(self.ahead(length + 1)) {
            length += 1;
            length += self.letters(length);
        }
        let last = self.rest[..length].chars().last();
        if decimal && (last == Some('e') || last == Some('E')) && (self.ahead(length) == '-' || self.ahead(length) == '+') {
            length += 1;
            length += self.letters(length);
        }
        length
    }
    /// The length of the literal here, or 0
    fn literal(&self) -> Result<usize, LexError> {
        let (first, second, third) = (self.ahead(0), self.ahead(1), self.ahead(2));
        let length = if first.is_ascii_digit() {
            return Ok(self.number());
        } else if first == '"' {
            self.quoted(0)?
        } else if first == '\'' && (second == '\\' || self.ahead(1 + second.len_utf8()) == '\'') {
            self.quoted(0)?
        } else if first == 'b' && (second == '"' || second == '\'') {
            self.quoted(1)?
        } else if first == 'r' && (second == '"' || second == '#' && (third == '"' || third == '#')) {
            self.raw(1)?
        } else if self.rest.starts_with("br\"") || self.rest.starts_with("br#") {
            self.raw(2)?
        } else {
            return Ok(0);
        };
        Ok(length + self.letters(length))
    }
    fn stream(&mut self, end: char) -> Result<TokenStream, LexError> {
        let mut trees: Vec<TokenTree> = Vec::new();
        loop {
            self.skip_comments()?;
            let c = self.ahead(0);
            if self.rest.is_empty() || c == ')' || c == ']' || c == '}' {
                if c != end {
                    return Err(LexError);
                }
                return Ok(trees.into_iter().collect());
            }
            let literal = self.literal()?;
            let tree = if literal > 0 {
                Literal::from_text(self.take(literal).to_string()).into()
            } else if is_first_letter(c) {
                let raw = if self.rest.starts_with("r#") { 2 } else { 0 };
                Ident { name: self.take(raw + self.letters(raw)).into(), span: Span(0) }.into()
            } else if let Some(i) = "([{".find(c) {
                let kind = [Delimiter::Parenthesis, Delimiter::Bracket, Delimiter::Brace][i];
                self.take(1);
                let inside = self.stream(b")]}"[i] as char)?;
                self.take(1);
                Group::new(kind, inside).into()
            } else if is_operator(c) {
                self.take(1);
                let joint = if c == '\'' { is_first_letter(self.ahead(0)) } else { is_operator(self.ahead(0)) };
                Punct::new(c, if joint { Spacing::Joint } else { Spacing::Alone }).into()
            } else {
                return Err(LexError);
            };
            trees.push(tree);
        }
    }
}

impl FromStr for Literal {
    type Err = LexError;
    fn from_str(text: &str) -> Result<Literal, LexError> {
        let mut trees = text.parse::<TokenStream>()?.into_iter();
        let mut minus = "";
        let mut tree = trees.next();
        if let Some(TokenTree::Punct(p)) = &tree {
            if p.character == '-' {
                minus = "-";
                tree = trees.next();
            }
        }
        match (tree, trees.next()) {
            (Some(TokenTree::Literal(l)), None) => Ok(Literal::from_text(format!("{}{}", minus, l.text))),
            _ => Err(LexError),
        }
    }
}

impl FromStr for TokenStream {
    type Err = LexError;
    fn from_str(text: &str) -> Result<TokenStream, LexError> {
        Reader { rest: text }.stream('\0')
    }
}

// ------ Messages

#[derive(Copy, Clone, Debug)]
pub enum Level {
    Error,
    Warning,
    Note,
    Help,
}

pub trait MultiSpan {
    fn into_spans(self) -> Vec<Span>;
}

impl MultiSpan for Span {
    fn into_spans(self) -> Vec<Span> {
        vec![self]
    }
}

impl MultiSpan for Vec<Span> {
    fn into_spans(self) -> Vec<Span> {
        self
    }
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    level: Level,
    text: String,
}

impl Diagnostic {
    pub fn new<T: Into<String>>(level: Level, message: T) -> Diagnostic {
        Diagnostic { level, text: message.into() }
    }
    pub fn spanned<S: MultiSpan, T: Into<String>>(_spans: S, level: Level, message: T) -> Diagnostic {
        Diagnostic::new(level, message)
    }
    fn and(mut self, message: String) -> Diagnostic {
        self.text = self.text + "\n  " + &message;
        self
    }
    pub fn help<T: Into<String>>(self, message: T) -> Diagnostic {
        self.and(message.into())
    }
    pub fn note<T: Into<String>>(self, message: T) -> Diagnostic {
        self.and(message.into())
    }
    pub fn span_help<S: MultiSpan, T: Into<String>>(self, _spans: S, message: T) -> Diagnostic {
        self.and(message.into())
    }
    pub fn span_note<S: MultiSpan, T: Into<String>>(self, _spans: S, message: T) -> Diagnostic {
        self.and(message.into())
    }
    /// An error ends the program
    pub fn emit(self) {
        eprintln!("{:?}: {}", self.level, self.text);
        if let Level::Error = self.level {
            std::process::exit(1);
        }
    }
}

pub fn is_available() -> bool {
    true
}

// ------ The way in and out: one line for each token, with its place, the length of its text and the text. The invisible brackets are
// written $( and $), and the operators of the language are one token

pub struct Input<'a> {
    rest: &'a [u8],
    count: usize,
}

impl<'a> Input<'a> {
    pub fn new(text: &'a [u8]) -> Input<'a> {
        Input { rest: text, count: 0 }
    }
    /// The next bytes as an input of their own
    pub fn part(&mut self, length: usize) -> Input<'a> {
        let (part, rest) = self.rest.split_at(length);
        self.rest = rest;
        Input::new(part)
    }
    pub fn bytes(&self) -> &'a [u8] {
        self.rest
    }
    /// The next words up to the given sign, without it
    pub fn word(&mut self, end: u8) -> &'a str {
        let length = self.rest.iter().position(|b| *b == end).expect("text ends early");
        self.text(length, 1)
    }
    pub fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }
    fn text(&mut self, length: usize, behind: usize) -> &'a str {
        let text = std::str::from_utf8(&self.rest[..length]).expect("text in UTF-8");
        self.rest = &self.rest[length + behind..];
        text
    }
    /// The tokens up to a line with the text $. or up to the closing bracket, whose place comes along
    pub fn stream(&mut self) -> TokenStream {
        self.inside().0
    }
    fn inside(&mut self) -> (TokenStream, Span) {
        let mut trees: Vec<TokenTree> = Vec::new();
        loop {
            self.word(b' ');
            let length = self.word(b' ').parse().expect("length");
            let text = self.text(length, 1);
            let span = Span(self.count + 2);
            self.count += 1;
            let delimiter = match text {
                "(" => Delimiter::Parenthesis,
                "[" => Delimiter::Bracket,
                "{" => Delimiter::Brace,
                "$(" => Delimiter::None,
                ")" | "]" | "}" | "$)" | "$." => return (trees.into_iter().collect(), span),
                "$crate" => {
                    trees.push(Ident { name: text.into(), span }.into());
                    continue;
                }
                _ => {
                    let part = text.parse::<TokenStream>().unwrap_or_else(|_| panic!("no token: {}", text));
                    trees.extend(part.into_iter().map(|mut tree| {
                        tree.set_span(span);
                        tree
                    }));
                    continue;
                }
            };
            let (stream, close) = self.inside();
            trees.push(Group { delimiter, stream, open: span, close }.into());
        }
    }
}

fn write_token(out: &mut Vec<u8>, span: Span, text: &str) {
    out.extend(format!("{} {} {}\n", span.0, text.len(), text).as_bytes());
}

fn write_trees(out: &mut Vec<u8>, stream: &TokenStream) {
    let mut run = String::new(); // of joint signs
    for tree in stream.0.iter() {
        if let TokenTree::Punct(p) = tree {
            run.push(p.character);
            if p.spacing == Spacing::Alone {
                write_token(out, p.span, &run);
                run.clear();
            }
            continue;
        }
        if run != "" && !run.ends_with('\'') {
            write_token(out, tree.span(), &run);
            run.clear();
        }
        match tree {
            TokenTree::Group(g) => {
                let (open, close) = if g.delimiter == Delimiter::None { ("$(", "$)") } else { brackets(g.delimiter) };
                write_token(out, g.open, open);
                write_trees(out, &g.stream);
                write_token(out, g.close, close);
            }
            TokenTree::Ident(t) => write_token(out, t.span, &(std::mem::take(&mut run) + &t.name)),
            TokenTree::Literal(t) => write_token(out, t.span, &t.text),
            TokenTree::Punct(_) => {}
        }
    }
    if run != "" {
        write_token(out, Span(0), &run);
    }
}

impl TokenStream {
    pub fn write(&self, out: &mut Vec<u8>) {
        write_trees(out, self);
        write_token(out, Span(0), "$.");
    }
}

/// What a macro reads besides its input
pub mod tracked {
    pub fn env_var<K: AsRef<std::ffi::OsStr> + AsRef<str>>(key: K) -> Result<String, std::env::VarError> {
        std::env::var(AsRef::<std::ffi::OsStr>::as_ref(&key))
    }

    pub fn path<P: AsRef<std::path::Path>>(_: P) {}
}
