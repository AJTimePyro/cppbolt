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

/// Which declarations a consumer accepts after name lookup.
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

/// The result of merging lookup sets from non-virtual base subobjects.
#[derive(Debug, Clone)]
enum LookupSet {
    Empty,
    /// [class.member.lookup]/6.2: an invalid declaration set.
    Invalid,
    Members {
        decls: Vec<MemberDecl>,
        subobjects: Vec<BasePath>,
    },
}

impl LookupSet {
    fn prefix(&mut self, edge: usize) {
        if let LookupSet::Members { subobjects, .. } = self {
            for path in subobjects {
                *path = path.prefixed(edge);
            }
        }
    }

    fn into_lookup(self) -> MemberLookup {
        match self {
            LookupSet::Empty => MemberLookup::NotFound,
            LookupSet::Invalid => MemberLookup::Ambiguous,
            LookupSet::Members { decls, subobjects } => MemberLookup::Found { decls, subobjects },
        }
    }
}

/// The sorted keys of a declaration set, deduplicated by own-member lookup.
fn decl_keys(decls: &[MemberDecl]) -> Vec<String> {
    let mut keys: Vec<String> = decls.iter().map(MemberDecl::key).collect();
    keys.sort();
    keys
}

/// Merges sibling branches with [class.member.lookup]/6.2-6.3.
/// Paths start with different direct-base indices, so they are disjoint
/// and no path is a prefix of a path in the other set.
fn merge(into: LookupSet, next: LookupSet) -> LookupSet {
    match (into, next) {
        (LookupSet::Empty, set) | (set, LookupSet::Empty) => set,
        (
            LookupSet::Members {
                decls,
                mut subobjects,
            },
            LookupSet::Members {
                decls: other_decls,
                subobjects: other_subobjects,
            },
        ) if decl_keys(&decls) == decl_keys(&other_decls) => {
            subobjects.extend(other_subobjects);
            LookupSet::Members { decls, subobjects }
        }
        _ => LookupSet::Invalid,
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
    /// The registered spelling of a class that can already be looked up.
    pub(in crate::sema) fn formed_member_class(&self, name: &str) -> Option<String> {
        let name = self.canonical_class_name(name, self.current_class.as_deref());
        let canonical = self.identity_spelling(&name).unwrap_or(&name);
        [
            canonical,
            QualifiedName::new(canonical).alternate().as_ref(),
        ]
        .into_iter()
        .find(|name| {
            self.struct_layouts.contains_key(*name)
                || self.instantiated_class_definitions.contains_key(*name)
        })
        .map(str::to_string)
    }

    /// Layout under the written spelling or its `std::` alternate.
    fn lookup_layout(&self, class: &str) -> Option<&StructLayout> {
        self.struct_layouts
            .get(class)
            .or_else(|| {
                let alt = QualifiedName::new(class).alternate().into_owned();
                self.struct_layouts.get(&alt)
            })
            .or_else(|| {
                let plain = QualifiedName::new(class).plain().to_string();
                self.struct_layouts.get(&plain)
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
            .enumerate()
            .filter_map(|(edge, (name, offset))| {
                if layout.base_virtual.get(edge).copied().unwrap_or(false) {
                    return None;
                }
                let base = self.lookup_layout(name)?;
                // An empty base at offset zero does not advance the cursor.
                if *offset == 0 && base.fields.is_empty() && !base.has_vtable {
                    Some(0)
                } else {
                    Some(offset.saturating_add(base.nonvirtual_size))
                }
            })
            .max()
            .unwrap_or(0)
    }

    /// The data fields named `name` that `class` itself declares (/4).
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

    /// All declarations of `name` that `class` itself declares (/4), across
    /// member kinds and including members introduced by a using-declaration.
    fn own_member_decls(&self, class: &str, name: &str) -> Vec<MemberDecl> {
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
        for spelling in &spellings {
            let qual = format!("{}::{}", spelling, name);
            if let Some(sym) = self
                .global_vars
                .get(&qual)
                .filter(|sym| QualifiedName::new(&sym.name).matches(QualifiedName::new(&qual)))
            {
                decls.push(MemberDecl {
                    owner: class.to_string(),
                    kind: MemberKind::Static(sym.clone()),
                });
            }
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
                decls.extend(using.decls.iter().cloned());
            }
        }
        let mut seen = crate::collections::HashSet::default();
        decls.retain(|decl| seen.insert(decl.key()));
        decls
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
            if let Some(layout) = self.lookup_layout(c) {
                layout.base_classes.clone()
            } else {
                self.instantiated_class_definitions
                    .get(c)
                    .map(|definition| definition.base_classes.clone())
                    .unwrap_or_default()
            }
        };
        let own = |c: &str| self.own_member_decls(c, name);
        let mut result = lookup_set(class, &bases, &own).into_lookup();
        // A declaration of a different kind still hides names in bases.
        if let MemberLookup::Found { decls, .. } = &mut result {
            decls.retain(|decl| filter.accepts(&decl.kind));
            if decls.is_empty() {
                return MemberLookup::NotFound;
            }
        }
        result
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

mod using_decls;
pub(in crate::sema) use using_decls::ResolvedUsingMember;
#[cfg(test)]
mod tests;
