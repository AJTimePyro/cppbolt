//! Type checks for explicit casts.

use crate::sema::initialization::constructors::ConstructorCall;
use crate::sema::*;

impl Sema {
    pub(super) fn validate_static_cast(&self, src: &Type, target: &Type) -> Result<(), CompileError> {
        let src_inner = src.deref_type().or(Some(src)).map(|t| t.strip_const());
        let tgt_inner = target
            .deref_type()
            .or(Some(target))
            .map(|t| t.strip_const());
        if let (Some(Type::Struct(s_src)), Some(Type::Struct(s_tgt))) = (src_inner, tgt_inner)
            && (target.is_pointer() && src.is_pointer()
                || target.is_reference()
                    && (src.is_reference() || matches!(src.strip_const(), Type::Struct(_))))
            && !crate::name::QualifiedName::new(s_src)
                .matches(crate::name::QualifiedName::new(s_tgt))
            && !self.is_subclass(s_src, s_tgt)
            && !self.is_subclass(s_tgt, s_src)
        {
            return Err(CompileError::new(
                format!(
                    "static_cast from '{}' to '{}', which are not related by inheritance, is not allowed",
                    src.to_c_type(),
                    target.to_c_type()
                ),
                self.current_line,
                self.current_col,
            ));
        }
        Ok(())
    }

    pub(super) fn validate_reinterpret_cast(&self, src: &Type, target: &Type) -> Result<(), CompileError> {
        let clean_src = src.strip_const().strip_reference();
        let clean_tgt = target.strip_const().strip_reference();
        let is_ref = target.is_reference() || src.is_reference();
        let invalid_float = !is_ref
            && (matches!(clean_src, Type::Float | Type::Double | Type::LongDouble)
                || matches!(clean_tgt, Type::Float | Type::Double | Type::LongDouble));
        let invalid_struct = !is_ref
            && (matches!(clean_src, Type::Struct(_)) || matches!(clean_tgt, Type::Struct(_)));
        let valid = (clean_src.is_pointer() || clean_src == &Type::Nullptr)
            && (clean_tgt.is_pointer() || clean_tgt.is_integer())
            || clean_src.is_integer() && clean_tgt.is_pointer()
            || target.is_reference();

        if invalid_float || invalid_struct || !valid {
            return Err(CompileError::new(
                format!(
                    "reinterpret_cast from '{}' to '{}' is not allowed",
                    src.to_c_type(),
                    target.to_c_type()
                ),
                self.current_line,
                self.current_col,
            ));
        }
        Ok(())
    }

    /// [expr.static.cast]/4: a class target is direct-initialized, so a
    /// conversion constructor has to run instead of a bit-preserving cast.
    /// Only differing class types are rewritten; a same-type cast already
    /// has the target representation.
    pub(super) fn try_static_cast_ctor_init(
        &mut self,
        expr_ty: &Type,
        target_type: &Type,
        expr: &mut Expr,
    ) -> Result<Option<Type>, CompileError> {
        if target_type.is_reference() {
            return Ok(None);
        }
        let Type::Struct(tname) = target_type.strip_const().clone() else {
            return Ok(None);
        };
        let Type::Struct(sname) = expr_ty.strip_reference().strip_const().clone() else {
            return Ok(None);
        };
        if sname == tname {
            return Ok(None);
        }
        let pos = ExprPos::new(self.current_line, self.current_col);
        let operand = std::mem::replace(expr, Expr::IntLiteral(0, Type::Int));
        let mut args = vec![operand];
        match self.analyze_constructor_call(&tname, &mut args, std::slice::from_ref(expr_ty), pos)? {
            ConstructorCall::Elided(inner) => *expr = inner,
            ConstructorCall::Selected => {
                *expr = Expr::Call {
                    callee: Box::new(Expr::Identifier(tname.clone())),
                    args,
                    pos,
                    dependent: false,
                };
            }
        }
        Ok(Some(Type::Struct(tname)))
    }
}
