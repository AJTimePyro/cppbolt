use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn is_struct_lvalue(&self, expr: &Expr, ctx: &FunctionContext) -> bool {
        match expr {
            Expr::Identifier(_) | Expr::MemberAccess { .. } => true,
            // [expr.comma]/1 and [expr.cond]/5: the result has the value
            // category of the selected operand.
            Expr::Binary {
                op: BinaryOp::Comma,
                right,
                ..
            } => self.is_struct_lvalue(right, ctx),
            Expr::Ternary {
                then_expr,
                else_expr,
                ..
            } => self.is_struct_lvalue(then_expr, ctx) && self.is_struct_lvalue(else_expr, ctx),
            Expr::Unary {
                op: UnaryOp::Deref,
                expr,
                ..
            } => {
                let ty = self.get_expr_type(expr, ctx);
                if let Type::Struct(sname) = ty.strip_reference().strip_const()
                    && let Some((_, sig)) = self.find_method(sname, "operator*", &[])
                {
                    return sig.return_type.is_lvalue_reference();
                }
                if let Some((_, sig)) = self.find_free_operator("operator*", &ty) {
                    return sig.return_type.is_lvalue_reference();
                }
                true
            }
            Expr::ArraySubscript { .. } => true,
            // [expr.cast]/1: a cast to an lvalue reference yields an lvalue.
            Expr::Cast { target_type, .. } => target_type.is_lvalue_reference(),
            Expr::Call { callee, args, .. } => {
                let arg_types: Vec<Type> =
                    args.iter().map(|a| self.get_expr_type(a, ctx)).collect();
                if let Expr::Identifier(name) = &**callee {
                    if let Some((_, sig)) = self.find_function(name, &arg_types) {
                        return sig.return_type.is_lvalue_reference();
                    }
                } else if let Expr::MemberAccess { object, member, .. } = &**callee {
                    let obj_ty = self.get_expr_type(object, ctx);
                    if let Type::Struct(sname) = obj_ty.strip_const().strip_reference()
                        && let Some((_, sig)) = self.find_method(sname, member, &arg_types)
                    {
                        return sig.return_type.is_lvalue_reference();
                    }
                }
                false
            }
            _ => false,
        }
    }

    pub(in crate::codegen) fn is_expr_lvalue(&self, expr: &Expr, ctx: &FunctionContext) -> bool {
        match expr {
            // `*it` is an lvalue only when operator* returns an lvalue
            // reference; a move_iterator's `T&&` result is an xvalue.
            Expr::Unary {
                op: UnaryOp::Deref, ..
            } => self.is_struct_lvalue(expr, ctx),
            Expr::Call { .. } => self.get_expr_type_raw(expr, ctx).is_lvalue_reference(),
            // An overloaded binary operator can return an lvalue reference. The
            // AST's generic binary-expression check cannot see that return type.
            Expr::Binary { .. } => {
                expr.is_lvalue() || self.get_expr_type_raw(expr, ctx).is_lvalue_reference()
            }
            _ => expr.is_lvalue(),
        }
    }

    /// Lvalue classification for a binary-spine operand whose result type
    /// the caller already tracks (`known_lref`): a Binary spine node is an
    /// lvalue exactly when the AST check says so, since the
    /// lvalue-reference-returning case is the tracked type. Re-deriving
    /// the sub-spine type at every step turns a wide chain quadratic.
    /// Non-Binary operands (the spine base) keep the full classification.
    pub(in crate::codegen) fn spine_operand_lvalue(
        &self,
        expr: &Expr,
        ctx: &FunctionContext,
        known_lref: bool,
    ) -> bool {
        if known_lref {
            return true;
        }
        match expr {
            Expr::Binary { .. } => expr.is_lvalue(),
            _ => self.is_expr_lvalue(expr, ctx),
        }
    }

    pub(in crate::codegen) fn is_expr_xvalue(&self, expr: &Expr, ctx: &FunctionContext) -> bool {
        match expr {
            Expr::Cast { target_type, .. } => target_type.is_rvalue_reference(),
            Expr::Binary {
                op: BinaryOp::Comma,
                right,
                ..
            } => self.is_expr_xvalue(right, ctx),
            Expr::Ternary {
                then_expr,
                else_expr,
                ..
            } => self.is_expr_xvalue(then_expr, ctx) && self.is_expr_xvalue(else_expr, ctx),
            Expr::Call { .. } | Expr::Unary { .. } => {
                let raw_ty = self.get_expr_type_raw(expr, ctx);
                raw_ty.is_rvalue_reference()
            }
            _ => false,
        }
    }
}
