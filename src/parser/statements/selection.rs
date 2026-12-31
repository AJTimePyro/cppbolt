use crate::parser::*;

impl Parser {
    fn try_parse_selection_decl(
        &mut self,
        saved_pos: usize,
        saved_splits: usize,
        saved_locals: Option<HashSet<String>>,
    ) -> Result<Option<(Box<Stmt>, Expr)>, CompileError> {
        self.rollback_pos(saved_pos, saved_splits);
        self.clear_bare_dependent_record();
        match self.parse_condition_decl() {
            Ok((decl, name)) => {
                if let Some(error) = self.bare_dependent_error() {
                    if !Self::is_ambig_bare_dep_cond_decl(&decl) {
                        return Err(error);
                    }
                    self.rollback_with_locals(saved_pos, saved_splits, saved_locals);
                    return Ok(None);
                }
                self.expect(TokenKind::RParen)?;
                Ok(Some((Box::new(decl), Expr::Identifier(name))))
            }
            Err(error) => {
                if self.nesting_exceeded.get() {
                    return Err(error);
                }
                if error.message.contains("parenthesized initializer")
                    && let Some(typename_error) = self.bare_dependent_error()
                {
                    return Err(typename_error);
                }
                self.rollback_with_locals(saved_pos, saved_splits, saved_locals);
                Ok(None)
            }
        }
    }

    /// Parses the optional init-statement and condition of an `if` or `switch` selection statement.
    pub(in crate::parser) fn parse_selection_init_and_cond(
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
            let saved_locals = self.scoped_locals.last().cloned();
            let _leniency = self.enter_typename_leniency();
            self.clear_bare_dependent_record();
            match self.parse_var_decl() {
                Ok(decl) => {
                    let Some(error) = self.bare_dependent_error() else {
                        let cond = self.parse_expr()?;
                        self.expect(TokenKind::RParen)?;
                        return Ok((Some(Box::new(decl)), cond));
                    };
                    if !Self::is_ambig_bare_dep_decl(&decl) {
                        return Err(error);
                    }
                    self.rollback_with_locals(saved_pos, saved_splits, saved_locals);
                }
                Err(error) => {
                    if self.nesting_exceeded.get() {
                        return Err(error);
                    }
                    if let Some((decl, cond)) =
                        self.try_parse_selection_decl(saved_pos, saved_splits, saved_locals)?
                    {
                        return Ok((Some(decl), cond));
                    }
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
        let depth = self.nested_if_chain_depth();
        if depth < 200 {
            return self.parse_stmt();
        }
        self.parse_nested_if_chain(depth)
    }

    fn nested_if_chain_depth(&self) -> usize {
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
            if !ok || i >= self.tokens.len() || self.tokens[i].kind != TokenKind::LBrace {
                break;
            }
            depth += 1;
        }
        depth
    }

    fn parse_nested_if_chain(&mut self, depth: usize) -> Result<Stmt, CompileError> {
        let mut levels = Vec::with_capacity(depth);
        let mut guards = Vec::new();
        guards.push(self.enter_block()?);
        self.expect(TokenKind::LBrace)?;
        let mut aliases = self.namespace_aliases.clone();
        self.scoped_aliases.push(HashMap::default());
        for _ in 0..depth {
            let (line, col) = (self.current().line, self.current().col);
            guards.push(self.enter_statement()?);
            self.advance();
            self.expect(TokenKind::LParen)?;
            let (init, cond) = self.parse_selection_init_and_cond()?;
            guards.push(self.enter_block()?);
            self.expect(TokenKind::LBrace)?;
            self.scoped_aliases.push(HashMap::default());
            levels.push((init, cond, line, col, aliases));
            aliases = self.namespace_aliases.clone();
        }

        let pos = (self.current().line, self.current().col);
        let mut current = self.finish_compound_stmt(Vec::new(), pos, aliases)?;
        for (init, cond, line, col, aliases) in levels.into_iter().rev() {
            guards.pop();
            let branch = (cond, Box::new(current));
            let if_stmt = self.parse_if_branches(line, col, branch, false)?;
            let if_stmt = Self::wrap_selection_init(init, if_stmt);
            guards.pop();
            current = self.finish_compound_stmt(vec![if_stmt], (line, col), aliases)?;
        }
        Ok(current)
    }

    pub(in crate::parser) fn parse_if_stmt(&mut self) -> Result<Stmt, CompileError> {
        let tok = self.current().clone();
        self.advance();
        let is_constexpr = self.peek() == &TokenKind::KwConstexpr;
        if is_constexpr {
            self.advance();
        }
        self.expect(TokenKind::LParen)?;
        self.with_local_scope(|this| {
            let (first_init, cond) = this.parse_selection_init_and_cond()?;
            let then_stmt = Box::new(this.parse_stmt_or_nested_if_chain()?);
            let if_stmt =
                this.parse_if_branches(tok.line, tok.col, (cond, then_stmt), is_constexpr)?;
            Ok(Self::wrap_selection_init(first_init, if_stmt))
        })
    }

    fn wrap_selection_init(init: Option<Box<Stmt>>, stmt: Stmt) -> Stmt {
        if let Some(init) = init {
            let (line, col) = (stmt.line, stmt.col);
            Stmt::new(StmtKind::Compound(vec![*init, stmt]), line, col)
        } else {
            stmt
        }
    }

    /// Iteratively gathers `else if` and `else` branches to avoid stack recursion on long chains.
    fn parse_if_branches(
        &mut self,
        line: usize,
        col: usize,
        first_branch: (Expr, Box<Stmt>),
        is_constexpr: bool,
    ) -> Result<Stmt, CompileError> {
        let mut branches = vec![first_branch];
        let mut else_stmt = None;
        while self.peek() == &TokenKind::KwElse {
            self.advance();
            if self.peek() == &TokenKind::KwIf {
                self.advance();
                // `else if constexpr` is a new if statement: it has its own
                // constexpr flag, so it is nested instead of flattened when it
                // differs from the enclosing one.
                let nested_constexpr = self.peek() == &TokenKind::KwConstexpr;
                if nested_constexpr {
                    self.advance();
                }
                self.expect(TokenKind::LParen)?;
                let (init, cond) = self.parse_selection_init_and_cond()?;
                let then_stmt = Box::new(self.parse_stmt_or_nested_if_chain()?);
                if let Some(init_s) = init {
                    let inner =
                        self.parse_if_branches(line, col, (cond, then_stmt), nested_constexpr)?;
                    else_stmt = Some(Box::new(Self::wrap_selection_init(Some(init_s), inner)));
                    break;
                }
                if nested_constexpr == is_constexpr {
                    branches.push((cond, then_stmt));
                } else {
                    else_stmt = Some(Box::new(Stmt::new(
                        StmtKind::If {
                            branches: vec![(cond, then_stmt)],
                            else_stmt: None,
                            is_constexpr: nested_constexpr,
                        },
                        line,
                        col,
                    )));
                    break;
                }
            } else {
                else_stmt = Some(Box::new(self.parse_stmt()?));
                break;
            }
        }
        Ok(Stmt::new(
            StmtKind::If {
                branches,
                else_stmt,
                is_constexpr,
            },
            line,
            col,
        ))
    }

    /// Parses a `switch` statement, desugaring any C++17 init-statement into an enclosing compound block.
    pub(in crate::parser) fn parse_switch_stmt(&mut self) -> Result<Stmt, CompileError> {
        let tok = self.current().clone();
        self.advance();
        self.expect(TokenKind::LParen)?;
        self.with_local_scope(|this| {
            let (init, expr) = this.parse_selection_init_and_cond()?;
            let body = Box::new(this.parse_stmt()?);
            let switch_stmt = Stmt::new(StmtKind::Switch { expr, body }, tok.line, tok.col);
            Ok(Self::wrap_selection_init(init, switch_stmt))
        })
    }
}
