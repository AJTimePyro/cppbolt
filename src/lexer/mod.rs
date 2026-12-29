//! Hand-written lexer for the supported C++ subset.
//!
//! See the mdBook guide at `docs/book/internals/lexer.md`.

mod literals;
pub mod token;

pub use token::{Token, TokenKind};

/// Reads one escape sequence starting at `*pos` (the char after the
/// backslash), advancing `*pos` past it. Octal/hex escapes are range-checked
/// against `max` (the literal element type's maximum); `\u`/`\U` keep the
/// historical unchecked behaviour, including surrogate-pair combining.
pub(crate) fn read_escape(chars: &[char], pos: &mut usize, max: u32) -> Result<u32, &'static str> {
    let escape = chars
        .get(*pos)
        .copied()
        .ok_or("unterminated escape sequence")?;
    *pos += 1;
    match escape {
        'a' => Ok(7),
        'b' => Ok(8),
        'f' => Ok(12),
        'n' => Ok(10),
        'r' => Ok(13),
        't' => Ok(9),
        'v' => Ok(11),
        'e' => Ok(27),
        '\\' => Ok(u32::from('\\')),
        '\'' => Ok(u32::from('\'')),
        '"' => Ok(u32::from('"')),
        '?' => Ok(63),
        '0'..='7' => {
            let mut value = escape.to_digit(8).unwrap_or(0);
            for _ in 1..3 {
                match chars.get(*pos).and_then(|c| c.to_digit(8)) {
                    Some(digit) => {
                        value = value * 8 + digit;
                        *pos += 1;
                    }
                    None => break,
                }
            }
            if value > max {
                Err("octal escape sequence out of range")
            } else {
                Ok(value)
            }
        }
        'x' => {
            let mut value: u64 = 0;
            let mut digits = 0;
            while let Some(digit) = chars.get(*pos).and_then(|c| c.to_digit(16)) {
                value = value.saturating_mul(16).saturating_add(u64::from(digit));
                *pos += 1;
                digits += 1;
            }
            if digits == 0 {
                Err("\\x used with no following hex digits")
            } else if value > u64::from(max) {
                Err("hex escape sequence out of range")
            } else {
                Ok(value as u32)
            }
        }
        'u' | 'U' => {
            let digits = if escape == 'u' { 4 } else { 8 };
            let mut cp: u32 = 0;
            for _ in 0..digits {
                let digit = chars
                    .get(*pos)
                    .and_then(|c| c.to_digit(16))
                    .ok_or("Invalid Unicode escape in literal")?;
                cp = cp * 16 + digit;
                *pos += 1;
            }
            if (0xD800..0xDC00).contains(&cp)
                && chars.get(*pos) == Some(&'\\')
                && chars.get(*pos + 1) == Some(&'u')
            {
                let save = *pos;
                let mut low: u32 = 0;
                let mut p = *pos + 2;
                let mut ok = true;
                for _ in 0..4 {
                    match chars.get(p).and_then(|c| c.to_digit(16)) {
                        Some(digit) => {
                            low = low * 16 + digit;
                            p += 1;
                        }
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok && (0xDC00..0xE000).contains(&low) {
                    *pos = p;
                    return Ok(0x10000 + ((cp - 0xD800) << 10) + (low - 0xDC00));
                }
                *pos = save;
            }
            Ok(cp)
        }
        other => Ok(other as u32),
    }
}

use crate::diagnostics::CompileError;
use crate::source::{FileId, Span};

pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
    file_id: FileId,
}

impl Lexer {
    pub fn new(input: &str) -> Self {
        Self::new_with_file(input, FileId(0))
    }

    pub fn new_with_file(input: &str, file_id: FileId) -> Self {
        Self {
            chars: input.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
            file_id,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    /// Length of a literal prefix (L, u, U, u8) that directly precedes a
    /// string or character literal quote.
    fn literal_prefix_len(&self) -> Option<usize> {
        let mut idx = self.pos;
        let mut len = 0;
        while idx < self.chars.len()
            && (self.chars[idx].is_alphanumeric() || self.chars[idx] == '_')
        {
            len += 1;
            idx += 1;
        }
        if len > 0
            && matches!(
                self.chars[self.pos..idx]
                    .iter()
                    .collect::<String>()
                    .as_str(),
                "L" | "u" | "U" | "u8"
            )
            && idx < self.chars.len()
            && (self.chars[idx] == '"' || self.chars[idx] == '\'')
        {
            Some(len)
        } else {
            None
        }
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, CompileError> {
        let mut tokens = Vec::new();

        while let Some(c) = self.peek() {
            let start_line = self.line;
            let start_col = self.col;
            let start_offset = self.pos as u32;

            if self.skip_trivia(c, start_line, start_col)? {
                continue;
            }

            if c.is_alphabetic() || c == '_' {
                // A string/char literal prefix (L, u, U, u8) may directly
                // precede a quote; consume the prefix and lex the literal
                // with the prefix-aware token kind.
                if let Some(len) = self.literal_prefix_len() {
                    let prefix: String = self.chars[self.pos..self.pos + len].iter().collect();
                    for _ in 0..len {
                        if self.advance().is_none() {
                            break;
                        }
                    }
                    let is_string = self.peek() == Some('"');
                    let max = match prefix.as_str() {
                        "u" => 0xFFFF,
                        "L" | "U" => u32::MAX,
                        _ => 0xFF,
                    };
                    let value = if is_string {
                        let value = self.read_string(start_line, start_col, max)?;
                        match prefix.as_str() {
                            "L" => TokenKind::WideStringLiteral(value),
                            "u" => TokenKind::U16StringLiteral(value),
                            "U" => TokenKind::U32StringLiteral(value),
                            _ => TokenKind::StringLiteral(value),
                        }
                    } else {
                        let value = self.read_char_literal(start_line, start_col, max)?;
                        if prefix == "u" && (value as u32) > 0xFFFF {
                            return Err(CompileError::new(
                                "character not encodable in a single code unit",
                                start_line,
                                start_col,
                            ));
                        }
                        match prefix.as_str() {
                            "L" => TokenKind::WideCharLiteral(value),
                            "u" => TokenKind::U16CharLiteral(value),
                            "U" => TokenKind::U32CharLiteral(value),
                            _ => TokenKind::CharLiteral(value),
                        }
                    };
                    self.push_token(&mut tokens, value, start_line, start_col, start_offset);
                    continue;
                }
            }
            if c == '"' {
                let value = self.read_string(start_line, start_col, 0xFF)?;
                self.push_token(
                    &mut tokens,
                    TokenKind::StringLiteral(value),
                    start_line,
                    start_col,
                    start_offset,
                );
                continue;
            }

            if c == '\'' {
                let value = self.read_char_literal(start_line, start_col, 0xFF)?;
                self.push_token(
                    &mut tokens,
                    TokenKind::CharLiteral(value),
                    start_line,
                    start_col,
                    start_offset,
                );
                continue;
            }

            if c.is_ascii_digit()
                || (c == '.' && self.peek_next().is_some_and(|next| next.is_ascii_digit()))
            {
                let kind = self.read_number(start_line, start_col)?.kind;
                self.push_token(&mut tokens, kind, start_line, start_col, start_offset);
                continue;
            }

            if c.is_alphabetic() || c == '_' {
                let ident = self.read_ident();
                let kind = classify_word(&ident);
                self.push_token(&mut tokens, kind, start_line, start_col, start_offset);
                continue;
            }

            self.advance();
            let kind = self.scan_operator(c, start_line, start_col)?;
            self.push_token(&mut tokens, kind, start_line, start_col, start_offset);
        }

        let mut eof = Token::new(TokenKind::Eof, self.line, self.col);
        eof.span = Span::new(self.file_id, self.line as u32, self.col as u32, 0);
        tokens.push(eof);
        Ok(tokens)
    }

    fn skip_trivia(
        &mut self,
        c: char,
        start_line: usize,
        start_col: usize,
    ) -> Result<bool, CompileError> {
        if c.is_whitespace() {
            self.advance();
            return Ok(true);
        }
        if c == '/' && self.peek_next() == Some('/') {
            self.advance();
            self.advance();
            while let Some(ch) = self.peek() {
                self.advance();
                if ch == '\n' {
                    break;
                }
            }
            return Ok(true);
        }
        if c == '/' && self.peek_next() == Some('*') {
            self.advance();
            self.advance();
            let mut closed = false;
            while let Some(ch) = self.advance() {
                if ch == '*' && self.peek() == Some('/') {
                    self.advance();
                    closed = true;
                    break;
                }
            }
            if !closed {
                return Err(CompileError::new(
                    "Unterminated block comment",
                    start_line,
                    start_col,
                ));
            }
            return Ok(true);
        }
        Ok(false)
    }

    fn push_token(
        &self,
        tokens: &mut Vec<Token>,
        kind: TokenKind,
        line: usize,
        col: usize,
        start_offset: u32,
    ) {
        let mut token = Token::new(kind, line, col);
        token.span = Span::new(
            self.file_id,
            line as u32,
            col as u32,
            self.pos as u32 - start_offset,
        );
        tokens.push(token);
    }

    fn read_ident(&mut self) -> String {
        let mut text = String::new();
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' {
                text.push(c);
                self.advance();
            } else {
                break;
            }
        }
        text
    }

    fn scan_operator(
        &mut self,
        first: char,
        line: usize,
        col: usize,
    ) -> Result<TokenKind, CompileError> {
        let kind = match first {
            '+' => self.one_of(
                &[('+', TokenKind::PlusPlus), ('=', TokenKind::PlusAssign)],
                TokenKind::Plus,
            ),
            '-' => self.one_of(
                &[
                    ('-', TokenKind::MinusMinus),
                    ('>', TokenKind::Arrow),
                    ('=', TokenKind::MinusAssign),
                ],
                TokenKind::Minus,
            ),
            '*' => self.one_of(&[('=', TokenKind::StarAssign)], TokenKind::Star),
            '/' => self.one_of(&[('=', TokenKind::SlashAssign)], TokenKind::Slash),
            '%' => self.one_of(&[('=', TokenKind::PercentAssign)], TokenKind::Percent),
            '&' => self.one_of(
                &[('&', TokenKind::AndAnd), ('=', TokenKind::AmpAssign)],
                TokenKind::Amp,
            ),
            '|' => self.one_of(
                &[('|', TokenKind::OrOr), ('=', TokenKind::PipeAssign)],
                TokenKind::Pipe,
            ),
            '^' => self.one_of(&[('=', TokenKind::CaretAssign)], TokenKind::Caret),
            '~' => TokenKind::Tilde,
            '!' => self.one_of(&[('=', TokenKind::BangEq)], TokenKind::Bang),
            '=' => self.one_of(&[('=', TokenKind::EqEq)], TokenKind::Assign),
            '<' => self.scan_angle(false),
            '>' => self.scan_angle(true),
            ':' => self.one_of(&[(':', TokenKind::ColonColon)], TokenKind::Colon),
            '?' => TokenKind::Question,
            '.' => {
                if self.peek() == Some('.') && self.peek_next() == Some('.') {
                    self.advance();
                    self.advance();
                    TokenKind::Ellipsis
                } else {
                    TokenKind::Dot
                }
            }
            ',' => TokenKind::Comma,
            ';' => TokenKind::Semi,
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            unknown => {
                return Err(CompileError::new(
                    format!("Unexpected character '{}'", unknown),
                    line,
                    col,
                ));
            }
        };
        Ok(kind)
    }

    fn one_of(&mut self, options: &[(char, TokenKind)], fallback: TokenKind) -> TokenKind {
        for (expected, kind) in options {
            if self.peek() == Some(*expected) {
                self.advance();
                return kind.clone();
            }
        }
        fallback
    }

    fn scan_angle(&mut self, right: bool) -> TokenKind {
        let (single, double, assign) = if right {
            (TokenKind::Gt, TokenKind::Shr, TokenKind::ShrAssign)
        } else {
            (TokenKind::Lt, TokenKind::Shl, TokenKind::ShlAssign)
        };
        let doubled = if right { '>' } else { '<' };
        if self.peek() == Some(doubled) {
            self.advance();
            if self.peek() == Some('=') {
                self.advance();
                return assign;
            }
            return double;
        }
        if self.peek() == Some('=') {
            self.advance();
            return if right {
                TokenKind::GtEq
            } else {
                TokenKind::LtEq
            };
        }
        single
    }
}

fn classify_word(word: &str) -> TokenKind {
    match word {
        "int" => TokenKind::KwInt,
        "long" => TokenKind::KwLong,
        "char" => TokenKind::KwChar,
        "bool" => TokenKind::KwBool,
        "float" => TokenKind::KwFloat,
        "double" => TokenKind::KwDouble,
        "unsigned" => TokenKind::KwUnsigned,
        "signed" => TokenKind::KwSigned,
        "short" => TokenKind::KwShort,
        "void" => TokenKind::KwVoid,
        "auto" => TokenKind::KwAuto,
        "const" => TokenKind::KwConst,
        "static_assert" => TokenKind::KwStaticAssert,
        "static" => TokenKind::KwStatic,
        "if" => TokenKind::KwIf,
        "else" => TokenKind::KwElse,
        "for" => TokenKind::KwFor,
        "while" => TokenKind::KwWhile,
        "do" => TokenKind::KwDo,
        "switch" => TokenKind::KwSwitch,
        "case" => TokenKind::KwCase,
        "default" => TokenKind::KwDefault,
        "break" => TokenKind::KwBreak,
        "continue" => TokenKind::KwContinue,
        "return" => TokenKind::KwReturn,
        "sizeof" => TokenKind::KwSizeof,
        "alignas" => TokenKind::KwAlignas,
        "alignof" => TokenKind::KwAlignof,
        "enum" => TokenKind::KwEnum,
        "struct" => TokenKind::KwStruct,
        "class" => TokenKind::KwClass,
        "public" => TokenKind::KwPublic,
        "private" => TokenKind::KwPrivate,
        "protected" => TokenKind::KwProtected,
        "virtual" => TokenKind::KwVirtual,
        "inline" => TokenKind::KwInline,
        "extern" => TokenKind::KwExtern,
        "template" => TokenKind::KwTemplate,
        "typename" => TokenKind::KwTypename,
        "new" => TokenKind::KwNew,
        "delete" => TokenKind::KwDelete,
        "this" => TokenKind::KwThis,
        "operator" => TokenKind::KwOperator,
        "override" => TokenKind::KwOverride,
        "namespace" => TokenKind::KwNamespace,
        "using" => TokenKind::KwUsing,
        "typedef" => TokenKind::KwTypedef,
        "nullptr" => TokenKind::KwNullptr,
        "static_cast" => TokenKind::KwStaticCast,
        "reinterpret_cast" => TokenKind::KwReinterpretCast,
        "const_cast" => TokenKind::KwConstCast,
        "dynamic_cast" => TokenKind::KwDynamicCast,
        "typeid" => TokenKind::KwTypeid,
        "constexpr" => TokenKind::KwConstexpr,
        "decltype" => TokenKind::KwDecltype,
        "explicit" => TokenKind::KwExplicit,
        "friend" => TokenKind::KwFriend,
        "throw" => TokenKind::KwThrow,
        "try" => TokenKind::KwTry,
        "catch" => TokenKind::KwCatch,
        "noexcept" => TokenKind::KwNoexcept,
        "and" => TokenKind::AndAnd,
        "and_eq" => TokenKind::AmpAssign,
        "bitand" => TokenKind::Amp,
        "bitor" => TokenKind::Pipe,
        "compl" => TokenKind::Tilde,
        "not" => TokenKind::Bang,
        "not_eq" => TokenKind::BangEq,
        "or" => TokenKind::OrOr,
        "or_eq" => TokenKind::PipeAssign,
        "xor" => TokenKind::Caret,
        "xor_eq" => TokenKind::CaretAssign,
        "true" => TokenKind::BoolLiteral(true),
        "false" => TokenKind::BoolLiteral(false),
        _ => TokenKind::Ident(word.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_carry_line_column_and_length() -> Result<(), Box<dyn std::error::Error>> {
        let mut lexer = Lexer::new_with_file("int x = 42;\nx++;", FileId(7));
        let tokens = lexer.tokenize()?;
        let spans: Vec<_> = tokens.iter().map(|token| token.span).collect();

        assert_eq!(
            (spans[0].file, spans[0].line, spans[0].col, spans[0].len),
            (FileId(7), 1, 1, 3)
        );
        assert_eq!((spans[3].line, spans[3].col, spans[3].len), (1, 9, 2));
        assert_eq!((spans[5].line, spans[5].col, spans[5].len), (2, 1, 1));
        assert_eq!((spans[6].line, spans[6].col, spans[6].len), (2, 2, 2));
        assert_eq!(tokens[6].kind, TokenKind::PlusPlus);
        Ok(())
    }

    #[test]
    fn test_lex_reinterpret_cast() -> Result<(), Box<dyn std::error::Error>> {
        let mut lexer = Lexer::new("reinterpret_cast<int*>(ptr)");
        let tokens = lexer.tokenize()?;
        assert_eq!(tokens[0].kind, TokenKind::KwReinterpretCast);
        Ok(())
    }

    #[test]
    fn test_lex_ellipsis() -> Result<(), Box<dyn std::error::Error>> {
        let mut lexer = Lexer::new("...");
        let tokens = lexer.tokenize()?;
        assert_eq!(tokens[0].kind, TokenKind::Ellipsis);
        Ok(())
    }
}
