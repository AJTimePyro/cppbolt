//! Variable declaration and initializer parsing.

use super::mark_static;
use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_var_decl(&mut self) -> Result<Stmt, CompileError> {
        let tok = self.current().clone();
        let specifiers = match self.parse_specifier_type() {
            Ok(specifiers) => specifiers,
            Err(error) => {
                self.record_bare_dependent.set(false);
                return Err(error);
            }
        };
        // Specifiers may follow the type, as in `int static x = 1;`.
        let mut is_static = false;
        while self.peek() == &TokenKind::KwStatic {
            is_static = true;
            self.advance();
        }
        if specifiers.strip_const() == &Type::Auto {
            if self.peek() == &TokenKind::LBracket {
                // No declarator follows; initializer types must not record.
                self.record_bare_dependent.set(false);
                return self.parse_structured_binding(tok.line, tok.col, specifiers);
            } else if matches!(self.peek(), TokenKind::Amp | TokenKind::AndAnd)
                && self.peek_ahead(1) == &TokenKind::LBracket
            {
                self.advance();
                self.record_bare_dependent.set(false);
                return self.parse_structured_binding(
                    tok.line,
                    tok.col,
                    Type::Reference(Box::new(specifiers)),
                );
            }
        }
        let first = match self.parse_declarator(&specifiers, "Expected variable name") {
            Ok(first) => first,
            Err(error) => {
                self.record_bare_dependent.set(false);
                return Err(error);
            }
        };
        // Initializer types are not the declared type; stop recording.
        self.record_bare_dependent.set(false);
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
        let specifiers = match self.parse_specifier_type() {
            Ok(specifiers) => specifiers,
            Err(error) => {
                self.record_bare_dependent.set(false);
                return Err(error);
            }
        };
        if self.peek() == &TokenKind::KwStatic
            || (specifiers.strip_const() == &Type::Auto && self.peek() == &TokenKind::LBracket)
        {
            self.record_bare_dependent.set(false);
            return Err(CompileError::new(
                "not a condition declaration",
                tok.line,
                tok.col,
            ));
        }
        let (ty, name) = match self.parse_declarator(&specifiers, "Expected variable name") {
            Ok(declarator) => declarator,
            Err(error) => {
                self.record_bare_dependent.set(false);
                return Err(error);
            }
        };
        // Initializer types are not the declared type; stop recording.
        self.record_bare_dependent.set(false);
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

    pub(in crate::parser) fn finish_var_decl(
        &mut self,
        tok: &Token,
        specifiers: &Type,
        first: (Type, String),
    ) -> Result<Stmt, CompileError> {
        let mut declarators = Vec::new();
        let (first_ty, first_name) = first;
        let (first_init, first_direct) = self.parse_var_init(&first_ty, tok.line, tok.col)?;
        self.declare_local(&first_name);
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
            self.declare_local(&name);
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
