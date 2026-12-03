use super::*;

impl Parser {
    /// Parses the optional init-statement and condition of an `if` or `switch` selection statement.
    pub(super) fn parse_selection_init_and_cond(
        &mut self,
    ) -> Result<(Option<Box<Stmt>>, Expr), CompileError> {
        let _guard = self.enter_expression()?;
        if self.peek() == &TokenKind::Semi {
            self.advance();
            let cond = self.parse_expr()?;
            self.expect(TokenKind::RParen)?;
            return Ok((None, cond));
        }

        if self.is_type_start() {
            let saved_pos = self.pos;
            let saved_splits = self.shr_splits.len();
            match self.parse_var_decl() {
                Ok(decl) => {
                    let cond = self.parse_expr()?;
                    self.expect(TokenKind::RParen)?;
                    return Ok((Some(Box::new(decl)), cond));
                }
                Err(error) => {
                    if self.nesting_exceeded.get() {
                        return Err(error);
                    }
                    self.rollback_pos(saved_pos, saved_splits);
                }
            }
        }

        let first = self.parse_expr()?;
        if self.peek() == &TokenKind::Semi {
            let line = self.current().line;
            let col = self.current().col;
            self.advance();
            let cond = self.parse_expr()?;
            self.expect(TokenKind::RParen)?;
            let init_stmt = Stmt::new(StmtKind::Expr(first), line, col);
            return Ok((Some(Box::new(init_stmt)), cond));
        }

        self.expect(TokenKind::RParen)?;
        Ok((None, first))
    }

    /// Parses an `if` statement, desugaring any C++17 init-statement into an enclosing compound block.
    fn parse_stmt_or_nested_if_chain(&mut self) -> Result<Stmt, CompileError> {
        if self.peek() != &TokenKind::LBrace {
            return self.parse_stmt();
        }
        // Count nested `if (...) { if (...) { ... } }` pattern.
        let mut depth = 0usize;
        let mut i = self.pos;
        loop {
            if i >= self.tokens.len() || self.tokens[i].kind != TokenKind::LBrace {
                break;
            }
            i += 1;
            if i >= self.tokens.len() || self.tokens[i].kind != TokenKind::KwIf {
                break;
            }
            i += 1;
            if i >= self.tokens.len() || self.tokens[i].kind != TokenKind::LParen {
                break;
            }
            let mut paren = 0i32;
            let mut ok = false;
            while i < self.tokens.len() {
                match self.tokens[i].kind {
                    TokenKind::LParen => {
                        paren += 1;
                        i += 1;
                    }
                    TokenKind::RParen => {
                        paren -= 1;
                        i += 1;
                        if paren == 0 {
                            ok = true;
                            break;
                        }
                    }
                    TokenKind::Eof => break,
                    _ => i += 1,
                }
            }
            if !ok {
                break;
            }
            if i >= self.tokens.len() || self.tokens[i].kind != TokenKind::LBrace {
                break;
            }
            depth += 1;
        }
        if depth < 200 {
            return self.parse_stmt();
        }

        // Parse iteratively. Each level is a compound containing a single if.
        // We build from outermost down, collecting (if_token_pos, cond, block_tok) per level.
        let mut levels: Vec<(Expr, usize, usize, crate::ast::expr::ExprPos)> =
            Vec::with_capacity(depth);
        let mut guards = Vec::new();
        let _outer_block_tok = self.current().clone();
        // outer compound
        guards.push(self.enter_block()?);
        self.expect(TokenKind::LBrace)?;
        let prev_aliases = self.namespace_aliases.clone();
        self.scoped_aliases.push(HashMap::new());
        // For each nested level, parse: if (cond) { ... }
        for _ in 0..depth {
            let if_tok = self.current().clone();
            guards.push(self.enter_statement()?);
            self.advance(); // if
            self.expect(TokenKind::LParen)?;
            let (_init, cond) = self.parse_selection_init_and_cond()?;
            let block_tok = self.current().clone();
            guards.push(self.enter_block()?);
            self.expect(TokenKind::LBrace)?;
            self.scoped_aliases.push(HashMap::new());
            levels.push((
                cond,
                if_tok.line,
                if_tok.col,
                crate::ast::expr::ExprPos {
                    line: block_tok.line,
                    col: block_tok.col,
                },
            ));
            // Do not consume closing braces or inner stmt yet
        }
        // Now we are inside the deepest compound. Parse its statements normally.
        let mut innermost_stmts = Vec::new();
        while self.peek() != &TokenKind::RBrace && self.peek() != &TokenKind::Eof {
            innermost_stmts.push(self.parse_stmt()?);
        }
        // Close from inside out
        let mut current = Stmt::new(
            StmtKind::Compound(innermost_stmts),
            self.current().line,
            self.current().col,
        );
        self.expect(TokenKind::RBrace)?; // deepest
        self.scoped_aliases.pop();
        for (cond, line, col, _) in levels.into_iter().rev() {
            let if_stmt = Stmt::new(
                StmtKind::If {
                    branches: vec![(cond, Box::new(current))],
                    else_stmt: None,
                },
                line,
                col,
            );
            current = Stmt::new(StmtKind::Compound(vec![if_stmt]), line, col);
            self.expect(TokenKind::RBrace)?;
            self.scoped_aliases.pop();
        }
        // close outer compound
        self.namespace_aliases = prev_aliases;
        drop(guards);
        Ok(current)
    }

    pub(super) fn parse_if_stmt(&mut self) -> Result<Stmt, CompileError> {
        let tok = self.current().clone();
        self.advance();
        self.expect(TokenKind::LParen)?;
        let (first_init, cond) = self.parse_selection_init_and_cond()?;
        let then_stmt = Box::new(self.parse_stmt_or_nested_if_chain()?);
        let if_stmt = self.parse_if_branches(tok.line, tok.col, (cond, then_stmt))?;
        if let Some(init) = first_init {
            Ok(Stmt::new(
                StmtKind::Compound(vec![*init, if_stmt]),
                tok.line,
                tok.col,
            ))
        } else {
            Ok(if_stmt)
        }
    }

    /// Iteratively gathers `else if` and `else` branches to avoid stack recursion on long chains.
    fn parse_if_branches(
        &mut self,
        line: usize,
        col: usize,
        first_branch: (Expr, Box<Stmt>),
    ) -> Result<Stmt, CompileError> {
        let mut branches = vec![first_branch];
        let mut else_stmt = None;
        while self.peek() == &TokenKind::KwElse {
            self.advance();
            if self.peek() == &TokenKind::KwIf {
                self.advance();
                self.expect(TokenKind::LParen)?;
                let (init, cond) = self.parse_selection_init_and_cond()?;
                let then_stmt = Box::new(self.parse_stmt_or_nested_if_chain()?);
                if let Some(init_s) = init {
                    let inner = self.parse_if_branches(line, col, (cond, then_stmt))?;
                    else_stmt = Some(Box::new(Stmt::new(
                        StmtKind::Compound(vec![*init_s, inner]),
                        line,
                        col,
                    )));
                    break;
                }
                branches.push((cond, then_stmt));
            } else {
                else_stmt = Some(Box::new(self.parse_stmt()?));
                break;
            }
        }
        Ok(Stmt::new(
            StmtKind::If {
                branches,
                else_stmt,
            },
            line,
            col,
        ))
    }

    /// Parses a `switch` statement, desugaring any C++17 init-statement into an enclosing compound block.
    pub(super) fn parse_switch_stmt(&mut self) -> Result<Stmt, CompileError> {
        let tok = self.current().clone();
        self.advance();
        self.expect(TokenKind::LParen)?;
        let (init, expr) = self.parse_selection_init_and_cond()?;
        let body = Box::new(self.parse_stmt()?);
        let switch_stmt = Stmt::new(StmtKind::Switch { expr, body }, tok.line, tok.col);
        if let Some(init_s) = init {
            Ok(Stmt::new(
                StmtKind::Compound(vec![*init_s, switch_stmt]),
                tok.line,
                tok.col,
            ))
        } else {
            Ok(switch_stmt)
        }
    }
}
