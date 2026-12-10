//! Lexer (manuscript §11 lexical rules).
//!
//! * Identifiers are ASCII, case-sensitive, `[A-Za-z_][A-Za-z0-9_]*`; reserved
//!   words become [`Kw`] tokens.
//! * `//` and `/* */` comments and whitespace are skipped.
//! * `1..N` lexes as `Int(1)`, `..`, `Ident(N)` — never as a decimal.
//! * A number immediately followed by `ns|us|ms|s` (not followed by an
//!   identifier character) is a time literal.

use crate::diag::Diagnostic;
use crate::span::Span;

macro_rules! keywords {
    ($($variant:ident => $text:literal),* $(,)?) => {
        /// Reserved words of the grammar.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Kw { $($variant),* }

        impl Kw {
            pub const ALL: &'static [Kw] = &[$(Kw::$variant),*];

            pub fn as_str(self) -> &'static str {
                match self { $(Kw::$variant => $text),* }
            }

            pub fn from_text(s: &str) -> Option<Kw> {
                match s { $($text => Some(Kw::$variant),)* _ => None }
            }
        }
    };
}

keywords! {
    Qfhdl => "qfhdl", Module => "module", Unitary => "unitary", Const => "const",
    Uint => "uint", In => "in", Inout => "inout", Qubit => "qubit", Bit => "bit",
    Bool => "bool", Port => "port", Let => "let", Measure => "measure",
    Adjoint => "adjoint", If => "if", Else => "else", For => "for",
    Parallel => "parallel", Return => "return", Discard => "discard",
    H => "h", X => "x", Y => "y", Z => "z", S => "s", T => "t", Rx => "rx",
    Ry => "ry", Rz => "rz", Cx => "cx", Cz => "cz", Swap => "swap", Reset => "reset",
    Fabric => "fabric", Sites => "sites", Connect => "connect", Native => "native",
    Switchable => "switchable", Initially => "initially", On => "on", Off => "off",
    Duration => "duration", Error => "error", Deploy => "deploy", Place => "place",
    At => "at", Require => "require", Prefer => "prefer", Minimize => "minimize",
    Pi => "pi", True => "true", False => "false",
}

impl Kw {
    /// Gate names of the core grammar (`gate_name`).
    pub fn is_gate(self) -> bool {
        matches!(
            self,
            Kw::H
                | Kw::X
                | Kw::Y
                | Kw::Z
                | Kw::S
                | Kw::T
                | Kw::Rx
                | Kw::Ry
                | Kw::Rz
                | Kw::Cx
                | Kw::Cz
                | Kw::Swap
                | Kw::Reset
        )
    }
}

/// Punctuation and operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Punct {
    Semi,
    Comma,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Arrow,
    BiArrow,
    DotDot,
    At,
    Colon,
    Assign,
    EqEq,
    NotEq,
    Le,
    Ge,
    Lt,
    Gt,
    AndAnd,
    OrOr,
    Plus,
    Minus,
    Star,
    Slash,
    Bang,
}

impl Punct {
    pub fn as_str(self) -> &'static str {
        match self {
            Punct::Semi => ";",
            Punct::Comma => ",",
            Punct::LParen => "(",
            Punct::RParen => ")",
            Punct::LBracket => "[",
            Punct::RBracket => "]",
            Punct::LBrace => "{",
            Punct::RBrace => "}",
            Punct::Arrow => "->",
            Punct::BiArrow => "<->",
            Punct::DotDot => "..",
            Punct::At => "@",
            Punct::Colon => ":",
            Punct::Assign => "=",
            Punct::EqEq => "==",
            Punct::NotEq => "!=",
            Punct::Le => "<=",
            Punct::Ge => ">=",
            Punct::Lt => "<",
            Punct::Gt => ">",
            Punct::AndAnd => "&&",
            Punct::OrOr => "||",
            Punct::Plus => "+",
            Punct::Minus => "-",
            Punct::Star => "*",
            Punct::Slash => "/",
            Punct::Bang => "!",
        }
    }
}

/// Longest-match table, ordered so that multi-character operators win.
const PUNCTS: &[(&str, Punct)] = &[
    ("<->", Punct::BiArrow),
    ("->", Punct::Arrow),
    ("..", Punct::DotDot),
    ("==", Punct::EqEq),
    ("!=", Punct::NotEq),
    ("<=", Punct::Le),
    (">=", Punct::Ge),
    ("&&", Punct::AndAnd),
    ("||", Punct::OrOr),
    (";", Punct::Semi),
    (",", Punct::Comma),
    ("(", Punct::LParen),
    (")", Punct::RParen),
    ("[", Punct::LBracket),
    ("]", Punct::RBracket),
    ("{", Punct::LBrace),
    ("}", Punct::RBrace),
    ("@", Punct::At),
    (":", Punct::Colon),
    ("=", Punct::Assign),
    ("<", Punct::Lt),
    (">", Punct::Gt),
    ("+", Punct::Plus),
    ("-", Punct::Minus),
    ("*", Punct::Star),
    ("/", Punct::Slash),
    ("!", Punct::Bang),
];

/// Time units accepted in time literals.
pub const TIME_UNITS: [&str; 4] = ["ns", "us", "ms", "s"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokKind {
    Ident,
    Kw(Kw),
    /// Digits only.
    Int,
    /// Digits `.` digits.
    Decimal,
    /// Number immediately followed by a time unit.
    Time,
    Punct(Punct),
    Eof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub kind: TokKind,
    pub span: Span,
}

impl Token {
    pub fn text<'a>(&self, src: &'a str) -> &'a str {
        &src[self.span.range()]
    }
}

/// Human description of a token kind for messages.
pub fn describe(kind: TokKind, text: &str) -> String {
    match kind {
        TokKind::Ident => format!("identifier `{text}`"),
        TokKind::Kw(k) => format!("keyword `{}`", k.as_str()),
        TokKind::Int | TokKind::Decimal => format!("number `{text}`"),
        TokKind::Time => format!("time literal `{text}`"),
        TokKind::Punct(p) => format!("`{}`", p.as_str()),
        TokKind::Eof => "end of file".to_owned(),
    }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Tokenize `src`. Lexical errors are reported and the offending characters
/// skipped, so the parser always receives a token stream ending in `Eof`.
pub fn lex(src: &str) -> (Vec<Token>, Vec<Diagnostic>) {
    let bytes = src.as_bytes();
    let mut toks = Vec::new();
    let mut diags = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if src[i..].starts_with("//") {
            i = src[i..].find('\n').map_or(bytes.len(), |n| i + n);
            continue;
        }
        if src[i..].starts_with("/*") {
            match src[i + 2..].find("*/") {
                Some(n) => i += n + 4,
                None => {
                    diags.push(
                        Diagnostic::error("E0002", "unterminated block comment")
                            .with_primary(Span::new(i, i + 2), "comment starts here")
                            .with_rule("§11 comments"),
                    );
                    i = bytes.len();
                }
            }
            continue;
        }
        let start = i;
        if is_ident_start(b) {
            while i < bytes.len() && is_ident_continue(bytes[i]) {
                i += 1;
            }
            let text = &src[start..i];
            let kind = Kw::from_text(text).map_or(TokKind::Ident, TokKind::Kw);
            toks.push(Token {
                kind,
                span: Span::new(start, i),
            });
            continue;
        }
        if b.is_ascii_digit() {
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let mut kind = TokKind::Int;
            if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                kind = TokKind::Decimal;
            }
            // Adjacent time unit?
            if i < bytes.len() && is_ident_start(bytes[i]) {
                let mut j = i;
                while j < bytes.len() && is_ident_continue(bytes[j]) {
                    j += 1;
                }
                if TIME_UNITS.contains(&&src[i..j]) {
                    toks.push(Token {
                        kind: TokKind::Time,
                        span: Span::new(start, j),
                    });
                } else {
                    diags.push(
                        Diagnostic::error(
                            "E0003",
                            format!("invalid suffix `{}` on number", &src[i..j]),
                        )
                        .with_primary(Span::new(i, j), "expected a time unit: ns, us, ms or s")
                        .with_rule("§11 time_lit"),
                    );
                    toks.push(Token {
                        kind,
                        span: Span::new(start, i),
                    });
                }
                i = j;
                continue;
            }
            toks.push(Token {
                kind,
                span: Span::new(start, i),
            });
            continue;
        }
        if let Some((text, p)) = PUNCTS.iter().find(|(t, _)| src[i..].starts_with(t)) {
            i += text.len();
            toks.push(Token {
                kind: TokKind::Punct(*p),
                span: Span::new(start, i),
            });
            continue;
        }
        let ch = src[i..].chars().next().unwrap_or('\u{fffd}');
        let end = i + ch.len_utf8();
        let mut d = Diagnostic::error("E0004", format!("unexpected character `{ch}`"))
            .with_primary(Span::new(i, end), "not valid here")
            .with_rule("§11 lexical rules");
        if !ch.is_ascii() {
            d = d.with_note("identifiers are ASCII; non-ASCII text is allowed only in comments");
        }
        diags.push(d);
        i = end;
    }
    toks.push(Token {
        kind: TokKind::Eof,
        span: Span::new(bytes.len(), bytes.len()),
    });
    (toks, diags)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<TokKind> {
        lex(src).0.into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn ranges_are_not_decimals() {
        assert_eq!(
            kinds("1..N"),
            vec![
                TokKind::Int,
                TokKind::Punct(Punct::DotDot),
                TokKind::Ident,
                TokKind::Eof
            ]
        );
        assert_eq!(kinds("0.1"), vec![TokKind::Decimal, TokKind::Eof]);
    }

    #[test]
    fn time_literals_and_bad_suffixes() {
        assert_eq!(
            kinds("2us 50ns 1.5ms"),
            vec![TokKind::Time; 3]
                .into_iter()
                .chain([TokKind::Eof])
                .collect::<Vec<_>>()
        );
        let (_, d) = lex("2usx");
        assert_eq!(d[0].code, "E0003");
    }

    #[test]
    fn comments_and_operators() {
        let (t, d) = lex("a /* x */ <-> // c\n b");
        assert!(d.is_empty());
        assert_eq!(t[1].kind, TokKind::Punct(Punct::BiArrow));
        let (_, d) = lex("/* open");
        assert_eq!(d[0].code, "E0002");
    }

    #[test]
    fn keywords_are_reserved() {
        assert_eq!(kinds("measure")[0], TokKind::Kw(Kw::Measure));
        assert_eq!(kinds("measured")[0], TokKind::Ident);
    }
}
