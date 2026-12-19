//! Type checks for explicit casts.

use crate::sema::initialization::constructors::ConstructorCall;
use crate::sema::*;

/// The outcome of rewriting a class-target cast as a constructor call.
pub(super) enum CastInit {
    /// The cast is now a constructor call for the given class type.
    Applied(Type),
    /// A C-style probe found no constructor; the caller may fall back.
    NoConstructor,
    /// The cast needs no constructor rewrite.
    NotApplicable,
}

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

    /// [expr.static.cast]/4 and [expr.cast]/4: a class target is
    /// direct-initialized, so a constructor has to run instead of a
    /// bit-preserving cast. A same-class prvalue initializes the target
    /// directly ([dcl.init]/17.6.1), so it is left alone.
    ///
    /// With `probe`, the constructor search is only checked and no state is
    /// mutated when it fails, so a C-style cast can fall back to its other
    /// interpretations.
    pub(super) fn try_cast_ctor_init(
        &mut self,
        expr_ty: &Type,
        target_type: &Type,
        expr: &mut Expr,
        probe: bool,
    ) -> Result<CastInit, CompileError> {
        if target_type.is_reference() {
            return Ok(CastInit::NotApplicable);
        }
        let Type::Struct(tname) = target_type.strip_const().clone() else {
            return Ok(CastInit::NotApplicable);
        };
        // An enum name can arrive spelled as a struct; there is no object to
        // construct for it.
        if !self.struct_layouts.contains_key(&tname) {
            return Ok(CastInit::NotApplicable);
        }
        // An xvalue operand is a candidate for the move constructor even when
        // it is not written as a cast, e.g. `std::move(a)`.
        let is_xvalue = expr_ty.is_rvalue_reference()
            || matches!(expr, Expr::Cast { target_type, .. }
                if target_type.is_rvalue_reference());
        let is_prvalue = !expr.is_lvalue() && !is_xvalue;
        let same_class = matches!(
            expr_ty.strip_reference().strip_const(),
            Type::Struct(sname) if *sname == tname
        );
        if same_class && is_prvalue {
            return Ok(CastInit::NotApplicable);
        }
        if probe
            && self
                .find_constructor_for(
                    &tname,
                    std::slice::from_ref(expr_ty),
                    Some(std::slice::from_ref(expr)),
                )
                .is_none()
            && !self.is_copy_initialization(&tname, std::slice::from_ref(expr_ty))
        {
            return Ok(CastInit::NoConstructor);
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
        Ok(CastInit::Applied(Type::Struct(tname)))
    }
}
