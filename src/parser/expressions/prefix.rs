use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_prefix(&mut self) -> Result<Expr, CompileError> {
        if let Some(expr) = self.parse_unary_prefix()? {
            return Ok(expr);
        }
        if self.is_type_start()
            && !matches!(self.peek(), TokenKind::LParen)
            && !self.is_qualified_call_ahead()
        {
            let saved_pos = self.pos;
            let saved_splits = self.shr_splits.len();
            let start = self.current_pos();
            if let Ok(ty) = self.parse_type() {
                if self.peek() == &TokenKind::LBrace {
                    let (elements, pos) = self.parse_brace_expr_list()?;
                    let init_expr = Expr::TypedInitList { ty, elements, pos };
                    return self.parse_postfix(init_expr, start);
                }
                if self.peek() == &TokenKind::LParen {
                    if ty.is_scalar() {
                        return self.parse_functional_cast(ty, start);
                    }
                    if matches!(
                        ty,
                        Type::Struct(_) | Type::TemplateInstance { .. } | Type::TypeParam(_)
                    ) {
                        self.advance();
                        let args = self.parse_call_args()?;
                        let call = Expr::Call {
                            callee: Box::new(Expr::Identifier(ty.to_c_type())),
                            args,
                            pos: start,
                            dependent: false,
                        };
                        return self.parse_postfix(call, start);
                    }
                }
            }
            self.rollback_pos(saved_pos, saved_splits);
        }
        match self.peek() {
            TokenKind::ColonColon
                if matches!(self.peek_ahead(1), TokenKind::KwNew | TokenKind::KwDelete) =>
            {
                self.advance();
                if self.peek() == &TokenKind::KwNew {
                    self.parse_new_expr(true)
                } else {
                    self.parse_delete_expr(true)
                }
            }
            TokenKind::KwNew => self.parse_new_expr(false),
            TokenKind::KwDelete => self.parse_delete_expr(false),
            TokenKind::KwStaticCast => self.parse_named_cast(CastKind::Static),
            TokenKind::KwReinterpretCast => self.parse_named_cast(CastKind::Reinterpret),
            TokenKind::KwConstCast => self.parse_named_cast(CastKind::Const),
            TokenKind::KwDynamicCast => self.parse_named_cast(CastKind::Dynamic),
            TokenKind::KwTypeid => self.parse_typeid_expr(),
            TokenKind::KwSizeof => self.parse_sizeof_expr(),
            TokenKind::KwAlignof => self.parse_alignof_expr(),
            TokenKind::KwNoexcept => self.parse_noexcept_expr(),
            TokenKind::LParen => self.parse_parenthesized_expr(),
            _ => {
                let start = self.current_pos();
                let atom = self.parse_atom()?;
                self.parse_postfix(atom, start)
            }
        }
    }

    fn parse_plain_paren_group(&mut self, start: ExprPos) -> Result<Expr, CompileError> {
        let saved_depth = self.template_arg_paren_depth;
        let result = (|| {
            self.advance();
            let mut guards = Vec::new();
            while self.peek() == &TokenKind::LParen
                && self.delimiter_ends.get(self.pos).is_some_and(|&end| {
                    end != 0
                        && self
                            .tokens
                            .get(end + 1)
                            .is_some_and(|token| token.kind == TokenKind::RParen)
                })
                && !self.is_cast_ahead()
                && !self.has_depth1_ellipsis()
            {
                guards.push(self.enter_parenthesis()?);
                self.template_arg_paren_depth += 1;
                self.advance();
            }
            let expr = self.parse_expr()?;
            for _ in 0..=guards.len() {
                self.expect(TokenKind::RParen)?;
            }
            self.parse_postfix(expr, start)
        })();
        self.template_arg_paren_depth = saved_depth;
        result
    }

    fn parse_unary_prefix(&mut self) -> Result<Option<Expr>, CompileError> {
        let op = match self.peek() {
            TokenKind::Plus => UnaryOp::Plus,
            TokenKind::Minus => UnaryOp::Neg,
            TokenKind::Bang => UnaryOp::Not,
            TokenKind::Tilde => UnaryOp::BitNot,
            TokenKind::Star => UnaryOp::Deref,
            TokenKind::Amp => UnaryOp::AddrOf,
            TokenKind::PlusPlus => UnaryOp::PreInc,
            TokenKind::MinusMinus => UnaryOp::PreDec,
            _ => return Ok(None),
        };
        let pos = self.current_pos();
        self.advance();
        let expr = self.parse_prefix()?;
        Ok(Some(Expr::Unary {
            op,
            expr: Box::new(expr),
            pos,
        }))
    }

    fn parse_new_expr(&mut self, is_global: bool) -> Result<Expr, CompileError> {
        self.advance();
        let mut placement = Vec::new();
        if self.peek() == &TokenKind::LParen {
            let saved_pos = self.pos;
            let saved_splits = self.shr_splits.len();
            self.advance();
            if let Ok(list) = self.parse_paren_expr_list()
                && !list.is_empty()
                && (self.is_type_start() || self.peek() == &TokenKind::LParen)
            {
                placement = list;
            } else {
                self.rollback_pos(saved_pos, saved_splits);
            }
        }
        let ty = if self.peek() == &TokenKind::LParen {
            self.advance();
            let inner = self.parse_type()?;
            self.expect(TokenKind::RParen)?;
            inner
        } else {
            self.parse_type()?
        };
        if self.peek() == &TokenKind::LBracket {
            return self.parse_new_array_tail(ty, placement, is_global);
        }
        if self.peek() == &TokenKind::LParen {
            self.advance();
            let args = self.parse_paren_expr_list()?;
            Ok(Expr::New {
                ty,
                args,
                is_array: false,
                array_size: None,
                placement,
                is_global,
                value_init: true,
            })
        } else if self.peek() == &TokenKind::LBrace {
            let pos = crate::ast::expr::ExprPos::new(self.current().line, self.current().col);
            let (elements, _) = self.parse_brace_expr_list()?;
            Ok(Expr::New {
                ty,
                args: vec![Expr::InitializerList { elements, pos }],
                is_array: false,
                array_size: None,
                placement,
                is_global,
                value_init: true,
            })
        } else {
            Ok(Expr::New {
                ty,
                args: vec![],
                is_array: false,
                array_size: None,
                placement,
                is_global,
                value_init: false,
            })
        }
    }

    fn parse_new_array_tail(
        &mut self,
        ty: Type,
        placement: Vec<Expr>,
        is_global: bool,
    ) -> Result<Expr, CompileError> {
        self.advance();
        let size = self.parse_expr()?;
        self.expect(TokenKind::RBracket)?;
        let (args, value_init) = if self.peek() == &TokenKind::LBrace {
            (self.parse_brace_expr_list()?.0, true)
        } else if self.peek() == &TokenKind::LParen {
            self.advance();
            (self.parse_paren_expr_list()?, true)
        } else {
            (vec![], false)
        };
        Ok(Expr::New {
            ty,
            args,
            is_array: true,
            array_size: Some(Box::new(size)),
            placement,
            is_global,
            value_init,
        })
    }

    fn parse_delete_expr(&mut self, is_global: bool) -> Result<Expr, CompileError> {
        self.advance();
        let is_array = if self.peek() == &TokenKind::LBracket {
            self.advance();
            self.expect(TokenKind::RBracket)?;
            true
        } else {
            false
        };
        let expr = self.parse_prefix()?;
        Ok(Expr::Delete {
            expr: Box::new(expr),
            is_array,
            is_global,
        })
    }

    fn parse_named_cast(&mut self, kind: CastKind) -> Result<Expr, CompileError> {
        let start = self.current_pos();
        self.advance();
        self.expect(TokenKind::Lt)?;
        let target_type = self.parse_type()?;
        self.expect(TokenKind::Gt)?;
        self.expect(TokenKind::LParen)?;
        let expr = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;
        let cast = Expr::Cast {
            kind,
            target_type,
            expr: Box::new(expr),
        };
        self.parse_postfix(cast, start)
    }

    fn parse_sizeof_expr(&mut self) -> Result<Expr, CompileError> {
        let pos = self.current_pos();
        self.advance();
        if self.peek() == &TokenKind::Ellipsis {
            self.advance();
            self.expect(TokenKind::LParen)?;
            let id_pos = self.current_pos();
            let name = match self.advance().kind.clone() {
                TokenKind::Ident(id) => id,
                _ => {
                    return Err(CompileError::new(
                        "expected identifier",
                        id_pos.line,
                        id_pos.col,
                    ));
                }
            };
            self.expect(TokenKind::RParen)?;
            return Ok(Expr::SizeofPack { name, pos });
        }
        self.expect(TokenKind::LParen)?;
        if self.is_type_start() && !self.is_template_call_ahead() {
            // `sizeof(X)` is a type-id only when X by itself fills the
            // parentheses. With permissive unknown-type parsing, `sizeof(g(0))`
            // would otherwise consume `g` as a type and fail on the `(`.
            let saved_pos = self.pos;
            let saved_splits = self.shr_splits.len();
            if let Ok(ty) = self.parse_type()
                && self.peek() == &TokenKind::RParen
            {
                self.advance();
                return Ok(Expr::SizeofType(ty));
            }
            self.rollback_pos(saved_pos, saved_splits);
        }
        let expr = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;
        Ok(Expr::SizeofExpr(Box::new(expr)))
    }

    fn parse_typeid_expr(&mut self) -> Result<Expr, CompileError> {
        let start = self.current_pos();
        self.advance();
        self.expect(TokenKind::LParen)?;
        if self.is_type_start() && !self.is_template_call_ahead() {
            let saved_pos = self.pos;
            let saved_splits = self.shr_splits.len();
            if let Ok(ty) = self.parse_type()
                && self.peek() == &TokenKind::RParen
            {
                self.advance();
                return self.parse_postfix(Expr::TypeidType(ty), start);
            }
            self.rollback_pos(saved_pos, saved_splits);
        }
        let expr = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;
        self.parse_postfix(Expr::TypeidExpr(Box::new(expr)), start)
    }

    fn parse_alignof_expr(&mut self) -> Result<Expr, CompileError> {
        self.advance();
        self.expect(TokenKind::LParen)?;
        let ty = self.parse_type()?;
        self.expect(TokenKind::RParen)?;
        Ok(Expr::AlignofType(ty))
    }

    fn parse_noexcept_expr(&mut self) -> Result<Expr, CompileError> {
        let tok = self.advance();
        let pos = ExprPos::new(tok.line, tok.col);
        self.expect(TokenKind::LParen)?;
        let expr = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;
        Ok(Expr::Noexcept(Box::new(expr), pos))
    }

    fn parse_parenthesized_expr(&mut self) -> Result<Expr, CompileError> {
        // One parenthesis costs one level of the parenthesis budget.
        let _guard = self.enter_parenthesis()?;
        self.template_arg_paren_depth += 1;
        let start = self.current_pos();
        let res = (|| {
            if self.has_depth1_ellipsis() {
                self.advance();
                match self.parse_fold_expr(start) {
                    Ok(expr) => self.parse_postfix(expr, start),
                    Err(err) => Err(err),
                }
            } else if self.is_cast_ahead() {
                let saved_pos = self.pos;
                let saved_splits = self.shr_splits.len();
                self.advance();
                let cast_res = (|| -> Result<Expr, CompileError> {
                    let ty = self.parse_type()?;
                    self.expect(TokenKind::RParen)?;
                    let expr = self.parse_prefix()?;
                    Ok(Expr::Cast {
                        kind: CastKind::CStyle,
                        target_type: ty,
                        expr: Box::new(expr),
                    })
                })();
                match cast_res {
                    Ok(cast_expr) => Ok(cast_expr),
                    Err(error) => {
                        if self.nesting_exceeded.get() {
                            return Err(error);
                        }
                        self.rollback_pos(saved_pos, saved_splits);
                        self.advance();
                        let expr = self.parse_expr()?;
                        self.expect(TokenKind::RParen)?;
                        self.parse_postfix(expr, start)
                    }
                }
            } else {
                self.parse_plain_paren_group(start)
            }
        })();
        self.template_arg_paren_depth -= 1;
        res
    }

    pub(in crate::parser) fn is_cast_ahead(&self) -> bool {
        if self.peek() != &TokenKind::LParen {
            return false;
        }
        match self.peek_ahead(1) {
            TokenKind::KwVoid
            | TokenKind::KwInt
            | TokenKind::KwLong
            | TokenKind::KwChar
            | TokenKind::KwBool
            | TokenKind::KwFloat
            | TokenKind::KwDouble
            | TokenKind::KwUnsigned
            | TokenKind::KwSigned
            | TokenKind::KwShort
            | TokenKind::KwConst
            | TokenKind::ColonColon => true,
            TokenKind::Ident(id) => {
                if id == "std" {
                    if self.peek_ahead(2) == &TokenKind::ColonColon {
                        if let TokenKind::Ident(sub) = self.peek_ahead(3) {
                            sub == "size_t"
                                || sub == "ptrdiff_t"
                                || sub == "nullptr_t"
                                || self.known_types.contains(sub)
                                || self.known_types.contains(&format!("std::{}", sub))
                                || self.is_known_template(sub)
                                || self.type_aliases.contains_key(sub)
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    id == "size_t"
                        || id == "ptrdiff_t"
                        || self.known_types.contains(id)
                        || self.is_known_template(id)
                        || self.is_active_type_param(id)
                        || self.type_aliases.contains_key(id)
                }
            }
            _ => false,
        }
    }
}
