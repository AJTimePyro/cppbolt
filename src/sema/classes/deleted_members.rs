//! Availability of the implicit special members when a subobject blocks them.

use super::implicit_lifecycle::set_contains_type;
use crate::sema::*;

/// True when `name` cannot be default-initialized: its default constructor is
/// deleted, inaccessible, ambiguous, or absent while a subobject blocks it
/// ([class.default.ctor]/5).
pub(crate) fn default_ctor_blocked(sema: &Sema, name: &str, depth: usize) -> bool {
    if depth > 16 {
        return true;
    }
    if let Some(sig) = sema.find_any_constructor(name, &[]) {
        return sig.qualifiers.is_deleted || sema.deleted_functions.contains(&sig.mangled_name);
    }
    let Some(layout) = sema.struct_layouts.get(name) else {
        return false;
    };
    layout
        .base_classes
        .iter()
        .any(|base| default_ctor_blocked(sema, base, depth + 1))
        || layout.fields.iter().any(|field| {
            // An NSDMI'd member is initialized by its initializer, so it
            // does not block the implicit default constructor
            // ([class.default.ctor]/5).
            field.default_init.is_none() && type_default_ctor_blocked(sema, &field.ty, depth + 1)
        })
}

pub(crate) fn type_default_ctor_blocked(sema: &Sema, ty: &Type, depth: usize) -> bool {
    match ty.strip_const() {
        Type::Struct(name) => default_ctor_blocked(sema, name, depth),
        Type::Array(inner, _) | Type::DependentArray(inner, _) => {
            type_default_ctor_blocked(sema, inner, depth + 1)
        }
        _ => false,
    }
}

pub(crate) fn type_has_dtor(ty: &Type, structs_with_dtor: &HashSet<String>) -> bool {
    match ty.strip_const() {
        Type::Struct(name) => set_contains_type(structs_with_dtor, name),
        Type::Array(element, _) => type_has_dtor(element, structs_with_dtor),
        _ => false,
    }
}

pub(crate) fn type_has_move(ty: &Type, structs_with_move: &HashSet<String>) -> bool {
    match ty.strip_const() {
        Type::Struct(name) => set_contains_type(structs_with_move, name),
        Type::Array(element, _) => type_has_move(element, structs_with_move),
        _ => false,
    }
}

/// True when `name` declares a copy constructor that is deleted or
/// otherwise unavailable.
pub(crate) fn copy_ctor_deleted(sema: &Sema, name: &str) -> bool {
    let short = QualifiedName::new(name).class_short_name();
    // The `#copy` key is class-name-wide: a specialization shares the short
    // name with its primary template but does not inherit its members.
    let declares_ctors = sema
        .struct_layouts
        .get(name)
        .is_some_and(|layout| layout.has_user_declared_constructors);
    if declares_ctors
        && sema
            .deleted_functions
            .contains(&crate::name::copy_ctor_key(short))
    {
        return true;
    }
    let keys = [
        format!("{name}::{short}"),
        format!("std::{short}::{short}"),
        format!("{short}::{short}"),
    ];
    declares_ctors
        && keys.iter().any(|key| {
            sema.functions.get(key).is_some_and(|sigs| {
                sigs.iter().any(|sig| {
                    sig.param_types.len() == 2
                        && sig.param_types[1].is_lvalue_reference()
                        && matches!(
                            sig.param_types[1].deref_type().map(|t| t.strip_const()),
                            Some(Type::Struct(p))
                                if QualifiedName::new(p).matches(QualifiedName::new(name))
                        )
                        && (sig.qualifiers.is_deleted
                            || sema.deleted_functions.contains(&sig.mangled_name))
                })
            })
        })
}
