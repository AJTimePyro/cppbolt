//! Overloaded operator and conversion function names.

use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_operator_name(&mut self) -> Result<String, CompileError> {
        let tok = self.advance().clone();
        let name = match tok.kind {
            TokenKind::Assign => "operator=",
            TokenKind::Plus => "operator+",
            TokenKind::Minus => "operator-",
            TokenKind::Star => "operator*",
            TokenKind::Slash => "operator/",
            TokenKind::Percent => "operator%",
            TokenKind::EqEq => "operator==",
            TokenKind::BangEq => "operator!=",
            TokenKind::Lt => "operator<",
            TokenKind::LtEq => "operator<=",
            TokenKind::Gt => "operator>",
            TokenKind::GtEq => "operator>=",
            TokenKind::Shl => "operator<<",
            TokenKind::Shr => "operator>>",
            TokenKind::ShlAssign => "operator<<=",
            TokenKind::ShrAssign => "operator>>=",
            TokenKind::LBracket => {
                self.expect(TokenKind::RBracket)?;
                "operator[]"
            }
            TokenKind::PlusAssign => "operator+=",
            TokenKind::MinusAssign => "operator-=",
            TokenKind::StarAssign => "operator*=",
            TokenKind::SlashAssign => "operator/=",
            TokenKind::PlusPlus => "operator++",
            TokenKind::MinusMinus => "operator--",
            TokenKind::Bang => "operator!",
            TokenKind::Tilde => "operator~",
            TokenKind::Amp => "operator&",
            TokenKind::AmpAssign => "operator&=",
            TokenKind::Pipe => "operator|",
            TokenKind::Caret => "operator^",
            TokenKind::PercentAssign => "operator%=",
            TokenKind::PipeAssign => "operator|=",
            TokenKind::CaretAssign => "operator^=",
            TokenKind::Comma => "operator,",
            TokenKind::Arrow => "operator->",
            TokenKind::KwBool => "operator bool",
            TokenKind::LParen => {
                self.expect(TokenKind::RParen)?;
                "operator()"
            }
            TokenKind::KwNew => {
                if self.peek() == &TokenKind::LBracket {
                    self.advance();
                    self.expect(TokenKind::RBracket)?;
                    "operator new[]"
                } else {
                    "operator new"
                }
            }
            TokenKind::KwDelete => {
                if self.peek() == &TokenKind::LBracket {
                    self.advance();
                    self.expect(TokenKind::RBracket)?;
                    "operator delete[]"
                } else {
                    "operator delete"
                }
            }
            _ => {
                return Err(CompileError::new(
                    format!(
                        "Unsupported operator in operator overload: {}",
                        tok.kind.diagnostic_name()
                    ),
                    tok.line,
                    tok.col,
                ));
            }
        };
        Ok(name.to_string())
    }

    pub(in crate::parser) fn is_conversion_operator_type_ahead(&self, offset: usize) -> bool {
        let tok = self.peek_ahead(offset);
        matches!(
            tok,
            TokenKind::KwInt
                | TokenKind::KwLong
                | TokenKind::KwChar
                | TokenKind::KwBool
                | TokenKind::KwFloat
                | TokenKind::KwDouble
                | TokenKind::KwUnsigned
                | TokenKind::KwSigned
                | TokenKind::KwShort
                | TokenKind::KwVoid
                | TokenKind::KwConst
                | TokenKind::KwAuto
                | TokenKind::KwDecltype
                | TokenKind::ColonColon
        ) || matches!(
            tok,
            TokenKind::Ident(id)
                if self.known_types.contains(id)
                    || self.type_aliases.contains_key(id)
                    || self.is_known_template(id)
                    || self.is_active_type_param(id)
                    || self.peek_ahead(offset + 1) == &TokenKind::ColonColon
        )
    }

    pub(in crate::parser) fn parse_operator_or_conversion_name(
        &mut self,
    ) -> Result<String, CompileError> {
        if self.is_conversion_operator_type_ahead(0) {
            let target_type = self.parse_type()?;
            return Ok(format!("operator {}", target_type.to_c_type()));
        }
        self.parse_operator_name()
    }
}
