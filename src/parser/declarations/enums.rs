//! Enum declarations and enumerators.

use crate::parser::*;

/// Folds the integral constant expressions allowed in an enumerator.
/// Earlier enumerators of the same enum are visible by name.
fn const_int_expr(expr: &Expr, variants: &[(String, i64)]) -> Option<i64> {
    match expr {
        Expr::IntLiteral(value, _) => i64::try_from(*value).ok(),
        Expr::CharLiteral(value) => Some(*value as i64),
        Expr::SizeofType(ty) => ty
            .checked_size_of(&crate::collections::HashMap::default())
            .and_then(|size| i64::try_from(size).ok()),
        Expr::Identifier(name) => variants
            .iter()
            .rev()
            .find(|(variant, _)| variant == name)
            .map(|(_, value)| *value),
        Expr::Unary { op, expr, .. } => {
            let value = const_int_expr(expr, variants)?;
            match op {
                UnaryOp::Neg => Some(-value),
                UnaryOp::Plus => Some(value),
                UnaryOp::BitNot => Some(!value),
                _ => None,
            }
        }
        Expr::Binary {
            op, left, right, ..
        } => {
            let left = const_int_expr(left, variants)?;
            let right = const_int_expr(right, variants)?;
            match op {
                BinaryOp::Add => Some(left.wrapping_add(right)),
                BinaryOp::Sub => Some(left.wrapping_sub(right)),
                BinaryOp::Mul => Some(left.wrapping_mul(right)),
                BinaryOp::Div => left.checked_div(right),
                BinaryOp::Rem => left.checked_rem(right),
                BinaryOp::BitAnd => Some(left & right),
                BinaryOp::BitOr => Some(left | right),
                BinaryOp::BitXor => Some(left ^ right),
                BinaryOp::Shl => u32::try_from(right).ok().and_then(|r| left.checked_shl(r)),
                BinaryOp::Shr => u32::try_from(right).ok().and_then(|r| left.checked_shr(r)),
                _ => None,
            }
        }
        _ => None,
    }
}

impl Parser {
    pub(in crate::parser) fn parse_enum(&mut self) -> Result<Decl, CompileError> {
        let enum_tok = self.current().clone();
        self.advance();
        let is_scoped = if self.peek() == &TokenKind::KwClass || self.peek() == &TokenKind::KwStruct
        {
            self.advance();
            true
        } else {
            false
        };
        let raw_name = match self.peek().clone() {
            TokenKind::Ident(id) => {
                self.advance();
                id
            }
            // [dcl.enum]/2: an unscoped enumeration may omit its name.
            TokenKind::LBrace | TokenKind::Colon if !is_scoped => {
                format!("__unnamed_enum_{}_{}", enum_tok.line, enum_tok.col)
            }
            _ => {
                return Err(CompileError::new(
                    "Expected enum name",
                    self.current().line,
                    self.current().col,
                ));
            }
        };
        let name = self.qualify_name(raw_name.clone());
        if self.peek() == &TokenKind::Colon {
            self.advance();
            let _underlying = self.parse_type()?;
        }
        self.known_types.insert(raw_name.clone());
        self.known_types.insert(name.clone());
        self.known_enums.insert(raw_name);
        self.known_enums.insert(name.clone());

        // [dcl.enum]/3: an opaque-enum-declaration is complete.
        let variants = if self.peek() == &TokenKind::Semi {
            self.advance();
            Vec::new()
        } else {
            self.parse_enum_body()?
        };
        Ok(Decl::EnumDecl {
            name,
            is_scoped,
            variants,
        })
    }

    fn parse_enum_body(&mut self) -> Result<Vec<(String, i64)>, CompileError> {
        self.expect(TokenKind::LBrace)?;
        let mut variants = Vec::new();
        let mut next_val = 0i64;

        while self.peek() != &TokenKind::RBrace && self.peek() != &TokenKind::Eof {
            let vname = match self.advance().kind.clone() {
                TokenKind::Ident(id) => id,
                _ => {
                    return Err(CompileError::new(
                        "Expected enum variant identifier",
                        self.current().line,
                        self.current().col,
                    ));
                }
            };

            let val = if self.peek() == &TokenKind::Assign {
                self.advance();
                let expr = self.parse_expr_prec(2)?;
                match const_int_expr(&expr, &variants) {
                    Some(v) => v,
                    None => {
                        return Err(CompileError::new(
                            "Enum variant value must be constant integer",
                            self.current().line,
                            self.current().col,
                        ));
                    }
                }
            } else {
                next_val
            };

            variants.push((vname, val));
            next_val = val + 1;

            if self.peek() == &TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }

        self.expect(TokenKind::RBrace)?;
        self.expect(TokenKind::Semi)?;
        Ok(variants)
    }
}
