use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_atom(&mut self) -> Result<Expr, CompileError> {
        let tok = self.advance().clone();
        match tok.kind {
            TokenKind::IntLiteral(val, raw) => {
                let ty = int_literal_type(val, &raw).ok_or_else(|| {
                    CompileError::new(
                        format!(
                            "Integer literal '{}' is too large to be represented in any signed integer type",
                            raw
                        ),
                        tok.line,
                        tok.col,
                    )
                })?;
                Ok(Expr::IntLiteral(val as i128, ty))
            }
            TokenKind::FloatLiteral(val, raw) => {
                let ty = if raw.ends_with('f') || raw.ends_with('F') {
                    Type::Float
                } else if raw.ends_with('l') || raw.ends_with('L') {
                    Type::LongDouble
                } else {
                    Type::Double
                };
                Ok(Expr::FloatLiteral(val, ty))
            }
            TokenKind::KwThis => Ok(Expr::This),
            TokenKind::KwNullptr => Ok(Expr::IntLiteral(0, Type::Nullptr)),
            TokenKind::BoolLiteral(val) => Ok(Expr::BoolLiteral(val)),
            TokenKind::CharLiteral(val) => Ok(Expr::CharLiteral(val)),
            TokenKind::StringLiteral(val) => Ok(Expr::StringLiteral(val)),
            TokenKind::WideCharLiteral(val) => Ok(Expr::WideCharLiteral(val)),
            TokenKind::U16CharLiteral(val) => Ok(Expr::U16CharLiteral(val)),
            TokenKind::U32CharLiteral(val) => Ok(Expr::U32CharLiteral(val)),
            TokenKind::WideStringLiteral(val) => Ok(Expr::WideStringLiteral(val)),
            TokenKind::U16StringLiteral(val) => Ok(Expr::U16StringLiteral(val)),
            TokenKind::U32StringLiteral(val) => Ok(Expr::U32StringLiteral(val)),
            TokenKind::LBracket => self.parse_lambda(tok.line, tok.col),
            TokenKind::ColonColon => {
                if self.peek() == &TokenKind::KwOperator {
                    self.advance();
                    let mut op = self.parse_operator_or_conversion_name()?;
                    if self.peek() == &TokenKind::Lt && self.is_call_template_args_ahead() {
                        self.append_template_args(&mut op)?;
                    }
                    op.insert_str(0, "::");
                    return Ok(Expr::Identifier(op));
                }
                let first = match self.advance().kind.clone() {
                    TokenKind::Ident(sub) => sub,
                    _ => {
                        return Err(CompileError::new(
                            "Expected identifier after '::'",
                            tok.line,
                            tok.col,
                        ));
                    }
                };
                self.parse_identifier_expr(first, true, (tok.line, tok.col))
            }
            TokenKind::KwOperator => {
                let mut op = self.parse_operator_or_conversion_name()?;
                if self.peek() == &TokenKind::Lt && self.is_call_template_args_ahead() {
                    self.append_template_args(&mut op)?;
                }
                Ok(Expr::Identifier(op))
            }
            TokenKind::Ident(id) => self.parse_identifier_expr(id, false, (tok.line, tok.col)),
            TokenKind::KwThrow => self.parse_throw_expr(&tok),
            _ => Err(CompileError::new(
                format!(
                    "Unexpected token in expression: {}",
                    tok.kind.diagnostic_name()
                ),
                tok.line,
                tok.col,
            )),
        }
    }

    fn parse_identifier_expr(
        &mut self,
        first: String,
        global: bool,
        pos: (usize, usize),
    ) -> Result<Expr, CompileError> {
        if first == "__is_empty" && !global && self.peek() == &TokenKind::LParen {
            self.advance();
            let ty = self.parse_type()?;
            self.expect(TokenKind::RParen)?;
            return Ok(Expr::IsEmptyType(ty));
        }
        let mut id = self.parse_qualified_tail(first, Some(pos))?;
        let in_std = id.starts_with("std::");
        let qualified = id.contains("::");
        let plain = QualifiedName::new(&id).plain();
        if self.peek() == &TokenKind::Lt
            && !(self.is_local_name(&id) && !self.last_qualified_template_kw)
            && (self.last_qualified_template_kw
                || self.is_known_template(&id)
                || self.known_call_templates.contains(&id)
                || self.known_call_templates.contains(plain)
                || (qualified && self.is_call_template_args_ahead()))
        {
            if id.contains("::") {
                self.require_template_disambiguator(
                    &id,
                    (self.current().line, self.current().col),
                )?;
            }
            self.append_template_args(&mut id)?;
            if self.peek() == &TokenKind::ColonColon {
                id = self.parse_qualified_tail(id, None)?;
                if self.peek() == &TokenKind::Lt && self.is_call_template_args_ahead() {
                    self.append_template_args(&mut id)?;
                }
            }
        }
        if global && !in_std {
            id.insert_str(0, "::");
        }
        Ok(Expr::Identifier(id))
    }

    fn parse_throw_expr(&mut self, tok: &Token) -> Result<Expr, CompileError> {
        let start_pos = ExprPos::new(tok.line, tok.col);
        let expr = if matches!(
            self.peek(),
            TokenKind::Semi
                | TokenKind::RParen
                | TokenKind::Comma
                | TokenKind::Colon
                | TokenKind::Eof
        ) {
            None
        } else {
            Some(Box::new(self.parse_expr()?))
        };
        Ok(Expr::Throw(expr, start_pos))
    }

    pub(in crate::parser) fn parse_postfix(
        &mut self,
        mut expr: Expr,
        start: ExprPos,
    ) -> Result<Expr, CompileError> {
        loop {
            match self.peek() {
                TokenKind::LParen => {
                    self.advance();
                    let args = self.parse_call_args()?;
                    expr = Expr::Call {
                        callee: Box::new(expr),
                        args,
                        pos: start,
                        dependent: false,
                    };
                }
                TokenKind::LBrace => {
                    if let Expr::Identifier(ref name) = expr {
                        let (elements, pos) = self.parse_brace_expr_list()?;
                        expr = Expr::TypedInitList {
                            ty: Type::Struct(name.clone()),
                            elements,
                            pos,
                        };
                    } else {
                        break;
                    }
                }
                TokenKind::LBracket => {
                    self.advance();
                    let index = self.parse_expr()?;
                    self.expect(TokenKind::RBracket)?;
                    expr = Expr::ArraySubscript {
                        array: Box::new(expr),
                        index: Box::new(index),
                        pos: start,
                    };
                }
                TokenKind::Dot if self.peek_ahead(1) != &TokenKind::Star => {
                    self.advance();
                    let member = self.parse_member_name(".")?;
                    expr = Expr::MemberAccess {
                        object: Box::new(expr),
                        member,
                        is_arrow: false,
                        pos: start,
                    };
                }
                TokenKind::Arrow if self.peek_ahead(1) != &TokenKind::Star => {
                    self.advance();
                    let member = self.parse_member_name("->")?;
                    expr = Expr::MemberAccess {
                        object: Box::new(expr),
                        member,
                        is_arrow: true,
                        pos: start,
                    };
                }
                TokenKind::PlusPlus => {
                    self.advance();
                    expr = Expr::Unary {
                        op: UnaryOp::PostInc,
                        expr: Box::new(expr),
                        pos: start,
                    };
                }
                TokenKind::MinusMinus => {
                    self.advance();
                    expr = Expr::Unary {
                        op: UnaryOp::PostDec,
                        expr: Box::new(expr),
                        pos: start,
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    pub(in crate::parser) fn parse_functional_cast(
        &mut self,
        ty: Type,
        start: ExprPos,
    ) -> Result<Expr, CompileError> {
        self.advance();
        let mut args = self.parse_call_args()?;
        let expr = if args.is_empty() {
            zero_literal_for_type(&ty)
        } else if args.len() == 1 {
            Expr::Cast {
                kind: CastKind::Functional,
                target_type: ty,
                expr: Box::new(args.swap_remove(0)),
            }
        } else {
            return Err(CompileError::new(
                "scalar functional cast requires 0 or 1 arguments",
                start.line,
                start.col,
            ));
        };
        self.parse_postfix(expr, start)
    }

    pub(in crate::parser) fn parse_call_args(&mut self) -> Result<Vec<Expr>, CompileError> {
        // One call costs one level of the call budget.
        let _guard = self.enter_call()?;
        self.parse_paren_expr_list()
    }

    fn parse_member_name(&mut self, operator: &str) -> Result<String, CompileError> {
        if self.peek() == &TokenKind::Tilde {
            self.advance();
            match self.advance().kind.clone() {
                TokenKind::Ident(id) => Ok(format!("~{}", id)),
                _ => Err(CompileError::new(
                    "Expected destructor name after '~'",
                    self.current().line,
                    self.current().col,
                )),
            }
        } else {
            let has_template = self.peek() == &TokenKind::KwTemplate;
            if has_template {
                self.advance();
            }
            if self.peek() == &TokenKind::KwOperator {
                self.advance();
                let mut op = self.parse_operator_or_conversion_name()?;
                if self.peek() == &TokenKind::Lt
                    && (has_template || self.is_call_template_args_ahead())
                {
                    self.append_template_args(&mut op)?;
                }
                if self.peek() == &TokenKind::ColonColon {
                    op = self.parse_qualified_tail(op, None)?;
                }
                return Ok(op);
            }
            match self.advance().kind.clone() {
                TokenKind::Ident(id) => {
                    let qualified = self.peek() == &TokenKind::ColonColon;
                    let mut id = if qualified {
                        self.parse_qualified_tail(id, None)?
                    } else {
                        id
                    };
                    if self.peek() == &TokenKind::Lt
                        && (if qualified {
                            self.last_qualified_template_kw
                        } else {
                            has_template
                        } || self.is_call_template_args_ahead()
                            || (self.is_known_template(&id)
                                && self.is_member_template_args_ahead()))
                    {
                        self.append_template_args(&mut id)?;
                        if self.peek() == &TokenKind::ColonColon {
                            id = self.parse_qualified_tail(id, None)?;
                            if self.peek() == &TokenKind::Lt
                                && self.is_call_template_args_ahead()
                            {
                                self.append_template_args(&mut id)?;
                            }
                        }
                    }
                    Ok(id)
                }
                _ => Err(CompileError::new(
                    format!("Expected member name after '{}'", operator),
                    self.current().line,
                    self.current().col,
                )),
            }
        }
    }

    fn is_member_template_args_ahead(&self) -> bool {
        let Some(end) = self.skip_template_angles(0) else {
            return false;
        };
        if !self.member_angles_plausible(end) {
            return false;
        }
        !matches!(
            self.peek_ahead(end),
            TokenKind::Ident(_)
                | TokenKind::IntLiteral(..)
                | TokenKind::FloatLiteral(..)
                | TokenKind::CharLiteral(_)
                | TokenKind::StringLiteral(_)
                | TokenKind::WideCharLiteral(_)
                | TokenKind::U16CharLiteral(_)
                | TokenKind::U32CharLiteral(_)
                | TokenKind::WideStringLiteral(_)
                | TokenKind::U16StringLiteral(_)
                | TokenKind::U32StringLiteral(_)
                | TokenKind::BoolLiteral(_)
                | TokenKind::KwNullptr
                | TokenKind::KwThis
                | TokenKind::KwSizeof
                | TokenKind::KwAlignof
                | TokenKind::KwNoexcept
                | TokenKind::KwNew
                | TokenKind::Plus
                | TokenKind::Minus
                | TokenKind::Bang
                | TokenKind::Tilde
        )
    }

    fn member_angles_plausible(&self, end: usize) -> bool {
        let (mut paren, mut bracket, mut brace) = (0usize, 0usize, 0usize);
        for idx in 1..end.saturating_sub(1) {
            match self.peek_ahead(idx) {
                TokenKind::LParen => paren += 1,
                TokenKind::RParen => paren = paren.saturating_sub(1),
                TokenKind::LBracket => bracket += 1,
                TokenKind::RBracket => bracket = bracket.saturating_sub(1),
                TokenKind::LBrace => brace += 1,
                TokenKind::RBrace => brace = brace.saturating_sub(1),
                TokenKind::AndAnd | TokenKind::OrOr | TokenKind::Assign | TokenKind::Semi
                    if paren == 0 && bracket == 0 && brace == 0 =>
                {
                    return false;
                }
                _ => {}
            }
        }
        true
    }
}

/// C++17 [lex.icon]/2: picks the first type from the literal's suffix list
/// that can represent `val`. `None` means the literal fits no signed type
/// (an overflowing decimal without a `u`/`U` suffix).
fn int_literal_type(val: u64, raw: &str) -> Option<Type> {
    let lower = raw.to_lowercase();
    let has_u = lower.contains('u');
    let has_ll = lower.contains("ll");
    let has_l = !has_ll && lower.contains('l');

    let is_non_decimal = raw.starts_with("0x")
        || raw.starts_with("0X")
        || raw.starts_with("0b")
        || raw.starts_with("0B")
        || (raw.starts_with('0') && raw.len() > 1 && !raw.contains('.'));

    if !is_non_decimal && !has_u && val > i64::MAX as u64 {
        return None;
    }

    let fits_i32 = val <= i32::MAX as u64;
    let fits_u32 = val <= u32::MAX as u64;
    let fits_i64 = val <= i64::MAX as u64;

    Some(if has_u && has_ll {
        Type::UnsignedLongLong
    } else if has_ll {
        if fits_i64 {
            Type::LongLong
        } else {
            Type::UnsignedLongLong
        }
    } else if has_u && has_l {
        if fits_u32 {
            Type::UnsignedLong
        } else {
            Type::UnsignedLongLong
        }
    } else if has_l {
        if fits_i32 {
            Type::Long
        } else if is_non_decimal && fits_u32 {
            Type::UnsignedLong
        } else if fits_i64 {
            Type::LongLong
        } else {
            Type::UnsignedLongLong
        }
    } else if has_u {
        if fits_u32 {
            Type::UnsignedInt
        } else {
            Type::UnsignedLongLong
        }
    } else if fits_i32 {
        Type::Int
    } else if is_non_decimal && fits_u32 {
        Type::UnsignedInt
    } else if fits_i64 {
        Type::LongLong
    } else {
        // Only reachable for non-decimal literals: decimal overflow returned
        // `None` above.
        Type::UnsignedLongLong
    })
}
