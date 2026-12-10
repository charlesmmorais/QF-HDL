//! Tokenizer for the OpenQASM 2/3 subset accepted by the importer.

use crate::InteropError;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(u64),
    Float(f64),
    Str(String),
    /// Punctuation and operators, longest match.
    P(&'static str),
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
    pub column: u32,
}

/// Longest match first. Operators the importer never accepts (`:`, `%`,
/// `<<`, …) are still tokens, so the parser can reject the construct that
/// uses them with a precise message instead of a lexical error.
const PUNCT: [&str; 40] = [
    "**", "->", "==", "!=", "<=", ">=", "&&", "||", "++", "<<", ">>", "+=", "-=", "*=", "/=", ";",
    ",", "[", "]", "(", ")", "{", "}", "=", "!", "+", "-", "*", "/", "<", ">", "@", ":", "%", "^",
    "&", "|", "~", "?", ".",
];

pub fn lex(src: &str) -> Result<Vec<Token>, InteropError> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line, mut col) = (0usize, 1u32, 1u32);
    let advance = |i: &mut usize, line: &mut u32, col: &mut u32, n: usize, chars: &[char]| {
        for _ in 0..n {
            if chars[*i] == '\n' {
                *line += 1;
                *col = 1;
            } else {
                *col += 1;
            }
            *i += 1;
        }
    };
    while i < chars.len() {
        let c = chars[i];
        let (l0, c0) = (line, col);
        if c.is_whitespace() {
            advance(&mut i, &mut line, &mut col, 1, &chars);
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                advance(&mut i, &mut line, &mut col, 1, &chars);
            }
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            advance(&mut i, &mut line, &mut col, 2, &chars);
            loop {
                if i + 1 >= chars.len() {
                    return Err(InteropError::at(l0, c0, "unterminated block comment"));
                }
                if chars[i] == '*' && chars[i + 1] == '/' {
                    advance(&mut i, &mut line, &mut col, 2, &chars);
                    break;
                }
                advance(&mut i, &mut line, &mut col, 1, &chars);
            }
            continue;
        }
        let tok =
            if c.is_alphabetic() || c == '_' || c == '$' || c == 'π' || c == 'τ' {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_alphanumeric() || chars[i] == '_' || chars[i] == '$')
                {
                    advance(&mut i, &mut line, &mut col, 1, &chars);
                }
                Tok::Ident(chars[start..i].iter().collect())
            } else if c.is_ascii_digit()
                || c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)
            {
                let start = i;
                let mut float = false;
                while i < chars.len() {
                    let d = chars[i];
                    let exp_sign = (d == '+' || d == '-')
                        && matches!(chars[i - 1], 'e' | 'E')
                        && float_exp(&chars[start..i]);
                    if d.is_ascii_digit() || d == '_' {
                    } else if d == '.' || d == 'e' || d == 'E' || exp_sign {
                        float = true;
                    } else {
                        break;
                    }
                    advance(&mut i, &mut line, &mut col, 1, &chars);
                }
                let text: String = chars[start..i].iter().filter(|c| **c != '_').collect();
                if float {
                    Tok::Float(text.parse().map_err(|_| {
                        InteropError::at(l0, c0, format!("invalid number `{text}`"))
                    })?)
                } else {
                    Tok::Int(text.parse().map_err(|_| {
                        InteropError::at(l0, c0, format!("integer `{text}` is too large"))
                    })?)
                }
            } else if c == '"' || c == '\'' {
                let start = i + 1;
                advance(&mut i, &mut line, &mut col, 1, &chars);
                while i < chars.len() && chars[i] != c && chars[i] != '\n' {
                    advance(&mut i, &mut line, &mut col, 1, &chars);
                }
                if i >= chars.len() || chars[i] != c {
                    return Err(InteropError::at(l0, c0, "unterminated string"));
                }
                let s: String = chars[start..i].iter().collect();
                advance(&mut i, &mut line, &mut col, 1, &chars);
                Tok::Str(s)
            } else if let Some(p) = PUNCT.iter().find(|p| {
                i + p.len() <= chars.len() && p.chars().zip(&chars[i..]).all(|(a, b)| a == *b)
            }) {
                advance(&mut i, &mut line, &mut col, p.len(), &chars);
                Tok::P(p)
            } else {
                return Err(InteropError::at(
                    l0,
                    c0,
                    format!("unexpected character `{c}`"),
                ));
            };
        out.push(Token {
            tok,
            line: l0,
            column: c0,
        });
    }
    out.push(Token {
        tok: Tok::Eof,
        line,
        column: col,
    });
    Ok(out)
}

/// Whether the number text so far is in an exponent (`1.5e`).
fn float_exp(text: &[char]) -> bool {
    text.iter().any(|c| matches!(c, 'e' | 'E'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<Tok> {
        lex(s).unwrap().into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn numbers_and_operators() {
        assert_eq!(
            toks("rz(1.5e-3) q[0]; c -> d == 1_000"),
            vec![
                Tok::Ident("rz".into()),
                Tok::P("("),
                Tok::Float(1.5e-3),
                Tok::P(")"),
                Tok::Ident("q".into()),
                Tok::P("["),
                Tok::Int(0),
                Tok::P("]"),
                Tok::P(";"),
                Tok::Ident("c".into()),
                Tok::P("->"),
                Tok::Ident("d".into()),
                Tok::P("=="),
                Tok::Int(1000),
                Tok::Eof
            ]
        );
    }

    #[test]
    fn comments_and_positions() {
        let t = lex("// c\n/* x\n y */ h q;").unwrap();
        assert_eq!((t[0].line, t[0].column), (3, 7));
    }
}
