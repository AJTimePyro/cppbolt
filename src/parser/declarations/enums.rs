//! Enum declarations and enumerators.

use crate::ast::types::{default_enum_underlying, integer_range};
use crate::parser::*;

fn is_unsigned_wide_expr(expr: &Expr) -> bool {
    match expr {
        Expr::IntLiteral(_, Type::UnsignedLongLong) => true,
        Expr::Unary { expr, .. } => is_unsigned_wide_expr(expr),
        Expr::Binary {
            op: BinaryOp::Shl | BinaryOp::Shr,
            left,
            ..
        } => is_unsigned_wide_expr(left),
        Expr::Binary { left, right, .. } => {
            is_unsigned_wide_expr(left) || is_unsigned_wide_expr(right)
        }
        _ => false,
    }
}

fn checked_shift(op: &BinaryOp, left: i128, count: u32, unsigned_wide: bool) -> Option<i128> {
    let count = (count < u64::BITS).then_some(count)?;
    let unsigned = unsigned_wide || left > i128::from(i64::MAX);
    let value = if unsigned {
        i128::from(u64::try_from(left).ok()?)
    } else {
        i128::from(i64::try_from(left).ok()?)
    };
    let shifted = match op {
        BinaryOp::Shl => value << count,
        _ => value >> count,
    };
    Some(if unsigned {
        i128::from(shifted as u64)
    } else {
        i128::from(shifted as i64)
    })
}

/// Folds the integral constant expressions allowed in an enumerator.
/// Earlier enumerators of the same enum are visible by name.
fn const_int_expr(expr: &Expr, variants: &[(String, i128)]) -> Option<i128> {
    match expr {
        Expr::IntLiteral(value, _) => Some(*value),
        Expr::CharLiteral(value)
        | Expr::WideCharLiteral(value)
        | Expr::U16CharLiteral(value)
        | Expr::U32CharLiteral(value) => Some(*value as i128),
        Expr::SizeofType(ty) => ty
            .checked_size_of(&crate::collections::HashMap::default())
            .map(|size| size as i128),
        Expr::Identifier(name) => variants
            .iter()
            .rev()
            .find(|(variant, _)| variant == name)
            .map(|(_, value)| *value),
        Expr::Unary { op, expr, .. } => {
            let value = const_int_expr(expr, variants)?;
            match op {
                UnaryOp::Neg => value.checked_neg(),
                UnaryOp::Plus => Some(value),
                UnaryOp::BitNot => Some(!value),
                _ => None,
            }
        }
        Expr::Binary {
            op, left, right, ..
        } => {
            let unsigned_wide = is_unsigned_wide_expr(left);
            let left = const_int_expr(left, variants)?;
            let right = const_int_expr(right, variants)?;
            match op {
                BinaryOp::Add => left.checked_add(right),
                BinaryOp::Sub => left.checked_sub(right),
                BinaryOp::Mul => left.checked_mul(right),
                BinaryOp::Div => left.checked_div(right),
                BinaryOp::Rem => left.checked_rem(right),
                BinaryOp::BitAnd => Some(left & right),
                BinaryOp::BitOr => Some(left | right),
                BinaryOp::BitXor => Some(left ^ right),
                BinaryOp::Shl | BinaryOp::Shr => {
                    checked_shift(op, left, u32::try_from(right).ok()?, unsigned_wide)
                }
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
        let raw_name = self.parse_enum_name(&enum_tok, is_scoped)?;
        let name = self.qualify_name(raw_name.clone());
        let underlying = self.parse_enum_base()?;
        self.known_types.insert(name.clone());
        // Preserve the earlier representation when completing an opaque enum.
        self.enum_underlying
            .entry(name.clone())
            .or_insert(Type::Int);
        if name == raw_name {
            self.global_plain_type_names.insert(raw_name);
        } else if name.strip_prefix("std::") == Some(raw_name.as_str()) {
            // Keep the implicit std spelling available to type lookahead.
            self.known_types.insert(raw_name.clone());
            self.std_plain_type_names.insert(raw_name);
        }

        // [dcl.enum]/3: an opaque-enum-declaration is complete.
        let body_tok = self.current().clone();
        let is_opaque = self.peek() == &TokenKind::Semi;
        let variants = if is_opaque {
            if !is_scoped && underlying.is_none() {
                return Err(CompileError::new(
                    "Opaque enum declaration requires an underlying type",
                    body_tok.line,
                    body_tok.col,
                ));
            }
            self.advance();
            Vec::new()
        } else {
            self.parse_enum_body()?
        };
        // [dcl.enum]/5: a scoped enumeration defaults to int; otherwise
        // [dcl.enum]/7 picks a type that represents every enumerator.
        let representation = underlying.clone().unwrap_or_else(|| {
            if is_scoped {
                Type::Int
            } else {
                default_enum_underlying(&variants)
            }
        });
        if self.opaque_enums.contains(&name) {
            let declared = self.enum_underlying.get(&name);
            check_enum_redeclaration(
                declared,
                &representation,
                underlying.is_some() || is_scoped,
                &body_tok,
            )?;
        }
        check_enum_range(&representation, &variants, body_tok.line, body_tok.col)?;
        if is_opaque {
            self.opaque_enums.insert(name.clone());
        } else {
            self.opaque_enums.remove(&name);
        }
        self.enum_underlying.insert(name.clone(), representation);
        Ok(Decl::EnumDecl {
            name,
            is_scoped,
            variants,
            underlying,
        })
    }

    fn parse_enum_name(
        &mut self,
        enum_tok: &Token,
        is_scoped: bool,
    ) -> Result<String, CompileError> {
        match self.peek().clone() {
            TokenKind::Ident(id) => {
                self.advance();
                Ok(id)
            }
            // [dcl.enum]/2: an unscoped enumeration may omit its name.
            TokenKind::LBrace | TokenKind::Colon if !is_scoped => {
                Ok(format!("__unnamed_enum_{}_{}", enum_tok.line, enum_tok.col))
            }
            _ => Err(CompileError::new(
                "Expected enum name",
                self.current().line,
                self.current().col,
            )),
        }
    }

    fn parse_enum_base(&mut self) -> Result<Option<Type>, CompileError> {
        if self.peek() != &TokenKind::Colon {
            return Ok(None);
        }
        self.advance();
        let base_tok = self.current().clone();
        let ty = self.parse_type()?;
        // [dcl.enum]/2: the enum-base shall name an integral type, and any
        // cv-qualification is ignored. An enum type is not an integral type.
        let clean = ty.strip_const().clone();
        if !clean.is_integer() || matches!(clean, Type::Enum(_)) {
            return Err(CompileError::new(
                "Enum underlying type must be an integral type",
                base_tok.line,
                base_tok.col,
            ));
        }
        Ok(Some(clean))
    }

    fn parse_enum_body(&mut self) -> Result<Vec<(String, i128)>, CompileError> {
        self.expect(TokenKind::LBrace)?;
        let mut variants = Vec::new();
        let mut next_val = Some(0i128);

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
                next_val.ok_or_else(|| {
                    CompileError::new(
                        "Enum variant value is too large",
                        self.current().line,
                        self.current().col,
                    )
                })?
            };

            variants.push((vname, val));
            next_val = val.checked_add(1);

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

/// [dcl.enum]/3: a redeclaration keeps the underlying type of the opaque
/// declaration, and a definition must be fixed when the opaque one was.
fn check_enum_redeclaration(
    declared: Option<&Type>,
    representation: &Type,
    is_fixed: bool,
    enum_tok: &Token,
) -> Result<(), CompileError> {
    let Some(declared) = declared else {
        return Ok(());
    };
    if *declared != *representation || !is_fixed {
        return Err(CompileError::new(
            "Enum underlying type does not match its earlier declaration",
            enum_tok.line,
            enum_tok.col,
        ));
    }
    Ok(())
}

/// [dcl.enum]/5: with a fixed underlying type, each enumerator is a converted
/// constant expression of that type.
fn check_enum_range(
    underlying: &Type,
    variants: &[(String, i128)],
    line: usize,
    col: usize,
) -> Result<(), CompileError> {
    let (min, max) = integer_range(underlying).unwrap_or((i128::MIN, i128::MAX));
    for (vname, value) in variants {
        if *value < min || *value > max {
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
