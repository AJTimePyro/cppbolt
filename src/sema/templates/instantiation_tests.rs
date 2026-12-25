use crate::lexer::Lexer;
use crate::parser::Parser;
use crate::sema::templates::resolve_types::ResolveMode;
use crate::sema::*;

#[test]
fn failed_class_instantiation_restores_state_and_allows_retry()
-> Result<(), Box<dyn std::error::Error>> {
    let code = r#"
        struct Bad {};
        struct Good { using type = int; };
        template <typename T> struct Traits { using type = typename T::type; };
        template <typename T> struct Box { using X = typename Traits<T>::type; int v; };
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    sema.analyze_program(&mut program)?;

    assert!(
        sema.instantiate_class_template("Box", &[Type::Struct("Bad".into())], 1, 1)
            .is_err_and(|e| e.message == "no type named 'type' in 'Bad'")
    );
    assert_eq!(sema.instantiation_depth, 0);
    assert!(sema.instantiation_stack.is_empty());
    assert!(sema.class_completion.is_empty());
    assert!(!sema.instantiated_classes.contains("Box<Bad>"));
    assert!(!sema.instantiated_classes.contains("Traits<Bad>"));
    assert!(!sema.struct_layouts.contains_key("Box<Bad>"));
    assert!(!sema.type_aliases.contains_key("Box<Bad>::X"));

    let ok = sema.instantiate_class_template("Box", &[Type::Struct("Good".into())], 1, 1)?;
    assert_eq!(ok, "Box<Good>");
    assert!(sema.instantiated_classes.contains("Box<Good>"));
    assert!(sema.struct_layouts.contains_key("Box<Good>"));
    Ok(())
}

#[test]
fn failed_function_instantiation_does_not_cache_specialization()
-> Result<(), Box<dyn std::error::Error>> {
    let code = r#"
        template <typename T> int f(T x) { return missing_function(x); }
        int main() { return f(1); }
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    assert!(sema.analyze_program(&mut program).is_err());
    assert_eq!(sema.instantiation_depth, 0);
    assert!(sema.instantiation_stack.is_empty());
    assert!(sema.instantiated_functions.is_empty());
    assert!(sema.synthesized_decls.is_empty());
    Ok(())
}

#[test]
fn late_class_instantiation_failure_restores_published_state()
-> Result<(), Box<dyn std::error::Error>> {
    let code = r#"
        template <typename T> struct V {
            virtual int f() { return this->nope; }
            int v;
        };
        V<int> x;
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    assert!(sema.analyze_program(&mut program).is_err());
    assert!(!sema.struct_layouts.contains_key("V<int>"));
    assert!(!sema.struct_sizes.contains_key("V<int>"));
    assert!(
        !sema
            .synthesized_decls
            .iter()
            .any(|d| matches!(d, Decl::StructDecl { name, .. } if name == "V<int>"))
    );
    assert!(!sema.instantiated_classes.contains("V<int>"));
    assert_eq!(sema.instantiation_depth, 0);
    assert!(sema.instantiation_stack.is_empty());
    Ok(())
}

#[test]
fn speculative_decltype_check_leaves_state_unchanged() -> Result<(), Box<dyn std::error::Error>> {
    let code = r#"
        struct S { int v; };
        int g;
        int f(S s) { return s.v; }
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    sema.analyze_program(&mut program)?;
    let before = sema.clone();

    let bad = Expr::Identifier("missing_decltype_name".to_string());
    assert!(sema.resolve_decltype_type(&bad, false, None, 1, 1).is_err());
    assert_eq!(
        sema.struct_layouts
            .keys()
            .collect::<crate::collections::HashSet<_>>(),
        before
            .struct_layouts
            .keys()
            .collect::<crate::collections::HashSet<_>>()
    );
    assert_eq!(
        sema.global_vars
            .keys()
            .collect::<crate::collections::HashSet<_>>(),
        before
            .global_vars
            .keys()
            .collect::<crate::collections::HashSet<_>>()
    );
    assert_eq!(
        sema.functions
            .keys()
            .collect::<crate::collections::HashSet<_>>(),
        before
            .functions
            .keys()
            .collect::<crate::collections::HashSet<_>>()
    );
    assert_eq!(sema.synthesized_decls.len(), before.synthesized_decls.len());
    assert_eq!(sema.instantiated_classes, before.instantiated_classes);
    assert_eq!(sema.instantiated_functions, before.instantiated_functions);
    assert_eq!(sema.instantiation_depth, before.instantiation_depth);
    assert!(sema.instantiation_stack.is_empty());

    let good = Expr::Identifier("g".to_string());
    let ty = sema.resolve_decltype_type(&good, false, None, 1, 1)?;
    assert_eq!(ty, Type::Int);
    assert_eq!(
        sema.struct_layouts
            .keys()
            .collect::<crate::collections::HashSet<_>>(),
        before
            .struct_layouts
            .keys()
            .collect::<crate::collections::HashSet<_>>()
    );
    assert_eq!(
        sema.functions
            .keys()
            .collect::<crate::collections::HashSet<_>>(),
        before
            .functions
            .keys()
            .collect::<crate::collections::HashSet<_>>()
    );
    assert_eq!(sema.instantiated_classes, before.instantiated_classes);
    Ok(())
}

#[test]
fn variable_template_specialization_is_registered_once() -> Result<(), Box<dyn std::error::Error>> {
    let mut sema = Sema::new();
    let param = crate::ast::template::TemplateParam {
        name: "T".to_string(),
        default_type: Some(Type::Int),
        template_params: None,
        param_type: None,
        is_pack: false,
        line: 1,
        col: 1,
    };
    sema.variable_templates.insert(
        "v".to_string(),
        (
            vec![param],
            Type::Const(Box::new(Type::Bool)),
            Some(Expr::BoolLiteral(true)),
        ),
    );

    let first = sema.instantiate_variable_template("v<int>", 1, 1)?;
    let second = sema.instantiate_variable_template("::v<>", 1, 1)?;
    assert_eq!(first, second);
    assert_eq!(sema.instantiated_variable_templates.len(), 1);
    assert_eq!(sema.synthesized_decls.len(), 1);
    assert_eq!(sema.global_vars["::v<>"].name, "v<int>");
    assert_eq!(sema.static_const_values.get("v<int>"), Some(&1));
    Ok(())
}

#[test]
fn failed_pending_method_analysis_keeps_method_for_retry() -> Result<(), Box<dyn std::error::Error>>
{
    let mut sema = Sema::new();
    let method = FunctionDecl {
        qualifiers: FunctionQualifiers::default(),
        noexcept_expr: None,
        substituted_noexcept_expr: None,
        name: "finish".to_string(),
        return_type: Type::Void,
        params: Vec::new(),
        body: Some(Stmt::new(
            StmtKind::Expr(Expr::Identifier("missing".to_string())),
            1,
            1,
        )),
        is_virtual: false,
        is_pure_virtual: false,
        is_const: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        is_static: false,
        ctor_initializers: Vec::new(),
        template_params: Vec::new(),
        line: 1,
        col: 1,
    };
    let mangled = "Owner<int>::finish".to_string();
    sema.pending_template_methods
        .insert(mangled.clone(), ("Owner<int>".to_string(), method));

    assert!(sema.instantiate_pending_method(&mangled).is_err());
    assert!(sema.pending_template_methods.contains_key(&mangled));
    assert!(sema.synthesized_decls.is_empty());

    sema.register_function(FunctionSig {
        qualifiers: FunctionQualifiers::default(),
        name: "missing".to_string(),
        mangled_name: "missing".to_string(),
        return_type: Type::Void,
        param_types: Vec::new(),
        default_args: Vec::new(),
        is_static: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        declaring_class: None,
    });
    assert!(sema.instantiate_pending_method(&mangled).is_ok());
    assert!(!sema.pending_template_methods.contains_key(&mangled));
    assert!(sema.synthesized_decls.iter().any(|decl| {
        matches!(decl, Decl::StructDecl { name, methods, .. }
            if name == "Owner<int>" && methods.iter().any(|m| m.name == "finish"))
    }));
    Ok(())
}

#[test]
fn nontype_template_arg_is_not_resolved_as_nested_type() {
    let mut sema = Sema::new();
    let params = vec![crate::ast::template::TemplateParam {
        name: "V".to_string(),
        param_type: Some(Type::Bool),
        default_type: None,
        is_pack: false,
        template_params: None,
        line: 1,
        col: 1,
    }];
    sema.register_alias_template("BoolAlias".to_string(), Type::Bool, params);
    let mut args = vec![Type::Struct("Missing<int>::value".to_string())];
    assert!(
        sema.resolve_template_arg_types_with_mode(
            "BoolAlias",
            &mut args,
            false,
            ResolveMode::Complete,
            (1, 1),
        )
        .is_ok()
    );
    assert_eq!(args, vec![Type::Struct("Missing<int>::value".to_string())]);
}

#[test]
fn default_and_explicit_spellings_share_one_completed_identity()
-> Result<(), Box<dyn std::error::Error>> {
    let code = r#"
        template <typename T, typename U = T> struct Box { using type = T; };
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    sema.analyze_program(&mut program)?;

    let omitted = sema.form_class_specialization("Box", &[Type::Int], (1, 1))?;
    let explicit = sema.form_class_specialization("Box", &[Type::Int, Type::Int], (1, 1))?;
    let first = sema.complete_class_specialization(omitted, (1, 1))?;
    let second = sema.complete_class_specialization(explicit, (1, 1))?;

    assert_eq!(first, second);
    assert_eq!(sema.class_completion.len(), 1);
    assert_eq!(sema.identity_spelling("Box<int>"), Some(first.as_str()));
    assert_eq!(
        sema.identity_spelling("Box<int, int>"),
        Some(first.as_str())
    );
    assert_eq!(
        sema.ensure_class_instantiated("Box<int>", 1, 1)?,
        Some(first.clone())
    );
    Ok(())
}

#[test]
fn complete_object_type_demands_a_formed_specialization() -> Result<(), Box<dyn std::error::Error>>
{
    let code = r#"
        template <typename T> struct Box { using type = T; };
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    sema.analyze_program(&mut program)?;

    let _formed = sema.form_class_specialization("Box", &[Type::Int], (1, 1))?;
    assert!(!sema.struct_layouts.contains_key("Box<int>"));
    let mut ty = Type::Struct("Box<int>".to_string());
    sema.complete_object_type(&mut ty, 1, 1)?;
    assert!(sema.struct_layouts.contains_key("Box<int>"));
    Ok(())
}

#[test]
fn pointer_and_member_alias_only_form_class_specialization() -> Result<(), Box<dyn std::error::Error>>
{
    let code = r#"
        template <typename T> struct Box { char buf[sizeof(T)]; };
        struct Self;
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    sema.analyze_program(&mut program)?;

    let mut ptr_ty = Type::Pointer(Box::new(Type::TemplateInstance {
        name: "Box".to_string(),
        args: vec![Type::Struct("Self".to_string())],
    }));
    sema.resolve_type_with_mode(
        &mut ptr_ty,
        ResolveMode::FormClass,
        1,
        1,
    )?;
    assert!(sema.specialization_keys.contains_key("Box<Self>"));
    assert!(!sema.struct_layouts.contains_key("Box<Self>"));

    let mut fn_ptr_ty = Type::Pointer(Box::new(Type::Function {
        return_type: Box::new(Type::TemplateInstance {
            name: "Box".to_string(),
            args: vec![Type::Struct("Self".to_string())],
        }),
        param_types: vec![Type::TemplateInstance {
            name: "Box".to_string(),
            args: vec![Type::Struct("Self".to_string())],
        }],
        qualifiers: FunctionQualifiers::default(),
    }));
    sema.resolve_type_with_mode(
        &mut fn_ptr_ty,
        ResolveMode::FormClass,
        1,
        1,
    )?;
    assert!(!sema.struct_layouts.contains_key("Box<Self>"));

    let mut aligned_ptr_ty = Type::Pointer(Box::new(Type::Aligned(
        Box::new(Type::TemplateInstance {
            name: "Box".to_string(),
            args: vec![Type::Struct("Self".to_string())],
        }),
        16,
    )));
    sema.resolve_type_with_mode(&mut aligned_ptr_ty, ResolveMode::FormClass, 1, 1)?;
    assert!(!sema.struct_layouts.contains_key("Box<Self>"));

    let mut obj_ty = Type::Struct("Box<Self>".to_string());
    let err = match sema.complete_object_type(&mut obj_ty, 1, 1) {
        Ok(()) => return Err("completing Box<Self> must reject incomplete Self".into()),
        Err(err) => err,
    };
    assert!(
        err.message.contains("incomplete type 'Self'"),
        "unexpected error: {}",
        err.message
    );
    Ok(())
}

#[test]
fn instantiate_pending_method_rejects_incomplete_by_value_return()
-> Result<(), Box<dyn std::error::Error>> {
    let code = r#"
        template <typename T> struct Box { char buf[sizeof(T)]; };
        struct Self;
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    sema.analyze_program(&mut program)?;
    let _ = sema.form_class_specialization("Box", &[Type::Struct("Self".to_string())], (1, 1))?;

    let method = FunctionDecl {
        qualifiers: FunctionQualifiers::default(),
        noexcept_expr: None,
        substituted_noexcept_expr: None,
        name: "make".to_string(),
        return_type: Type::Struct("Box<Self>".to_string()),
        params: Vec::new(),
        body: Some(Stmt::new(StmtKind::Compound(Vec::new()), 1, 1)),
        is_virtual: false,
        is_pure_virtual: false,
        is_const: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        is_static: false,
        ctor_initializers: Vec::new(),
        template_params: Vec::new(),
        line: 1,
        col: 1,
    };
    let mangled = "Owner::make".to_string();
    sema.pending_template_methods
        .insert(mangled.clone(), ("Owner".to_string(), method));

    let err = match sema.instantiate_pending_method(&mangled) {
        Ok(()) => return Err("pending method with incomplete by-value return must fail".into()),
        Err(err) => err,
    };
    assert!(
        err.message.contains("incomplete type 'Self'"),
        "unexpected error: {}",
        err.message
    );
    assert!(sema.pending_template_methods.contains_key(&mangled));
    Ok(())
}

#[test]
fn complete_maybe_ref_struct_propagates_hard_errors_but_allows_incomplete()
-> Result<(), Box<dyn std::error::Error>> {
    let code = r#"
        template <typename T> struct IncBox { char buf[sizeof(T)]; };
        template <typename T> struct BadBox { static_assert(sizeof(T) == 999, "boom"); T v; };
        struct Self;
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    sema.analyze_program(&mut program)?;

    let _ = sema.form_class_specialization("IncBox", &[Type::Struct("Self".to_string())], (1, 1))?;
    let inc_ref = Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(
        "IncBox<Self>".to_string(),
    )))));
    assert_eq!(sema.complete_maybe_ref_struct(&inc_ref, 1, 1)?, inc_ref);

    let _ = sema.form_class_specialization("BadBox", &[Type::Int], (1, 1))?;
    let bad_ref = Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(
        "BadBox<int>".to_string(),
    )))));
    let err = match sema.complete_maybe_ref_struct(&bad_ref, 1, 1) {
        Ok(_) => return Err("hard static_assert error inside reference target must propagate".into()),
        Err(err) => err,
    };
    assert!(
        err.message.contains("boom"),
        "unexpected error: {}",
        err.message
    );
    Ok(())
}

#[test]
fn root_qualified_global_alias_resolves_from_struct_type() -> Result<(), Box<dyn std::error::Error>>
{
    let code = r#"
        struct Target { int v; };
        using GlobalAlias = Target;
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    sema.analyze_program(&mut program)?;

    let mut ty = Type::Struct("::GlobalAlias".to_string());
    sema.resolve_type_with_mode(&mut ty, ResolveMode::FormClass, 1, 1)?;
    assert_eq!(ty, Type::Struct("Target".to_string()));
    Ok(())
}

#[test]
fn lookup_align_strips_root_qualifier_and_resolve_record_alignment_completes_lazy()
-> Result<(), Box<dyn std::error::Error>> {
    let mut aligns = crate::collections::HashMap::default();
    aligns.insert("BigAlign".to_string(), 32);
    assert_eq!(Type::Struct("::BigAlign".to_string()).align_of(&aligns), 32);

    let mut std_aligns = crate::collections::HashMap::default();
    std_aligns.insert("std::Tag".to_string(), 16);
    assert_eq!(Type::Struct("::Tag".to_string()).align_of(&std_aligns), 4);

    let code = r#"
        template <typename T> struct LazyAlign { alignas(32) T v; };
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    sema.analyze_program(&mut program)?;
    let _ = sema.form_class_specialization("LazyAlign", &[Type::Int], (1, 1))?;
    assert!(!sema.struct_aligns.contains_key("LazyAlign<int>"));

    let mut align_ty = Some(Type::Struct("LazyAlign<int>".to_string()));
    let resolved = sema.resolve_record_alignment(&mut align_ty, "", 1, 1)?;
    assert_eq!(resolved, Some(32));
    Ok(())
}

#[test]
fn recursive_class_formation_is_bounded() -> Result<(), Box<dyn std::error::Error>> {
    let code = r#"
        template <typename T> struct Loop;
        template <typename T> using Self = Loop<T>;
        template <typename T, typename U = Self<T> > struct Loop { };
        Loop<int> x;
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let mut parser = Parser::new(tokens);
    let mut program = parser.parse_program()?;
    let mut sema = Sema::new();
    let Err(error) = sema.analyze_program(&mut program) else {
        return Err("recursive formation must be rejected".into());
    };
    assert!(
        error.message.contains("recursive class template identity"),
        "unexpected diagnostic: {}",
        error.message
    );
    assert!(sema.forming_specializations.is_empty());
    Ok(())
}

#[test]
fn pointer_nontype_arg_skips_nested_type_resolution() {
    let mut sema = Sema::new();
    let params = vec![template_param(
        "P",
        Some(Type::Pointer(Box::new(Type::Int))),
        None,
    )];
    sema.register_alias_template("PtrAlias".to_string(), Type::Bool, params);
    let spelling = Type::Struct("Missing<int>::value".to_string());
    let mut args = vec![spelling.clone()];
    assert!(
        sema.resolve_template_arg_types_with_mode(
            "PtrAlias",
            &mut args,
            false,
            ResolveMode::Complete,
            (1, 1),
        )
        .is_ok()
    );
    assert_eq!(args, vec![spelling]);
}

#[test]
fn reference_nontype_arg_is_left_for_parameter_aware_evaluation() {
    let mut sema = Sema::new();
    let params = vec![template_param(
        "R",
        Some(Type::Reference(Box::new(Type::Int))),
        None,
    )];
    sema.register_alias_template("RefAlias".to_string(), Type::Bool, params);
    let spelling = Type::DependentNonType("1 + 1".to_string());
    let mut args = vec![spelling.clone()];
    assert!(
        sema.resolve_template_arg_types_with_mode(
            "RefAlias",
            &mut args,
            true,
            ResolveMode::Complete,
            (1, 1),
        )
        .is_ok()
    );
    // A reference parameter binds to identity, so the value is not folded early.
    assert_eq!(args, vec![spelling]);
}

#[test]
fn template_template_arg_is_not_resolved() {
    let mut sema = Sema::new();
    let mut param = template_param("TT", None, None);
    param.template_params = Some(vec![template_param("T", None, None)]);
    sema.register_alias_template("TtAlias".to_string(), Type::Bool, vec![param]);
    let spelling = Type::Struct("Missing<int>".to_string());
    let mut args = vec![spelling.clone()];
    assert!(
        sema.resolve_template_arg_types_with_mode(
            "TtAlias",
            &mut args,
            true,
            ResolveMode::Complete,
            (1, 1),
        )
        .is_ok()
    );
    assert_eq!(args, vec![spelling]);
}

fn template_param(
    name: &str,
    param_type: Option<Type>,
    default_type: Option<Type>,
) -> crate::ast::template::TemplateParam {
    crate::ast::template::TemplateParam {
        name: name.to_string(),
        param_type,
        default_type,
        is_pack: false,
        template_params: None,
        line: 1,
        col: 1,
    }
}
