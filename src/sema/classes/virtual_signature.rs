//! Canonical identity of a virtual function.
//!
//! C++ virtual dispatch keys on the function's name (with destructors
//! normalized), its parameter types, and its cv/ref qualifiers. Return type,
//! `noexcept`, and `override`/`final` are not part of the identity; they are
//! validated separately when an override is declared.

use crate::sema::*;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VirtualKey {
    pub(crate) name: String,
    pub(crate) params: Vec<Type>,
    pub(crate) is_const: bool,
    pub(crate) is_volatile: bool,
    pub(crate) ref_qualifier: RefQualifier,
}

/// C++17 [dcl.fct]: top-level cv on a by-value parameter is ignored; array and
/// function parameters become pointers. Pointee qualification is preserved.
pub(crate) fn canonical_param(ty: &Type) -> Type {
    match ty {
        Type::Const(inner) => canonical_param(inner),
        Type::Array(elem, _) => Type::Pointer(Box::new(canonical_param(elem))),
        Type::Function { .. } => Type::Pointer(Box::new(ty.clone())),
        other => other.clone(),
    }
}

/// Drops `<...>` argument lists from each `::` segment of a nested type
/// name at angle depth zero (`std::ctype<wchar_t>::_Mask` becomes
/// `std::ctype::_Mask`), matching how instantiated nested types are named
/// internally.
fn strip_template_args(name: &str) -> String {
    let mut segments: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '<' => {
                depth += 1;
                if depth == 1 {
                    // Skip the argument list.
                    let mut inner = 1i32;
                    for c2 in chars.by_ref() {
                        match c2 {
                            '<' => inner += 1,
                            '>' => {
                                inner -= 1;
                                if inner == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    depth = 0;
                    continue;
                }
            }
            '>' => depth = depth.saturating_sub(1),
            ':' if depth == 0 && chars.peek() == Some(&':') => {
                chars.next();
                segments.push(std::mem::take(&mut current));
            }
            _ => current.push(c),
        }
    }
    segments.push(current);
    segments.join("::")
}

/// Canonicalizes a parameter type for virtual identity: `canonical_param`
/// plus typedef expansion, so a derived class spelling
/// `ctype<wchar_t>::mask` matches the base's substituted `_Mask` enum.
pub(crate) fn canonical_param_with(sema: &Sema, ty: &Type) -> Type {
    canonical_ty(sema, &canonical_param(ty), 0, true)
}

fn canonical_ty(sema: &Sema, ty: &Type, depth: usize, top: bool) -> Type {
    match ty {
        Type::Pointer(inner) => Type::Pointer(Box::new(canonical_ty(sema, inner, depth, false))),
        Type::Reference(inner) => {
            Type::Reference(Box::new(canonical_ty(sema, inner, depth, false)))
        }
        Type::Const(inner) if !top => {
            Type::Const(Box::new(canonical_ty(sema, inner, depth, false)))
        }
        Type::Array(elem, len) => {
            Type::Array(Box::new(canonical_ty(sema, elem, depth, false)), *len)
        }
        Type::TemplateInstance { name, args } => Type::TemplateInstance {
            name: name.clone(),
            args: args
                .iter()
                .map(|a| canonical_ty(sema, a, depth, false))
                .collect(),
        },
        Type::Struct(name) => canonical_named(sema, name, depth),
        Type::Enum(et) => {
            let name = &et.name;
            let resolved = sema.resolve_alias_in_qualified_name(name);
            if depth < 16
                && let Some(target) = sema
                    .lookup_type_alias(&resolved)
                    .or_else(|| sema.lookup_type_alias(name))
                && target != *ty
            {
                return canonical_ty(sema, &canonical_param(&target), depth + 1, true);
            }
            let mut et = et.clone();
            et.name = strip_template_args(&resolved);
            Type::Enum(et)
        }
        other => other.clone(),
    }
}

fn canonical_named(sema: &Sema, name: &str, depth: usize) -> Type {
    let resolved = sema.resolve_alias_in_qualified_name(name);
    if depth < 16
        && let Some(target) = sema
            .lookup_type_alias(&resolved)
            .or_else(|| sema.lookup_type_alias(name))
        && target != Type::Struct(name.to_string())
    {
        return canonical_ty(sema, &canonical_param(&target), depth + 1, true);
    }
    Type::Struct(strip_template_args(&resolved))
}

impl VirtualKey {
    pub(crate) fn new(name: &str) -> Self {
        Self {
            name: normalize_name(name),
            params: Vec::new(),
            is_const: false,
            is_volatile: false,
            ref_qualifier: RefQualifier::None,
        }
    }

    pub(crate) fn from_decl(sema: &Sema, m: &FunctionDecl) -> Self {
        Self {
            name: normalize_name(&m.name),
            params: m
                .params
                .iter()
                .map(|p| canonical_param_with(sema, &p.ty))
                .collect(),
            is_const: m.is_const,
            is_volatile: m.qualifiers.is_volatile,
            ref_qualifier: m.ref_qualifier,
        }
    }

    pub(crate) fn from_sig(sema: &Sema, sig: &FunctionSig) -> Self {
        let params: Vec<Type> = if sig.is_static {
            sig.param_types
                .iter()
                .map(|t| canonical_param_with(sema, t))
                .collect()
        } else {
            sig.param_types
                .iter()
                .skip(1)
                .map(|t| canonical_param_with(sema, t))
                .collect()
        };
        Self {
            name: normalize_name(&sig.name),
            params,
            is_const: sig.qualifiers.is_const,
            is_volatile: sig.qualifiers.is_volatile,
            ref_qualifier: sig.ref_qualifier,
        }
    }

    pub(crate) fn is_destructor(&self) -> bool {
        self.name == "~"
    }

    pub(crate) fn matches_sig(&self, sema: &Sema, sig: &FunctionSig) -> bool {
        self == &Self::from_sig(sema, sig)
    }
}

pub(crate) fn normalize_name(name: &str) -> String {
    if name.starts_with('~') {
        "~".to_string()
    } else {
        name.to_string()
    }
}

/// Finds a registered overload of `class_name::name` whose VirtualKey matches.
pub(crate) fn find_sig<'a>(
    sema: &'a Sema,
    class_name: &str,
    key: &VirtualKey,
) -> Option<&'a FunctionSig> {
    let qual1 = format!("{}::{}", class_name, key.name);
    let alt_class = crate::name::QualifiedName::new(class_name).alternate();
    let qual2 = format!("{}::{}", alt_class, key.name);
    for name in [
        qual1.clone(),
        qual2.clone(),
        sema.resolve_alias_in_qualified_name(&qual1),
        sema.resolve_alias_in_qualified_name(&qual2),
    ] {
        if let Some(sig) = sema
            .functions
            .get(&name)
            .and_then(|sigs| sigs.iter().find(|sig| key.matches_sig(sema, sig)))
        {
            return Some(sig);
        }
    }
    if key.is_destructor() {
        let prefix1 = format!("{}::~", class_name);
        let prefix2 = format!("{}::~", alt_class);
        return sema
            .functions
            .iter()
            .filter(|(name, _)| name.starts_with(&prefix1) || name.starts_with(&prefix2))
            .flat_map(|(_, sigs)| sigs)
            .find(|sig| key.matches_sig(sema, sig));
    }
    None
}

/// C++17 exception-specification compatibility: an override may be at least
/// as restrictive as the base, but cannot be laxer.
pub(crate) fn noexcept_compatible(base: &FunctionSig, derived: &FunctionDecl) -> bool {
    !base.qualifiers.is_noexcept || derived.qualifiers.is_noexcept
}

/// Return types must match, or be a pointer/reference to a class derived from
/// the base return class through an unambiguous, accessible path (C++17
/// covariant returns). Pointee cv-qualification must be identical.
pub(crate) fn return_compatible(base: &Type, derived: &Type, sema: &Sema) -> bool {
    if base == derived {
        return true;
    }
    let (b, d) = match (base.strip_const(), derived.strip_const()) {
        (Type::Pointer(b), Type::Pointer(d)) | (Type::Reference(b), Type::Reference(d)) => (b, d),
        _ => return false,
    };
    // The derived class may be less cv-qualified than the base class, never
    // more. The pointer/reference itself must have the same cv-qualification.
    if d.is_const() && !b.is_const() {
        return false;
    }
    matches!((b.strip_const(), d.strip_const()),
        (Type::Struct(bc), Type::Struct(dc))
            if sema.check_member_pointer_base_conversion(dc, bc)
                == MemberPointerBaseConversion::Ok)
}

/// Byte adjustment converting an overrider's covariant return value into the
/// static return type expected by the base interface.
pub(crate) fn return_adjustment(base: &Type, derived: &Type, sema: &Sema) -> i32 {
    if base == derived {
        return 0;
    }
    let (b, d) = match (base.strip_const(), derived.strip_const()) {
        (Type::Pointer(b), Type::Pointer(d)) | (Type::Reference(b), Type::Reference(d)) => (b, d),
        _ => return 0,
    };
    match (b.strip_const(), d.strip_const()) {
        (Type::Struct(bc), Type::Struct(dc)) => {
            let off = sema.base_subobject_offset(dc, bc).unwrap_or(0);
            off as i32
        }
        _ => 0,
    }
}
