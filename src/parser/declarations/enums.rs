//! Enum declarations and enumerators.

use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_enum(&mut self) -> Result<Decl, CompileError> {
        self.advance();
        let is_scoped = if self.peek() == &TokenKind::KwClass || self.peek() == &TokenKind::KwStruct
        {
            self.advance();
            true
        } else {
            false
        };
        let name = match self.advance().kind.clone() {
            TokenKind::Ident(id) => id,
            _ => {
                return Err(CompileError::new(
                    "Expected enum name",
                    self.current().line,
                    self.current().col,
                ));
            }
        };
        if self.peek() == &TokenKind::Colon {
            self.advance();
            let _underlying = self.parse_type()?;
        }
        self.known_types.insert(name.clone());
        self.known_enums.insert(name.clone());

        self.expect(TokenKind::LBrace)?;
        let mut variants = Vec::new();
        let mut next_val = 0i64;

        while self.peek() != &TokenKind::RBrace && self.peek() != &TokenKind::Eof {
            let vname = match self.advance().kind.clone() {
                TokenKind::Ident(id) => id,
                _ => {
                    return Err(CompileError::new(
                        "Expected enum variant identifier",
                        self.current().line,
                        self.current().col,
                    ));
                }
            };

            let val = if self.peek() == &TokenKind::Assign {
                self.advance();
                let expr = self.parse_expr_prec(2)?;
                match expr {
                    Expr::IntLiteral(v, _) => v,
                    _ => {
                        return Err(CompileError::new(
                            "Enum variant value must be constant integer",
                            self.current().line,
                            self.current().col,
                        ));
                    }
                }
            } else {
                next_val
            };

            variants.push((vname, val));
            next_val = val + 1;

            if self.peek() == &TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }

        self.expect(TokenKind::RBrace)?;
        self.expect(TokenKind::Semi)?;

        Ok(Decl::EnumDecl {
            name,
            is_scoped,
            variants,
        })
    }
}
