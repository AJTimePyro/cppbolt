use super::class_parts::substitute_struct;
use super::functions::{SubstContext, substitute_function};
use super::types::substitute_type;
use crate::sema::*;

#[test]
fn test_substitute_scalar_type() -> Result<(), Box<dyn std::error::Error>> {
    let mut mapping = crate::collections::HashMap::default();
    mapping.insert("T".to_string(), TemplateArg::Type(Type::Int));

    let t_param = Type::TypeParam("T".to_string());
    assert_eq!(substitute_type(&t_param, &mapping, None)?, Type::Int);

    let ptr = Type::Pointer(Box::new(Type::TypeParam("T".to_string())));
    assert_eq!(
        substitute_type(&ptr, &mapping, None)?,
        Type::Pointer(Box::new(Type::Int))
    );
    Ok(())
}

#[test]
fn test_substitute_injected_class_name() -> Result<(), Box<dyn std::error::Error>> {
    let mapping = crate::collections::HashMap::default();
    let target_ty = Type::Struct("Holder<int>".to_string());
    let bare = Type::Struct("Holder".to_string());

    let res = substitute_type(&bare, &mapping, Some(("Holder", &target_ty)))?;
    assert_eq!(res, target_ty);
    Ok(())
}

fn dummy_func(name: &str, ret: Type, param: Type, is_const: bool) -> FunctionDecl {
    FunctionDecl {
        qualifiers: FunctionQualifiers::default(),
        noexcept_expr: None,
        substituted_noexcept_expr: None,
        name: name.to_string(),
        return_type: ret,
        params: vec![Param {
            name: "val".to_string(),
            ty: param,
            default_val: None,
            is_pack: false,
        }],
        body: None,
        is_virtual: false,
        is_pure_virtual: false,
        is_const,
        is_explicit: false,
        ref_qualifier: Default::default(),
        is_static: false,
        ctor_initializers: Vec::new(),
        template_params: Vec::new(),
        line: 1,
        col: 1,
    }
}

#[test]
fn test_substitute_function() -> Result<(), Box<dyn std::error::Error>> {
    let mut mapping = crate::collections::HashMap::default();
    mapping.insert("T".to_string(), TemplateArg::Type(Type::Int));
    let func = dummy_func(
        "get",
        Type::TypeParam("T".to_string()),
        Type::TypeParam("T".to_string()),
        true,
    );
    let subst = substitute_function(&func, &mapping, None, None)?;
    assert_eq!(subst.return_type, Type::Int);
    assert_eq!(subst.params[0].ty, Type::Int);
    Ok(())
}

#[test]
fn test_substitute_struct() -> Result<(), Box<dyn std::error::Error>> {
    let mut mapping = crate::collections::HashMap::default();
    mapping.insert("T".to_string(), TemplateArg::Type(Type::Int));
    let tclass = TemplateClass {
        name: "Holder".to_string(),
        pattern_args: None,
        is_class: true,
        is_final: false,
        base_classes: Vec::new(),
        base_access: Vec::new(),
        base_virtual: Vec::new(),
        fields: vec![("value".to_string(), Type::TypeParam("T".to_string()), None)],
        methods: vec![dummy_func(
            "Holder",
            Type::Void,
            Type::TypeParam("T".to_string()),
            false,
        )],
        friends: Vec::new(),
        friend_types: Vec::new(),
        static_fields: Vec::new(),
        private_members: Vec::new(),
        protected_members: Vec::new(),
        mutable_members: Vec::new(),
        inherited_ctor_bases: Vec::new(),
        using_members: Vec::new(),
        nested_structs: Vec::new(),
        member_aliases: Vec::new(),
        static_asserts: Vec::new(),
        alignment: None,
    };

    let mut ctx = SubstContext {
        mapping: &mapping,
        injected_class: None,
        pos: (1, 1),
        struct_aligns: None,
        sema: None,
    };
    let subst = substitute_struct(&tclass, "Holder<int>", &mut ctx)?;
    let Decl::StructDecl {
        name,
        fields,
        methods,
        ..
    } = subst
    else {
        unreachable!("expected StructDecl");
    };
    assert_eq!(name, "Holder<int>");
    assert_eq!(fields[0].1, Type::Int);
    assert_eq!(methods[0].name, "Holder<int>");
    assert_eq!(methods[0].params[0].ty, Type::Int);
    Ok(())
}
