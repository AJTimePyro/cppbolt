//! Member access control: [class.access], [class.access.base] and
//! [namespace.udecl]/19.

use crate::sema::classes::member_set::{MemberFilter, MemberLookup};
use crate::sema::*;

impl Sema {
    /// Checks that `member` is accessible on `class_name` from the current
    /// class context. Used both for ordinary member access and for
    /// `&Class::member`.

    /// Hiding ([class.member.lookup]/3): only the nearest declaration's
    /// access matters. Walk from class_name upward and stop at the first
    /// class that declares the member itself; None when undeclared.
    fn check_nearest_decl_access(
        &self,
        class_name: &str,
        member: &str,
        pos: ExprPos,
    ) -> Option<Result<(), CompileError>> {
        // Hiding ([class.member.lookup]/3): only the nearest declaration's
        // access matters. Walk from class_name upward and stop at the first
        // class that declares the member itself.
        {
            let mut visited_walk = crate::collections::HashSet::default();
            let mut queue = vec![class_name.to_string()];
            while let Some(cur) = queue.pop() {
                if !visited_walk.insert(cur.clone()) {
                    continue;
                }
                let declares_here = match self.member_lookup(&cur, member, MemberFilter::All) {
                    MemberLookup::Found { decls, .. } => decls.iter().any(|d| d.owner == cur),
                    _ => false,
                };
                if declares_here {
                    if self.has_class_access(&cur, true) {
                        return Some(Ok(()));
                    }
                    let Some(layout) = self.layout_for(&cur) else {
                        return Some(Ok(()));
                    };
                    // The layout access sets overlap (protected names also
                    // appear in the private set), so test protected first.
                    let in_protected = layout.protected_members.contains(member)
                        || layout
                            .protected_members
                            .contains(&format!("{}::{}", cur, member));
                    let in_private = layout.private_members.contains(member)
                        || layout
                            .private_members
                            .contains(&format!("{}::{}", cur, member));
                    if in_private && !in_protected {
                        return Some(Err(CompileError::new(
                            format!("'{}' is a private member of '{}'", member, class_name),
                            pos.line,
                            pos.col,
                        )));
                    }
                    if in_protected {
                        // Protected: accessible from members/friends of derived
                        // classes ([class.access.base]/4). The current scope is
                        // the accessing class; it must derive from `cur`.
                        if self.current_scope_is_derived_from(&cur) {
                            return Some(Ok(()));
                        }
                        return Some(Err(CompileError::new(
                            format!("'{}' is a private member of '{}'", member, class_name),
                            pos.line,
                            pos.col,
                        )));
                    }
                    return Some(Ok(()));
                }
                if let Some(layout) = self.layout_for(&cur) {
                    for base in &layout.base_classes {
                        queue.push(base.clone());
                    }
                }
            }
        }
        None
    }

    pub(in crate::sema) fn check_member_access(
        &self,
        class_name: &str,
        member: &str,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        if self.has_class_access(class_name, true) {
            return Ok(());
        }
        if let Some(result) = self.check_nearest_decl_access(class_name, member, pos) {
            return result;
        }
        let mut visited = crate::collections::HashSet::default();
        if !self.is_member_in_hierarchy(
            class_name,
            member,
            |layout| &layout.private_members,
            &mut visited,
        ) {
            return Ok(());
        }
        // A protected member is accessible to members and friends of derived
        // classes ([class.access.base]/4, [class.protected]). The walk keeps
        // its own visited set: a diamond base may be reached on a path that
        // the private walk already pruned.
        let mut visited = crate::collections::HashSet::default();
        if self.is_member_in_hierarchy(
            class_name,
            member,
            |layout| &layout.protected_members,
            &mut visited,
        ) && self.current_scope_is_derived_from(class_name)
        {
            return Ok(());
        }
        Err(CompileError::new(
            format!("'{}' is a private member of '{}'", member, class_name),
            pos.line,
            pos.col,
        ))
    }

    fn has_class_access(&self, class_name: &str, include_base_friends: bool) -> bool {
        let owner = QualifiedName::new(class_name).plain();
        self.current_class.as_deref().is_some_and(|current| {
            let current = QualifiedName::new(current).plain();
            current == owner
                || current
                    .strip_prefix(owner)
                    .is_some_and(|tail| tail.starts_with("::"))
        }) || self.has_friend_access(class_name, include_base_friends)
    }

    /// True when the current class, or one of its enclosing classes, derives
    /// from `class_name`.
    fn current_scope_is_derived_from(&self, class_name: &str) -> bool {
        let mut scope = self.current_class.clone();
        while let Some(class) = scope {
            if self.is_subclass(&class, class_name) {
                return true;
            }
            scope = QualifiedName::new(&class).parent();
        }
        false
    }

    /// True when `member` belongs to the member set picked by `members` on
    /// `class_name` or one of its bases, visiting each class once.
    fn is_member_in_hierarchy(
        &self,
        class_name: &str,
        member: &str,
        members: fn(&StructLayout) -> &crate::collections::HashSet<String>,
        visited: &mut crate::collections::HashSet<String>,
    ) -> bool {
        if !visited.insert(class_name.to_string()) {
            return false;
        }
        let Some(layout) = self.layout_for(class_name) else {
            return false;
        };
        if members(layout).contains(member) {
            return true;
        }
        layout
            .base_classes
            .iter()
            .any(|b| self.is_member_in_hierarchy(b, member, members, visited))
    }
    /// [namespace.udecl]/19: a member introduced by a using-declaration has
    /// the access of the using-declaration.
    pub(in crate::sema) fn check_using_access(
        &self,
        class_name: &str,
        member: &str,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let Some(usings) = self.using_members.get(class_name) else {
            return Ok(());
        };
        // The access belongs to the class that introduced the declaration.
        if self.has_class_access(class_name, false) {
            return Ok(());
        }
        for using in usings
            .iter()
            .filter(|using| using.member == member && using.access_private)
        {
            let accessible =
                using.access_protected && self.current_scope_is_derived_from(class_name);
            if !accessible {
                return Err(CompileError::new(
                    format!("'{}' is a private member of '{}'", member, class_name),
                    pos.line,
                    pos.col,
                ));
            }
        }
        Ok(())
    }

    /// True when `member` is introduced into `class_name` by a
    /// using-declaration.
    pub(in crate::sema) fn member_introduced_by_using(
        &self,
        class_name: &str,
        member: &str,
    ) -> bool {
        self.using_members
            .get(class_name)
            .is_some_and(|usings| usings.iter().any(|using| using.member == member))
    }

    /// [class.access.base]/4: a member found in a base class is only usable
    /// when the base path from the object class is accessible.
    pub(in crate::sema) fn check_field_base_access(
        &self,
        class_name: &str,
        member: &str,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        // A using-declaration introduces a synonym whose access is its own
        // ([namespace.udecl]/19); the base path to the designated member is
        // not converted through. The unique-subobject rule still applies.
        if self.member_introduced_by_using(class_name, member) {
            return Ok(());
        }
        let MemberLookup::Found { decls, .. } =
            self.member_lookup(class_name, member, MemberFilter::Fields)
        else {
            return Ok(());
        };
        for owner in decls.iter().map(|decl| &decl.owner) {
            if !self.base_path_is_accessible(class_name, owner) {
                return Err(CompileError::new(
                    format!("'{}' is an inaccessible base of '{}'", owner, class_name),
                    pos.line,
                    pos.col,
                ));
            }
        }
        Ok(())
    }
}
