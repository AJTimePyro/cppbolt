use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_stmt(&mut self) -> Result<Stmt, CompileError> {
        // A compound block has its own budget, so a nested `if` with its
        // block costs one statement level and one block level.
        if self.peek() == &TokenKind::LBrace {
            return self.parse_compound_stmt();
        }
        let _guard = self.enter_statement()?;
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
                self.known_types.insert(name.clone());
                if let Some(scope) = self.scoped_aliases.last_mut() {
                    scope.insert(name.clone(), ty.clone());
                }
                Ok(Stmt::new(StmtKind::TypeAlias { name, ty }, line, col))
            } else {
                self.expect(TokenKind::Semi)?;
                Ok(Stmt::new(StmtKind::UsingDecl(name), line, col))
            }
        }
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
        let mut stmt = self.parse_var_decl()?;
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
            match self.parse_var_decl() {
                Ok(stmt) => return Ok(stmt),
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
        self.scoped_aliases.push(HashMap::new());
        self.scoped_locals.push(HashSet::new());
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

    pub(in crate::parser) fn parse_var_decl(&mut self) -> Result<Stmt, CompileError> {
        let tok = self.current().clone();
        let specifiers = self.parse_specifier_type()?;
        // Specifiers may follow the type, as in `int static x = 1;`.
        let mut is_static = false;
        while self.peek() == &TokenKind::KwStatic {
            is_static = true;
            self.advance();
        }
        if specifiers.strip_const() == &Type::Auto {
            if self.peek() == &TokenKind::LBracket {
                return self.parse_structured_binding(tok.line, tok.col, specifiers);
            } else if matches!(self.peek(), TokenKind::Amp | TokenKind::AndAnd)
                && self.peek_ahead(1) == &TokenKind::LBracket
            {
                self.advance();
                return self.parse_structured_binding(
                    tok.line,
                    tok.col,
                    Type::Reference(Box::new(specifiers)),
                );
            }
        }
        let first = self.parse_declarator(&specifiers, "Expected variable name")?;
        let mut stmt = self.finish_var_decl(&tok, &specifiers, first)?;
        if is_static {
            mark_static(&mut stmt.kind);
        }
        Ok(stmt)
    }

    fn parse_structured_binding(
        &mut self,
        line: usize,
        col: usize,
        ty: Type,
    ) -> Result<Stmt, CompileError> {
        self.expect(TokenKind::LBracket)?;
        let mut bindings = Vec::new();
        while self.peek() != &TokenKind::RBracket && self.peek() != &TokenKind::Eof {
            let tok = self.advance().clone();
            let name = match tok.kind {
                TokenKind::Ident(id) => id,
                _ => {
                    return Err(CompileError::new(
                        "Expected identifier in structured binding",
                        tok.line,
                        tok.col,
                    ));
                }
            };
            bindings.push(name);
            if self.peek() == &TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(TokenKind::RBracket)?;
        self.expect(TokenKind::Assign)?;
        let init = self.parse_expr()?;
        self.expect(TokenKind::Semi)?;
        for binding in &bindings {
            self.declare_local(binding);
        }

        Ok(Stmt::new(
            StmtKind::StructuredBinding { bindings, ty, init },
            line,
            col,
        ))
    }

    fn finish_var_decl(
        &mut self,
        tok: &Token,
        specifiers: &Type,
        first: (Type, String),
    ) -> Result<Stmt, CompileError> {
        let mut declarators = Vec::new();
        let (first_ty, first_name) = first;
        let first_init = self.parse_var_init(&first_ty, tok.line, tok.col)?;
        self.declare_local(&first_name);
        declarators.push(Stmt::new(
            StmtKind::VarDecl {
                name: first_name,
                ty: first_ty,
                init: first_init,
                is_static: false,
            },
            tok.line,
            tok.col,
        ));
        while self.peek() == &TokenKind::Comma {
            self.advance();
            let (ty, name) = self.parse_declarator(specifiers, "Expected variable name")?;
            let init = self.parse_var_init(&ty, tok.line, tok.col)?;
            self.declare_local(&name);
            declarators.push(Stmt::new(
                StmtKind::VarDecl {
                    name,
                    ty,
                    init,
                    is_static: false,
                },
                tok.line,
                tok.col,
            ));
        }
        self.expect(TokenKind::Semi)?;
        match declarators.len() {
            1 => declarators
                .pop()
                .ok_or_else(|| crate::internal_error!(tok.line, tok.col, "missing declarator")),
            _ => Ok(Stmt::new(
                StmtKind::VarDeclGroup(declarators),
                tok.line,
                tok.col,
            )),
        }
    }

    /// Parses the initializer of one declarator of type `ty`.
    pub(in crate::parser) fn parse_var_init(
        &mut self,
        ty: &Type,
        line: usize,
        col: usize,
    ) -> Result<Option<Expr>, CompileError> {
        if self.peek() == &TokenKind::Assign {
            self.advance();
            Ok(Some(self.parse_initializer()?))
        } else if self.peek() == &TokenKind::LParen {
            self.advance();
            let args = self.parse_paren_expr_list()?;
            match ty.strip_const() {
                // A parenthesized initializer of a class type is a
                // constructor call, not an initializer list.
                Type::Struct(_) | Type::TemplateInstance { .. } => Ok(Some(Expr::Call {
                    callee: Box::new(Expr::Identifier(ty.strip_const().to_c_type())),
                    args,
                    pos: ExprPos::new(line, col),
                    dependent: false,
                })),
                // Scalar types unpack a single expression; arrays stay an initializer list.
                _ if args.len() == 1 && !matches!(ty.strip_const(), Type::Array(_, _)) => {
                    Ok(args.into_iter().next())
                }
                _ => Ok(Some(Expr::InitializerList {
                    elements: args,
                    pos: ExprPos::new(line, col),
                })),
            }
        } else if self.peek() == &TokenKind::LBrace {
            let (elements, pos) = self.parse_brace_expr_list()?;
            Ok(Some(Expr::TypedInitList {
                ty: ty.clone(),
                elements,
                pos,
            }))
        } else {
            Ok(None)
        }
    }

    pub(in crate::parser) fn parse_initializer(&mut self) -> Result<Expr, CompileError> {
        let _guard = self.enter_expression()?;
        if self.peek() == &TokenKind::LBrace {
            let (elements, pos) = self.parse_brace_expr_list()?;
            Ok(Expr::InitializerList { elements, pos })
        } else {
            self.parse_expr_prec(2)
        }
    }

    pub(in crate::parser) fn parse_while_stmt(&mut self) -> Result<Stmt, CompileError> {
        let tok = self.current().clone();
        self.advance();
        self.expect(TokenKind::LParen)?;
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
        if self.peek() == &TokenKind::Colon {
            self.advance();
            let range = self.parse_expr()?;
            self.expect(TokenKind::RParen)?;
            self.scoped_locals.push(HashSet::new());
            self.declare_local(&first.1);
            let body = self.parse_stmt();
            self.scoped_locals.pop();
            let body = Box::new(body?);
            let decl = Box::new(Stmt::new(
                StmtKind::VarDecl {
                    name: first.1,
                    ty: first.0,
                    init: None,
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
        Ok(Stmt::new(
            StmtKind::Expr(expr),
            expr_tok.line,
            expr_tok.col,
        ))
    }
}

enum ForInit {
    Decl(Stmt),
    RangeFor(Stmt),
    NotADecl,
}

/// Marks every declarator of one declaration as `static`.
fn mark_static(kind: &mut StmtKind) {
    match kind {
        StmtKind::VarDecl { is_static, .. } => *is_static = true,
        StmtKind::VarDeclGroup(stmts) => {
            for stmt in stmts {
                mark_static(&mut stmt.kind);
            }
        }
        _ => {}
    }
}
