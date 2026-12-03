//! Compiler intrinsics for C++17 operation-validity and nothrow queries.

use super::template_deduce::{
    fill_default_template_args, parse_types_list, split_template_call_name,
};
use super::*;
use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::diagnostics::CompileError;
use crate::name::QualifiedName;

#[derive(Clone, Copy)]
enum TraitQuery {
    Constructible,
    NothrowConstructible,
    Assignable,
    NothrowAssignable,
    Destructible,
    NothrowDestructible,
    Swappable,
    NothrowSwappable,
    Copy,
    Move,
    NothrowCopy,
    NothrowMove,
    Convertible,
}

impl TraitQuery {
    fn from_name(base: &str) -> Option<Self> {
        match QualifiedName::new(base).plain() {
            "__cppbolt_is_constructible" => Some(Self::Constructible),
            "__cppbolt_is_nothrow_constructible" => Some(Self::NothrowConstructible),
            "__cppbolt_is_assignable" => Some(Self::Assignable),
            "__cppbolt_is_nothrow_assignable" => Some(Self::NothrowAssignable),
            "__cppbolt_is_destructible" => Some(Self::Destructible),
            "__cppbolt_is_nothrow_destructible" => Some(Self::NothrowDestructible),
            "__cppbolt_is_swappable" => Some(Self::Swappable),
            "__cppbolt_is_nothrow_swappable" => Some(Self::NothrowSwappable),
            "__cppbolt_is_copy_constructible" => Some(Self::Copy),
            "__cppbolt_is_move_constructible" => Some(Self::Move),
            "__cppbolt_is_nothrow_copy_constructible" => Some(Self::NothrowCopy),
            "__cppbolt_is_nothrow_move_constructible" => Some(Self::NothrowMove),
            "__cppbolt_is_convertible" => Some(Self::Convertible),
            _ => None,
        }
    }

    fn nothrow(self) -> bool {
        matches!(
            self,
            Self::NothrowConstructible
                | Self::NothrowAssignable
                | Self::NothrowDestructible
                | Self::NothrowCopy
                | Self::NothrowMove
                | Self::NothrowSwappable
        )
    }
}

impl Sema {
    /// Evaluates `__is_empty(T)` according to C++17 `[meta.unary.prop]`.
    pub(crate) fn is_empty_type(
        &self,
        ty: &Type,
        pos: (usize, usize),
    ) -> Result<bool, CompileError> {
        let Type::Struct(name) = ty.strip_const() else {
            return Ok(false);
        };
        let plain = QualifiedName::new(name).plain();
        if self.incomplete_structs.contains(name) || self.incomplete_structs.contains(plain) {
            return Err(CompileError::new(
                format!("invalid application of '__is_empty' to an incomplete type '{name}'"),
                pos.0,
                pos.1,
            ));
        }
        let Some(layout) = self
            .struct_layouts
            .get(name)
            .or_else(|| self.struct_layouts.get(&*plain))
        else {
            return Err(CompileError::new(
                format!("invalid application of '__is_empty' to an incomplete type '{name}'"),
                pos.0,
                pos.1,
            ));
        };
        Ok(layout.fields.is_empty() && !layout.has_vtable)
    }

    /// Replaces a type-trait call with a boolean literal during analysis.
    pub(super) fn try_type_trait_builtin(
        &self,
        name: &str,
        _pos: crate::ast::expr::ExprPos,
    ) -> Result<Option<Expr>, CompileError> {
        let Some((base, args)) = split_template_call_name(name) else {
            return Ok(None);
        };
        let Some(query) = TraitQuery::from_name(base) else {
            return Ok(None);
        };
        let types = self.parse_query_types(args);
        Ok(Some(Expr::BoolLiteral(self.query_value(query, &types))))
    }

    /// The same query for codegen, which sees calls in constant initializers.
    pub(crate) fn type_trait_builtin_value(&self, name: &str) -> Option<bool> {
        let (base, args) = split_template_call_name(name)?;
        let query = TraitQuery::from_name(base)?;
        let types = self.parse_query_types(args);
        Some(self.query_value(query, &types))
    }

    fn parse_query_types(&self, args: &str) -> Vec<Type> {
        let known: Vec<String> = self.class_templates.keys().cloned().collect();
        parse_types_list(args, &known).unwrap_or_default()
    }

    fn query_value(&self, query: TraitQuery, types: &[Type]) -> bool {
        let resolved: Vec<Type> = types.iter().map(|t| self.resolve_query_type(t)).collect();
        match query {
            TraitQuery::Copy => self.special_constructible(&resolved, true, false),
            TraitQuery::Move => self.special_constructible(&resolved, false, false),
            TraitQuery::NothrowCopy => self.special_constructible(&resolved, true, true),
            TraitQuery::NothrowMove => self.special_constructible(&resolved, false, true),
            TraitQuery::Constructible | TraitQuery::NothrowConstructible => {
                self.constructible(&resolved, query.nothrow())
            }
            TraitQuery::Assignable | TraitQuery::NothrowAssignable => {
                self.assignable(&resolved, query.nothrow())
            }
            TraitQuery::Destructible | TraitQuery::NothrowDestructible => {
                self.destructible(resolved.first(), query.nothrow())
            }
            TraitQuery::Swappable | TraitQuery::NothrowSwappable => {
                self.swappable(&resolved, query.nothrow())
            }
            TraitQuery::Convertible => self.convertible(&resolved),
        }
    }

    /// Codegen has only an immutable `Sema`, so default template arguments are
    /// filled from the registered class template without instantiating again.
    fn resolve_query_type(&self, ty: &Type) -> Type {
        match ty {
            Type::Reference(inner) => Type::Reference(Box::new(self.resolve_query_type(inner))),
            Type::RvalueReference(inner) => {
                Type::RvalueReference(Box::new(self.resolve_query_type(inner)))
            }
            Type::Const(inner) => Type::Const(Box::new(self.resolve_query_type(inner))),
            Type::TemplateInstance { name, args } => {
                let plain = QualifiedName::new(name).plain();
                let params = self
                    .class_templates
                    .get(name)
                    .or_else(|| self.class_templates.get(&*plain))
                    .or_else(|| self.class_templates.get(&format!("std::{plain}")));
                if let Some((_, params)) = params
                    && let Ok(effective) = fill_default_template_args(name, params, args, (0, 0))
                {
                    let canonical = effective
                        .iter()
                        .map(|a| a.to_c_type())
                        .collect::<Vec<_>>()
                        .join(", ");
                    for prefix in [
                        name,
                        &format!("std::{name}"),
                        plain,
                        &format!("std::{plain}"),
                    ] {
                        let inst = format!("{prefix}<{canonical}>");
                        if self.struct_layouts.contains_key(&inst) {
                            return Type::Struct(inst);
                        }
                    }
                }
                ty.clone()
            }
            _ => ty.clone(),
        }
    }

    fn special_constructible(&self, types: &[Type], copy: bool, nothrow: bool) -> bool {
        let Some(ty) = types.first() else {
            return false;
        };
        if matches!(ty, Type::Reference(_) | Type::RvalueReference(_)) {
            return true;
        }
        let Type::Struct(name) = ty.strip_const().strip_reference() else {
            return ty.is_scalar();
        };
        let arg = if copy {
            Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(name.clone())))))
        } else {
            Type::RvalueReference(Box::new(Type::Struct(name.clone())))
        };
        let Some(sig) = self.find_constructor_for(name, &[arg], None) else {
            return true;
        };
        if self.operation_unavailable(name, &sig) {
            return false;
        }
        !nothrow || self.sig_is_noexcept(&sig)
    }

    fn constructible(&self, types: &[Type], nothrow: bool) -> bool {
        let Some(target) = types.first() else {
            return false;
        };
        if matches!(target, Type::Reference(_) | Type::RvalueReference(_)) {
            return types.len() == 2
                && self
                    .score_reference_conversion(target, &types[1], None)
                    .is_ok();
        }
        if let Type::Struct(name) = target.strip_const() {
            let args = &types[1..];
            let Some(sig) = self.find_any_constructor(name, args) else {
                return args.is_empty();
            };
            return !self.operation_unavailable(name, &sig)
                && (!nothrow || self.sig_is_noexcept(&sig));
        }
        if matches!(target, Type::Void) || matches!(target, Type::Function { .. }) {
            return false;
        }
        if types.len() == 1 {
            return true;
        }
        types.len() == 2 && self.can_assign(target, &types[1])
    }

    fn assignable(&self, types: &[Type], nothrow: bool) -> bool {
        if types.len() != 2 {
            return false;
        }
        let target = &types[0];
        let source = &types[1];
        let stripped = target.strip_reference().strip_const();
        if let Type::Struct(name) = stripped {
            let sigs = self.find_method_overloads_in_class(name, "operator=", false);
            let mut best = None;
            let mut best_score = usize::MAX;
            for sig in sigs {
                let params = if sig.param_types.is_empty() {
                    &[][..]
                } else {
                    &sig.param_types[1..]
                };
                if let Ok(score) = self.score_arguments(params, std::slice::from_ref(source), None)
                    && score < best_score
                {
                    best_score = score;
                    best = Some(sig);
                }
            }
            return match best {
                Some(sig) => {
                    !self.operation_unavailable(name, &sig)
                        && (!nothrow || self.sig_is_noexcept(&sig))
                }
                None => {
                    let short = QualifiedName::new(name).class_short_name();
                    let same = matches!(source.strip_reference().strip_const(), Type::Struct(s)
                        if s.as_str() == name.as_str() || QualifiedName::new(s).class_short_name() == short);
                    if !same && !self.can_assign(target, source) {
                        return false;
                    }
                    !nothrow || self.implicit_assign_nothrow(name)
                }
            };
        }
        self.can_assign(target, source)
    }

    fn implicit_assign_nothrow(&self, class_name: &str) -> bool {
        let Some(layout) = self.struct_layouts.get(class_name) else {
            return true;
        };
        layout.fields.iter().all(|field| {
            let resolved = self.resolve_query_type(&field.ty);
            self.assignable(&[resolved.clone(), resolved], true)
        })
    }

    fn destructible(&self, ty: Option<&Type>, nothrow: bool) -> bool {
        let Some(ty) = ty else {
            return false;
        };
        if matches!(ty, Type::Void) || matches!(ty, Type::Function { .. }) {
            return false;
        }
        let Type::Struct(name) = ty.strip_reference().strip_const() else {
            return true;
        };
        let short = QualifiedName::new(name).class_short_name();
        let dtor = format!("~{}", short);
        let key = format!("{name}::~{dtor}");
        if self.deleted_functions.contains(&key)
            || self.deleted_functions.contains(&dtor)
            || self
                .struct_layouts
                .get(name)
                .is_some_and(|l| l.private_members.contains(&key))
        {
            return false;
        }
        let Some(sig) = self
            .functions
            .get(&format!("{name}::~{short}"))
            .and_then(|sigs| sigs.first())
        else {
            return true;
        };
        !nothrow || self.sig_is_noexcept(sig)
    }

    fn swappable(&self, types: &[Type], nothrow: bool) -> bool {
        if types.len() != 2 {
            return false;
        }
        let mut probe = self.clone();
        let mut candidates = probe.adl_candidates("swap", types);
        for key in ["swap", "std::swap"] {
            if let Some(ordinary) = probe.functions.get(key).cloned() {
                candidates.extend(ordinary);
            }
        }
        if let Ok(Some(sig)) = probe.try_resolve_function_template_call(
            "swap",
            types,
            &[],
            crate::ast::expr::ExprPos::new(0, 0),
        ) {
            candidates.push(sig);
        }
        candidates.dedup_by(|a, b| a.mangled_name == b.mangled_name);
        let mut best = None;
        let mut best_score = usize::MAX;
        for sig in candidates {
            if let Ok(score) = self.score_arguments(&sig.param_types, types, None)
                && score < best_score
            {
                best_score = score;
                best = Some(sig);
            }
        }
        match best {
            Some(sig) => {
                if !nothrow {
                    return true;
                }
                let generic =
                    sig.mangled_name.contains("swap<") || sig.mangled_name.starts_with("std::swap");
                let moves_ok = !generic
                    || types.iter().all(|ty| {
                        if !matches!(ty.strip_reference().strip_const(), Type::Struct(_)) {
                            return true;
                        }
                        let value = ty.strip_reference().strip_const().clone();
                        self.special_constructible(std::slice::from_ref(&value), false, true)
                            && self.assignable(
                                &[
                                    Type::Reference(Box::new(value.clone())),
                                    Type::RvalueReference(Box::new(value)),
                                ],
                                true,
                            )
                    });
                moves_ok && self.sig_is_noexcept(&sig)
            }
            None => false,
        }
    }

    fn operation_unavailable(&self, class_name: &str, sig: &crate::sema::FunctionSig) -> bool {
        let short = QualifiedName::new(class_name).class_short_name();
        let special_key = match sig.param_types.get(1) {
            Some(Type::Reference(inner)) if inner.is_const() => {
                Some(crate::name::copy_ctor_key(short))
            }
            Some(Type::RvalueReference(_)) => Some(crate::name::move_ctor_key(short)),
            _ => None,
        };
        self.deleted_functions.contains(&sig.mangled_name)
            || special_key
                .as_ref()
                .is_some_and(|key| self.deleted_functions.contains(key))
            || self
                .struct_layouts
                .get(class_name)
                .is_some_and(|l| l.private_members.contains(&sig.name))
            || self
                .struct_layouts
                .get(short)
                .is_some_and(|l| l.private_members.contains(&sig.name))
    }

    fn convertible(&self, types: &[Type]) -> bool {
        if types.len() != 2 {
            return false;
        }
        let (from, to) = (&types[0], &types[1]);
        if matches!(to, Type::Void) {
            return matches!(from, Type::Void);
        }
        if matches!(from, Type::Void)
            || matches!(to.strip_const(), Type::Function { .. } | Type::Array(_, _))
        {
            return false;
        }
        if matches!(to, Type::Reference(_) | Type::RvalueReference(_)) {
            return self.score_reference_conversion(to, from, None).is_ok();
        }
        if let Type::Struct(name) = to.strip_const() {
            let arg = [from.clone()];
            if let Some(sig) = self.find_any_constructor(name, &arg) {
                return !sig.is_explicit && !self.operation_unavailable(name, &sig);
            }
            if let Type::Struct(from_name) = from.strip_reference().strip_const() {
                let is_const = from.strip_reference().is_const();
                if self.find_conversion_to(from_name, to, is_const).is_some() {
                    return true;
                }
                return QualifiedName::new(from_name).matches(QualifiedName::new(name))
                    || self.struct_layouts.get(from_name).is_some_and(|l| {
                        l.base_offsets
                            .iter()
                            .any(|(b, _)| QualifiedName::new(b).matches(QualifiedName::new(name)))
                    });
            }
            return false;
        }
        if let Type::Struct(from_name) = from.strip_reference().strip_const() {
            let is_const = from.strip_reference().is_const();
            if self.find_conversion_to(from_name, to, is_const).is_some() {
                return true;
            }
        }
        self.can_assign(to, from)
    }

    fn find_any_constructor(&self, name: &str, args: &[Type]) -> Option<FunctionSig> {
        if let Some(sig) = self.find_constructor_for(name, args, None) {
            return Some(sig);
        }
        if !self.has_member_templates_for(name) {
            return None;
        }
        let mut probe = self.clone();
        let dummy_args = vec![Expr::BoolLiteral(false); args.len()];
        probe
            .try_instantiate_member_template_constructor(
                name,
                args,
                &dummy_args,
                ExprPos::new(0, 0),
            )
            .ok()
            .flatten()
    }

    pub(super) fn has_template_converting_ctor(&self, name: &str, arg_ty: &Type) -> bool {
        if self.in_converting_ctor_probe.get() || !self.has_member_templates_for(name) {
            return false;
        }
        let mut probe = self.clone();
        probe.in_converting_ctor_probe.set(true);
        let dummy = [Expr::BoolLiteral(false)];
        probe
            .try_instantiate_member_template_constructor(
                name,
                std::slice::from_ref(arg_ty),
                &dummy,
                ExprPos::new(0, 0),
            )
            .ok()
            .flatten()
            .is_some_and(|sig| !sig.is_explicit && !self.operation_unavailable(name, &sig))
    }
}
