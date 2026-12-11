//! Local constant values visible to constant-expression evaluation.

use crate::ast::expr::Expr;
use crate::sema::*;

impl Sema {
    /// Rewrites `sizeof(obj.member)` to a type query. The object need not be a
    /// constant when the member is static, so the operand is never evaluated.
    pub(in crate::sema) fn fold_sizeof_members(&mut self, expr: &mut Expr) {
        match expr {
            Expr::SizeofExpr(inner) if matches!(&**inner, Expr::MemberAccess { .. }) => {
                let pos = inner.pos();
                if let Ok(ty) = self.resolve_decltype_type(inner, true, None, pos.line, pos.col) {
                    *expr = Expr::SizeofType(ty.strip_reference().clone());
                }
            }
            Expr::Binary { left, right, .. } => {
                self.fold_sizeof_members(left);
                self.fold_sizeof_members(right);
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.fold_sizeof_members(cond);
                self.fold_sizeof_members(then_expr);
                self.fold_sizeof_members(else_expr);
            }
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => self.fold_sizeof_members(expr),
            Expr::Call { args, .. } => {
                for arg in args {
                    self.fold_sizeof_members(arg);
                }
            }
            _ => {}
        }
    }

    /// Namespace constants plus local const values visible from the current
    /// scopes, with inner declarations shadowing outer ones.
    pub(in crate::sema) fn local_constants(&self) -> crate::collections::HashMap<String, i128> {
        let mut constants = self.static_const_values.clone();
        for scope in &self.scopes {
            for (name, value) in &scope.const_values {
                constants.insert(name.clone(), *value);
            }
        }
        constants
    }

    /// Namespace floating constants plus local ones visible from the current
    /// scopes, with inner declarations shadowing outer ones.
    pub(in crate::sema) fn local_float_constants(&self) -> crate::collections::HashMap<String, f64> {
        let mut floats = self.static_float_values.clone();
        for scope in &self.scopes {
            for (name, value) in &scope.float_values {
                floats.insert(name.clone(), *value);
            }
        }
        floats
    }
}
