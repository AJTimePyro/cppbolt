use super::*;
use crate::collections::HashSet;

fn layout(base_classes: Vec<String>) -> StructLayout {
    StructLayout {
        is_class: true,
        is_final: false,
        has_user_declared_constructors: false,
        base_classes,
        base_access: Vec::new(),
        base_virtual: Vec::new(),
        virtual_bases: Vec::new(),
        virtual_base_offsets: Vec::new(),
        nonvirtual_size: 4,
        vbptr_offset: None,
        base_offsets: Vec::new(),
        direct_base_offsets: Vec::new(),
        fields: Vec::new(),
        size: 4,
        align: 4,
        has_vtable: false,
        vtable_slots: Vec::new(),
        vtables: Vec::new(),
        dropped_vtables: Vec::new(),
        private_members: HashSet::default(),
        protected_members: HashSet::default(),
        is_abstract: false,
        pure_virtuals: HashSet::default(),
        final_methods: Vec::new(),
    }
}

fn method(name: &str, mangled_name: &str, is_static: bool) -> FunctionSig {
    FunctionSig {
        qualifiers: FunctionQualifiers::default(),
        name: name.to_string(),
        mangled_name: mangled_name.to_string(),
        return_type: Type::Int,
        param_types: vec![Type::Int],
        default_args: vec![None],
        is_static,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        declaring_class: name.rsplit_once("::").map(|(owner, _)| owner.to_string()),
    }
}

#[test]
fn finds_static_methods_in_secondary_bases_only() {
    let mut sema = Sema::new();
    sema.struct_layouts
        .insert("C".to_string(), layout(vec!["B".to_string()]));
    sema.struct_layouts
        .insert("B".to_string(), layout(Vec::new()));
    sema.register_function(method("B::add", "B_add_i_i", true));
    sema.register_function(method("B::run", "B_run_i_i", false));

    let statics = sema.find_static_methods_in_class("C", "add");
    assert_eq!(statics.len(), 1);
    assert_eq!(statics[0].mangled_name, "B_add_i_i");
    assert!(sema.find_static_methods_in_class("C", "run").is_empty());
}
