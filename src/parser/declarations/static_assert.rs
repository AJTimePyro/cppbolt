//! static_assert declaration parsing.

use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_static_assert_decl(&mut self) -> Result<Decl, CompileError> {
        let tok = self.current().clone();
        self.advance();
        self.expect(TokenKind::LParen)?;
        let condition = self.parse_expr_prec(2)?;
        let message = if self.peek() == &TokenKind::Comma {
            self.advance();
            let msg = self.current().clone();
            match &msg.kind {
                TokenKind::StringLiteral(s)
                | TokenKind::WideStringLiteral(s)
                | TokenKind::U16StringLiteral(s)
                | TokenKind::U32StringLiteral(s) => {
                    self.advance();
                    Some(s.clone())
                }
                _ => {
                    return Err(CompileError::new(
                        "static_assert message must be a string literal",
                        msg.line,
                        msg.col,
                    ));
                }
            }
        } else {
            None
        };
        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::Semi)?;
        Ok(Decl::StaticAssert {
            condition,
            message,
            namespace: self.current_namespace.join("::"),
            line: tok.line,
            col: tok.col,
        })
    }

    pub(in crate::parser) fn parse_struct_static_assert(
        &mut self,
        body: &mut crate::parser::classes::parse::StructBody,
    ) -> Result<(), CompileError> {
        let Decl::StaticAssert {
            condition,
            message,
            namespace,
            line,
            col,
        } = self.parse_static_assert_decl()?
        else {
            unreachable!();
        };
        body.static_asserts.push(StaticAssertDecl {
            condition,
            message,
            namespace,
            line,
            col,
        });
        Ok(())
    }
}
