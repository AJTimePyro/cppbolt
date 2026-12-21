//! Canonical identity for class-template specializations.
//!
//! One specialization is written in several forms during a single
//! instantiation: `TemplateInstance { name, args }` while arguments are still
//! syntax, `Struct("name<args>")` once the surrounding type is rendered, an
//! alias spelling, or a name with the implicit `std::` qualifier present or
//! absent. The body cache and recursion stack compare those spellings as
//! strings, so two spellings of one specialization become two entries.
//!
//! `SpecializationKey` is the semantic identity behind a spelling: the
//! matched declaration plus recursively canonical arguments. The rendered
//! legacy spelling is kept for codegen names and diagnostics; it is not
//! injective (a reference argument and a value argument can render alike), so
//! identity comparisons use the key, never the spelling. `Sema` keeps a
//! spelling-to-key registry so a lookup given either spelling reaches the one
//! registered definition.

use crate::ast::types::Type;
use crate::name::QualifiedName;
use crate::sema::Sema;
use crate::sema::templates::deduction::arguments::{
    parse_types_list_inner, split_template_call_name,
};

/// Completion state of a formed specialization, kept separately from its
/// identity: a specialization can be named before its definition exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::sema) enum ClassCompletion {
    /// The body is being executed; recursive references may use the identity
    /// but must not treat the definition as finished.
    InProgress,
    /// The body executed and its declarations are registered.
    Complete,
}

/// Identity of a class-template specialization.
#[derive(Debug, Clone)]
pub(in crate::sema) struct SpecializationKey {
    /// Matched declaration key, with the implicit `std::` qualifier removed.
    head: String,
    /// Canonical arguments after alias expansion, default completion and
    /// non-type folding, in declaration order.
    args: Vec<Type>,
    /// Spelling used for codegen and diagnostics. Not part of equality.
    spelling: String,
}

impl PartialEq for SpecializationKey {
    fn eq(&self, other: &Self) -> bool {
        self.head == other.head && self.args == other.args
    }
}

impl Eq for SpecializationKey {}

impl std::hash::Hash for SpecializationKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        // `Type` does not implement `Hash`; its structural `Debug` form is a
        // function of the value, so equal keys hash equal.
        std::hash::Hash::hash(&format!("{:?}", (&self.head, &self.args)), state);
    }
}

impl SpecializationKey {
    /// Forms the identity of `head<args>` and keeps its legacy spelling.
    pub(in crate::sema) fn new(head: &str, args: &[Type]) -> Self {
        let spelling = format!(
            "{}<{}>",
            QualifiedName::new(head).plain(),
            args.iter()
                .map(Type::to_c_type)
                .collect::<Vec<_>>()
                .join(", ")
        );
        Self {
            head: canonical_name(head),
            args: args.iter().map(canonical_type).collect(),
            spelling,
        }
    }

    /// Recovers the identity from a rendered specialization spelling, or
    /// `None` when an argument does not parse back into a type. Used to check
    /// that a spelling and the identity it was derived from agree.
    #[cfg(test)]
    pub(in crate::sema) fn from_spelling(spelling: &str) -> Option<Self> {
        let (head, args) = split_template_call_name(spelling)?;
        let args = parse_types_list_inner(args, &[], &[], false).ok()?;
        Some(Self::new(head, &args))
    }

    /// The codegen and diagnostic name for this specialization.
    pub(in crate::sema) fn spelling(&self) -> &str {
        &self.spelling
    }
}

impl Sema {
    /// Records that `spelling` named `key`, so lookup by either form reaches
    /// the same definition. A spelling shared by two identities becomes
    /// ambiguous and stops resolving: the legacy spelling is not injective.
    pub(in crate::sema) fn record_specialization_spelling(
        &mut self,
        spelling: &str,
        key: &SpecializationKey,
    ) {
        match self.specialization_keys.get(spelling) {
            Some(Some(existing)) if existing != key => {
                self.specialization_keys.insert(spelling.to_string(), None);
            }
            Some(_) => {}
            None => {
                self.specialization_keys
                    .insert(spelling.to_string(), Some(key.clone()));
            }
        }
    }

    /// The spelling under which the definition named by `spelling` is
    /// registered, when `spelling` names exactly one specialization.
    pub(in crate::sema) fn identity_spelling(&self, spelling: &str) -> Option<&str> {
        let key = self.specialization_keys.get(spelling)?.as_ref()?;
        // The canonical spelling must itself be unambiguous: the legacy name
        // is not injective, so a different identity may render alike.
        match self.specialization_keys.get(key.spelling()) {
            Some(Some(registered)) if registered == key => Some(key.spelling()),
            _ => None,
        }
    }
}

/// Declaration identity: cppbolt's symbol tables register every declaration
/// under both its `std::` and unqualified spellings, so the unqualified name
/// is the shared identity.
fn canonical_name(name: &str) -> String {
    QualifiedName::new(name).plain().to_string()
}

/// Canonical argument form. A rendered `Struct` template-id is parsed into the
/// same structured shape that argument formation produces, so identity does
/// not depend on whether a type was completed yet.
fn canonical_type(ty: &Type) -> Type {
    match ty {
        Type::Struct(name) => canonical_struct(name),
        Type::Enum(name) => Type::Enum(canonical_name(name)),
        Type::DependentNested(name) => Type::DependentNested(canonical_name(name)),
        Type::TemplateInstance { name, args } => Type::TemplateInstance {
            name: canonical_name(name),
            args: args.iter().map(canonical_type).collect(),
        },
        Type::Const(inner) => Type::Const(Box::new(canonical_type(inner))),
        Type::Pointer(inner) => Type::Pointer(Box::new(canonical_type(inner))),
        Type::Reference(inner) => Type::Reference(Box::new(canonical_type(inner))),
        Type::RvalueReference(inner) => Type::RvalueReference(Box::new(canonical_type(inner))),
        Type::Array(inner, size) => Type::Array(Box::new(canonical_type(inner)), *size),
        Type::DependentArray(inner, bound) => {
            Type::DependentArray(Box::new(canonical_type(inner)), bound.clone())
        }
        Type::Aligned(inner, align) => Type::Aligned(Box::new(canonical_type(inner)), *align),
        Type::DependentAlignas(inner, spec) => {
            Type::DependentAlignas(Box::new(canonical_type(inner)), spec.clone())
        }
        Type::PackExpansion(inner) => Type::PackExpansion(Box::new(canonical_type(inner))),
        Type::TypedNonType(value, inner) => {
            Type::TypedNonType(*value, Box::new(canonical_type(inner)))
        }
        Type::MemberPointer {
            class_name,
            member_type,
        } => Type::MemberPointer {
            class_name: canonical_name(class_name),
            member_type: Box::new(canonical_type(member_type)),
        },
        Type::BoundMemberFunction {
            class_name,
            member_type,
        } => Type::BoundMemberFunction {
            class_name: canonical_name(class_name),
            member_type: Box::new(canonical_type(member_type)),
        },
        Type::Function {
            return_type,
            param_types,
            qualifiers,
        } => Type::Function {
            return_type: Box::new(canonical_type(return_type)),
            param_types: param_types.iter().map(canonical_type).collect(),
            qualifiers: *qualifiers,
        },
        other => other.clone(),
    }
}

/// A plain `Struct` name stays a declaration name; a rendered template-id is
/// parsed back into `TemplateInstance` so it equals the structured form.
fn canonical_struct(name: &str) -> Type {
    if let Some((head, args)) = split_template_call_name(name)
        && let Ok(args) = parse_types_list_inner(args, &[], &[], false)
    {
        return Type::TemplateInstance {
            name: canonical_name(head),
            args: args.iter().map(canonical_type).collect(),
        };
    }
    Type::Struct(canonical_name(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key_of(ty: &Type) -> SpecializationKey {
        SpecializationKey::new("A", std::slice::from_ref(ty))
    }

    #[test]
    fn identity_survives_completion() {
        let formed = Type::TemplateInstance {
            name: "Bomb".to_string(),
            args: vec![Type::Int],
        };
        let completed = Type::Struct("Bomb<int>".to_string());
        assert_eq!(key_of(&formed), key_of(&completed));
    }

    #[test]
    fn nested_identity_survives_completion() {
        let formed = Type::TemplateInstance {
            name: "conjunction".to_string(),
            args: vec![
                Type::Struct("std::false_type".to_string()),
                Type::TemplateInstance {
                    name: "Bomb".to_string(),
                    args: vec![Type::Int],
                },
            ],
        };
        let completed = Type::Struct("conjunction<false_type, Bomb<int>>".to_string());
        assert_eq!(key_of(&formed), key_of(&completed));
    }

    #[test]
    fn implicit_std_spelling_is_one_identity() {
        assert_eq!(
            key_of(&Type::Struct("std::false_type".to_string())),
            key_of(&Type::Struct("false_type".to_string()))
        );
    }

    #[test]
    fn spelling_round_trips_through_identity() {
        let key = SpecializationKey::new(
            "std::A",
            &[Type::Int, Type::Struct("std::false_type".to_string())],
        );
        assert_eq!(key.spelling(), "A<int, std::false_type>");
        assert_eq!(SpecializationKey::from_spelling(key.spelling()), Some(key));
    }

    #[test]
    fn non_type_identities_stay_distinct() {
        let reference = Type::DependentNonType("@ref:x".to_string());
        let value = Type::DependentNonType("x".to_string());
        // Both render as `x`, which is why the legacy spelling cannot be the key.
        assert_eq!(reference.to_c_type(), value.to_c_type());
        assert_ne!(key_of(&reference), key_of(&value));
        assert_ne!(
            key_of(&Type::NonType(1)),
            key_of(&Type::TypedNonType(1, Box::new(Type::Bool)))
        );
        assert_ne!(
            key_of(&Type::NonType(1)),
            key_of(&Type::Enum("E".to_string()))
        );
        assert_ne!(
            key_of(&Type::DependentNonType("@addr:x".to_string())),
            key_of(&Type::DependentNonType("x".to_string()))
        );
    }

    #[test]
    fn a_spelling_two_identities_render_alike_stops_resolving() {
        let mut sema = crate::sema::Sema::new();
        let reference = key_of(&Type::DependentNonType("@ref:x".to_string()));
        let value = key_of(&Type::DependentNonType("x".to_string()));
        sema.record_specialization_spelling("A<x>", &reference);
        assert_eq!(sema.identity_spelling("A<x>"), Some("A<x>"));
        sema.record_specialization_spelling("A<x>", &value);
        assert_eq!(sema.identity_spelling("A<x>"), None);
    }

    #[test]
    fn pack_shape_is_part_of_identity() {
        assert_ne!(
            key_of(&Type::PackExpansion(Box::new(Type::Int))),
            key_of(&Type::Int)
        );
    }
}
