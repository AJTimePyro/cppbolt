//! Validation of `const_cast` conversions ([expr.const.cast]).

use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn validate_const_cast(
        &self,
        src: &Type,
        target: &Type,
        expr: &Expr,
    ) -> Result<(), CompileError> {
        if target.is_reference() && !expr.is_lvalue() {
            return Err(CompileError::new(
                "const_cast to reference type requires an lvalue operand",
                self.current_line,
                self.current_col,
            ));
        }
        let src_ty = src.strip_reference();
        let decayed = decay_array_for_const_cast(src_ty, target);
        let lhs = decayed.as_ref().unwrap_or(src_ty);
        if !same_up_to_cv(lhs, target.strip_reference(), 0) {
            return Err(CompileError::new(
                format!(
                    "const_cast from '{}' to '{}' is not allowed",
                    src.to_c_type(),
                    target.to_c_type()
                ),
                self.current_line,
                self.current_col,
            ));
        }
        Ok(())
    }
}

/// Decays array operands (including `const` arrays and array references) to
/// pointers when casting to a pointer target ([expr.const.cast], [conv.array]).
fn decay_array_for_const_cast(src_ty: &Type, target: &Type) -> Option<Type> {
    if !target.is_pointer() {
        return None;
    }
    let Type::Array(elem, _) = src_ty.strip_const() else {
        return None;
    };
    let decayed_elem = if src_ty.is_const_ignoring_align() {
        Box::new(Type::Const(elem.clone()))
    } else {
        elem.clone()
    };
    Some(Type::Pointer(decayed_elem))
}

/// True when two types are identical up to cv-qualification. A cv difference
/// is accepted only at the first level below the top; cppbolt's shallow const
/// model cannot express the full [expr.const.cast]/7 analysis.
fn same_up_to_cv(left: &Type, right: &Type, depth: usize) -> bool {
    match (left, right) {
        (Type::Const(inner), Type::Const(other)) => same_up_to_cv(inner, other, depth),
        (Type::Const(inner), _) => depth <= 1 && same_up_to_cv(inner, right, depth),
        (_, Type::Const(inner)) => depth <= 1 && same_up_to_cv(left, inner, depth),
        (Type::Pointer(a), Type::Pointer(b))
        | (Type::Reference(a), Type::Reference(b))
        | (Type::RvalueReference(a), Type::RvalueReference(b)) => same_up_to_cv(a, b, depth + 1),
        _ => left == right,
    }
}
