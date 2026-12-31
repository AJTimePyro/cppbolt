use super::mark_static;
use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_stmt(&mut self) -> Result<Stmt, CompileError> {
        // A compound block has its own budget, so a nested `if` with its
        // block costs one statement level and one block level.
        if self.peek() == &TokenKind::LBrace {
            return self.parse_compound_stmt();
        }
        let _guard = self.enter_statement()?;
        self.skip_cxx_attributes()?;
        let tok = self.current().clone();
        let line = tok.line;
        let col = tok.col;
        match self.peek() {
            TokenKind::KwStaticAssert => {
                let decl = self.parse_static_assert_decl()?;
                let Decl::StaticAssert {
                    condition, message, ..
                } = decl
                else {
                    unreachable!()
                };
                Ok(Stmt::new(
                    StmtKind::StaticAssert { condition, message },
                    line,
                    col,
                ))
            }
            TokenKind::KwUsing => self.parse_using_stmt(line, col),
            TokenKind::KwTypedef => self.parse_typedef_stmt(line, col),
            TokenKind::Semi => {
                self.advance();
                Ok(Stmt::new(StmtKind::Empty, line, col))
            }
            TokenKind::KwIf => self.parse_if_stmt(),
            TokenKind::KwWhile => self.parse_while_stmt(),
            TokenKind::KwDo => self.parse_do_while_stmt(),
            TokenKind::KwFor => self.parse_for_stmt(),
            TokenKind::KwSwitch => self.parse_switch_stmt(),
            TokenKind::KwCase => self.parse_case_label(line, col),
            TokenKind::KwDefault => {
                self.advance();
                self.expect(TokenKind::Colon)?;
                Ok(Stmt::new(StmtKind::Default, line, col))
            }
            TokenKind::KwBreak => {
                self.advance();
                self.expect(TokenKind::Semi)?;
                Ok(Stmt::new(StmtKind::Break, line, col))
            }
            TokenKind::KwContinue => {
                self.advance();
                self.expect(TokenKind::Semi)?;
                Ok(Stmt::new(StmtKind::Continue, line, col))
            }
            TokenKind::KwReturn => self.parse_return_stmt(line, col),
            TokenKind::KwThrow => self.parse_throw_stmt(line, col),
            TokenKind::KwTry => self.parse_try_stmt(line, col),
            TokenKind::KwStatic => self.parse_static_stmt(),
            TokenKind::KwNamespace => self.parse_local_namespace_alias(line, col),
            _ => self.parse_expr_or_decl_stmt(line, col),
        }
    }

    fn parse_local_namespace_alias(
        &mut self,
        line: usize,
        col: usize,
    ) -> Result<Stmt, CompileError> {
        self.advance();
        let alias = match self.advance().kind.clone() {
            TokenKind::Ident(id) => id,
            _ => {
                return Err(CompileError::new(
                    "Expected namespace alias name",
                    line,
                    col,
                ));
            }
        };
        self.expect(TokenKind::Assign)?;
        let target = self.parse_qualified_name()?;
        self.expect(TokenKind::Semi)?;
        self.namespace_aliases.insert(alias.clone(), target.clone());
        Ok(Stmt::new(
            StmtKind::NamespaceAlias { alias, target },
            line,
            col,
        ))
    }

    fn parse_using_stmt(&mut self, line: usize, col: usize) -> Result<Stmt, CompileError> {
        self.advance();
        if self.peek() == &TokenKind::KwNamespace {
            self.advance();
            let raw_ns = self.parse_qualified_name()?;
            let ns = self.resolve_namespace_alias(&raw_ns);
            self.expect(TokenKind::Semi)?;
            self.open_namespaces.push(ns.clone());
            Ok(Stmt::new(StmtKind::UsingNamespace(ns), line, col))
        } else {
            let name = self.parse_qualified_name()?;
            if self.peek() == &TokenKind::Assign {
                self.advance();
                let ty = self.parse_type()?;
                self.expect(TokenKind::Semi)?;
                self.register_scoped_alias(name.clone(), ty.clone(), line, col)?;
                Ok(Stmt::new(StmtKind::TypeAlias { name, ty }, line, col))
            } else {
                self.expect(TokenKind::Semi)?;
                Ok(Stmt::new(StmtKind::UsingDecl(name), line, col))
            }
        }
    }

    /// A block-scope `typedef`: the same declarator grammar as a namespace-scope
    /// typedef, but the alias lives in the block scope instead of the global
    /// type table.
    fn parse_typedef_stmt(&mut self, line: usize, col: usize) -> Result<Stmt, CompileError> {
        self.advance();
        let base_type = self.parse_type()?;
        let (mut ty, name) = self.parse_declarator(&base_type, "Expected typedef alias name")?;
        ty.set_decltype_alias(name.clone());
        self.expect(TokenKind::Semi)?;
        self.register_scoped_alias(name.clone(), ty.clone(), line, col)?;
        Ok(Stmt::new(StmtKind::TypeAlias { name, ty }, line, col))
    }

    /// Records a block-scope alias, rejecting a conflicting redeclaration of the
    /// same name in the same block ([basic.scope.block], [dcl.typedef]).
    fn register_scoped_alias(
        &mut self,
        name: String,
        ty: Type,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        if let Some(scope) = self.scoped_aliases.last_mut() {
            if scope.get(&name).is_some_and(|previous| previous != &ty) {
                return Err(CompileError::new(
                    format!("Redefinition of type alias '{name}'"),
                    line,
                    col,
                ));
            }
            scope.insert(name.clone(), ty);
        }
        self.known_types.insert(name);
        Ok(())
    }

    fn parse_case_label(&mut self, line: usize, col: usize) -> Result<Stmt, CompileError> {
        self.advance();
        let expr = self.parse_expr()?;
        self.expect(TokenKind::Colon)?;
        Ok(Stmt::new(StmtKind::Case(expr, 0), line, col))
    }

    fn parse_return_stmt(&mut self, line: usize, col: usize) -> Result<Stmt, CompileError> {
        self.advance();
        let expr = if self.peek() == &TokenKind::LBrace {
            Some(self.parse_initializer()?)
        } else if self.peek() != &TokenKind::Semi {
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect(TokenKind::Semi)?;
        Ok(Stmt::new(StmtKind::Return(expr, None), line, col))
    }

    fn parse_static_stmt(&mut self) -> Result<Stmt, CompileError> {
        self.advance();
        self.clear_bare_dependent_record();
        let mut stmt = self.parse_var_decl()?;
        if let Some(error) = self.bare_dependent_error() {
            return Err(error);
        }
        mark_static(&mut stmt.kind);
        Ok(stmt)
    }

    fn parse_expr_or_decl_stmt(&mut self, line: usize, col: usize) -> Result<Stmt, CompileError> {
        if self.peek() == &TokenKind::KwTypename {
            return self.parse_var_decl();
        }
        if self.is_type_start() {
            let saved_pos = self.pos;
            let saved_splits = self.shr_splits.len();
            let saved_locals = self.scoped_locals.last().cloned();
            let _leniency = self.enter_typename_leniency();
            self.clear_bare_dependent_record();
            match self.parse_var_decl() {
                Ok(stmt) => {
                    let Some(error) = self.bare_dependent_error() else {
                        return Ok(stmt);
                    };
                    if !Self::is_ambig_bare_dep_decl(&stmt) {
                        return Err(error);
                    }
                    self.rollback_with_locals(saved_pos, saved_splits, saved_locals);
                }
                Err(error) => {
                    if error.message.contains("constant") || self.nesting_exceeded.get() {
                        return Err(error);
                    }
                    self.rollback_pos(saved_pos, saved_splits);
                }
            }
        }
        let expr = self.parse_expr()?;
        self.expect(TokenKind::Semi)?;
        Ok(Stmt::new(StmtKind::Expr(expr), line, col))
    }

    pub(in crate::parser) fn parse_compound_stmt(&mut self) -> Result<Stmt, CompileError> {
        // One compound block costs one level of the block budget.
        let _guard = self.enter_block()?;
        let tok = self.current().clone();
        self.expect(TokenKind::LBrace)?;
        let prev_aliases = self.namespace_aliases.clone();
        self.scoped_aliases.push(HashMap::default());
        self.scoped_locals.push(HashSet::default());
        let result = self.finish_compound_stmt(Vec::new(), (tok.line, tok.col), prev_aliases);
        self.scoped_locals.pop();
        result
    }

    pub(in crate::parser) fn finish_compound_stmt(
        &mut self,
        mut stmts: Vec<Stmt>,
        (line, col): (usize, usize),
        aliases: HashMap<String, String>,
    ) -> Result<Stmt, CompileError> {
        while !matches!(self.peek(), TokenKind::RBrace | TokenKind::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        self.expect(TokenKind::RBrace)?;
        self.namespace_aliases = aliases;
        self.scoped_aliases.pop();
        Ok(Stmt::new(StmtKind::Compound(stmts), line, col))
    }

    pub(in crate::parser) fn parse_while_stmt(&mut self) -> Result<Stmt, CompileError> {
        let tok = self.current().clone();
        self.advance();
        self.expect(TokenKind::LParen)?;
        self.with_local_scope(|this| this.parse_while_body(tok))
    }

    fn parse_while_body(&mut self, tok: Token) -> Result<Stmt, CompileError> {
        if self.is_type_start() {
            let saved_pos = self.pos;
            let saved_splits = self.shr_splits.len();
            let saved_locals = self.scoped_locals.last().cloned();
            let _leniency = self.enter_typename_leniency();
            self.clear_bare_dependent_record();
            match self.parse_condition_decl() {
                Ok((decl, name)) => {
                    if let Some(error) = self.bare_dependent_error() {
                        if !Self::is_ambig_bare_dep_cond_decl(&decl) {
                            return Err(error);
                        }
                        self.rollback_with_locals(saved_pos, saved_splits, saved_locals);
                    } else {
                        self.expect(TokenKind::RParen)?;
                        let body = self.parse_stmt()?;
                        // Desugar to while(true){decl; if(!x) break; body}:
                        // `continue` re-enters the compound and re-initializes
                        // the declared variable, matching condition semantics.
                        let guard = Stmt::new(
                            StmtKind::If {
                                branches: vec![(
                                    Expr::Unary {
                                        op: UnaryOp::Not,
                                        expr: Box::new(Expr::Identifier(name)),
                                        pos: ExprPos::new(tok.line, tok.col),
                                    },
                                    Box::new(Stmt::new(StmtKind::Break, tok.line, tok.col)),
                                )],
                                else_stmt: None,
                                is_constexpr: false,
                            },
                            tok.line,
                            tok.col,
                        );
                        let loop_body = Stmt::new(
                            StmtKind::Compound(vec![decl, guard, body]),
                            tok.line,
                            tok.col,
                        );
                        return Ok(Stmt::new(
                            StmtKind::While {
                                cond: Expr::BoolLiteral(true),
                                body: Box::new(loop_body),
                            },
                            tok.line,
                            tok.col,
                        ));
                    }
                }
                Err(error) => {
                    if self.nesting_exceeded.get() {
                        return Err(error);
                    }
                    self.rollback_pos(saved_pos, saved_splits);
                }
            }
        }
        let cond = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;
        let body = Box::new(self.parse_stmt()?);
        Ok(Stmt::new(StmtKind::While { cond, body }, tok.line, tok.col))
    }

    pub(in crate::parser) fn parse_do_while_stmt(&mut self) -> Result<Stmt, CompileError> {
        let tok = self.current().clone();
        self.advance();
        let body = Box::new(self.parse_stmt()?);
        self.expect(TokenKind::KwWhile)?;
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::Semi)?;
        Ok(Stmt::new(
            StmtKind::DoWhile { body, cond },
            tok.line,
            tok.col,
        ))
    }

    pub(in crate::parser) fn parse_for_stmt(&mut self) -> Result<Stmt, CompileError> {
        let tok = self.current().clone();
        self.advance();
        self.expect(TokenKind::LParen)?;

        let init = if self.peek() == &TokenKind::Semi {
            self.advance();
            None
        } else if self.is_type_start() {
            match self.parse_for_init(&tok)? {
                ForInit::RangeFor(stmt) => return Ok(stmt),
                ForInit::Decl(stmt) => Some(Box::new(stmt)),
                ForInit::NotADecl => Some(Box::new(self.parse_for_expr_init()?)),
            }
        } else {
            Some(Box::new(self.parse_for_expr_init()?))
        };

        let cond = if self.peek() != &TokenKind::Semi {
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect(TokenKind::Semi)?;

        let step = if self.peek() != &TokenKind::RParen {
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect(TokenKind::RParen)?;

        let body = Box::new(self.parse_stmt()?);
        Ok(Stmt::new(
            StmtKind::For {
                init,
                cond,
                step,
                body,
            },
            tok.line,
            tok.col,
        ))
    }

    /// Parses `for`'s init as a declaration, or reports that it is not one.
    fn parse_for_init(&mut self, tok: &Token) -> Result<ForInit, CompileError> {
        let _leniency = self.enter_typename_leniency();
        self.clear_bare_dependent_record();
        let saved_pos = self.pos;
        let saved_splits = self.shr_splits.len();
        let decl_tok = self.current().clone();
        let specifiers = match self.parse_specifier_type() {
            Ok(specifiers) => specifiers,
            Err(error) => return self.for_init_not_a_decl(error, saved_pos, saved_splits),
        };
        let first = match self.parse_declarator(&specifiers, "Expected variable name") {
            Ok(first) => first,
            Err(error) => return self.for_init_not_a_decl(error, saved_pos, saved_splits),
        };
        self.record_bare_dependent.set(false);
        if let Some(error) = self.bare_dependent_error() {
            let ambig_binop = matches!(
                first.0,
                Type::Pointer(_) | Type::Reference(_) | Type::RvalueReference(_)
            ) && !matches!(
                self.peek(),
                TokenKind::Assign | TokenKind::LBrace | TokenKind::Colon
            );
            if ambig_binop {
                return self.for_init_not_a_decl(error, saved_pos, saved_splits);
            }
            return Err(error);
        }
        if self.peek() == &TokenKind::Colon {
            self.advance();
            let range = if self.peek() == &TokenKind::LBrace {
                let (elements, pos) = self.parse_brace_expr_list()?;
                Expr::InitializerList { elements, pos }
            } else {
                self.parse_expr()?
            };
            self.expect(TokenKind::RParen)?;
            self.scoped_locals.push(HashSet::default());
            self.declare_local(&first.1);
            let body = self.parse_stmt();
            self.scoped_locals.pop();
            let body = Box::new(body?);
            let decl = Box::new(Stmt::new(
                StmtKind::VarDecl {
                    name: first.1,
                    ty: first.0,
                    init: None,
                    is_direct: true,
                    is_static: false,
                },
                decl_tok.line,
                decl_tok.col,
            ));
            return Ok(ForInit::RangeFor(Stmt::new(
                StmtKind::RangeFor { decl, range, body },
                tok.line,
                tok.col,
            )));
        }
        Ok(ForInit::Decl(self.finish_var_decl(
            &decl_tok,
            &specifiers,
            first,
        )?))
    }

    fn for_init_not_a_decl(
        &mut self,
        error: CompileError,
        saved_pos: usize,
        saved_splits: usize,
    ) -> Result<ForInit, CompileError> {
        if self.nesting_exceeded.get() {
            return Err(error);
        }
        self.rollback_pos(saved_pos, saved_splits);
        Ok(ForInit::NotADecl)
    }

    fn parse_for_expr_init(&mut self) -> Result<Stmt, CompileError> {
        let expr_tok = self.current().clone();
        let expr = self.parse_expr()?;
        self.expect(TokenKind::Semi)?;
        Ok(Stmt::new(StmtKind::Expr(expr), expr_tok.line, expr_tok.col))
    }
}

enum ForInit {
    Decl(Stmt),
    RangeFor(Stmt),
    NotADecl,
}
