//! Applies a selected conversion function to a cast expression.
use crate::diagnostics::CompileError;
use crate::sema::{Expr, ExprPos, FunctionSig, Sema, Type};

pub(in crate::sema) fn apply_conversion_function(
    sema: &mut Sema,
    expr: &mut Expr,
    sig: FunctionSig,
    target_type: &Type,
) -> Result<Type, CompileError> {
    let mangled = sig.mangled_name.clone();
    sema.instantiate_pending_method(&mangled)?;
    let old_expr = expr.clone();
    let pos = ExprPos::new(sema.current_line, sema.current_col);
    *expr = Expr::Call {
        callee: Box::new(Expr::MemberAccess {
            object: Box::new(old_expr),
            member: sig.name.clone(),
            is_arrow: false,
            pos,
        }),
        args: vec![],
        pos,
        dependent: false,
    };
    Ok(target_type.clone())
}
