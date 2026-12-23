//! Unit tests of the [class.member.lookup] merge and its Sema wiring.

use super::*;

fn layout(bases: &[&str]) -> StructLayout {
    StructLayout {
        is_class: true,
        is_final: false,
        has_user_declared_constructors: false,
        base_classes: bases.iter().map(|b| b.to_string()).collect(),
        base_access: Vec::new(),
        base_offsets: Vec::new(),
        direct_base_offsets: bases
            .iter()
            .enumerate()
            .map(|(i, b)| (b.to_string(), i * 4))
            .collect(),
        fields: Vec::new(),
        size: 4,
        align: 4,
        has_vtable: false,
        vtable_slots: Vec::new(),
        vtables: Vec::new(),
        private_members: crate::collections::HashSet::default(),
        is_abstract: false,
        pure_virtuals: crate::collections::HashSet::default(),
        final_methods: Vec::new(),
    }
}

fn field(name: &str, offset: usize) -> MemberDecl {
    MemberDecl {
        owner: String::new(),
        field: StructField {
            name: name.to_string(),
            ty: Type::Int,
            offset,
            default_init: None,
            is_mutable: false,
        },
    }
}

fn owned(owner: &str, name: &str) -> MemberDecl {
    MemberDecl {
        owner: owner.to_string(),
        field: StructField {
            name: name.to_string(),
            ty: Type::Int,
            offset: 0,
            default_init: None,
            is_mutable: false,
        },
    }
}

fn run(
    bases: &HashMap<String, Vec<String>>,
    own: &HashMap<String, Vec<MemberDecl>>,
    class: &str,
) -> LookupSet {
    let b = |c: &str| bases.get(c).cloned().unwrap_or_default();
    let o = |c: &str| own.get(c).cloned().unwrap_or_default();
    lookup_set(class, &b, &o)
}

/// The declaration and subobject sets of a successful lookup; empty on an
/// invalid set so the following assertions report the mismatch.
fn members(set: LookupSet) -> (Vec<MemberDecl>, Vec<BasePath>) {
    match set {
        LookupSet::Members { decls, subobjects } => (decls, subobjects),
        _ => (Vec::new(), Vec::new()),
    }
}

/// The declaration and subobject sets of a found member lookup.
fn found(lookup: MemberLookup) -> (Vec<MemberDecl>, Vec<BasePath>) {
    match lookup {
        MemberLookup::Found { decls, subobjects } => (decls, subobjects),
        _ => (Vec::new(), Vec::new()),
    }
}

fn map_bases(entries: &[(&str, &[&str])]) -> HashMap<String, Vec<String>> {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect()))
        .collect()
}

fn map_own(entries: &[(&str, Vec<MemberDecl>)]) -> HashMap<String, Vec<MemberDecl>> {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

#[test]
fn diamond_of_same_declaration_finds_one_declaration_and_two_subobjects() {
    // S(x,Z) = {{A::x}, {X in Z, Y in Z}}. Object access is rejected later by
    // [expr.ref]/5, not by the lookup itself.
    let bases = map_bases(&[("Z", &["X", "Y"]), ("X", &["A"]), ("Y", &["A"])]);
    let own = map_own(&[("A", vec![field("x", 0)])]);
    let (decls, subobjects) = members(run(&bases, &own, "Z"));
    assert_eq!(decls.len(), 1);
    assert_eq!(subobjects.len(), 2);
    assert_eq!(subobjects[0].0, vec![0, 0]);
    assert_eq!(subobjects[1].0, vec![1, 0]);
}

#[test]
fn distinct_declarations_are_invalid() {
    let bases = map_bases(&[("Z", &["X", "Y"])]);
    let own = map_own(&[("X", vec![field("x", 0)]), ("Y", vec![field("x", 4)])]);
    assert!(matches!(run(&bases, &own, "Z"), LookupSet::Invalid { .. }));
}

#[test]
fn own_declaration_hides_bases() {
    let bases = map_bases(&[("D", &["B"])]);
    let own = map_own(&[("B", vec![owned("B", "x")]), ("D", vec![owned("D", "x")])]);
    let (decls, subobjects) = members(run(&bases, &own, "D"));
    assert_eq!(decls.len(), 1);
    assert_eq!(decls[0].owner, "D");
    assert_eq!(subobjects, vec![BasePath(Vec::new())]);
}

#[test]
fn using_declaration_makes_own_declaration() {
    // `struct Z : X, Y { using X::x; };` contributes X's designated member as
    // an own declaration of Z (/4), so lookup is unambiguous; the ambiguous
    // base conversion is still rejected later (/18, [expr.ref]/5).
    let bases = map_bases(&[("Z", &["X", "Y"]), ("X", &["A"]), ("Y", &["A"])]);
    let own = map_own(&[("A", vec![owned("A", "x")]), ("Z", vec![owned("A", "x")])]);
    let (decls, subobjects) = members(run(&bases, &own, "Z"));
    assert_eq!(decls.len(), 1);
    assert_eq!(subobjects, vec![BasePath(Vec::new())]);
}

#[test]
fn repeated_base_keeps_each_subobject_path() {
    // Z : X, Y and Y : X, so X is reached directly and through Y. Without
    // virtual inheritance these are two distinct subobjects.
    let bases = map_bases(&[("Z", &["X", "Y"]), ("Y", &["X"])]);
    let own = map_own(&[("X", vec![field("x", 0)])]);
    let (_, subobjects) = members(run(&bases, &own, "Z"));
    assert_eq!(subobjects.len(), 2);
}

#[test]
fn same_declaration_through_shared_path_is_not_duplicated() {
    let bases = map_bases(&[("Z", &["X", "Y"]), ("X", &["M"]), ("Y", &["M"])]);
    let own = map_own(&[("M", vec![field("t", 0)])]);
    let (_, subobjects) = members(run(&bases, &own, "Z"));
    assert_eq!(subobjects.len(), 2);
}

#[test]
fn sema_backed_lookup_finds_the_shared_field_through_two_subobjects() {
    let mut sema = Sema::new();
    sema.struct_layouts.insert("A".into(), layout(&[]));
    sema.struct_layouts.insert("X".into(), layout(&["A"]));
    sema.struct_layouts.insert("Y".into(), layout(&["A"]));
    sema.struct_layouts.insert("Z".into(), layout(&["X", "Y"]));
    if let Some(a) = sema.struct_layouts.get_mut("A") {
        a.fields.push(StructField {
            name: "v".to_string(),
            ty: Type::Int,
            offset: 0,
            default_init: None,
            is_mutable: false,
        });
    }
    let (decls, subobjects) = found(sema.member_lookup("Z", "v"));
    assert_eq!(decls.len(), 1);
    assert_eq!(decls[0].owner, "A");
    assert_eq!(subobjects.len(), 2);

    // A declaration in each branch makes the name ambiguous.
    for branch in ["X", "Y"] {
        if let Some(l) = sema.struct_layouts.get_mut(branch) {
            l.fields.push(StructField {
                name: "w".to_string(),
                ty: Type::Int,
                offset: 4,
                default_init: None,
                is_mutable: false,
            });
            l.size = 8;
        }
    }
    assert!(matches!(
        sema.member_lookup("Z", "w"),
        MemberLookup::Ambiguous
    ));

    // A declaration in the derived class hides both base declarations.
    if let Some(z) = sema.struct_layouts.get_mut("Z") {
        z.direct_base_offsets = vec![("X".into(), 0), ("Y".into(), 8)];
        z.size = 20;
        z.fields.push(StructField {
            name: "w".to_string(),
            ty: Type::Int,
            offset: 16,
            default_init: None,
            is_mutable: false,
        });
    }
    let (decls, subobjects) = found(sema.member_lookup("Z", "w"));
    assert_eq!(decls.len(), 1);
    assert_eq!(decls[0].owner, "Z");
    assert_eq!(subobjects, vec![BasePath(Vec::new())]);
}
