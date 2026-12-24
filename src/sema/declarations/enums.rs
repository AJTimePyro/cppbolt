//! Enum type and enumerator registration.

use crate::ast::types::{EnumType, default_enum_underlying, enum_value_range, promotion_for_range};
use crate::sema::state::EnumRepr;
use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn enumerator_value_and_type(&self, name: &str) -> Option<(i128, Type)> {
        let value = *self.enum_values.get(name)?;
        let ty = self
            .enum_types
            .get(name)
            .map_or(Type::Int, |name| self.enum_type(name));
        Some((value, ty))
    }

    pub(in crate::sema) fn register_enum_decl(
        &mut self,
        name: &str,
        is_scoped: bool,
        variants: &[(String, i128)],
        underlying: Option<&Type>,
        member: bool,
    ) {
        if is_scoped {
            self.scoped_enums.insert(name.to_string());
        }
        // [conv.prom]/4 promotes a fixed underlying type; [conv.prom]/3 uses
        // the enumeration's value range when the underlying type is implicit.
        let promotion = match underlying {
            Some(base) => base.integer_promotion(),
            None => {
                let (min, max) = enum_value_range(variants);
                promotion_for_range(min, max)
            }
        };
        let underlying = underlying.cloned().unwrap_or_else(|| {
            if is_scoped {
                Type::Int
            } else {
                default_enum_underlying(variants)
            }
        });
        let repr = EnumRepr {
            underlying,
            promotion,
        };
        self.enum_reprs.insert(name.to_string(), repr.clone());
        let parent = QualifiedName::new(name).parent();
        let short = QualifiedName::new(name).plain().to_string();
        self.enum_types.insert(name.to_string(), name.to_string());
        if short != name {
            self.enum_types.insert(short.clone(), name.to_string());
            self.enum_reprs.insert(short.clone(), repr);
        }
        for (vname, val) in variants {
            let scoped_name = format!("{}::{}", name, vname);
            self.enum_values.insert(scoped_name.clone(), *val);
            self.enum_types.insert(scoped_name, name.to_string());
            if member {
                // An unscoped enumerator of a class-scope enum is a member of
                // the class, never of the enclosing namespace.
                if !is_scoped {
                    let class_member = format!("{}::{}", parent.as_deref().unwrap_or(""), vname);
                    self.enum_values.insert(class_member.clone(), *val);
                    self.enum_types.insert(class_member, name.to_string());
                }
            } else {
                let short_scoped = format!("{}::{}", short, vname);
                self.enum_values.insert(short_scoped.clone(), *val);
                self.enum_types.insert(short_scoped, short.clone());
                if !is_scoped {
                    self.enum_values.insert(vname.clone(), *val);
                    self.enum_types.insert(vname.clone(), short.clone());
                    if let Some(parent) = &parent {
                        let ns_member = format!("{}::{}", parent, vname);
                        self.enum_values.insert(ns_member.clone(), *val);
                        self.enum_types.insert(ns_member, name.to_string());
                    }
                }
            }
        }
    }

    /// The enum type named `name`. Identity is the spelling in use, so a
    /// parameter and an argument written the same way compare equal; the
    /// representation is resolved through the declaration name in
    /// `enum_types`.
    pub(in crate::sema) fn enum_type(&self, name: &str) -> Type {
        let canonical = self.enum_types.get(name).map(String::as_str);
        let repr = self
            .enum_reprs
            .get(name)
            .or_else(|| canonical.and_then(|c| self.enum_reprs.get(c)))
            .cloned()
            .unwrap_or_default();
        Type::Enum(EnumType::new(name, repr.underlying, repr.promotion))
    }

    /// Registers the class-scope enum of a class-template specialization under
    /// `S<int>::E` as an alias of the declaration-time identity `S::E`, so a
    /// field typed `E` accepts the instantiated spelling of its enumerators.
    pub(in crate::sema) fn register_instantiated_class_enum(
        &mut self,
        inst_name: &str,
        name: &str,
        is_scoped: bool,
        variants: &[(String, i128)],
    ) {
        let short = QualifiedName::new(name).class_short_name();
        let inst_enum = format!("{}::{}", inst_name, short);
        self.enum_types.insert(inst_enum.clone(), name.to_string());
        if let Some(repr) = self.enum_reprs.get(name).cloned() {
            self.enum_reprs.insert(inst_enum.clone(), repr);
        }
        if is_scoped {
            self.scoped_enums.insert(inst_enum.clone());
        }
        for (vname, val) in variants {
            let scoped = format!("{}::{}", inst_enum, vname);
            self.enum_values.insert(scoped.clone(), *val);
            self.enum_types.insert(scoped, name.to_string());
            if !is_scoped {
                let member = format!("{}::{}", inst_name, vname);
                self.enum_values.insert(member.clone(), *val);
                self.enum_types.insert(member, name.to_string());
            }
        }
    }
}
