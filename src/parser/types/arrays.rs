//! Array declarator suffix parsing for types.

use crate::ast::types::{Type, UNBOUNDED_ARRAY};
use crate::diagnostics::CompileError;
use crate::parser::*;

enum ArrayDim {
    Fixed(usize),
    Dependent(String),
}

pub(crate) fn expr_to_dependent_str(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Identifier(id) => Some(id.clone()),
        Expr::IntLiteral(..)
        | Expr::BoolLiteral(_)
        | Expr::CharLiteral(_)
        | Expr::WideCharLiteral(_)
        | Expr::U16CharLiteral(_)
        | Expr::U32CharLiteral(_) => Some(expr.to_source()),
        Expr::SizeofPack { name, .. } => Some(format!("sizeof...({name})")),
        Expr::SizeofType(ty) => Some(format!("sizeof({})", ty.to_c_type())),
        Expr::SizeofExpr(inner) => Some(format!("sizeof({})", expr_to_dependent_str(inner)?)),
        Expr::Noexcept(inner, _) => Some(format!("noexcept({})", expr_to_dependent_str(inner)?)),
        Expr::AlignofType(ty) => Some(format!("alignof({})", ty.to_c_type())),
        Expr::IsEmptyType(ty) => Some(format!("__is_empty({})", ty.to_c_type())),
        Expr::Cast { expr: inner, .. } => {
            expr_to_dependent_str(inner)?;
            Some(expr.to_source())
        }
        Expr::Call { .. } => Some(expr.to_source()),
        Expr::Unary { op, expr, .. } => {
            let inner = expr_to_dependent_str(expr)?;
            let sym = match op {
                UnaryOp::Plus => "+",
                UnaryOp::Neg => "-",
                UnaryOp::BitNot => "~",
                UnaryOp::Not => "!",
                _ => return None,
            };
            Some(format!("{sym}{inner}"))
        }
        Expr::Binary {
            op, left, right, ..
        } => {
            let l = expr_to_dependent_str(left)?;
            let r = expr_to_dependent_str(right)?;
            let sym = binary_dep_symbol(op)?;
            Some(format!("({l} {sym} {r})"))
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            let c = expr_to_dependent_str(cond)?;
            let t = expr_to_dependent_str(then_expr)?;
            let e = expr_to_dependent_str(else_expr)?;
            Some(format!("({c} ? {t} : {e})"))
        }
        Expr::FoldExpr {
            op, left, right, ..
        } => match (left.as_deref(), right.as_deref()) {
            (None, Some(r)) => {
                let r_str = expr_to_dependent_str(r)?;
                Some(format!("(... {} {r_str})", op.as_str()))
            }
            (Some(l), None) => {
                let l_str = expr_to_dependent_str(l)?;
                Some(format!("({l_str} {} ...)", op.as_str()))
            }
            (Some(l), Some(r)) => {
                let l_str = expr_to_dependent_str(l)?;
                let r_str = expr_to_dependent_str(r)?;
                Some(format!(
                    "({l_str} {} ... {} {r_str})",
                    op.as_str(),
                    op.as_str()
                ))
            }
            (None, None) => None,
        },
        _ => None,
    }
}

fn expr_mentions_layout_query(expr: &Expr) -> bool {
    match expr {
        Expr::SizeofType(_) | Expr::SizeofExpr(_) | Expr::AlignofType(_) | Expr::IsEmptyType(_) => {
            true
        }
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => expr_mentions_layout_query(expr),
        Expr::Binary { left, right, .. } => {
            expr_mentions_layout_query(left) || expr_mentions_layout_query(right)
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            expr_mentions_layout_query(cond)
                || expr_mentions_layout_query(then_expr)
                || expr_mentions_layout_query(else_expr)
        }
        _ => false,
    }
}

fn binary_dep_symbol(op: &BinaryOp) -> Option<&'static str> {
    match op {
        BinaryOp::Comma | BinaryOp::DotStar | BinaryOp::ArrowStar => None,
        _ => Some(op.symbol()),
    }
}

impl Parser {
    pub(in crate::parser) fn parse_array_suffix(
        &mut self,
        elem_type: Type,
    ) -> Result<Type, CompileError> {
        let mut dimensions = Vec::new();
        while self.peek() == &TokenKind::LBracket {
            let bracket_pos = self.current_pos();
            self.advance();
            let dim = if self.peek() != &TokenKind::RBracket {
                // The bound is a conditional-expression, not a full expression:
                // a comma here separates the enclosing template arguments.
                let expr = self.parse_expr_prec(3)?;
                if let Expr::Identifier(ref id) = expr
                    && self.is_active_type_param(id)
                {
                    ArrayDim::Dependent(id.clone())
                } else if let Some(dep_str) = expr_to_dependent_str(&expr)
                    && (crate::parser::templates::dependence::text_mentions_active(
                        &dep_str,
                        &self.active_type_params,
                    ) || matches!(expr, Expr::SizeofPack { .. } | Expr::Call { .. }))
                {
                    // A literal bound such as `[3]` is fixed even inside a
                    // template; only expressions that mention a parameter are
                    // dependent. Otherwise `T[3]` would match any array bound.
                    ArrayDim::Dependent(dep_str)
                } else {
                    match crate::sema::constexpr::eval::eval_integral_constexpr(&expr, None) {
                        Ok(n) if n >= 0 => ArrayDim::Fixed(n as usize),
                        Ok(_) => {
                            return Err(CompileError::new(
                                "Array dimension must be non-negative integer constant",
                                bracket_pos.line,
                                bracket_pos.col,
                            ));
                        }
                        Err(mut err) => {
                            // A variable-template specialization or qualified
                            // static member is a constant expression resolved
                            // after parsing, even outside a template.
                            let named_constant = matches!(&expr, Expr::Identifier(id)
                                if id.contains('<') || id.contains("::"));
                            if let Some(dep_str) = expr_to_dependent_str(&expr)
                                && (!self.active_type_params.is_empty()
                                    || !self.active_struct_scopes.is_empty()
                                    || named_constant
                                    || expr_mentions_layout_query(&expr))
                            {
                                ArrayDim::Dependent(dep_str)
                            } else {
                                err.line = bracket_pos.line;
                                err.col = bracket_pos.col;
                                return Err(err);
                            }
                        }
                    }
                }
            } else {
                ArrayDim::Fixed(UNBOUNDED_ARRAY)
            };
            self.expect(TokenKind::RBracket)?;
            dimensions.push(dim);
        }
        let mut cur_type = elem_type;
        for dim in dimensions.into_iter().rev() {
            match dim {
                ArrayDim::Fixed(size) => cur_type = Type::Array(Box::new(cur_type), size),
                ArrayDim::Dependent(param) => {
                    cur_type = Type::DependentArray(Box::new(cur_type), param);
                }
            }
        }
        Ok(cur_type)
    }
}
