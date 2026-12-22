use crate::sema::*;

/// The rank of a valid pointer conversion ([over.ics.scs]/3 Table 13).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PointerConversionRank {
    /// A qualification adjustment: Exact Match rank.
    Qualification,
    /// A pointer conversion (to `void*`, a base class, a noexcept function
    /// pointer): Conversion rank.
    Conversion,
}

thread_local! {
    static ACTIVE_ASSIGN_CHECKS: std::cell::RefCell<crate::collections::HashSet<(String, String)>> =
        std::cell::RefCell::new(crate::collections::HashSet::default());
}

impl Sema {
    pub fn is_null_pointer_constant(expr: &Expr) -> bool {
        match expr {
            Expr::IntLiteral(0, ty) => ty.is_integer() || matches!(ty, Type::Nullptr),
            _ => false,
        }
    }

    pub fn can_assign(&self, target: &Type, value: &Type) -> bool {
        self.can_assign_expr(target, value, None)
    }

    pub(crate) fn reference_types_compatible(&self, target: &Type, source: &Type) -> bool {
        if target == source {
            return true;
        }
        if let (
            Type::Function {
                return_type: ret_to,
                param_types: params_to,
                qualifiers: quals_to,
            },
            Type::Function {
                return_type: ret_from,
                param_types: params_from,
                qualifiers: quals_from,
            },
        ) = (target, source)
        {
            return ret_to == ret_from
                && params_to == params_from
                && (!quals_to.is_noexcept || quals_from.is_noexcept);
        }
        if let (Type::Struct(s1), Type::Struct(s2)) = (target, source) {
            let p1 = QualifiedName::new(s1).plain();
            let p2 = QualifiedName::new(s2).plain();
            s1 == s2
                || p1 == p2
                || self.base_conversion_ok(s2, s1)
                || self.base_conversion_ok(p2.as_ref(), p1.as_ref())
        } else {
            false
        }
    }

    fn can_assign_reference(
        &self,
        target: &Type,
        value: &Type,
        expr: Option<&Expr>,
    ) -> Option<bool> {
        if let Type::RvalueReference(inner) = target {
            if expr.is_some_and(Expr::is_lvalue) || value.is_lvalue_reference() {
                return Some(false);
            }
            if value.strip_reference().is_const() && !inner.is_const() {
                return Some(false);
            }
            return Some(
                self.reference_types_compatible(
                    inner.strip_const(),
                    value.strip_reference().strip_const(),
                ) || self.can_assign(inner.strip_const(), value.strip_reference().strip_const()),
            );
        }
        if let Type::Reference(inner) = target {
            if matches!(inner.strip_const(), Type::Function { .. }) {
                let actual = if let Type::Pointer(p_in) = value.strip_reference().strip_const() {
                    p_in.as_ref()
                } else {
                    value.strip_reference().strip_const()
                };
                return Some(self.reference_types_compatible(inner.strip_const(), actual));
            }
            if inner.is_const() {
                // Binding to a const reference never goes through the by-value
                // move-only rejection below; a compatible pointee binds.
                if self.reference_types_compatible(
                    inner.strip_const(),
                    value.strip_reference().strip_const(),
                ) {
                    return Some(true);
                }
                return Some(self.can_assign_expr(inner.strip_const(), value, expr));
            }
            if value.is_rvalue_reference() && !expr.is_some_and(Expr::is_lvalue) {
                return Some(false);
            }
            if let Some(e) = expr
                && !value.is_reference()
                && !e.is_lvalue()
            {
                return Some(false);
            }
            if value.strip_reference().is_const() {
                return Some(false);
            }
            return Some(self.reference_types_compatible(
                inner.strip_const(),
                value.strip_reference().strip_const(),
            ));
        }
        None
    }

    /// Copy-initialization ([dcl.init]/15). `nullptr` converts to `bool`
    /// only in direct-initialization ([conv.bool]/1), so the shared
    /// conversion check is narrowed here for the copy contexts.
    pub fn can_copy_assign(&self, target: &Type, value: &Type, expr: Option<&Expr>) -> bool {
        if matches!(value.strip_reference().strip_const(), Type::Nullptr)
            && matches!(strip_assign_type(target), Type::Bool)
        {
            return false;
        }
        self.can_assign_expr(target, value, expr)
    }

    pub fn can_assign_expr(&self, target: &Type, value: &Type, expr: Option<&Expr>) -> bool {
        if let Some(ok) = self.can_assign_reference(target, value, expr) {
            return ok;
        }
        let is_lvalue_val = expr.is_some_and(Expr::is_lvalue) || value.is_lvalue_reference();
        let target = strip_assign_type(target);
        let value = strip_assign_type(value);
        if target == value {
            if let Type::Struct(sname) = target.strip_const()
                && self.is_move_only_struct(sname)
                && (expr.is_none() || is_lvalue_val)
            {
                return false;
            }
            return true;
        }
        if matches!(target.strip_const(), Type::Nullptr)
            && let Some(e) = expr
            && Self::is_null_pointer_constant(e)
        {
            return true;
        }
        if matches!(value.strip_const(), Type::Nullptr) {
            let target = target.strip_const();
            if target.is_pointer()
                || matches!(target, Type::MemberPointer { .. })
                || matches!(target, Type::Bool)
            {
                return true;
            }
            // nullptr converts to a class type through a converting
            // constructor taking a pointer ([conv], [over.ics.user]); other
            // targets have no such conversion.
            if !matches!(target, Type::Struct(_)) {
                return false;
            }
        }
        if let Type::Enum(ename) = value
            && self.scoped_enums.contains(ename)
        {
            return false;
        }
        if let Type::Enum(ename) = target
            && self.scoped_enums.contains(ename)
        {
            return false;
        }
        if self.struct_assignable(target, value) {
            return true;
        }
        if let Type::Struct(sname) = value.strip_reference().strip_const() {
            let is_const = value.strip_reference().is_const();
            if self.find_conversion_to(sname, target, is_const).is_some() {
                return true;
            }
        }
        if target.is_integer() && value.is_integer() {
            return true;
        }
        if (target.is_floating() && value.is_integer())
            || (target.is_integer() && value.is_floating())
            || (target.is_floating() && value.is_floating())
        {
            return true;
        }
        if self.pointer_assignable(target, value, expr) {
            return true;
        }
        if self.member_pointer_assignable(target, value, expr) {
            return true;
        }
        if let (Type::Reference(t_in), Type::Reference(v_in)) = (target, value)
            && let (Type::Struct(base), Type::Struct(derived)) =
                (t_in.strip_const(), v_in.strip_const())
            && self.base_conversion_ok(derived, base)
        {
            return true;
        }
        false
    }

    /// Returns true when the conversion to the parameter type uses a
    /// converting constructor of a class.
    ///
    /// A user-defined conversion is worse than a standard conversion, so the
    /// two need different ranks in the overload resolution.
    pub(crate) fn is_user_conversion(&self, param: &Type, arg: &Type) -> bool {
        let param = param.strip_reference().strip_const();
        let Type::Struct(sname) = param else {
            return false;
        };
        let short_name = QualifiedName::new(sname).class_short_name();
        let q1 = format!("{sname}::{short_name}");
        let q2 = format!("std::{short_name}::{short_name}");
        let q3 = format!("{short_name}::{short_name}");
        for q in &[&q1, &q2, &q3] {
            let Some(sigs) = self.functions.get(*q) else {
                continue;
            };
            for sig in sigs {
                let params = if sig.param_types.is_empty() {
                    &[][..]
                } else {
                    &sig.param_types[1..]
                };
                if params.len() != 1 {
                    continue;
                }
                let converted = params[0].strip_reference().strip_const();
                if converted != param && self.can_assign(&params[0], arg) {
                    return true;
                }
            }
        }
        false
    }

    fn struct_assignable(&self, target: &Type, value: &Type) -> bool {
        // Constructor lookup can propose a converting constructor whose
        // parameter leads back to the same conversion. Repetition is a cycle,
        // not a second conversion sequence, so stop it here.
        let key = (target.to_c_type(), value.to_c_type());
        let active = ACTIVE_ASSIGN_CHECKS.with(|checks| {
            let mut checks = checks.borrow_mut();
            checks.len() < 128 && checks.insert(key.clone())
        });
        if !active {
            return false;
        }
        let result = self.struct_assignable_inner(target, value);
        ACTIVE_ASSIGN_CHECKS.with(|set| set.borrow_mut().remove(&key));
        result
    }

    fn struct_assignable_inner(&self, target: &Type, value: &Type) -> bool {
        let s_target = if let Type::Struct(s) = target {
            Some(QualifiedName::new(s).plain())
        } else {
            None
        };
        let s_val = if let Type::Struct(s) = value {
            Some(QualifiedName::new(s).plain())
        } else {
            None
        };
        if let (Type::Struct(t), Type::Struct(v)) = (target, value)
            && (t == v || self.base_conversion_ok(v, t))
        {
            return true;
        }
        if let (Some(s1), Some(s2)) = (s_target, s_val)
            && (s1 == s2 || self.base_conversion_ok(s2, s1))
        {
            return true;
        }
        if let Type::Struct(sname) = target.strip_const() {
            let short = QualifiedName::new(sname).class_short_name();
            for q in [format!("{sname}::operator="), format!("{short}::operator=")] {
                if let Some(sigs) = self.functions.get(&q) {
                    for sig in sigs {
                        if sig.param_types.len() == 2
                            && !matches!(
                                sig.param_types[1].strip_reference().strip_const(),
                                Type::Struct(_)
                            )
                            && self.can_assign(&sig.param_types[1], value)
                        {
                            return true;
                        }
                    }
                }
            }
        }
        if let Type::Struct(sname) = target {
            let short_name = QualifiedName::new(sname).class_short_name();
            let q1 = format!("{}::{}", sname, short_name);
            let q2 = format!("std::{}::{}", short_name, short_name);
            let q3 = format!("{}::{}", short_name, short_name);
            for q in &[&q1, &q2, &q3] {
                if let Some(sigs) = self.functions.get(*q) {
                    for sig in sigs {
                        // Explicit constructors cannot be used in implicit conversions ([over.match.conv]).
                        if sig.is_explicit {
                            continue;
                        }
                        let params = if !sig.param_types.is_empty() {
                            &sig.param_types[1..]
                        } else {
                            &[]
                        };
                        if params.len() == 1 {
                            let p = &params[0];
                            let p_clean = p.strip_reference().strip_const();
                            if p_clean != target
                                && p_clean != target.strip_reference().strip_const()
                                && self.can_assign(p, value)
                            {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        if matches!(target, Type::Struct(_)) && value == &Type::Void {
            return true;
        }
        if let Type::Array(_, _) = target
            && value == &Type::Void
        {
            return true;
        }
        false
    }

    fn pointer_assignable(&self, target: &Type, value: &Type, expr: Option<&Expr>) -> bool {
        if !target.strip_const().is_pointer() {
            return false;
        }
        if let Some(e) = expr
            && Self::is_null_pointer_constant(e)
        {
            return true;
        }
        if matches!(value.strip_const(), Type::Nullptr) {
            return true;
        }
        let target_decay = target.strip_const().decay_array();
        let value_decay = value.strip_const().decay_array();
        self.check_pointer_conversion(&target_decay, &value_decay)
    }

    pub fn check_pointer_conversion(&self, target: &Type, value: &Type) -> bool {
        let (levels_to, base_to) = decompose_pointer(target);
        let (levels_from, base_from) = decompose_pointer(value);

        if levels_to.is_empty() || levels_from.is_empty() {
            return false;
        }

        if levels_to.len() == 1 && base_to == &Type::Void {
            let from_pointee_const = levels_from[0];
            let to_pointee_const = levels_to[0];
            if from_pointee_const && !to_pointee_const {
                return false;
            }
            return true;
        }

        if levels_to.len() != levels_from.len() {
            return false;
        }

        let n = levels_to.len();
        for i in 0..n {
            let c_from = levels_from[i];
            let c_to = levels_to[i];
            if c_from && !c_to {
                return false;
            }
            if c_to && !c_from && levels_to[..i].iter().any(|&c| !c) {
                return false;
            }
        }

        if base_to == base_from {
            return true;
        }
        if n == 1
            && let (
                Type::Function {
                    return_type: ret_to,
                    param_types: params_to,
                    qualifiers: quals_to,
                },
                Type::Function {
                    return_type: ret_from,
                    param_types: params_from,
                    qualifiers: quals_from,
                },
            ) = (base_to, base_from)
        {
            if ret_to == ret_from && params_to == params_from {
                return !quals_to.is_noexcept || quals_from.is_noexcept;
            }
            return false;
        }
        if let (Type::Struct(base), Type::Struct(derived)) = (base_to, base_from) {
            let std_alias = QualifiedName::new(base).matches(QualifiedName::new(derived))
                && !(self.struct_order.contains(base) && self.struct_order.contains(derived));
            return std_alias || (n == 1 && self.base_conversion_ok(derived, base));
        }
        false
    }

    /// Classifies a valid pointer conversion by [over.ics.scs]/3 Table 13:
    /// a qualification adjustment has Exact Match rank, a pointer conversion
    /// has Conversion rank.
    pub fn pointer_conversion_rank(
        &self,
        target: &Type,
        value: &Type,
    ) -> Option<PointerConversionRank> {
        if !self.check_pointer_conversion(target, value) {
            return None;
        }
        let (levels_to, base_to) = decompose_pointer(target);
        let (levels_from, base_from) = decompose_pointer(value);
        let same_base = base_to == base_from
            || matches!((base_to, base_from), (Type::Struct(a), Type::Struct(b))
                if QualifiedName::new(a).matches(QualifiedName::new(b)))
            || matches!((base_to, base_from),
                (Type::Function { return_type: r1, param_types: p1, .. },
                 Type::Function { return_type: r2, param_types: p2, .. })
                    if r1 == r2 && p1 == p2);
        Some(if levels_to.len() == levels_from.len() && same_base {
            PointerConversionRank::Qualification
        } else {
            PointerConversionRank::Conversion
        })
    }

    /// Finds a non-explicit conversion operator from a struct to `target_ty`.
    pub fn find_conversion_to(
        &self,
        sname: &str,
        target_ty: &Type,
        is_const: bool,
    ) -> Option<FunctionSig> {
        let conv_name = format!("operator {}", target_ty.to_c_type());
        if let Some(sig) = self.find_method_in_class_for_receiver(sname, &conv_name, is_const)
            && !sig.is_explicit
        {
            return Some(sig);
        }
        if target_ty.is_integer()
            && let Some(sig) =
                self.find_method_in_class_for_receiver(sname, "operator int", is_const)
            && !sig.is_explicit
        {
            return Some(sig);
        }
        // A user-defined conversion followed by a standard conversion
        // ([over.best.ics]/3): e.g. a proxy with operator bool passed to int.
        if (target_ty.is_integer() || target_ty.is_floating())
            && let Some(sig) =
                self.find_method_in_class_for_receiver(sname, "operator bool", is_const)
            && !sig.is_explicit
        {
            return Some(sig);
        }
        if let Type::Pointer(inner) = target_ty.strip_const()
            && let Type::Function {
                return_type,
                param_types,
                ..
            } = &**inner
            && let Some(sig) =
                self.find_method_in_class_for_receiver(sname, "__to_fn_ptr", is_const)
            && let Type::Pointer(sig_inner) = &sig.return_type
            && let Type::Function {
                return_type: sig_ret,
                param_types: sig_params,
                ..
            } = &**sig_inner
            && return_type == sig_ret
            && param_types == sig_params
        {
            return Some(sig);
        }
        None
    }

    /// Wraps an expression in a user-defined conversion call node.
    pub fn wrap_conversion_call(expr: &mut Expr, conv_name: &str, pos: ExprPos) {
        let old = std::mem::replace(expr, Expr::BoolLiteral(false));
        *expr = Expr::Call {
            callee: Box::new(Expr::MemberAccess {
                object: Box::new(old),
                member: conv_name.to_string(),
                is_arrow: false,
                pos,
            }),
            args: vec![],
            pos,
            dependent: false,
        };
    }
}

fn strip_assign_type(ty: &Type) -> &Type {
    let ty = ty.strip_const();
    if let Type::Reference(inner) | Type::RvalueReference(inner) = ty {
        inner.strip_const()
    } else {
        ty
    }
}

pub(crate) fn decompose_pointer(mut ty: &Type) -> (Vec<bool>, &Type) {
    let mut levels = Vec::new();
    while let Type::Pointer(inner) = ty.strip_const() {
        levels.push(inner.is_const());
        ty = inner.strip_const();
    }
    (levels, ty)
}
