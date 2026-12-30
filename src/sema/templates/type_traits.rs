//! Compiler intrinsics for C++17 operation-validity and nothrow queries.

use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::name::QualifiedName;
use crate::sema::templates::deduction::arguments::{
    fill_default_template_args, parse_types_list, split_template_call_name,
};
use crate::sema::*;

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
    IsEnum,
    IsFinal,
    StandardLayout,
    TriviallyCopyable,
    TriviallyDefaultConstructible,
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
            "__cppbolt_is_enum" => Some(Self::IsEnum),
            "__cppbolt_is_final" => Some(Self::IsFinal),
            "__cppbolt_is_standard_layout" => Some(Self::StandardLayout),
            "__cppbolt_is_trivially_copyable" => Some(Self::TriviallyCopyable),
            "__cppbolt_is_trivially_default_constructible" => {
                Some(Self::TriviallyDefaultConstructible)
            }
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
    pub(in crate::sema) fn is_trait_query(name: &str) -> bool {
        split_template_call_name(name)
            .and_then(|(base, _)| TraitQuery::from_name(base))
            .is_some()
    }

    pub(in crate::sema) fn complete_trait_query_types(
        &mut self,
        name: &str,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let Some((base, args)) = split_template_call_name(name) else {
            return Ok(());
        };
        let Some(query) = TraitQuery::from_name(base) else {
            return Ok(());
        };
        let needs_ref_target = matches!(
            query,
            TraitQuery::Assignable
                | TraitQuery::NothrowAssignable
                | TraitQuery::Swappable
                | TraitQuery::NothrowSwappable
        );
        for mut obj in self.parse_query_types(args) {
            if obj.is_reference() {
                if !needs_ref_target {
                    continue;
                }
                obj = obj.strip_reference().clone();
            }
            if let Err(err) = self.resolve_and_instantiate_type(&mut obj, pos.0, pos.1)
                && err.kind != crate::diagnostics::ErrorKind::IncompleteType
            {
                return Err(err);
            }
            if let Err(err) = self.complete_object_type(&mut obj, pos.0, pos.1)
                && err.kind != crate::diagnostics::ErrorKind::IncompleteType
            {
                return Err(err);
            }
        }
        Ok(())
    }

    pub(crate) fn type_trait_builtin_value(&self, name: &str) -> Option<bool> {
        let (base, args) = split_template_call_name(name)?;
        let query = TraitQuery::from_name(base)?;
        let types = self.parse_query_types(args);
        Some(self.query_value(query, &types))
    }

    pub(crate) fn parse_query_types(&self, args: &str) -> Vec<Type> {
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
            TraitQuery::IsEnum => resolved.first().is_some_and(|ty| self.is_enum_type(ty)),
            TraitQuery::IsFinal => resolved
                .first()
                .and_then(|ty| match ty.strip_const().strip_reference() {
                    Type::Struct(name) => self
                        .struct_layouts
                        .get(name)
                        .or_else(|| self.struct_layouts.get(QualifiedName::new(name).plain())),
                    _ => None,
                })
                .is_some_and(|layout| layout.is_final),
            TraitQuery::StandardLayout => resolved
                .first()
                .is_some_and(|ty| self.trait_is_standard_layout(ty, 0)),
            TraitQuery::TriviallyCopyable => resolved
                .first()
                .is_some_and(|ty| self.trait_is_trivially_copyable(ty, 0)),
            TraitQuery::TriviallyDefaultConstructible => resolved
                .first()
                .is_some_and(|ty| self.trait_is_trivially_default_constructible(ty, 0)),
        }
    }

    /// Whether `source` (ignoring references and const) is the same
    /// enumeration as an Enum `target`.
    fn same_enum(target: &Type, source: &Type) -> bool {
        matches!(target.strip_const(), Type::Enum(_))
            && target.strip_const() == source.strip_reference().strip_const()
    }

    /// Named enum types arrive as `Type::Struct` from the type-list parser,
    /// so the registered enum names are consulted as well.
    fn is_enum_type(&self, ty: &Type) -> bool {
        match ty.strip_const().strip_reference() {
            Type::Enum(_) => true,
            Type::Struct(name) => self
                .canonical_enum_names()
                .into_iter()
                .any(|enum_name| QualifiedName::new(name).matches(QualifiedName::new(enum_name))),
            _ => false,
        }
    }

    fn trait_layout(&self, name: &str) -> Option<StructLayout> {
        self.struct_layouts
            .get(name)
            .or_else(|| self.struct_layouts.get(QualifiedName::new(name).plain()))
            .cloned()
    }

    /// Constructor signatures registered for `name`, across the spellings
    /// concrete and template-primary registrations use.
    fn special_member_sigs(&self, name: &str) -> Vec<FunctionSig> {
        let short = QualifiedName::new(name).class_short_name();
        let mut sigs = Vec::new();
        for key in [
            format!("{name}::{short}"),
            format!("std::{short}::{short}"),
            format!("{short}::{short}"),
            format!("{name}::operator="),
            format!("std::{short}::operator="),
            format!("{short}::operator="),
        ] {
            if let Some(registered) = self.functions.get(&key) {
                for sig in registered {
                    if !sigs
                        .iter()
                        .any(|s: &FunctionSig| s.mangled_name == sig.mangled_name)
                    {
                        sigs.push(sig.clone());
                    }
                }
            }
        }
        sigs
    }

    fn has_user_provided_member(&self, name: &str, pred: impl Fn(&FunctionSig) -> bool) -> bool {
        self.special_member_sigs(name)
            .iter()
            .any(|sig| pred(sig) && !sig.qualifiers.is_implicit && !sig.qualifiers.is_defaulted)
    }

    fn same_class_param(sig: &FunctionSig, name: &str, rvalue_ref: bool) -> bool {
        sig.param_types.len() == 2
            && (if rvalue_ref {
                sig.param_types[1].is_rvalue_reference()
            } else {
                sig.param_types[1].is_lvalue_reference()
            })
            && matches!(
                sig.param_types[1].deref_type().map(|t| t.strip_const()),
                Some(Type::Struct(p)) if QualifiedName::new(p).matches(QualifiedName::new(name))
            )
    }

    fn has_user_provided_dtor(&self, name: &str) -> bool {
        let short = QualifiedName::new(name).class_short_name();
        let base = short.split('<').next().unwrap_or(short);
        for member in [format!("~{base}"), format!("~{short}")] {
            for sig in self.find_method_overloads_in_class(name, &member, false) {
                if !sig.qualifiers.is_implicit && !sig.qualifiers.is_defaulted {
                    return true;
                }
            }
        }
        false
    }

    fn trait_is_standard_layout(&self, ty: &Type, depth: usize) -> bool {
        if depth > 32 {
            return false;
        }
        if self.is_enum_type(ty) {
            return true;
        }
        match ty.strip_const() {
            Type::Reference(_)
            | Type::RvalueReference(_)
            | Type::Function { .. }
            | Type::BoundMemberFunction { .. }
            | Type::Void
            | Type::Auto
            | Type::DecltypeAuto => false,
            Type::Array(elem, _) | Type::DependentArray(elem, _) => {
                self.trait_is_standard_layout(elem, depth + 1)
            }
            Type::TemplateInstance { .. } => {
                let resolved = self.resolve_query_type(ty);
                self.trait_is_standard_layout(&resolved, depth + 1)
            }
            Type::Struct(name) => {
                let Some(layout) = self.trait_layout(name) else {
                    return false;
                };
                if layout.has_vtable {
                    return false;
                }
                for base in &layout.base_classes {
                    if !self.trait_is_standard_layout(&Type::Struct(base.clone()), depth + 1) {
                        return false;
                    }
                }
                // Layout fields list base subobjects first, then own members.
                let inherited: usize = layout
                    .base_classes
                    .iter()
                    .map(|b| self.trait_layout(b).map_or(0, |l| l.fields.len()))
                    .sum();
                let own_fields: &[StructField] = if layout.fields.len() >= inherited {
                    &layout.fields[inherited..]
                } else {
                    &layout.fields
                };
                // Non-static data members may be declared in only one class of
                // the hierarchy: the most derived class, or a single base.
                let bases_with_members = layout
                    .base_classes
                    .iter()
                    .filter(|b| self.trait_layout(b).is_some_and(|l| !l.fields.is_empty()))
                    .count();
                if own_fields.is_empty() {
                    if bases_with_members > 1 {
                        return false;
                    }
                } else if bases_with_members > 0 {
                    return false;
                }
                for f in own_fields {
                    if let Type::Struct(s) = f.ty.strip_const()
                        && layout
                            .base_classes
                            .iter()
                            .any(|b| QualifiedName::new(s).matches(QualifiedName::new(b)))
                    {
                        return false;
                    }
                }
                let access = |f: &StructField| {
                    if layout.protected_members.contains(&f.name) {
                        1
                    } else if layout.private_members.contains(&f.name) {
                        0
                    } else {
                        2
                    }
                };
                if own_fields
                    .windows(2)
                    .any(|w| access(&w[0]) != access(&w[1]))
                {
                    return false;
                }
                own_fields
                    .iter()
                    .all(|f| self.trait_is_standard_layout(&f.ty, depth + 1))
            }
            _ => ty.strip_const().is_scalar(),
        }
    }

    fn trait_is_trivially_copyable(&self, ty: &Type, depth: usize) -> bool {
        if depth > 32 {
            return false;
        }
        if self.is_enum_type(ty) {
            return true;
        }
        match ty.strip_const() {
            Type::Reference(_)
            | Type::RvalueReference(_)
            | Type::Function { .. }
            | Type::BoundMemberFunction { .. }
            | Type::Void
            | Type::Auto
            | Type::DecltypeAuto => false,
            Type::Array(elem, _) | Type::DependentArray(elem, _) => {
                self.trait_is_trivially_copyable(elem, depth + 1)
            }
            Type::TemplateInstance { .. } => {
                let resolved = self.resolve_query_type(ty);
                self.trait_is_trivially_copyable(&resolved, depth + 1)
            }
            Type::Struct(name) => {
                let Some(layout) = self.trait_layout(name) else {
                    return false;
                };
                if layout.has_vtable {
                    return false;
                }
                if self
                    .has_user_provided_member(name, |sig| Self::same_class_param(sig, name, false))
                {
                    return false;
                }
                if self.has_user_provided_member(name, |sig| {
                    sig.name == "operator=" && Self::same_class_param(sig, name, false)
                }) {
                    return false;
                }
                // A user-declared move operation suppresses the implicit copy
                // operations, so the class has no trivial copy at all.
                if self
                    .has_user_provided_member(name, |sig| Self::same_class_param(sig, name, true))
                {
                    return false;
                }
                if self.has_user_provided_dtor(name) {
                    return false;
                }
                layout
                    .base_classes
                    .iter()
                    .all(|b| self.trait_is_trivially_copyable(&Type::Struct(b.clone()), depth + 1))
                    && layout
                        .fields
                        .iter()
                        .all(|f| self.trait_is_trivially_copyable(&f.ty, depth + 1))
            }
            _ => ty.strip_const().is_scalar(),
        }
    }

    fn trait_is_trivially_default_constructible(&self, ty: &Type, depth: usize) -> bool {
        if depth > 32 {
            return false;
        }
        if self.is_enum_type(ty) {
            return true;
        }
        match ty.strip_const() {
            Type::Reference(_)
            | Type::RvalueReference(_)
            | Type::Function { .. }
            | Type::BoundMemberFunction { .. }
            | Type::Void
            | Type::Auto
            | Type::DecltypeAuto => false,
            Type::Array(elem, _) | Type::DependentArray(elem, _) => {
                self.trait_is_trivially_default_constructible(elem, depth + 1)
            }
            Type::TemplateInstance { .. } => {
                let resolved = self.resolve_query_type(ty);
                self.trait_is_trivially_default_constructible(&resolved, depth + 1)
            }
            Type::Struct(name) => {
                let Some(layout) = self.trait_layout(name) else {
                    return false;
                };
                if layout.has_vtable {
                    return false;
                }
                match self.find_any_constructor(name, &[]) {
                    Some(sig) => {
                        if sig.qualifiers.is_deleted
                            || self.deleted_functions.contains(&sig.mangled_name)
                            || (!sig.qualifiers.is_implicit && !sig.qualifiers.is_defaulted)
                        {
                            return false;
                        }
                    }
                    None => {
                        if layout.has_user_declared_constructors {
                            return false;
                        }
                    }
                }
                layout.base_classes.iter().all(|b| {
                    self.trait_is_trivially_default_constructible(
                        &Type::Struct(b.clone()),
                        depth + 1,
                    )
                }) && layout.fields.iter().all(|f| {
                    // shortcut: any default member initializer counts as
                    // value-initialization; C++17 also requires it to be a
                    // constant expression, which is not checked here.
                    f.default_init.is_some()
                        || self.trait_is_trivially_default_constructible(&f.ty, depth + 1)
                })
            }
            _ => ty.strip_const().is_scalar(),
        }
    }

    pub(crate) fn resolve_query_type(&self, ty: &Type) -> Type {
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
            // Named enums arrive as Struct from the type-list parser; map
            // them through the enum registry so the integral gates (and
            // the scoped-enum gate) in assignment see an Enum.
            Type::Struct(name) => {
                let plain = QualifiedName::new(name).plain();
                match self
                    .enum_types
                    .get(name)
                    .or_else(|| self.enum_types.get(plain))
                {
                    Some(canonical) => self.enum_type(canonical),
                    None => ty.clone(),
                }
            }
            _ => ty.clone(),
        }
    }

    fn special_constructible(&self, types: &[Type], copy: bool, nothrow: bool) -> bool {
        let Some(ty) = types.first() else {
            return false;
        };
        if ty.is_reference() {
            return !copy || ty.is_lvalue_reference();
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
            return if copy {
                !crate::sema::type_copy_blocked(self, ty, 0)
            } else {
                !crate::sema::type_move_blocked(self, ty, 0)
            };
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
                // No viable constructor: an implicit default constructor
                // exists only when the class declares no constructors at
                // all (and no base/field blocks it).
                if !args.is_empty() {
                    return false;
                }
                let qname = QualifiedName::new(name);
                let short = qname.class_short_name();
                let alternate = qname.alternate();
                let has_declared_ctor = [
                    format!("{name}::{short}"),
                    format!("{name}::{name}"),
                    format!("{alternate}::{short}"),
                    format!("{alternate}::{alternate}"),
                ]
                .iter()
                .any(|k| self.functions.get(k).is_some_and(|sigs| !sigs.is_empty()));
                return !has_declared_ctor && !crate::sema::default_ctor_blocked(self, name, 0);
            };
            return !self.operation_unavailable(name, &sig)
                && (!nothrow || self.sig_is_noexcept(&sig));
        }
        if matches!(target, Type::Void) || matches!(target, Type::Function { .. }) {
            return false;
        }
        if matches!(target.strip_const(), Type::Enum(_)) {
            return types.len() == 1 || (types.len() == 2 && Self::same_enum(target, &types[1]));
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
        let is_const = target.strip_reference().is_const();
        if let Type::Struct(name) = stripped {
            let same_class = |ty: &Type| {
                matches!(ty.strip_reference().strip_const(), Type::Struct(s)
                    if QualifiedName::new(s).matches(QualifiedName::new(name)))
            };
            let sigs = self.find_method_overloads_in_class(name, "operator=", false);
            let mut best = None;
            let mut best_score = usize::MAX;
            for sig in &sigs {
                if is_const && !sig.qualifiers.is_const
                    || sig.ref_qualifier == RefQualifier::LValue && !target.is_lvalue_reference()
                    || sig.ref_qualifier == RefQualifier::RValue && target.is_lvalue_reference()
                {
                    continue;
                }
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
                    !self.operation_unavailable(name, sig)
                        && (!nothrow || self.sig_is_noexcept(sig))
                }
                None => {
                    !is_const
                        && !sigs
                            .iter()
                            .any(|sig| sig.param_types.get(1).is_some_and(same_class))
                        && (same_class(source)
                            || self.convertible(&[source.clone(), stripped.clone()]))
                        && (!nothrow || self.implicit_assign_nothrow(name))
                }
            };
        }
        if matches!(stripped, Type::Enum(_)) {
            return !is_const && target.is_lvalue_reference() && Self::same_enum(stripped, source);
        }
        !is_const
            && target.is_lvalue_reference()
            && stripped.is_scalar()
            && self.can_copy_assign(stripped, source, None)
    }

    fn implicit_assign_nothrow(&self, class_name: &str) -> bool {
        let Some(layout) = self.struct_layouts.get(class_name) else {
            return true;
        };
        layout.fields.iter().all(|field| {
            let resolved = self.resolve_query_type(&field.ty);
            self.assignable(
                &[Type::Reference(Box::new(resolved.clone())), resolved],
                true,
            )
        })
    }

    fn destructible(&self, ty: Option<&Type>, nothrow: bool) -> bool {
        let Some(ty) = ty else {
            return false;
        };
        if ty.is_reference() {
            return true;
        }
        let name = match ty.strip_const() {
            Type::Void
            | Type::Function { .. }
            | Type::Array(_, crate::ast::types::UNBOUNDED_ARRAY) => return false,
            Type::Array(element, _) => return self.destructible(Some(element), nothrow),
            Type::Struct(name) => name,
            _ => return true,
        };
        let short = QualifiedName::new(name).class_short_name();
        let dtor = format!("~{short}");
        let key = format!("{name}::{dtor}");
        if self.deleted_functions.contains(&key)
            || self.struct_layouts.get(name).is_some_and(|l| {
                l.private_members.contains(&dtor) || l.private_members.contains(&key)
            })
        {
            return false;
        }
        let Some(sig) = self.functions.get(&key).and_then(|sigs| sigs.first()) else {
            return true;
        };
        !sig.qualifiers.is_deleted
            && !self.deleted_functions.contains(&sig.mangled_name)
            && (!nothrow || self.sig_is_noexcept(sig))
    }

    fn swappable(&self, types: &[Type], nothrow: bool) -> bool {
        if types.iter().any(|ty| {
            matches!(
                ty.strip_reference().strip_const(),
                Type::Void | Type::Function { .. }
            )
        }) {
            return false;
        }
        if let [ty] = types {
            let ty = ty.strip_reference();
            let reference = Type::Reference(Box::new(ty.clone()));
            return self.swappable_one_way(&[reference.clone(), reference], nothrow);
        }
        let [left, right] = types else {
            return false;
        };
        self.swappable_one_way(types, nothrow)
            && (left == right || self.swappable_one_way(&[right.clone(), left.clone()], nothrow))
    }

    fn swappable_one_way(&self, types: &[Type], nothrow: bool) -> bool {
        let mut probe = self.clone();
        // `using std::swap; swap(a, b);` sees ADL candidates plus the std
        // overloads, never the enclosing class's members.
        let mut candidates = probe.adl_candidates("swap", types);
        if let Ok(Some(sig)) = probe.try_resolve_function_template_call(
            "std::swap",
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
                probe.sig_is_noexcept(&sig)
            }
            None => false,
        }
    }

    pub(in crate::sema) fn operation_unavailable(
        &self,
        class_name: &str,
        sig: &crate::sema::FunctionSig,
    ) -> bool {
        let short = QualifiedName::new(class_name).class_short_name();
        let special_key = match sig
            .param_types
            .get(1)
            .filter(|_| !sig.name.starts_with("operator"))
        {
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
        if matches!(to.strip_const(), Type::Void) {
            return matches!(from.strip_const(), Type::Void);
        }
        if matches!(from.strip_const(), Type::Void)
            || matches!(to.strip_const(), Type::Function { .. } | Type::Array(_, _))
        {
            return false;
        }
        if matches!(to, Type::Reference(_) | Type::RvalueReference(_)) {
            return self.score_reference_conversion(to, from, None).is_ok();
        }
        // An enumeration converts only from itself; integral-to-enum is
        // not a standard conversion even though both are integral.
        if matches!(to.strip_const(), Type::Enum(_)) {
            return Self::same_enum(to, from);
        }
        if let Type::Struct(name) = to.strip_const() {
            // Copy-initialization semantics: the converting constructor
            // (if any) is the one user-defined conversion, so its parameter
            // must be reachable from `from` by a standard conversion alone.
            // Merely being callable with `from` (find_any_constructor)
            // conflates this with direct-init and accepts a second user
            // conversion through the parameter (e.g. `Src` -> `B<int>` ->
            // `A`, or `Conv` -> `int` -> `ToInt`).
            if self.has_standard_ctor_param(name, from) {
                return true;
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
        self.can_copy_init_assign(to, from, None)
    }

    /// Whether `name` has a non-explicit, available constructor whose
    /// first parameter is reachable from `from` by a standard conversion
    /// alone (identity, derived-to-base, arithmetic, qualification).
    /// Member-template constructors are probed through
    /// `find_any_constructor`, whose substituted parameter is then held
    /// to the same standard-conversion requirement.
    fn has_standard_ctor_param(&self, name: &str, from: &Type) -> bool {
        fn standard(from: &Sema, from_ty: &Type, param_ty: &Type) -> bool {
            let f = from_ty.strip_reference().strip_const();
            let p = param_ty.strip_reference().strip_const();
            if f == p {
                return true;
            }
            if let (Type::Struct(fs), Type::Struct(ps)) = (f, p) {
                return QualifiedName::new(fs).matches(QualifiedName::new(ps))
                    || from.is_subclass(fs, ps);
            }
            !(matches!(f, Type::Struct(_)) || matches!(p, Type::Struct(_)))
                && !matches!(p, Type::Enum(_))
                && (f.is_integer() || f.is_floating() || matches!(f, Type::Bool))
                && (p.is_integer() || p.is_floating() || matches!(p, Type::Bool))
        }
        let usable = |sig: &crate::sema::FunctionSig| {
            !sig.is_explicit
                && !self.operation_unavailable(name, sig)
                && sig.param_types.len() >= 2
                // Callable with the single `from` argument: every trailing
                // parameter needs a default.
                && sig
                    .param_types
                    .iter()
                    .enumerate()
                    .skip(2)
                    .all(|(i, _)| matches!(sig.default_args.get(i), Some(Some(_))))
                && sig
                    .param_types
                    .get(1)
                    .is_some_and(|p| standard(self, from, p))
        };
        let qname = QualifiedName::new(name);
        let short = qname.class_short_name();
        let alternate = qname.alternate();
        for key in [
            format!("{name}::{short}"),
            format!("{name}::{name}"),
            format!("{alternate}::{short}"),
            format!("{alternate}::{alternate}"),
        ] {
            if let Some(sigs) = self.functions.get(&key)
                && sigs.iter().any(usable)
            {
                return true;
            }
        }
        let arg = [from.clone()];
        if let Some(sig) = self.find_any_constructor(name, &arg)
            && usable(&sig)
        {
            return true;
        }
        // find_any_constructor may report the copy constructor when a
        // member-template converting constructor is the real match
        // (e.g. polymorphic_allocator<U> from polymorphic_allocator<T>):
        // probe the template directly and apply the same standard-
        // conversion requirement to its substituted parameter.
        if self.has_member_templates_for(name) {
            let mut probe = self.clone();
            let dummy = vec![Expr::BoolLiteral(false)];
            if let Ok(Some(sig)) = probe.try_instantiate_member_template_constructor(
                name,
                &arg,
                &dummy,
                ExprPos::new(0, 0),
            ) && !sig.is_explicit
                && !probe.operation_unavailable(name, &sig)
                && sig
                    .param_types
                    .get(1)
                    .is_some_and(|p| standard(&probe, from, p))
            {
                return true;
            }
        }
        false
    }

    pub(in crate::sema) fn find_any_constructor(
        &self,
        name: &str,
        args: &[Type],
    ) -> Option<FunctionSig> {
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
}
