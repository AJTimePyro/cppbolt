use super::*;

impl Parser {
    pub fn parse_expr(&mut self) -> Result<Expr, CompileError> {
        self.parse_expr_prec(0)
    }

    pub(super) fn parse_expr_prec(&mut self, min_prec: u8) -> Result<Expr, CompileError> {
        let _guard = self.enter_expression()?;
        // Every expression node records the position of its first token.
        let start = self.current_pos();
        let mut lhs = self.parse_prefix()?;

        while let Some((op, prec, right_assoc)) = self.current_binary_op() {
            if prec < min_prec {
                break;
            }

            let is_two_token = matches!(
                op,
                BinaryOpChoice::Binary(BinaryOp::DotStar | BinaryOp::ArrowStar)
            );
            self.advance();
            if is_two_token {
                self.advance();
            }
            let next_min = if right_assoc { prec } else { prec + 1 };
            let rhs = if op == BinaryOpChoice::Assign && self.peek() == &TokenKind::LBrace {
                self.parse_initializer()?
            } else {
                self.parse_expr_prec(next_min)?
            };

            lhs = match op {
                BinaryOpChoice::Binary(bop) => Expr::Binary {
                    op: bop,
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                    pos: start,
                },
                BinaryOpChoice::Assign => Expr::Assign {
                    target: Box::new(lhs),
                    value: Box::new(rhs),
                    pos: start,
                },
                BinaryOpChoice::Compound(bop) => Expr::CompoundAssign {
                    op: bop,
                    target: Box::new(lhs),
                    value: Box::new(rhs),
                    pos: start,
                },
            };
        }

        if self.peek() == &TokenKind::Question && min_prec <= 3 {
            return self.parse_ternary_chain(lhs);
        }
        Ok(lhs)
    }

    fn parse_ternary_chain(&mut self, mut cond: Expr) -> Result<Expr, CompileError> {
        let mut chain: Vec<(Expr, Expr, ExprPos)> = Vec::new();
        let mut guards = Vec::new();
        loop {
            let qpos = self.current_pos();
            self.advance(); // ?
            let then_expr = self.parse_expr()?;
            self.expect(TokenKind::Colon)?;
            let saved_pos = self.pos;
            let saved_splits = self.shr_splits.len();
            let else_lhs = self.parse_expr_prec(4)?;
            if self.peek() == &TokenKind::Question {
                guards.push(self.enter_expression()?);
                chain.push((cond, then_expr, qpos));
                cond = else_lhs;
                continue;
            }
            self.rollback_pos(saved_pos, saved_splits);
            let else_expr = self.parse_expr_prec(3)?;
            let mut out = Expr::Ternary {
                cond: Box::new(cond),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            };
            for (c, t, _p) in chain.into_iter().rev() {
                out = Expr::Ternary {
                    cond: Box::new(c),
                    then_expr: Box::new(t),
                    else_expr: Box::new(out),
                };
            }
            drop(guards);
            return Ok(out);
        }
    }

    pub(super) fn current_binary_op(&self) -> Option<(BinaryOpChoice, u8, bool)> {
        match self.peek() {
            TokenKind::Comma => Some((BinaryOpChoice::Binary(BinaryOp::Comma), 1, false)),
            TokenKind::Assign => Some((BinaryOpChoice::Assign, 2, true)),
            TokenKind::PlusAssign => Some((BinaryOpChoice::Compound(BinaryOp::Add), 2, true)),
            TokenKind::MinusAssign => Some((BinaryOpChoice::Compound(BinaryOp::Sub), 2, true)),
            TokenKind::StarAssign => Some((BinaryOpChoice::Compound(BinaryOp::Mul), 2, true)),
            TokenKind::SlashAssign => Some((BinaryOpChoice::Compound(BinaryOp::Div), 2, true)),
            TokenKind::PercentAssign => Some((BinaryOpChoice::Compound(BinaryOp::Rem), 2, true)),
            TokenKind::AmpAssign => Some((BinaryOpChoice::Compound(BinaryOp::BitAnd), 2, true)),
            TokenKind::PipeAssign => Some((BinaryOpChoice::Compound(BinaryOp::BitOr), 2, true)),
            TokenKind::CaretAssign => Some((BinaryOpChoice::Compound(BinaryOp::BitXor), 2, true)),
            TokenKind::ShlAssign => Some((BinaryOpChoice::Compound(BinaryOp::Shl), 2, true)),
            TokenKind::ShrAssign => Some((BinaryOpChoice::Compound(BinaryOp::Shr), 2, true)),

            TokenKind::OrOr => Some((BinaryOpChoice::Binary(BinaryOp::LogicalOr), 4, false)),
            TokenKind::AndAnd => Some((BinaryOpChoice::Binary(BinaryOp::LogicalAnd), 5, false)),
            TokenKind::Pipe => Some((BinaryOpChoice::Binary(BinaryOp::BitOr), 6, false)),
            TokenKind::Caret => Some((BinaryOpChoice::Binary(BinaryOp::BitXor), 7, false)),
            TokenKind::Amp => Some((BinaryOpChoice::Binary(BinaryOp::BitAnd), 8, false)),
            TokenKind::EqEq => Some((BinaryOpChoice::Binary(BinaryOp::Eq), 9, false)),
            TokenKind::BangEq => Some((BinaryOpChoice::Binary(BinaryOp::Ne), 9, false)),
            TokenKind::Lt => Some((BinaryOpChoice::Binary(BinaryOp::Lt), 10, false)),
            TokenKind::LtEq => Some((BinaryOpChoice::Binary(BinaryOp::Le), 10, false)),
            TokenKind::Gt => {
                if self.in_template_arg && self.template_arg_paren_depth == 0 {
                    None
                } else {
                    Some((BinaryOpChoice::Binary(BinaryOp::Gt), 10, false))
                }
            }
            TokenKind::GtEq => Some((BinaryOpChoice::Binary(BinaryOp::Ge), 10, false)),
            TokenKind::Shl => Some((BinaryOpChoice::Binary(BinaryOp::Shl), 11, false)),
            TokenKind::Shr => {
                if self.in_template_arg && self.template_arg_paren_depth == 0 {
                    None
                } else {
                    Some((BinaryOpChoice::Binary(BinaryOp::Shr), 11, false))
                }
            }
            TokenKind::Plus => Some((BinaryOpChoice::Binary(BinaryOp::Add), 12, false)),
            TokenKind::Minus => Some((BinaryOpChoice::Binary(BinaryOp::Sub), 12, false)),
            TokenKind::Dot if self.peek_ahead(1) == &TokenKind::Star => {
                Some((BinaryOpChoice::Binary(BinaryOp::DotStar), 14, false))
            }
            TokenKind::Arrow if self.peek_ahead(1) == &TokenKind::Star => {
                Some((BinaryOpChoice::Binary(BinaryOp::ArrowStar), 14, false))
            }
            TokenKind::Star => Some((BinaryOpChoice::Binary(BinaryOp::Mul), 13, false)),
            TokenKind::Slash => Some((BinaryOpChoice::Binary(BinaryOp::Div), 13, false)),
            TokenKind::Percent => Some((BinaryOpChoice::Binary(BinaryOp::Rem), 13, false)),

            _ => None,
        }
    }

    pub(super) fn try_parse_nested_call_chain(&mut self) -> Result<Option<Expr>, CompileError> {
        let saved_pos = self.pos;
        let saved_splits = self.shr_splits.len();
        // Match chain: Ident ( Ident ( ... ( expr ) ... ) )
        let mut callees: Vec<(String, ExprPos)> = Vec::new();
        let mut guards = Vec::new();
        while let TokenKind::Ident(id) = self.peek() {
            let (name, pos) = (id.clone(), self.current_pos());
            // Look ahead: ident followed by '('
            if self.pos + 1 < self.tokens.len()
                && self.tokens[self.pos + 1].kind == TokenKind::LParen
            {
                match self.enter_call() {
                    Ok(g) => guards.push(g),
                    Err(e) => {
                        self.rollback_pos(saved_pos, saved_splits);
                        return Err(e);
                    }
                }
                callees.push((name, pos));
                self.advance(); // ident
                self.advance(); // (
                if matches!(self.peek(), TokenKind::RParen | TokenKind::Comma) {
                    self.rollback_pos(saved_pos, saved_splits);
                    return Ok(None);
                }
                continue;
            }
            break;
        }
        if callees.len() < 2 {
            self.rollback_pos(saved_pos, saved_splits);
            return Ok(None);
        }
        // Parse innermost arg (not a nested simple ident call we already consumed)
        let mut inner = if self.peek() == &TokenKind::LBrace {
            self.parse_initializer()?
        } else {
            // parse a base expression that may not start another ident( chain
            self.parse_expr_prec(2)?
        };
        // Close the call parens from inside out
        for (name, pos) in callees.into_iter().rev() {
            if self.peek() == &TokenKind::Comma {
                // Not a single-arg chain we can safely handle; bail out.
                self.rollback_pos(saved_pos, saved_splits);
                return Ok(None);
            }
            if self.peek() != &TokenKind::RParen {
                // Might have more args or something else; bail out.
                self.rollback_pos(saved_pos, saved_splits);
                return Ok(None);
            }
            self.advance(); // )
            inner = Expr::Call {
                callee: Box::new(Expr::Identifier(name)),
                args: vec![inner],
                pos,
                dependent: false,
            };
        }
        if !matches!(
            self.peek(),
            TokenKind::Comma | TokenKind::RParen | TokenKind::Ellipsis
        ) {
            self.rollback_pos(saved_pos, saved_splits);
            return Ok(None);
        }
        Ok(Some(inner))
    }
}

#[derive(PartialEq, Eq)]
pub(super) enum BinaryOpChoice {
    Binary(BinaryOp),
    Assign,
    Compound(BinaryOp),
}
