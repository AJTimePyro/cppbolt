//! Parser methods for exception statements (`try` and `throw`).

use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_throw_stmt(
        &mut self,
        line: usize,
        col: usize,
    ) -> Result<Stmt, CompileError> {
        self.advance();
        let expr = if self.peek() != &TokenKind::Semi && self.peek() != &TokenKind::Eof {
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect(TokenKind::Semi)?;
        Ok(Stmt::new(StmtKind::Throw(expr), line, col))
    }

    pub(in crate::parser) fn parse_try_stmt(
        &mut self,
        line: usize,
        col: usize,
    ) -> Result<Stmt, CompileError> {
        self.advance();
        self.parse_try_body_and_catches(line, col)
    }

    /// Parses the body and handlers of a `try` whose keyword was already
    /// consumed. Function-try-blocks put ctor initializers in between.
    pub(in crate::parser) fn parse_try_body_and_catches(
        &mut self,
        line: usize,
        col: usize,
    ) -> Result<Stmt, CompileError> {
        let try_body = self.parse_stmt()?;
        let mut catches = Vec::new();
        while self.peek() == &TokenKind::KwCatch {
            self.advance();
            self.expect(TokenKind::LParen)?;
            let catch_param = if self.peek() == &TokenKind::Ellipsis {
                self.advance();
                None
            } else {
                let base_type = self.parse_type()?;
                let (ty, name) = if self.is_function_pointer_declarator_ahead() {
                    self.parse_function_pointer_declarator(base_type, None)?
                } else {
                    let name = if let TokenKind::Ident(id) = self.peek() {
                        let n = id.clone();
                        self.advance();
                        n
                    } else {
                        String::new()
                    };
                    (base_type, name)
                };
                Some((ty, name))
            };
            self.expect(TokenKind::RParen)?;
            self.scoped_locals.push(HashSet::default());
            if let Some((_, name)) = &catch_param {
                self.declare_local(name);
            }
            let catch_body = self.parse_stmt();
            self.scoped_locals.pop();
            let catch_body = catch_body?;
            catches.push(CatchClause {
                param: catch_param,
                body: Box::new(catch_body),
            });
        }
        if catches.is_empty() {
            return Err(CompileError::new(
                "expected 'catch' after try block",
                line,
                col,
            ));
        }
        Ok(Stmt::new(
            StmtKind::Try {
                try_body: Box::new(try_body),
                catches,
            },
            line,
            col,
        ))
    }
}
