//! Variable declaration and initializer parsing.

use super::mark_static;
use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_var_decl(&mut self) -> Result<Stmt, CompileError> {
        let tok = self.current().clone();
        let header = (|| {
            let specifiers = self.parse_specifier_type()?;
            // Specifiers may follow the type, as in `int static x = 1;`.
            let mut is_static = false;
            while self.peek() == &TokenKind::KwStatic {
                is_static = true;
                self.advance();
            }
            if specifiers.strip_const() == &Type::Auto {
                if self.peek() == &TokenKind::LBracket {
                    return Ok((specifiers, false, None));
                } else if matches!(self.peek(), TokenKind::Amp | TokenKind::AndAnd)
                    && self.peek_ahead(1) == &TokenKind::LBracket
                {
                    self.advance();
                    return Ok((Type::Reference(Box::new(specifiers)), false, None));
                }
            }
            let first = self.parse_declarator(&specifiers, "Expected variable name")?;
            Ok((specifiers, is_static, Some(first)))
        })();
        // Initializer types are not the declared type; stop recording.
        self.record_bare_dependent.set(false);
        let (specifiers, is_static, first) = header?;
        let Some(first) = first else {
            return self.parse_structured_binding(tok.line, tok.col, specifiers);
        };
        let mut stmt = self.finish_var_decl(&tok, &specifiers, first)?;
        if is_static {
            mark_static(&mut stmt.kind);
        }
        Ok(stmt)
    }

    /// Parses a single-declarator declaration used as a condition, ending at
    /// `)` rather than `;`. Parenthesized and multiple declarators are
    /// ill-formed here and fail so the caller can roll back.
    /// `shortcut:` structured bindings (`auto [a] = ...`) are not accepted as
    /// conditions yet; upgrade when a fixture needs one.
    pub(in crate::parser) fn parse_condition_decl(
        &mut self,
    ) -> Result<(Stmt, String), CompileError> {
        let tok = self.current().clone();
        let header = (|| {
            let specifiers = self.parse_specifier_type()?;
            if self.peek() == &TokenKind::KwStatic
                || (specifiers.strip_const() == &Type::Auto
                    && self.peek() == &TokenKind::LBracket)
            {
                return Err(CompileError::new(
                    "not a condition declaration",
                    tok.line,
                    tok.col,
                ));
            }
            self.parse_declarator(&specifiers, "Expected variable name")
        })();
        // Initializer types are not the declared type; stop recording.
        self.record_bare_dependent.set(false);
        let (ty, name) = header?;
        if self.peek() == &TokenKind::LParen {
            return Err(CompileError::new(
                "variable declaration in condition cannot have a parenthesized initializer",
                tok.line,
                tok.col,
            ));
        }
        let (init, is_direct) = self.parse_var_init(&ty, tok.line, tok.col)?;
        if init.is_none() {
            return Err(CompileError::new(
                "variable declaration in condition must have an initializer",
                tok.line,
                tok.col,
            ));
        }
        if self.peek() == &TokenKind::Comma {
            return Err(CompileError::new(
                "variable declaration in condition cannot have multiple declarators",
                tok.line,
                tok.col,
            ));
        }
        self.declare_local(&name);
        Ok((
            Stmt::new(
                StmtKind::VarDecl {
                    name: name.clone(),
                    ty,
                    init,
                    is_direct,
                    is_static: false,
                },
                tok.line,
                tok.col,
            ),
            name,
        ))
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

    pub(in crate::parser) fn with_local_scope<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, CompileError>,
    ) -> Result<T, CompileError> {
        self.scoped_locals.push(HashSet::default());
        let res = f(self);
        self.scoped_locals.pop();
        res
    }

    pub(in crate::parser) fn rollback_with_locals(
        &mut self,
        saved_pos: usize,
        saved_splits: usize,
        saved_locals: Option<HashSet<String>>,
    ) {
        self.rollback_pos(saved_pos, saved_splits);
        if let Some(saved) = saved_locals
            && let Some(top) = self.scoped_locals.last_mut()
        {
            *top = saved;
        }
        *self.bare_dependent_leniency.borrow_mut() = None;
        self.record_bare_dependent.set(false);
    }

    pub(in crate::parser) fn is_ambig_bare_dep_decl(stmt: &Stmt) -> bool {
        let target = match &stmt.kind {
            StmtKind::VarDeclGroup(decls) => decls.first(),
            _ => Some(stmt),
        };
        matches!(
            target.map(|s| &s.kind),
            Some(StmtKind::VarDecl {
                ty: Type::Pointer(_) | Type::Reference(_) | Type::RvalueReference(_),
                init: None,
                ..
            })
        )
    }

    pub(in crate::parser) fn is_ambig_bare_dep_cond_decl(stmt: &Stmt) -> bool {
        matches!(
            &stmt.kind,
            StmtKind::VarDecl {
                ty: Type::Pointer(_) | Type::Reference(_) | Type::RvalueReference(_),
                ..
            }
        )
    }

    pub(in crate::parser) fn finish_var_decl(
        &mut self,
        tok: &Token,
        specifiers: &Type,
        first: (Type, String),
    ) -> Result<Stmt, CompileError> {
        let mut added_locals = Vec::new();
        let res = self.finish_var_decl_inner(tok, specifiers, first, &mut added_locals);
        if res.is_err()
            && !added_locals.is_empty()
            && let Some(top) = self.scoped_locals.last_mut()
        {
            for name in added_locals {
                top.remove(&name);
            }
        }
        res
    }

    fn record_new_local(&mut self, name: &str, added: &mut Vec<String>) {
        if let Some(scope) = self.scoped_locals.last_mut()
            && scope.insert(name.to_string())
        {
            added.push(name.to_string());
        }
    }

    fn finish_var_decl_inner(
        &mut self,
        tok: &Token,
        specifiers: &Type,
        first: (Type, String),
        added_locals: &mut Vec<String>,
    ) -> Result<Stmt, CompileError> {
        let mut declarators = Vec::new();
        let (first_ty, first_name) = first;
        let (first_init, first_direct) = self.parse_var_init(&first_ty, tok.line, tok.col)?;
        self.record_new_local(&first_name, added_locals);
        declarators.push(Stmt::new(
            StmtKind::VarDecl {
                name: first_name,
                ty: first_ty,
                init: first_init,
                is_direct: first_direct,
                is_static: false,
            },
            tok.line,
            tok.col,
        ));
        while self.peek() == &TokenKind::Comma {
            self.advance();
            let (ty, name) = self.parse_declarator(specifiers, "Expected variable name")?;
            let (init, is_direct) = self.parse_var_init(&ty, tok.line, tok.col)?;
            self.record_new_local(&name, added_locals);
            declarators.push(Stmt::new(
                StmtKind::VarDecl {
                    name,
                    ty,
                    init,
                    is_direct,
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

    pub(in crate::parser) fn parse_var_init(
        &mut self,
        ty: &Type,
        line: usize,
        col: usize,
    ) -> Result<(Option<Expr>, bool), CompileError> {
        if self.peek() == &TokenKind::Assign {
            self.advance();
            Ok((Some(self.parse_initializer()?), false))
        } else if self.peek() == &TokenKind::LParen {
            self.advance();
            let args = self.parse_paren_expr_list()?;
            match ty.strip_const() {
                Type::Struct(_) | Type::TemplateInstance { .. } => Ok((
                    Some(Expr::Call {
                        callee: Box::new(Expr::Identifier(ty.strip_const().to_c_type())),
                        args,
                        pos: ExprPos::new(line, col),
                        dependent: false,
                    }),
                    true,
                )),
                _ if args.len() == 1 && !matches!(ty.strip_const(), Type::Array(_, _)) => {
                    Ok((args.into_iter().next(), true))
                }
                _ => Ok((
                    Some(Expr::InitializerList {
                        elements: args,
                        pos: ExprPos::new(line, col),
                    }),
                    true,
                )),
            }
        } else if self.peek() == &TokenKind::LBrace {
            let (elements, pos) = self.parse_brace_expr_list()?;
            Ok((
                Some(Expr::TypedInitList {
                    ty: ty.clone(),
                    elements,
                    pos,
                }),
                true,
            ))
        } else {
            Ok((None, true))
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
}
