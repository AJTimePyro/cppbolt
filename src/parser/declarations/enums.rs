//! Enum declarations and enumerators.

use crate::ast::types::{default_enum_underlying, integer_range};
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
        let underlying = self.parse_enum_base(&enum_tok)?;
        if let Some(underlying) = &underlying {
            self.enum_underlying
                .insert(raw_name.clone(), underlying.clone());
            self.enum_underlying
                .insert(name.clone(), underlying.clone());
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
        if let Some(underlying) = &underlying {
            check_enum_range(underlying, &variants, enum_tok.line, enum_tok.col)?;
        } else {
            // [dcl.enum]/5: a scoped enumeration defaults to int; otherwise
            // [dcl.enum]/7 picks a type that represents every enumerator.
            let default = if is_scoped {
                Type::Int
            } else {
                default_enum_underlying(&variants)
            };
            self.enum_underlying.insert(name.clone(), default);
        }
        Ok(Decl::EnumDecl {
            name,
            is_scoped,
            variants,
            underlying,
        })
    }

    fn parse_enum_base(&mut self, enum_tok: &Token) -> Result<Option<Type>, CompileError> {
        if self.peek() != &TokenKind::Colon {
            return Ok(None);
        }
        self.advance();
        let ty = self.parse_type()?;
        // [dcl.enum]/2: the enum-base shall name an integral type, and any
        // cv-qualification is ignored. An enum type is not an integral type.
        let clean = ty.strip_const().clone();
        if !clean.is_integer() || matches!(clean, Type::Enum(_)) {
            return Err(CompileError::new(
                "Enum underlying type must be an integral type",
                enum_tok.line,
                enum_tok.col,
            ));
        }
        Ok(Some(clean))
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

/// [dcl.enum]/5: with a fixed underlying type, each enumerator is a converted
/// constant expression of that type.
fn check_enum_range(
    underlying: &Type,
    variants: &[(String, i64)],
    line: usize,
    col: usize,
) -> Result<(), CompileError> {
    let (min, max) = integer_range(underlying).unwrap_or((i128::MIN, i128::MAX));
    for (vname, value) in variants {
        if (*value as i128) < min || (*value as i128) > max {
            return Err(CompileError::new(
                format!(
                    "Enumerator '{}' is outside the range of the underlying type",
                    vname
                ),
                line,
                col,
            ));
        }
    }
    Ok(())
}
