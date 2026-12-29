//! Unit tests of the [class.member.lookup] merge and its Sema wiring.

use super::*;

fn layout(bases: &[&str]) -> StructLayout {
    StructLayout {
        is_class: true,
        is_final: false,
        has_user_declared_constructors: false,
        base_classes: bases.iter().map(|b| b.to_string()).collect(),
        base_access: Vec::new(),
        base_virtual: vec![false; bases.len()],
        virtual_bases: Vec::new(),
        virtual_base_offsets: Vec::new(),
        nonvirtual_size: 4,
        vbptr_offset: None,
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
        dropped_vtables: Vec::new(),
        private_members: crate::collections::HashSet::default(),
        protected_members: crate::collections::HashSet::default(),
        is_abstract: false,
        pure_virtuals: crate::collections::HashSet::default(),
        final_methods: Vec::new(),
    }
}

fn field(name: &str, offset: usize) -> MemberDecl {
    MemberDecl {
        owner: String::new(),
        kind: MemberKind::Field(StructField {
            name: name.to_string(),
            ty: Type::Int,
            offset,
            default_init: None,
            is_mutable: false,
        }),
    }
}

fn owned(owner: &str, name: &str) -> MemberDecl {
    MemberDecl {
        owner: owner.to_string(),
        kind: MemberKind::Field(StructField {
            name: name.to_string(),
            ty: Type::Int,
            offset: 0,
            default_init: None,
            is_mutable: false,
        }),
    }
}

fn method(owner: &str, mangled: &str) -> MemberDecl {
    MemberDecl {
        owner: owner.to_string(),
        kind: MemberKind::Method(FunctionSig {
            name: mangled.rsplit("::").next().unwrap_or(mangled).to_string(),
            mangled_name: mangled.to_string(),
            return_type: Type::Int,
            param_types: Vec::new(),
            default_args: Vec::new(),
            is_static: false,
            is_explicit: false,
            ref_qualifier: RefQualifier::None,
            qualifiers: FunctionQualifiers::default(),
            declaring_class: Some(owner.to_string()),
        }),
    }
}

fn static_member(owner: &str, name: &str) -> MemberDecl {
    MemberDecl {
        owner: owner.to_string(),
        kind: MemberKind::Static(VarSymbol {
            name: format!("{}::{}", owner, name),
            ty: Type::Int,
            is_global: true,
            is_param: false,
            stack_offset: 0,
        }),
    }
}

fn nested_type(owner: &str, name: &str) -> MemberDecl {
    MemberDecl {
        owner: owner.to_string(),
        kind: MemberKind::NestedType(format!("{}::{}", owner, name)),
    }
}

fn enumerator(owner: &str, name: &str) -> MemberDecl {
    MemberDecl {
        owner: owner.to_string(),
        kind: MemberKind::Enumerator(format!("{}::{}", owner, name)),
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
    assert!(matches!(run(&bases, &own, "Z"), LookupSet::Invalid));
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
    let (decls, subobjects) = found(sema.member_lookup("Z", "v", MemberFilter::All));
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
        sema.member_lookup("Z", "w", MemberFilter::All),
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
    let (decls, subobjects) = found(sema.member_lookup("Z", "w", MemberFilter::All));
    assert_eq!(decls.len(), 1);
    assert_eq!(decls[0].owner, "Z");
    assert_eq!(subobjects, vec![BasePath(Vec::new())]);
}

#[test]
fn method_through_two_subobjects_is_one_declaration() {
    let bases = map_bases(&[("Z", &["X", "Y"]), ("X", &["A"]), ("Y", &["A"])]);
    let own = map_own(&[("A", vec![method("A", "A::f()")])]);
    let (decls, subobjects) = members(run(&bases, &own, "Z"));
    assert_eq!(decls.len(), 1);
    assert!(matches!(decls[0].kind, MemberKind::Method(_)));
    assert_eq!(subobjects.len(), 2);
}

#[test]
fn distinct_methods_are_invalid() {
    let bases = map_bases(&[("Z", &["X", "Y"])]);
    let own = map_own(&[
        ("X", vec![method("X", "X::f()")]),
        ("Y", vec![method("Y", "Y::f()")]),
    ]);
    assert!(matches!(run(&bases, &own, "Z"), LookupSet::Invalid));
}

#[test]
fn static_through_repeated_base_is_one_declaration() {
    // [class.member.lookup]/9: a static member reached through several
    // subobjects is still one declaration; the subobject set is ignored later.
    let bases = map_bases(&[("Z", &["X", "Y"]), ("Y", &["X"])]);
    let own = map_own(&[("X", vec![static_member("X", "s")])]);
    let (decls, subobjects) = members(run(&bases, &own, "Z"));
    assert_eq!(decls.len(), 1);
    assert_eq!(subobjects.len(), 2);
}

#[test]
fn distinct_statics_are_invalid() {
    let bases = map_bases(&[("Z", &["X", "Y"])]);
    let own = map_own(&[
        ("X", vec![static_member("X", "s")]),
        ("Y", vec![static_member("Y", "s")]),
    ]);
    assert!(matches!(run(&bases, &own, "Z"), LookupSet::Invalid));
}

#[test]
fn nested_type_through_two_subobjects_is_one_declaration() {
    let bases = map_bases(&[("Z", &["X", "Y"]), ("X", &["A"]), ("Y", &["A"])]);
    let own = map_own(&[("A", vec![nested_type("A", "T")])]);
    let (decls, subobjects) = members(run(&bases, &own, "Z"));
    assert_eq!(decls.len(), 1);
    assert_eq!(subobjects.len(), 2);
}

#[test]
fn enumerator_through_two_subobjects_is_one_declaration() {
    let bases = map_bases(&[("Z", &["X", "Y"]), ("X", &["A"]), ("Y", &["A"])]);
    let own = map_own(&[("A", vec![enumerator("A", "E")])]);
    let (decls, subobjects) = members(run(&bases, &own, "Z"));
    assert_eq!(decls.len(), 1);
    assert_eq!(subobjects.len(), 2);
}

#[test]
fn a_field_and_a_method_of_one_name_are_distinct_declarations() {
    let bases = map_bases(&[("Z", &["X", "Y"])]);
    let own = map_own(&[
        ("X", vec![owned("X", "m")]),
        ("Y", vec![method("Y", "Y::m()")]),
    ]);
    assert!(matches!(run(&bases, &own, "Z"), LookupSet::Invalid));
}

#[test]
fn sema_backed_lookup_finds_a_using_declaration() {
    let mut sema = Sema::new();
    sema.struct_layouts.insert("B".into(), layout(&[]));
    sema.struct_layouts.insert("D".into(), layout(&["B"]));
    if let Some(b) = sema.struct_layouts.get_mut("B") {
        b.fields.push(StructField {
            name: "x".to_string(),
            ty: Type::Int,
            offset: 4,
            default_init: None,
            is_mutable: false,
        });
        b.size = 8;
    }
    if let Some(d) = sema.struct_layouts.get_mut("D") {
        d.direct_base_offsets = vec![("B".into(), 8)];
        d.base_offsets = vec![("B".into(), 8)];
        d.size = 16;
    }
    sema.using_members.insert(
        "D".into(),
        vec![ResolvedUsingMember {
            member: "x".into(),
            decls: vec![MemberDecl {
                owner: "B".into(),
                kind: MemberKind::Field(StructField {
                    name: "x".to_string(),
                    ty: Type::Int,
                    offset: 4,
                    default_init: None,
                    is_mutable: false,
                }),
            }],
            access_private: false,
            access_protected: false,
        }],
    );
    let (decls, subobjects) = found(sema.member_lookup("D", "x", MemberFilter::All));
    assert_eq!(decls.len(), 1);
    assert_eq!(decls[0].owner, "B");
    assert_eq!(subobjects, vec![BasePath(Vec::new())]);
    // The offset is the declaring class's field offset plus the base path.
    let field = sema.find_field_in_class("D", "x");
    assert_eq!(field.map(|field| field.offset), Some(12));
}

#[test]
fn a_using_declaration_does_not_make_an_ambiguous_base_usable() {
    // [expr.ref]/5: lookup is unambiguous but A is an ambiguous base of Z.
    let mut sema = Sema::new();
    for name in ["A", "X", "Y", "Z"] {
        let bases: &[&str] = match name {
            "X" | "Y" => &["A"],
            "Z" => &["X", "Y"],
            _ => &[],
        };
        sema.struct_layouts.insert(name.into(), layout(bases));
    }
    if let Some(a) = sema.struct_layouts.get_mut("A") {
        a.fields.push(StructField {
            name: "x".to_string(),
            ty: Type::Int,
            offset: 0,
            default_init: None,
            is_mutable: false,
        });
    }
    if let Some(z) = sema.struct_layouts.get_mut("Z") {
        z.base_offsets = vec![
            ("X".into(), 0),
            ("Y".into(), 4),
            ("A".into(), 0),
            ("A".into(), 4),
        ];
    }
    sema.using_members.insert(
        "Z".into(),
        vec![ResolvedUsingMember {
            member: "x".into(),
            decls: vec![MemberDecl {
                owner: "A".into(),
                kind: MemberKind::Field(StructField {
                    name: "x".to_string(),
                    ty: Type::Int,
                    offset: 0,
                    default_init: None,
                    is_mutable: false,
                }),
            }],
            access_private: false,
            access_protected: false,
        }],
    );
    let (decls, _) = found(sema.member_lookup("Z", "x", MemberFilter::All));
    assert_eq!(decls.len(), 1);
    assert!(sema.find_field_in_class("Z", "x").is_none());
}

#[test]
fn the_method_filter_ignores_fields() {
    let mut sema = Sema::new();
    sema.struct_layouts.insert("B".into(), layout(&[]));
    if let Some(b) = sema.struct_layouts.get_mut("B") {
        b.fields.push(StructField {
            name: "x".to_string(),
            ty: Type::Int,
            offset: 0,
            default_init: None,
            is_mutable: false,
        });
    }
    assert!(matches!(
        sema.member_lookup("B", "x", MemberFilter::Methods),
        MemberLookup::NotFound
    ));
    assert!(matches!(
        sema.member_lookup("B", "x", MemberFilter::Fields),
        MemberLookup::Found { .. }
    ));
}

#[test]
fn method_overloads_merge_on_subobject_paths() {
    let mut sema = Sema::new();
    for name in ["A", "X", "Y", "Z"] {
        let bases: &[&str] = match name {
            "X" | "Y" => &["A"],
            "Z" => &["X", "Y"],
            _ => &[],
        };
        sema.struct_layouts.insert(name.into(), layout(bases));
    }
    let MemberKind::Method(sig) = method("A", "A::f()").kind else {
        return;
    };
    sema.functions.insert("A::f".into(), vec![sig]);
    let overloads = sema.find_method_overloads_in_class("Z", "f", false);
    assert_eq!(overloads.len(), 1);
    assert_eq!(overloads[0].mangled_name, "A::f()");
}

#[test]
fn distinct_base_methods_are_ambiguous() {
    let mut sema = Sema::new();
    for name in ["X", "Y", "Z"] {
        let bases: &[&str] = if name == "Z" { &["X", "Y"] } else { &[] };
        sema.struct_layouts.insert(name.into(), layout(bases));
    }
    for owner in ["X", "Y"] {
        let MemberKind::Method(sig) = method(owner, &format!("{}::f()", owner)).kind else {
            return;
        };
        sema.functions.insert(format!("{}::f", owner), vec![sig]);
    }
    assert!(
        sema.find_method_overloads_checked("Z", "f", false).is_err(),
        "a name declared differently on two paths is invalid"
    );
}
