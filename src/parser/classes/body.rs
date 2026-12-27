//! The member lists of a class definition.

use super::deferred::DeferredRegion;
use crate::ast::types::Type;
use crate::ast::*;

#[derive(Default)]
pub(in crate::parser) struct StructBody {
    pub(in crate::parser) name: String,
    pub(in crate::parser) is_class: bool,
    pub(in crate::parser) is_final: bool,
    pub(in crate::parser) fields: Vec<StructFieldDecl>,
    pub(in crate::parser) mutable_members: Vec<String>,
    /// Base types named by `using Base::Base;`, which inherit constructors.
    pub(in crate::parser) inherited_ctor_bases: Vec<String>,
    /// Class-scope using-declarations other than inherited constructors.
    pub(in crate::parser) using_members: Vec<UsingMemberDecl>,
    pub(in crate::parser) methods: Vec<FunctionDecl>,
    pub(in crate::parser) static_fields: Vec<(String, Type, Option<Expr>)>,
    pub(in crate::parser) private_members: Vec<String>,
    /// Members declared in a protected access section.
    pub(in crate::parser) protected_members: Vec<String>,
    pub(in crate::parser) nested_structs: Vec<Decl>,
    pub(in crate::parser) static_asserts: Vec<StaticAssertDecl>,
    pub(in crate::parser) friends: Vec<FunctionDecl>,
    pub(in crate::parser) friend_types: Vec<FriendType>,
    /// Member bodies whose token ranges wait for the completed class.
    pub(in crate::parser) deferred: Vec<DeferredRegion>,
    pub(in crate::parser) is_private: bool,
    /// The current access section is protected (also counted as private).
    pub(in crate::parser) is_protected: bool,
    pub(in crate::parser) alignment: Option<Type>,
    pub(in crate::parser) is_forward: bool,
    pub(in crate::parser) line: usize,
    pub(in crate::parser) col: usize,
}

impl StructBody {
    pub(in crate::parser) fn new(
        name: String,
        is_class: bool,
        is_final: bool,
        line: usize,
        col: usize,
    ) -> Self {
        Self {
            name,
            is_class,
            is_final,
            is_private: is_class,
            line,
            col,
            ..Default::default()
        }
    }

    /// Records a member declared in the current access section. A protected
    /// member also stays in `private_members`, which every existing access
    /// consumer treats as non-public ([class.access]).
    pub(in crate::parser) fn record_non_public(&mut self, name: String) {
        if self.is_private {
            if self.is_protected {
                self.protected_members.push(name.clone());
            }
            self.private_members.push(name);
        }
    }

    pub(in crate::parser) fn into_decl(self, bases: Vec<(String, BaseAccess, bool)>) -> Decl {
        let mut base_classes = Vec::with_capacity(bases.len());
        let mut base_access = Vec::with_capacity(bases.len());
        let mut base_virtual = Vec::with_capacity(bases.len());
        for (name, access, is_virtual) in bases {
            base_classes.push(name);
            base_access.push(access);
            base_virtual.push(is_virtual);
        }
        Decl::StructDecl {
            name: self.name,
            is_class: self.is_class,
            is_final: self.is_final,
            base_classes,
            base_access,
            base_virtual,
            fields: self.fields,
            mutable_members: self.mutable_members,
            inherited_ctor_bases: self.inherited_ctor_bases,
            using_members: self.using_members,
            methods: self.methods,
            static_fields: self.static_fields,
            private_members: self.private_members,
            protected_members: self.protected_members,
            nested_structs: self.nested_structs,
            static_asserts: self.static_asserts,
            friend_types: self.friend_types,
            alignment: self.alignment,
            is_forward: self.is_forward,
            line: self.line,
            col: self.col,
        }
    }
}
