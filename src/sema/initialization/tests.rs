use crate::ast::types::FunctionQualifiers;
use crate::sema::*;

#[test]
fn test_narrowing_float_to_int_rejected() {
    let sema = Sema::new();
    let expr = Expr::FloatLiteral(3.25, Type::Double);
    let res = sema.check_narrowing(&expr, &Type::Double, &Type::Int, ExprPos::new(1, 1));
    assert!(matches!(res, Err(err) if err.to_string().contains("narrowing conversion")));
}

#[test]
fn test_narrowing_negative_to_unsigned_rejected() {
    let sema = Sema::new();
    let expr = Expr::IntLiteral(-1, Type::Int);
    let res = sema.check_narrowing(&expr, &Type::Int, &Type::UnsignedInt, ExprPos::new(1, 1));
    assert!(matches!(res, Err(err) if err.to_string().contains("narrowing conversion")));
}

#[test]
fn test_narrowing_overflow_constant_rejected() {
    let sema = Sema::new();
    let expr = Expr::IntLiteral(300, Type::Int);
    let res = sema.check_narrowing(&expr, &Type::Int, &Type::Char, ExprPos::new(1, 1));
    assert!(matches!(res, Err(err) if err.to_string().contains("narrowing conversion")));
}

#[test]
fn test_narrowing_ullong_max_to_long_long_rejected() {
    let sema = Sema::new();
    let expr = Expr::IntLiteral(u64::MAX as i128, Type::UnsignedLongLong);
    let res = sema.check_narrowing(
        &expr,
        &Type::UnsignedLongLong,
        &Type::LongLong,
        ExprPos::new(1, 1),
    );
    assert!(matches!(res, Err(err) if err.to_string().contains("narrowing conversion")));
}

#[test]
fn test_narrowing_signed_char_overflow_rejected() {
    let sema = Sema::new();
    let expr = Expr::IntLiteral(200, Type::Int);
    let res = sema.check_narrowing(&expr, &Type::Int, &Type::SignedChar, ExprPos::new(1, 1));
    assert!(matches!(res, Err(err) if err.to_string().contains("narrowing conversion")));
}

#[test]
fn test_fitting_constant_accepted() {
    let sema = Sema::new();
    let expr = Expr::IntLiteral(42, Type::Int);
    let res = sema.check_narrowing(&expr, &Type::Int, &Type::Char, ExprPos::new(1, 1));
    assert!(res.is_ok());
}

#[test]
fn test_fitting_negative_constant_accepted() {
    let sema = Sema::new();
    let expr = Expr::Unary {
        op: UnaryOp::Neg,
        expr: Box::new(Expr::IntLiteral(1, Type::Int)),
        pos: ExprPos::new(1, 1),
    };
    let res = sema.check_narrowing(&expr, &Type::Int, &Type::Char, ExprPos::new(1, 1));
    assert!(res.is_ok());
}

#[test]
fn test_user_declared_default_ctor_disqualifies_aggregate() {
    let mut sema = Sema::new();
    let layout = empty_layout();
    sema.struct_layouts.insert("HasDefCtor".to_string(), layout);
    assert!(!sema.is_cxx17_aggregate("HasDefCtor"));
}

#[test]
fn test_scalar_excess_elements_rejected() {
    let mut sema = Sema::new();
    let mut elems = vec![
        Expr::IntLiteral(1, Type::Int),
        Expr::IntLiteral(2, Type::Int),
    ];
    let res = sema.resolve_list_init(
        &Type::Int,
        &mut elems,
        InitContext::DirectList,
        ExprPos::new(1, 1),
    );
    assert!(
        matches!(res, Err(err) if err.to_string().contains("scalar initializer has multiple expressions"))
    );
}

#[test]
fn test_explicit_constructor_in_copy_list_rejected() {
    let mut sema = Sema::new();
    let layout = StructLayout {
        is_class: true,
        ..empty_layout()
    };
    sema.struct_layouts.insert("Foo".to_string(), layout);
    let sig = FunctionSig {
        qualifiers: FunctionQualifiers::default(),
        name: "Foo::Foo".to_string(),
        mangled_name: "_ZN3FooC1Ei".to_string(),
        return_type: Type::Void,
        param_types: vec![
            Type::Pointer(Box::new(Type::Struct("Foo".to_string()))),
            Type::Int,
        ],
        default_args: vec![None, None],
        is_static: false,
        is_explicit: true,
        ref_qualifier: RefQualifier::None,
        declaring_class: None,
    };
    sema.functions.insert("Foo::Foo".to_string(), vec![sig]);

    let mut elems = vec![Expr::IntLiteral(42, Type::Int)];
    let direct_res = sema.resolve_list_init(
        &Type::Struct("Foo".to_string()),
        &mut elems,
        InitContext::DirectList,
        ExprPos::new(1, 1),
    );
    assert!(direct_res.is_ok());

    let copy_res = sema.resolve_list_init(
        &Type::Struct("Foo".to_string()),
        &mut elems,
        InitContext::CopyListInitVar,
        ExprPos::new(1, 1),
    );
    assert!(
        matches!(copy_res, Err(err) if err.to_string().contains("is explicit in copy-list-initialization"))
    );
}

fn empty_layout() -> StructLayout {
    StructLayout {
        is_class: false,
        is_final: false,
        has_user_declared_constructors: true,
        base_classes: vec![],
        base_access: vec![],
        base_virtual: vec![],
        virtual_bases: vec![],
        virtual_base_offsets: vec![],
        nonvirtual_size: 4,
        vbptr_offset: None,
        base_offsets: vec![],
        direct_base_offsets: vec![],
        fields: vec![],
        size: 4,
        align: 4,
        has_vtable: false,
        vtable_slots: vec![],
        vtables: vec![],
        dropped_vtables: Vec::new(),
        private_members: HashSet::default(),
        protected_members: HashSet::default(),
        is_abstract: false,
        pure_virtuals: HashSet::default(),
        final_methods: Vec::new(),
    }
}

fn deleted_ctor_sig(
    name: &str,
    mangled: &str,
    params: Vec<Type>,
    is_explicit: bool,
) -> FunctionSig {
    FunctionSig {
        qualifiers: FunctionQualifiers {
            is_deleted: true,
            ..FunctionQualifiers::default()
        },
        name: format!("{name}::{name}"),
        mangled_name: mangled.to_string(),
        return_type: Type::Void,
        param_types: params,
        default_args: Vec::new(),
        is_static: false,
        is_explicit,
        ref_qualifier: RefQualifier::None,
        declaring_class: None,
    }
}

#[test]
fn test_deleted_default_aggregate_checks_bases_and_deleted_ctors() {
    let mut sema = Sema::new();
    let base_ok = empty_layout();
    sema.struct_layouts.insert("Base".to_string(), base_ok);
    sema.struct_layouts.insert("PrivBase".to_string(), {
        let mut l = empty_layout();
        l.base_classes = vec!["Base".to_string()];
        l.base_access = vec![crate::ast::BaseAccess::Private];
        l
    });
    sema.struct_layouts.insert("VirtBase".to_string(), {
        let mut l = empty_layout();
        l.base_classes = vec!["Base".to_string()];
        l.base_virtual = vec![true];
        l.virtual_bases = vec!["Base".to_string()];
        l
    });
    sema.struct_layouts
        .insert("DelCopy".to_string(), empty_layout());
    sema.struct_layouts
        .insert("DelExp".to_string(), empty_layout());

    let self_ptr = |n: &str| Type::Pointer(Box::new(Type::Struct(n.to_string())));
    sema.functions.insert(
        "PrivBase::PrivBase".to_string(),
        vec![deleted_ctor_sig(
            "PrivBase",
            "_ZN8PrivBaseC1Ev",
            vec![self_ptr("PrivBase")],
            false,
        )],
    );
    sema.functions.insert(
        "VirtBase::VirtBase".to_string(),
        vec![deleted_ctor_sig(
            "VirtBase",
            "_ZN8VirtBaseC1Ev",
            vec![self_ptr("VirtBase")],
            false,
        )],
    );
    sema.functions.insert(
        "DelCopy::DelCopy".to_string(),
        vec![
            deleted_ctor_sig(
                "DelCopy",
                "_ZN7DelCopyC1Ev",
                vec![self_ptr("DelCopy")],
                false,
            ),
            deleted_ctor_sig(
                "DelCopy",
                "_ZN7DelCopyC1ERKS_",
                vec![
                    self_ptr("DelCopy"),
                    Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(
                        "DelCopy".to_string(),
                    ))))),
                ],
                false,
            ),
        ],
    );
    sema.functions.insert(
        "DelExp::DelExp".to_string(),
        vec![
            deleted_ctor_sig("DelExp", "_ZN6DelExpC1Ev", vec![self_ptr("DelExp")], false),
            deleted_ctor_sig(
                "DelExp",
                "_ZN6DelExpC1Ei",
                vec![self_ptr("DelExp"), Type::Int],
                true,
            ),
        ],
    );

    let init = |s: &mut Sema, name: &str| {
        s.resolve_list_init(
            &Type::Struct(name.to_string()),
            &mut Vec::new(),
            InitContext::DirectList,
            ExprPos::new(1, 1),
        )
    };
    assert!(init(&mut sema, "PrivBase").is_err());
    assert!(init(&mut sema, "VirtBase").is_err());
    assert!(init(&mut sema, "DelCopy").is_ok());
    assert!(init(&mut sema, "DelExp").is_err());
}
