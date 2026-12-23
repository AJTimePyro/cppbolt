//! [class.member.lookup] declaration-set and subobject-set merge.
//!
//! No virtual inheritance is supported, so a subobject is identified by the
//! sequence of direct-base indices from the class where lookup started.

use crate::collections::HashMap;
use crate::sema::*;

/// One declaration found by a lookup.
#[derive(Debug, Clone)]
pub(in crate::sema) struct MemberDecl {
    /// The class that declares the member.
    pub owner: String,
    pub kind: MemberKind,
}

/// The declaration a member name designates. A using-declaration is replaced
/// by the member it designates in the declaration set ([class.member.lookup]/4).
#[derive(Debug, Clone)]
pub(in crate::sema) enum MemberKind {
    Field(StructField),
    Method(FunctionSig),
    Static(VarSymbol),
    NestedType(String),
    Enumerator(String),
}

impl MemberKind {
    /// Identity of the declaration inside a declaration set: the same
    /// declaration reached through two subobjects must collapse to one entry.
    fn key(&self) -> String {
        match self {
            MemberKind::Field(field) => format!("F{}#{}", field.name, field.offset),
            MemberKind::Method(sig) => format!("M{}", sig.mangled_name),
            MemberKind::Static(sym) => format!("S{}", sym.name),
            MemberKind::NestedType(name) => format!("T{}", name),
            MemberKind::Enumerator(name) => format!("E{}", name),
        }
    }
}

/// Which declarations a lookup considers ([class.member.lookup]/4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::sema) enum MemberFilter {
    All,
    Fields,
    Methods,
}

impl MemberFilter {
    fn accepts(self, kind: &MemberKind) -> bool {
        match self {
            MemberFilter::All => true,
            MemberFilter::Fields => matches!(kind, MemberKind::Field(_)),
            MemberFilter::Methods => matches!(kind, MemberKind::Method(_)),
        }
    }
}

impl MemberDecl {
    /// Identity of the declaration inside a declaration set.
    fn key(&self) -> String {
        format!("{}::{}", self.owner, self.kind.key())
    }

    /// The field this declaration names, if it is one.
    pub(in crate::sema) fn field(&self) -> Option<&StructField> {
        match &self.kind {
            MemberKind::Field(field) => Some(field),
            _ => None,
        }
    }
}

/// A base-class subobject, as the direct-base indices from the lookup root.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::sema) struct BasePath(Vec<usize>);

impl BasePath {
    fn prefixed(&self, edge: usize) -> Self {
        let mut path = self.clone();
        path.0.insert(0, edge);
        path
    }

    /// True for the empty path, the subobject set of an own declaration (/4).
    pub(in crate::sema) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The result of [class.member.lookup]/3-7 for one name.
#[derive(Debug, Clone)]
pub(in crate::sema) enum MemberLookup {
    /// /7: the declaration set. A non-static member is then used through a
    /// single subobject (/5); static members, nested types and enumerators
    /// ignore the subobject set (/9).
    Found {
        decls: Vec<MemberDecl>,
        subobjects: Vec<BasePath>,
    },
    /// /6.2: an invalid declaration set, which is ill-formed (/7).
    Ambiguous,
    NotFound,
}

impl MemberLookup {
    /// The declaring class when lookup found exactly one declaration.
    pub(in crate::sema) fn single_owner(&self) -> Option<&str> {
        match self {
            MemberLookup::Found { decls, .. } if decls.len() == 1 => Some(&decls[0].owner),
            _ => None,
        }
    }
}

/// The intermediate set of /3-6, where /6.2 is still merged further.
#[derive(Debug, Clone)]
enum LookupSet {
    Empty,
    /// [class.member.lookup]/6.2: an invalid declaration set.
    Invalid {
        subobjects: Vec<BasePath>,
    },
    Members {
        decls: Vec<MemberDecl>,
        subobjects: Vec<BasePath>,
    },
}

impl LookupSet {
    fn subobjects(&self) -> &[BasePath] {
        match self {
            LookupSet::Empty => &[],
            LookupSet::Invalid { subobjects } => subobjects,
            LookupSet::Members { subobjects, .. } => subobjects,
        }
    }

    fn prefix(&mut self, edge: usize) {
        let paths = match self {
            LookupSet::Empty => return,
            LookupSet::Invalid { subobjects } => subobjects,
            LookupSet::Members { subobjects, .. } => subobjects,
        };
        for path in paths.iter_mut() {
            *path = path.prefixed(edge);
        }
    }

    fn into_lookup(self) -> MemberLookup {
        match self {
            LookupSet::Empty => MemberLookup::NotFound,
            LookupSet::Invalid { .. } => MemberLookup::Ambiguous,
            LookupSet::Members { decls, subobjects } => MemberLookup::Found { decls, subobjects },
        }
    }
}

fn push_unique(paths: &mut Vec<BasePath>, path: BasePath) {
    if !paths.contains(&path) {
        paths.push(path);
    }
}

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

fn decl_keys(decls: &[MemberDecl]) -> Vec<String> {
    let mut keys: Vec<String> = decls.iter().map(MemberDecl::key).collect();
    keys.sort();
    keys.dedup();
    keys
}

/// True when `inner` names a base subobject of `outer`. Without virtual
/// inheritance every subobject is a tree node, so the path prefix decides.
fn is_base_subobject(inner: &BasePath, outer: &BasePath) -> bool {
    outer.0.starts_with(&inner.0)
}

/// Merges two lookup sets with [class.member.lookup]/6.1-6.3.
fn merge(into: LookupSet, next: LookupSet) -> LookupSet {
    let (a, b) = match (into, next) {
        (LookupSet::Empty, set) | (set, LookupSet::Empty) => return set,
        (a, b) => (a, b),
    };
    // 6.1: if every subobject of b is a base subobject of a subobject of a,
    // the declaration set of a is kept; symmetrically for b.
    let b_into_a = !b.subobjects().is_empty()
        && b.subobjects()
            .iter()
            .all(|p| a.subobjects().iter().any(|q| is_base_subobject(p, q)));
    if b_into_a {
        return a;
    }
    let a_into_b = !a.subobjects().is_empty()
        && a.subobjects()
            .iter()
            .all(|p| b.subobjects().iter().any(|q| is_base_subobject(p, q)));
    if a_into_b {
        return b;
    }
    let mut subobjects = a.subobjects().to_vec();
    for path in b.subobjects() {
        push_unique(&mut subobjects, path.clone());
    }
    match (&a, &b) {
        (LookupSet::Members { decls: da, .. }, LookupSet::Members { decls: db, .. }) => {
            if decl_keys(da) != decl_keys(db) {
                return LookupSet::Invalid { subobjects };
            }
            // 6.3: the shared declarations, with the union of the subobjects.
            let mut decls = da.clone();
            let mut seen: crate::collections::HashSet<String> =
                decls.iter().map(MemberDecl::key).collect();
            for decl in db {
                if seen.insert(decl.key()) {
                    decls.push(decl.clone());
                }
            }
            LookupSet::Members { decls, subobjects }
        }
        _ => LookupSet::Invalid { subobjects },
    }
}

/// [class.member.lookup]/3-7 for one name.
///
/// `bases` and `own` abstract the class graph so the merge can be tested
/// independently of where declarations live. The class graph is a DAG, so the
/// recursion is memoized per class; without the memo it is exponential in the
/// depth of a repeated diamond.
fn lookup_set(
    class: &str,
    bases: &dyn Fn(&str) -> Vec<String>,
    own: &dyn Fn(&str) -> Vec<MemberDecl>,
) -> LookupSet {
    let mut memo: HashMap<String, LookupSet> = HashMap::default();
    lookup_set_memo(class, bases, own, &mut memo)
}

fn lookup_set_memo(
    class: &str,
    bases: &dyn Fn(&str) -> Vec<String>,
    own: &dyn Fn(&str) -> Vec<MemberDecl>,
    memo: &mut HashMap<String, LookupSet>,
) -> LookupSet {
    if let Some(set) = memo.get(class) {
        return set.clone();
    }
    // /4: an own declaration (including a using-declaration) ends the search
    // with `{C}` as the subobject set.
    let own_decls = own(class);
    let result = if own_decls.is_empty() {
        let mut acc = LookupSet::Empty;
        for (edge, base) in bases(class).iter().enumerate() {
            let mut set = lookup_set_memo(base, bases, own, memo);
            set.prefix(edge);
            acc = merge(acc, set);
        }
        acc
    } else {
        LookupSet::Members {
            decls: own_decls,
            subobjects: vec![BasePath(Vec::new())],
        }
    };
    memo.insert(class.to_string(), result.clone());
    result
}

impl Sema {
    /// Layout under the written spelling or its `std::` alternate.
    fn lookup_layout(&self, class: &str) -> Option<&StructLayout> {
        self.struct_layouts.get(class).or_else(|| {
            let alt = QualifiedName::new(class).alternate().into_owned();
            self.struct_layouts.get(&alt)
        })
    }

    /// Start offset of the class's own fields, after every direct base.
    /// `layout.fields` holds inherited entries first, so an offset at or after
    /// this cursor belongs to the class itself.
    fn own_field_start(&self, class: &str) -> usize {
        let Some(layout) = self.lookup_layout(class) else {
            return 0;
        };
        layout
            .direct_base_offsets
            .iter()
            .filter_map(|(name, offset)| {
                let base = self.lookup_layout(name)?;
                // An empty base at offset zero does not advance the cursor.
                if *offset == 0 && base.fields.is_empty() && !base.has_vtable {
                    Some(0)
                } else {
                    Some(offset.saturating_add(base.size))
                }
            })
            .max()
            .unwrap_or(0)
    }

    /// The declarations of `name` that `class` itself declares (/4).
    fn own_field_decls(&self, class: &str, name: &str) -> Vec<MemberDecl> {
        let Some(layout) = self.lookup_layout(class) else {
            return Vec::new();
        };
        let own_start = self.own_field_start(class);
        layout
            .fields
            .iter()
            .filter(|field| field.name == name && field.offset >= own_start)
            .map(|field| MemberDecl {
                owner: class.to_string(),
                kind: MemberKind::Field(field.clone()),
            })
            .collect()
    }

    /// The declarations of `name` that `class` itself declares (/4), keeping
    /// only the kinds `filter` accepts.
    fn own_member_decls(&self, class: &str, name: &str, filter: MemberFilter) -> Vec<MemberDecl> {
        let mut decls = self.own_field_decls(class, name);
        // Methods may be registered under either the written or the implicit
        // `std` spelling of the class.
        let mut spellings = vec![class.to_string()];
        if let Some(alias) = QualifiedName::new(class).implicit_alias() {
            spellings.push(alias.into_owned());
        }
        for spelling in &spellings {
            let qual = format!("{}::{}", spelling, name);
            if let Some(sigs) = self.functions.get(&qual) {
                for sig in sigs.iter().filter(|sig| {
                    sig.declaring_class.as_deref() == Some(spelling.as_str())
                        || sig.declaring_class.as_deref() == Some(class)
                }) {
                    decls.push(MemberDecl {
                        owner: sig
                            .declaring_class
                            .clone()
                            .unwrap_or_else(|| class.to_string()),
                        kind: MemberKind::Method(sig.clone()),
                    });
                }
            }
        }
        let qual = format!("{}::{}", class, name);
        if let Some(sym) = self.global_vars.get(&qual).filter(|sym| sym.name == qual) {
            decls.push(MemberDecl {
                owner: class.to_string(),
                kind: MemberKind::Static(sym.clone()),
            });
        }
        if self.struct_layouts.contains_key(&qual) || self.type_aliases.contains_key(&qual) {
            decls.push(MemberDecl {
                owner: class.to_string(),
                kind: MemberKind::NestedType(qual.clone()),
            });
        }
        if self.enum_values.contains_key(&qual) {
            decls.push(MemberDecl {
                owner: class.to_string(),
                kind: MemberKind::Enumerator(qual),
            });
        }
        // A using-declaration is replaced by the members it designates (/4).
        if let Some(usings) = self.using_members.get(class) {
            for using in usings.iter().filter(|using| using.member == name) {
                for decl in &using.decls {
                    if !decls.iter().any(|existing| existing.key() == decl.key()) {
                        decls.push(decl.clone());
                    }
                }
            }
        }
        let mut seen = crate::collections::HashSet::default();
        decls.retain(|decl| seen.insert(decl.key()));
        decls.retain(|decl| filter.accepts(&decl.kind));
        decls
    }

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

    fn resolve_using_member(&mut self, class: &str, member: &UsingMemberDecl) {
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

    /// [class.member.lookup]/3-7 for the member `name` in `class`. Ambiguity is
    /// reported, not resolved: /5 and /9 are rules for the consumer.
    pub(in crate::sema) fn member_lookup(
        &self,
        class: &str,
        name: &str,
        filter: MemberFilter,
    ) -> MemberLookup {
        if class.is_empty() {
            return MemberLookup::NotFound;
        }
        let bases = |c: &str| {
            self.lookup_layout(c)
                .map(|l| l.base_classes.clone())
                .unwrap_or_default()
        };
        let own = |c: &str| self.own_member_decls(c, name, filter);
        lookup_set(class, &bases, &own).into_lookup()
    }

    /// Offset of a subobject path from the lookup root.
    pub(in crate::sema) fn subobject_path_offset(
        &self,
        class: &str,
        path: &BasePath,
    ) -> Option<usize> {
        let mut current = class.to_string();
        let mut offset = 0usize;
        for &edge in &path.0 {
            let layout = self.lookup_layout(&current)?;
            let (base, base_offset) = layout.direct_base_offsets.get(edge)?;
            offset = offset.checked_add(*base_offset)?;
            current = base.clone();
        }
        Some(offset)
    }
}

#[cfg(test)]
mod tests;
