use super::member_set::{MemberFilter, MemberKind, MemberLookup};
use crate::sema::*;
/// Result of checking a base-to-derived pointer-to-member conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemberPointerBaseConversion {
    Ok,
    Ambiguous,
    Inaccessible,
    Unrelated,
}

impl Sema {
    /// The other accepted spelling of a class name. `implicit_alias` only
    /// applies to unqualified names, but template arguments may themselves
    /// contain `::` (e.g. `queue<int, std::deque<int>>`).
    fn alternate_class_spelling(class_name: &str) -> Option<String> {
        if class_name.is_empty() {
            return None;
        }
        if let Some(plain) = class_name.strip_prefix("std::") {
            Some(plain.to_string())
        } else {
            Some(format!("std::{}", class_name))
        }
    }

    /// Counts distinct derivation paths from `derived` to `base`. Virtual
    /// inheritance is unsupported, so each path is a distinct subobject.
    ///
    /// The class graph is a DAG, so the count is memoized per class: the
    /// unmemoized recursion is exponential on a repeated diamond.
    pub fn base_subobject_path_count(&self, derived: &str, base: &str) -> usize {
        let mut memo = crate::collections::HashMap::default();
        self.base_subobject_path_count_memo(derived, base, &mut memo)
    }

    fn base_subobject_path_count_memo(
        &self,
        derived: &str,
        base: &str,
        memo: &mut crate::collections::HashMap<String, usize>,
    ) -> usize {
        if QualifiedName::new(derived).matches(QualifiedName::new(base)) {
            return 1;
        }
        if let Some(&count) = memo.get(derived) {
            return count;
        }
        let count = self
            .struct_layouts
            .get(derived)
            .map(|layout| {
                layout.base_classes.iter().fold(0usize, |acc, b| {
                    acc.saturating_add(self.base_subobject_path_count_memo(b, base, memo))
                })
            })
            .unwrap_or(0);
        memo.insert(derived.to_string(), count);
        count
    }
    /// True when every edge on a derivation path is public. Catch matching is
    /// done at namespace scope, where private and protected bases are not
    /// accessible even from a handler inside the derived class.
    pub fn base_path_is_public(&self, derived: &str, base: &str) -> bool {
        if derived == base {
            return true;
        }
        let Some(layout) = self.struct_layouts.get(derived) else {
            return false;
        };
        for (i, b) in layout.base_classes.iter().enumerate() {
            let access = layout.base_access.get(i).copied().unwrap_or_default();
            if access == crate::ast::BaseAccess::Public && self.base_path_is_public(b, base) {
                return true;
            }
        }
        false
    }

    pub(in crate::sema) fn base_path_is_accessible(&self, derived: &str, base: &str) -> bool {
        if QualifiedName::new(derived).matches(QualifiedName::new(base)) {
            return true;
        }
        let Some(layout) = self.struct_layouts.get(derived) else {
            return false;
        };
        let inside_derived = self
            .current_class
            .as_deref()
            .is_some_and(|c| self.is_subclass(c, derived));
        for (i, b) in layout.base_classes.iter().enumerate() {
            let access = layout.base_access.get(i).copied().unwrap_or_default();
            let accessible = match access {
                crate::ast::BaseAccess::Public => true,
                crate::ast::BaseAccess::Protected | crate::ast::BaseAccess::Private => {
                    inside_derived
                }
            };
            if accessible && self.base_path_is_accessible(b, base) {
                return true;
            }
        }
        false
    }
    pub(in crate::sema) fn check_member_pointer_base_conversion(
        &self,
        derived: &str,
        base: &str,
    ) -> MemberPointerBaseConversion {
        if derived == base {
            return MemberPointerBaseConversion::Ok;
        }
        match self.base_subobject_path_count(derived, base) {
            0 => MemberPointerBaseConversion::Unrelated,
            n if n > 1 => MemberPointerBaseConversion::Ambiguous,
            _ if !self.base_path_is_accessible(derived, base) => {
                MemberPointerBaseConversion::Inaccessible
            }
            _ => MemberPointerBaseConversion::Ok,
        }
    }
    /// True when `derived` converts to `base` through exactly one accessible
    /// base subobject ([conv.ptr]/3, [conv.mem]/2, [class.member.lookup]/11).
    pub(in crate::sema) fn base_conversion_ok(&self, derived: &str, base: &str) -> bool {
        if QualifiedName::new(derived).matches(QualifiedName::new(base))
            && !(self.struct_order.iter().any(|c| c == derived)
                && self.struct_order.iter().any(|c| c == base))
        {
            return true;
        }
        if !self.is_subclass(derived, base) {
            return false;
        }
        matches!(
            self.check_member_pointer_base_conversion(derived, base),
            MemberPointerBaseConversion::Ok
        )
    }

    pub fn is_subclass(&self, derived: &str, base: &str) -> bool {
        if derived == base {
            return true;
        }
        if let Some(layout) = self.struct_layouts.get(derived) {
            for b in &layout.base_classes {
                let qualified = self.canonical_class_name(b, Some(derived));
                if self.is_subclass(&qualified, base)
                    || qualified != *b && self.is_subclass(b, base)
                {
                    return true;
                }
            }
        }
        false
    }

    pub fn base_subobject_offset(&self, derived: &str, base: &str) -> Option<usize> {
        // A base reachable by more than one path has no single offset; the
        // caller must report the ambiguity ([class.member.lookup]/11,
        // [conv.ptr]/3).
        if self.base_subobject_path_count(derived, base) != 1 {
            return None;
        }
        self.struct_layouts.get(derived).and_then(|layout| {
            layout
                .base_offsets
                .iter()
                .find(|(b, _)| b == base)
                .map(|(_, off)| *off)
        })
    }

    pub fn find_field_in_class(&self, class_name: &str, field_name: &str) -> Option<StructField> {
        // A qualified member path names a class in the hierarchy first
        // ([expr.ref]/2). The nested class's lookup runs from there, and the
        // base subobject offset is added to the field offset.
        let (target_class, member) = self.resolve_qualified_member_target(class_name, field_name);
        if target_class != class_name {
            if self.base_subobject_path_count(class_name, &target_class) != 1 {
                return None;
            }
            let mut field = self.find_field_in_class(&target_class, member)?;
            let extra = self.base_subobject_offset(class_name, &target_class)?;
            field.offset = field.offset.checked_add(extra)?;
            return Some(field);
        }
        let field_name = member;
        // [class.member.lookup]/3-7 decides which declaration `field_name`
        // names; a non-static field is then used through exactly one
        // subobject (/5), and /9 does not apply to it.
        match self.member_lookup(class_name, field_name, MemberFilter::Fields) {
            MemberLookup::Found { decls, subobjects }
                if decls.len() == 1 && subobjects.len() == 1 =>
            {
                let field = decls[0].field()?;
                let owner = decls[0].owner.clone();
                let extra = if owner == class_name {
                    0
                } else {
                    // [expr.ref]/5: a non-static member is used through a
                    // single unambiguous base subobject.
                    if self.base_subobject_path_count(class_name, &owner) != 1 {
                        return None;
                    }
                    if subobjects[0].is_empty() {
                        // A using-declaration's own declaration set is {C}.
                        self.base_subobject_offset(class_name, &owner)?
                    } else {
                        self.subobject_path_offset(class_name, &subobjects[0])?
                    }
                };
                let mut field = field.clone();
                field.offset = field.offset.checked_add(extra)?;
                Some(field)
            }
            _ => None,
        }
    }

    pub fn find_static_member_symbol(&self, class_name: &str, member: &str) -> Option<VarSymbol> {
        if class_name.is_empty() {
            return None;
        }
        // A qualified member path names a class in the hierarchy first.
        let (target_class, member) = self.resolve_qualified_member_target(class_name, member);
        // [class.member.lookup]/9: a static member is found through the
        // declaration set; the subobject set is irrelevant.
        match self.member_lookup(&target_class, member, MemberFilter::StaticData) {
            MemberLookup::Found { decls, .. } => decls.iter().find_map(|decl| match &decl.kind {
                MemberKind::Static(sym) => Some(sym.clone()),
                _ => None,
            }),
            _ => None,
        }
    }

    pub fn find_method_in_class(&self, class_name: &str, method_name: &str) -> Option<FunctionSig> {
        self.find_method_in_class_for_receiver(class_name, method_name, false)
    }

    /// Aliases of the methods named by a qualified member-call spelling, used
    /// by reachability: `d.L::f()` is recorded as `L::f`, but the callee is
    /// registered under the class that declares it ([class.member.lookup]/4).
    pub fn qualified_member_call_aliases(&self, written: &str) -> Vec<String> {
        let Some((class, member)) = written.rsplit_once("::") else {
            return Vec::new();
        };
        let MemberLookup::Found { decls, .. } =
            self.member_lookup(class, member, MemberFilter::Methods)
        else {
            return Vec::new();
        };
        let mut aliases = Vec::new();
        for decl in decls {
            if let MemberKind::Method(sig) = &decl.kind {
                // The declaring class and the mangled name identify the
                // callee; a short name would keep every same-named overload
                // reachable.
                aliases.push(format!("{}::{}", decl.owner, sig.name));
                aliases.push(sig.mangled_name.clone());
            }
        }
        aliases
    }

    /// Finds a method, selecting the const overload when the receiver is const.
    pub fn find_method_in_class_for_receiver(
        &self,
        class_name: &str,
        method_name: &str,
        receiver_const: bool,
    ) -> Option<FunctionSig> {
        self.find_method_in_class_for_receiver_category(
            class_name,
            method_name,
            receiver_const,
            true,
        )
    }

    pub fn find_method_in_class_for_receiver_category(
        &self,
        class_name: &str,
        method_name: &str,
        receiver_const: bool,
        receiver_is_lvalue: bool,
    ) -> Option<FunctionSig> {
        if class_name.is_empty() {
            return None;
        }
        let pick_sig = |sigs: &[FunctionSig]| -> Option<FunctionSig> {
            let receiver_matches = |sig: &FunctionSig| {
                if receiver_const && !crate::sema::sig_receiver_is_const(sig) {
                    return false;
                }
                if receiver_is_lvalue && sig.ref_qualifier == RefQualifier::RValue {
                    return false;
                }
                if !receiver_is_lvalue
                    && sig.ref_qualifier == RefQualifier::LValue
                    && !crate::sema::sig_receiver_is_const(sig)
                {
                    return false;
                }
                true
            };
            if !receiver_is_lvalue
                && let Some(rval) = sigs
                    .iter()
                    .find(|s| receiver_matches(s) && s.ref_qualifier == RefQualifier::RValue)
            {
                return Some(rval.clone());
            }
            if receiver_is_lvalue
                && let Some(lval) = sigs
                    .iter()
                    .find(|s| receiver_matches(s) && s.ref_qualifier == RefQualifier::LValue)
            {
                return Some(lval.clone());
            }
            if let Some(non_const) = sigs
                .iter()
                .find(|s| receiver_matches(s) && !crate::sema::sig_receiver_is_const(s))
            {
                Some(non_const.clone())
            } else {
                sigs.iter().find(|s| receiver_matches(s)).cloned()
            }
        };
        let qual_name = format!("{}::{}", class_name, method_name);
        if let Some(sigs) = self.functions.get(&qual_name) {
            return pick_sig(sigs);
        }
        if let Some(alias) = Self::alternate_class_spelling(class_name) {
            let alt = format!("{}::{}", alias, method_name);
            if let Some(sigs) = self.functions.get(&alt) {
                return pick_sig(sigs);
            }
        }
        if let Some(layout) = self.struct_layouts.get(class_name) {
            for b in &layout.base_classes {
                if let Some(sig) = self.find_method_in_class_for_receiver_category(
                    b,
                    method_name,
                    receiver_const,
                    receiver_is_lvalue,
                ) {
                    return Some(sig);
                }
            }
        }
        None
    }

    pub fn find_static_methods_in_class(
        &self,
        class_name: &str,
        method_name: &str,
    ) -> Vec<FunctionSig> {
        let mut methods = Vec::new();
        self.collect_static_methods(class_name, method_name, &mut methods, &mut Vec::new());
        methods
    }

    /// Method overloads visible in `class_name` for `method_name`, per
    /// [class.member.lookup]/3-7. An invalid declaration set yields no
    /// overloads here; callers that need the diagnostic use
    /// `find_method_overloads_checked`.
    pub fn find_method_overloads_in_class(
        &self,
        class_name: &str,
        method_name: &str,
        receiver_const: bool,
    ) -> Vec<FunctionSig> {
        self.find_method_overloads_checked(class_name, method_name, receiver_const)
            .unwrap_or_default()
    }

    /// As `find_method_overloads_in_class`, but reports a name that two base
    /// paths declare differently ([class.member.lookup]/6.2).
    pub(in crate::sema) fn find_method_overloads_checked(
        &self,
        class_name: &str,
        method_name: &str,
        receiver_const: bool,
    ) -> Result<Vec<FunctionSig>, CompileError> {
        if class_name.is_empty() {
            return Ok(Vec::new());
        }
        match self.member_lookup(class_name, method_name, MemberFilter::Methods) {
            MemberLookup::Found { decls, .. } => Ok(decls
                .iter()
                .filter_map(|decl| match &decl.kind {
                    MemberKind::Method(sig) => Some(sig.clone()),
                    _ => None,
                })
                // A const object only calls const members ([over.match.funcs]).
                .filter(|sig| !receiver_const || crate::sema::sig_receiver_is_const(sig))
                .collect()),
            MemberLookup::Ambiguous => Err(CompileError::new(
                format!("reference to '{}' is ambiguous", method_name),
                self.current_line,
                self.current_col,
            )),
            MemberLookup::NotFound => Ok(Vec::new()),
        }
    }

    /// Finds a method with an exact parameter count (including the implicit receiver).
    pub fn find_method_with_param_count(
        &self,
        class_name: &str,
        method_name: &str,
        param_count: usize,
        receiver_const: bool,
    ) -> Option<FunctionSig> {
        let overloads =
            self.find_method_overloads_in_class(class_name, method_name, receiver_const);
        overloads
            .into_iter()
            .find(|s| s.param_types.len() == param_count)
    }

    fn collect_static_methods(
        &self,
        class_name: &str,
        method_name: &str,
        methods: &mut Vec<FunctionSig>,
        visited: &mut Vec<String>,
    ) {
        if visited.iter().any(|name| name == class_name) {
            return;
        }
        visited.push(class_name.to_string());
        let qual_name = format!("{}::{}", class_name, method_name);
        if let Some(sigs) = self.functions.get(&qual_name) {
            methods.extend(sigs.iter().filter(|sig| sig.is_static).cloned());
        }
        if let Some(layout) = self.struct_layouts.get(class_name) {
            for base in &layout.base_classes {
                self.collect_static_methods(base, method_name, methods, visited);
            }
        }
    }

    pub(in crate::sema) fn check_nested_type_access(
        &self,
        sname: &str,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let Some((parent, child)) = sname.rsplit_once("::") else {
            return Ok(());
        };
        let p_clean = QualifiedName::new(parent).plain();
        let Some(layout) = self
            .struct_layouts
            .get(parent)
            .or_else(|| self.struct_layouts.get(p_clean))
        else {
            return Ok(());
        };
        if layout.private_members.contains(child) || layout.private_members.contains(sname) {
            let cur_clean = self
                .current_class
                .as_deref()
                .map(|c| QualifiedName::new(c).plain());
            let s_clean = QualifiedName::new(sname).plain();
            let in_class = match cur_clean {
                Some(cur) => {
                    cur == p_clean
                        || cur.starts_with(&format!("{p_clean}::"))
                        || cur.starts_with(&format!("{p_clean}<"))
                        || cur.contains(sname)
                        || cur.contains(s_clean)
                }
                None => false,
            };
            if !in_class {
                let error = CompileError::new(
                    format!("'{child}' is a private member of '{p_clean}'"),
                    line,
                    col,
                );
                return Err(if self.in_substitution_context {
                    error.with_kind(crate::diagnostics::ErrorKind::Substitution)
                } else {
                    error
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
