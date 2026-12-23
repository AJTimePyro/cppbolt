//! Member access control: [class.access], [class.access.base] and
//! [namespace.udecl]/19.

use crate::sema::classes::member_set::{MemberFilter, MemberLookup};
use crate::sema::*;

impl Sema {
    /// Checks that `member` is accessible on `class_name` from the current
    /// class context. Used both for ordinary member access and for
    /// `&Class::member`.
    pub(in crate::sema) fn check_member_access(
        &self,
        class_name: &str,
        member: &str,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let cur_clean = self
            .current_class
            .as_deref()
            .map(|c| QualifiedName::new(c).plain());
        let s_clean = QualifiedName::new(class_name).plain();
        let in_class = match cur_clean {
            Some(cur) => cur == s_clean || cur.starts_with(&format!("{}::", s_clean)),
            None => false,
        };
        if in_class || self.is_friend_function_of(class_name) || self.is_friend_class_of(class_name)
        {
            return Ok(());
        }
        let mut visited = crate::collections::HashSet::default();
        if !self.is_member_private_in_hierarchy(class_name, member, &mut visited) {
            return Ok(());
        }
        // A protected member is accessible to members and friends of derived
        // classes ([class.access.base]/4, [class.protected]).
        let mut visited = crate::collections::HashSet::default();
        if self.is_member_protected_in_hierarchy(class_name, member, &mut visited)
            && self.current_scope_is_derived_from(class_name)
        {
            return Ok(());
        }
        Err(CompileError::new(
            format!("'{}' is a private member of '{}'", member, class_name),
            pos.line,
            pos.col,
        ))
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
    /// Whether the function currently being analyzed was declared a friend of
    /// `class_name` or one of its bases.
    fn is_friend_function_of(&self, class_name: &str) -> bool {
        let Some(current) = self.current_func_name.as_deref() else {
            return false;
        };
        // `operator<` specializes as `operator<<int>`; strip only the
        // trailing template argument list.
        let current =
            crate::sema::templates::deduction::arguments::split_template_call_name(current)
                .map_or(current, |(base, _)| base);
        let current = QualifiedName::new(current).plain().to_string();
        let mut visited = crate::collections::HashSet::default();
        let mut queue = vec![class_name.to_string()];
        while let Some(class) = queue.pop() {
            if !visited.insert(class.clone()) {
                continue;
            }
            let plain = QualifiedName::new(&class).plain();
            let granted = self
                .friend_template_names
                .get(&class)
                .or_else(|| self.friend_template_names.get(plain));
            if granted.is_some_and(|names| names.contains(&current)) {
                return true;
            }
            if let Some(layout) = self.struct_layouts.get(&class) {
                queue.extend(layout.base_classes.iter().cloned());
            }
        }
        false
    }

    fn is_member_private_in_hierarchy(
        &self,
        class_name: &str,
        member: &str,
        visited: &mut crate::collections::HashSet<String>,
    ) -> bool {
        if !visited.insert(class_name.to_string()) {
            return false;
        }
        let Some(layout) = self.struct_layouts.get(class_name) else {
            return false;
        };
        if layout.private_members.contains(member) {
            return true;
        }
        layout
            .base_classes
            .iter()
            .any(|b| self.is_member_private_in_hierarchy(b, member, visited))
    }

    fn is_member_protected_in_hierarchy(
        &self,
        class_name: &str,
        member: &str,
        visited: &mut crate::collections::HashSet<String>,
    ) -> bool {
        if !visited.insert(class_name.to_string()) {
            return false;
        }
        let Some(layout) = self.struct_layouts.get(class_name) else {
            return false;
        };
        if layout.protected_members.contains(member) {
            return true;
        }
        layout
            .base_classes
            .iter()
            .any(|b| self.is_member_protected_in_hierarchy(b, member, visited))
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
