//! Class-scope using-declarations resolved into member-lookup declarations.

use super::*;

/// A class-scope using-declaration resolved to the members it designates
/// ([namespace.udecl]/1, [class.member.lookup]/4).
#[derive(Debug, Clone)]
pub(in crate::sema) struct ResolvedUsingMember {
    /// The unqualified-id as written.
    pub member: String,
    /// The declarations designated in the target class.
    pub decls: Vec<MemberDecl>,
    /// Access of the using-declaration ([namespace.udecl]/19).
    pub access_private: bool,
    pub access_protected: bool,
}

impl Sema {
    /// Resolves the recorded class-scope using-declarations once every class
    /// layout exists. Each declaration designates the members found in its
    /// target class, which then count as declarations of the class itself
    /// ([class.member.lookup]/4).
    pub(in crate::sema) fn resolve_using_members(&mut self, program: &Program) {
        let mut pending = Vec::new();
        for decl in &program.declarations {
            if let Decl::StructDecl {
                name,
                using_members,
                ..
            } = decl
            {
                for member in using_members {
                    pending.push((name.clone(), member.clone()));
                }
            }
        }
        for (class, member) in pending {
            self.resolve_using_member(&class, &member);
        }
    }

    /// Resolves the using-declarations of an instantiated class.
    pub(in crate::sema) fn resolve_using_members_of(
        &mut self,
        class: &str,
        members: &[UsingMemberDecl],
    ) {
        for member in members {
            self.resolve_using_member(class, member);
        }
    }

    pub(in crate::sema) fn resolve_using_member(&mut self, class: &str, member: &UsingMemberDecl) {
        let Some(target) = self.using_target_class(&member.target) else {
            return;
        };
        let MemberLookup::Found { decls, .. } =
            self.member_lookup(&target, &member.member, MemberFilter::All)
        else {
            return;
        };
        self.using_members
            .entry(class.to_string())
            .or_default()
            .push(ResolvedUsingMember {
                member: member.member.clone(),
                decls,
                access_private: member.access_private,
                access_protected: member.access_protected,
            });
    }

    /// The class a using-declaration's nested-name-specifier names, if it is a
    /// known class.
    fn using_target_class(&self, target: &Type) -> Option<String> {
        let ty = target.strip_const();
        let spelling = match ty {
            Type::Struct(name) => name.clone(),
            Type::TemplateInstance { .. } => ty.to_c_type(),
            _ => return None,
        };
        let alternate = QualifiedName::new(&spelling).alternate().into_owned();
        [spelling, alternate]
            .into_iter()
            .find(|candidate| self.struct_layouts.contains_key(candidate))
    }
}
