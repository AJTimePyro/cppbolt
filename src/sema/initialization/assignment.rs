mod pointer;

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
            // Plain-name equality must not bridge `::ostream` and
            // `std::ostream` when both are registered classes.
            let both_registered = self.struct_order.iter().any(|c| c == s1)
                && self.struct_order.iter().any(|c| c == s2);
            let p1 = QualifiedName::new(s1).plain();
            let p2 = QualifiedName::new(s2).plain();
            s1 == s2
                || (!both_registered && p1 == p2)
                || self.base_conversion_ok(s2, s1)
                || self.base_conversion_ok(p2.as_ref(), p1.as_ref())
        } else {
            false
        }
    }

    pub(in crate::sema) fn is_const_array(ty: &Type) -> bool {
        let mut cur = ty;
        loop {
            match cur {
                Type::Const(_) => return true,
                Type::Array(inner, _)
                | Type::Aligned(inner, _)
                | Type::AlignedToType(inner, _)
                | Type::DependentAlignas(inner, _) => cur = inner,
                _ => return false,
            }
        }
    }

    /// Checks array lvalue-reference binding where cv-qualification lives on
    /// the element type and arrays remain invariant ([dcl.array]/1, [dcl.init.ref]/4).
    pub(in crate::sema) fn can_bind_array_reference(
        &self,
        target: &Type,
        value: &Type,
        expr: Option<&Expr>,
    ) -> Option<bool> {
        if !matches!(target.strip_const(), Type::Array(..)) {
            return None;
        }
        if !Self::is_const_array(target) {
            if value.is_rvalue_reference() && !expr.is_some_and(Expr::is_lvalue) {
                return Some(false);
            }
            if let Some(e) = expr
                && !value.is_reference()
                && !e.is_lvalue()
            {
                return Some(false);
            }
        }
        Some(Self::array_ref_types_compatible(
            target,
            value.strip_reference(),
            false,
            false,
        ))
    }

    fn array_ref_types_compatible(
        target: &Type,
        source: &Type,
        target_const: bool,
        source_const: bool,
    ) -> bool {
        let target_const = target_const || target.is_const_ignoring_align();
        let source_const = source_const || source.is_const_ignoring_align();
        match (target.strip_const(), source.strip_const()) {
            (Type::Array(t_elem, t_len), Type::Array(s_elem, s_len)) if t_len == s_len => {
                Self::array_ref_types_compatible(t_elem, s_elem, target_const, source_const)
            }
            _ if source_const && !target_const => false,
            (Type::Struct(s1), Type::Struct(s2)) => {
                QualifiedName::new(s1).matches(QualifiedName::new(s2))
            }
            (t_base, s_base) => t_base == s_base,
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
            if let Some(ok) = self.can_bind_array_reference(inner, value, expr) {
                return Some(ok);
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

    /// Conversion viability for assignment expressions, where an assignment
    /// operator may serve as the converting function. `nullptr` converts to
    /// `bool` only in direct-initialization ([conv.bool]/1), so that case is
    /// narrowed here. Initialization contexts use `can_copy_init_assign`.
    pub fn can_copy_assign(&self, target: &Type, value: &Type, expr: Option<&Expr>) -> bool {
        if matches!(value.strip_reference().strip_const(), Type::Nullptr)
            && matches!(strip_assign_type(target), Type::Bool)
        {
            return false;
        }
        self.can_assign_expr_allow(target, value, expr, true)
    }

    /// Copy-initialization viability: only a converting constructor (or a
    /// standard conversion) can convert, never an assignment operator, so
    /// `std::string s = some_enum;` stays ill-formed even though
    /// `s = some_enum;` converts through `operator=(char)`.
    pub fn can_copy_init_assign(&self, target: &Type, value: &Type, expr: Option<&Expr>) -> bool {
        if matches!(value.strip_reference().strip_const(), Type::Nullptr)
            && matches!(strip_assign_type(target), Type::Bool)
        {
            return false;
        }
        self.can_assign_expr_allow(target, value, expr, false)
    }

    pub fn can_assign_expr(&self, target: &Type, value: &Type, expr: Option<&Expr>) -> bool {
        self.can_assign_expr_allow(target, value, expr, true)
    }

    fn can_assign_with(&self, target: &Type, value: &Type, allow_assign_op: bool) -> bool {
        self.can_assign_expr_allow(target, value, None, allow_assign_op)
    }

    fn can_assign_expr_allow(
        &self,
        target: &Type,
        value: &Type,
        expr: Option<&Expr>,
        allow_assign_op: bool,
    ) -> bool {
        if let Some(ok) = self.can_assign_reference(target, value, expr) {
            return ok;
        }
        let is_lvalue_val = expr.is_some_and(Expr::is_lvalue) || value.is_lvalue_reference();
        let (target, value) = (strip_assign_type(target), strip_assign_type(value));
        if target == value {
            return !(matches!(target.strip_const(), Type::Struct(s) if self.is_move_only_struct(s))
                && (expr.is_none() || is_lvalue_val));
        }
        if value == &Type::Void
            && let Some(e) = expr
            && let Some(ok) = self.can_assign_init_list(target, e, allow_assign_op)
        {
            return ok;
        }
        if matches!(target.strip_const(), Type::Nullptr)
            && expr.is_some_and(Self::is_null_pointer_constant)
        {
            return true;
        }
        if matches!(value.strip_const(), Type::Nullptr) {
            let t = target.strip_const();
            if t.is_pointer() || matches!(t, Type::MemberPointer { .. } | Type::Bool) {
                return true;
            }
            if !matches!(t, Type::Struct(_)) {
                return false;
            }
        }
        if matches!(value, Type::Enum(e) if self.scoped_enums.contains(&e.name))
            || matches!(target, Type::Enum(e) if self.scoped_enums.contains(&e.name))
        {
            return false;
        }
        if let Type::Enum(t) = target.strip_const() {
            return matches!(value.strip_reference().strip_const(), Type::Enum(v) if t == v);
        }
        if self.struct_assignable(target, value, allow_assign_op) {
            return true;
        }
        if let Type::Struct(sname) = value.strip_reference().strip_const()
            && self
                .find_conversion_to(sname, target, value.strip_reference().is_const())
                .is_some()
        {
            return true;
        }
        let is_arith = |t: &Type| t.is_integer() || t.is_floating();
        if (is_arith(target) && is_arith(value))
            || self.pointer_assignable(target, value, expr)
            || self.member_pointer_assignable(target, value, expr)
        {
            return true;
        }
        matches!(
            (target, value),
            (Type::Reference(t_in), Type::Reference(v_in))
                if matches!(
                    (t_in.strip_const(), v_in.strip_const()),
                    (Type::Struct(base), Type::Struct(derived))
                        if self.base_conversion_ok(derived, base)
                )
        )
    }

    fn can_assign_init_list(
        &self,
        target: &Type,
        expr: &Expr,
        allow_assign_op: bool,
    ) -> Option<bool> {
        match (target.strip_const(), expr) {
            (
                Type::Struct(_) | Type::Array(_, _),
                Expr::InitializerList { .. } | Expr::TypedInitList { .. },
            ) => Some(true),
            (t, Expr::InitializerList { elements, .. })
                if !matches!(t, Type::Void) && elements.is_empty() =>
            {
                Some(true)
            }
            (t, Expr::InitializerList { elements, .. })
                if !matches!(t, Type::Void) && elements.len() == 1 =>
            {
                let mut probe = self.clone();
                probe.speculating = true;
                let mut elem = elements[0].clone();
                let Ok(elem_ty) = probe.analyze_expr(&mut elem) else {
                    return Some(false);
                };
                if probe
                    .check_narrowing(&elem, &elem_ty, target, elem.pos())
                    .is_err()
                {
                    return Some(false);
                }
                Some(probe.can_assign_expr_allow(target, &elem_ty, Some(&elem), allow_assign_op))
            }
            _ => None,
        }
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

    fn struct_assignable(&self, target: &Type, value: &Type, allow_assign_op: bool) -> bool {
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
        let result = self.struct_assignable_inner(target, value, allow_assign_op);
        ACTIVE_ASSIGN_CHECKS.with(|set| set.borrow_mut().remove(&key));
        result
    }

    fn struct_assignable_inner(&self, target: &Type, value: &Type, allow_assign_op: bool) -> bool {
        if let (Type::Struct(t), Type::Struct(v)) = (target, value) {
            let (st, sv) = (QualifiedName::new(t).plain(), QualifiedName::new(v).plain());
            if t == v
                || st == sv
                || self.base_conversion_ok(v, t)
                || self.base_conversion_ok(sv, st)
            {
                return true;
            }
        }
        if allow_assign_op
            && let Type::Struct(sname) = target.strip_const()
            && self.has_scalar_assign_op(sname, value)
        {
            return true;
        }
        let Type::Struct(sname) = target else {
            return false;
        };
        let short = QualifiedName::new(sname).class_short_name();
        let plain = QualifiedName::new(sname).plain();
        // Try both qualified and plain spellings for std-declared classes.
        let candidates = [
            format!("{sname}::{short}"),
            format!("std::{short}::{short}"),
            format!("{short}::{short}"),
            format!("std::{sname}::{short}"),
            format!("{plain}::{short}"),
        ];
        candidates
            .iter()
            .filter_map(|q| self.functions.get(q))
            .flatten()
            .any(|sig| self.is_converting_ctor_for(sig, target, value, allow_assign_op))
    }

    fn has_scalar_assign_op(&self, sname: &str, value: &Type) -> bool {
        let short = QualifiedName::new(sname).class_short_name();
        [format!("{sname}::operator="), format!("{short}::operator=")]
            .iter()
            .filter_map(|q| self.functions.get(q))
            .flatten()
            .any(|sig| {
                sig.param_types.len() == 2
                    && !matches!(
                        sig.param_types[1].strip_reference().strip_const(),
                        Type::Struct(_)
                    )
                    && self.can_assign(&sig.param_types[1], value)
            })
    }

    fn is_converting_ctor_for(
        &self,
        sig: &FunctionSig,
        target: &Type,
        value: &Type,
        allow_assign_op: bool,
    ) -> bool {
        // Explicit constructors cannot be used in implicit conversions ([over.match.conv]).
        if sig.is_explicit || sig.param_types.len() < 2 {
            return false;
        }
        let params = &sig.param_types[1..];
        let trailing_defaulted = sig.default_args.len() == sig.param_types.len()
            && sig
                .default_args
                .get(2..)
                .is_some_and(|ds| ds.iter().all(Option::is_some));
        if params.len() != 1 && !trailing_defaulted {
            return false;
        }
        let p = &params[0];
        let p_clean = p.strip_reference().strip_const();
        let target_clean = target.strip_reference().strip_const();
        let same_class = match (p_clean, target_clean) {
            (Type::Struct(ps), Type::Struct(ts)) => {
                QualifiedName::new(ps).matches(QualifiedName::new(ts))
            }
            _ => p_clean == target_clean,
        };
        !same_class && self.can_assign_with(p, value, allow_assign_op)
    }

    /// Finds a non-explicit conversion operator from a struct to `target_ty`.
    pub fn find_conversion_to(
        &self,
        sname: &str,
        target_ty: &Type,
        is_const: bool,
    ) -> Option<FunctionSig> {
        for conv_name in conversion_name_candidates(target_ty) {
            if let Some(sig) = self.find_method_in_class_for_receiver(sname, &conv_name, is_const)
                && !sig.is_explicit
            {
                return Some(sig);
            }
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

    /// Wraps an expression in a user-defined conversion call node, first
    /// instantiating the conversion body: the wrapped node is created after
    /// member-call analysis, so nothing else requests the instantiation and
    /// codegen would not find the method.
    pub fn wrap_conversion_call(
        &mut self,
        expr: &mut Expr,
        sig: &FunctionSig,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        self.instantiate_pending_method(&sig.mangled_name)?;
        let old = std::mem::replace(expr, Expr::BoolLiteral(false));
        *expr = Expr::Call {
            callee: Box::new(Expr::MemberAccess {
                object: Box::new(old),
                member: sig.name.clone(),
                is_arrow: false,
                pos,
            }),
            args: vec![],
            pos,
            dependent: false,
        };
        Ok(())
    }
}

/// Conversion-operator names to try for `target_ty`: the full type name,
/// then with trailing template arguments dropped one at a time. A
/// conversion declared with defaulted trailing arguments (e.g.
/// `operator basic_string_view<CharT>`) registers under the short spelling
/// while the target type carries the filled-in defaults.
pub(in crate::sema) fn conversion_name_candidates(target_ty: &Type) -> Vec<String> {
    let full = target_ty.to_c_type();
    let mut names = vec![format!("operator {full}")];
    // Conversion operators declared in namespace std register with the
    // std:: prefix even when the lookup type is written unqualified.
    if !full.starts_with("std::") {
        names.push(format!("operator std::{full}"));
    }
    let (Some(open), true) = (full.find('<'), full.ends_with('>')) else {
        return names;
    };
    let inner = &full[open + 1..full.len() - 1];
    let mut args: Vec<&str> = Vec::new();
    // Signed: `Wrapper<int>::Inner<double>` closes an earlier template
    // before opening the nested one, so depth goes negative there.
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, c) in inner.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                args.push(inner[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(inner[start..].trim());
    while args.len() > 1 {
        args.pop();
        names.push(format!("operator {}<{}>", &full[..open], args.join(", ")));
        if !full[..open].contains("::") {
            names.push(format!(
                "operator std::{}<{}>",
                &full[..open],
                args.join(", ")
            ));
        }
    }
    names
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
