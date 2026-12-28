//! Type checks for explicit casts.

use crate::sema::initialization::constructors::ConstructorCall;
use crate::sema::*;

pub(super) enum CastInit {
    Applied(Type),
    /// A C-style probe found no constructor; the caller may fall back.
    NoConstructor,
    NotApplicable,
}

impl Sema {
    pub(super) fn validate_static_cast(
        &mut self,
        src: &Type,
        target: &Type,
    ) -> Result<(), CompileError> {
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
        {
            // A formed-but-incomplete specialization (for example a lazy
            // template argument) has no base-offset table until completed.
            let mut src_ty = Type::Struct(s_src.clone());
            let mut tgt_ty = Type::Struct(s_tgt.clone());
            self.complete_object_type(&mut src_ty, self.current_line, self.current_col)?;
            self.complete_object_type(&mut tgt_ty, self.current_line, self.current_col)?;
            if let Some(message) = self.related_class_cast_error(src, target, s_src, s_tgt) {
                return Err(CompileError::new(
                    message,
                    self.current_line,
                    self.current_col,
                ));
            }
        }
        let member_pointer_pair = match (src.strip_const(), target.strip_const()) {
            (
                Type::MemberPointer {
                    class_name: src_class,
                    ..
                },
                Type::MemberPointer {
                    class_name: tgt_class,
                    ..
                },
            ) if !crate::name::QualifiedName::new(src_class)
                .matches(crate::name::QualifiedName::new(tgt_class)) =>
            {
                Some((src_class.as_str(), tgt_class.as_str()))
            }
            _ => None,
        };
        if let Some((src_class, tgt_class)) = member_pointer_pair
            && let Some(message) = self.member_pointer_cast_error(src, target, src_class, tgt_class)
        {
            return Err(CompileError::new(
                message,
                self.current_line,
                self.current_col,
            ));
        }
        Ok(())
    }

    /// The diagnostic for a pointer or reference cast between related classes
    /// whose base subobject is ambiguous or inaccessible.
    fn related_class_cast_error(
        &self,
        src: &Type,
        target: &Type,
        s_src: &str,
        s_tgt: &str,
    ) -> Option<String> {
        use crate::sema::MemberPointerBaseConversion as Conversion;
        // Downcasting from a virtual base needs dynamic_cast; the static
        // offset of the derived subobject is not fixed ([expr.static.cast]).
        let from_virtual_base = self.struct_layouts.get(s_tgt).is_some_and(|l| {
            l.virtual_bases.iter().any(|v| {
                crate::name::QualifiedName::new(v).matches(crate::name::QualifiedName::new(s_src))
            })
        });
        if from_virtual_base {
            let kind_word = if target.is_pointer() {
                "pointer"
            } else {
                "reference"
            };
            return Some(format!(
                "cannot convert from {kind_word} to base class '{s_src}' to {kind_word} to derived class '{s_tgt}' because the base is virtual"
            ));
        }
        let up = self.check_member_pointer_base_conversion(s_src, s_tgt);
        let down = self.check_member_pointer_base_conversion(s_tgt, s_src);
        match (up, down) {
            (Conversion::Ok, _) | (_, Conversion::Ok) => None,
            (Conversion::Ambiguous, _) | (_, Conversion::Ambiguous) => Some(format!(
                "static_cast from '{}' to '{}': '{}' is an ambiguous base",
                src.to_c_type(),
                target.to_c_type(),
                if up == Conversion::Unrelated {
                    s_tgt
                } else {
                    s_src
                }
            )),
            (Conversion::Inaccessible, _) | (_, Conversion::Inaccessible) => Some(format!(
                "static_cast from '{}' to '{}': base class is inaccessible",
                src.to_c_type(),
                target.to_c_type()
            )),
            _ => Some(format!(
                "static_cast from '{}' to '{}', which are not related by inheritance, is not allowed",
                src.to_c_type(),
                target.to_c_type()
            )),
        }
    }

    /// The diagnostic for a member-pointer cast whose class relationship is
    /// ambiguous or inaccessible.
    fn member_pointer_cast_error(
        &self,
        src: &Type,
        target: &Type,
        src_class: &str,
        tgt_class: &str,
    ) -> Option<String> {
        use crate::sema::MemberPointerBaseConversion as Conversion;
        if self.member_pointer_conversion_via_virtual(tgt_class, src_class) {
            return Some(format!(
                "pointer to member conversion via virtual base '{}'",
                src_class
            ));
        }
        match self.check_member_pointer_base_conversion(tgt_class, src_class) {
            Conversion::Ambiguous => Some(format!(
                "static_cast from '{}' to '{}': '{}' is an ambiguous base",
                src.to_c_type(),
                target.to_c_type(),
                src_class
            )),
            Conversion::Inaccessible => Some(format!(
                "static_cast from '{}' to '{}': base class is inaccessible",
                src.to_c_type(),
                target.to_c_type()
            )),
            _ => None,
        }
    }

    pub(super) fn validate_reinterpret_cast(
        &self,
        src: &Type,
        target: &Type,
    ) -> Result<(), CompileError> {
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

    /// Direct-initializes a class target ([expr.static.cast]/4, [expr.cast]/4).
    /// A same-class prvalue initializes the target directly ([dcl.init]/17.6.1).
    /// With `probe`, a failed constructor search leaves state intact so a
    /// C-style cast can try another interpretation.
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
        match self.analyze_constructor_call(
            &tname,
            &mut args,
            std::slice::from_ref(expr_ty),
            pos,
        )? {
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
