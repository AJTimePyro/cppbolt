use super::*;
use crate::ast::types::FunctionQualifiers;

fn context() -> FunctionContext {
    FunctionContext {
        current_func_name: "test".to_string(),
        line: 1,
        col: 1,
        ..FunctionContext::default()
    }
}

#[test]
fn frame_allocations_align_and_reject_overflow() {
    let mut ctx = context();
    assert_eq!(ctx.alloc_frame(1, 4), Ok(16));
    assert_eq!(ctx.alloc_frame(8, 8), Ok(24));
    assert_eq!(ctx.next_local_offset, 32);

    ctx.next_local_offset = u32::MAX;
    assert!(ctx.alloc_frame(4, 4).is_err());
}

#[test]
fn leaving_a_scope_restores_shadowed_names() {
    let mut ctx = context();
    ctx.bind_local("value".to_string(), 16, Type::Int);
    ctx.enter_scope();
    ctx.bind_local("value".to_string(), 20, Type::Double);
    ctx.bind_static("static_value".to_string(), 4096, Type::Int);
    assert_eq!(ctx.var_offsets["value"], 20);
    assert_eq!(ctx.var_types["value"], Type::Double);
    assert!(ctx.static_var_offsets.contains_key("static_value"));

    ctx.exit_scope();
    assert_eq!(ctx.var_offsets["value"], 16);
    assert_eq!(ctx.var_types["value"], Type::Int);
    assert!(!ctx.static_var_offsets.contains_key("static_value"));
}

#[test]
fn frame_size_patches_are_fixed_width_positive_leb128() {
    let mut ctx = context();
    ctx.frame_size = 1024;
    let mut code = Vec::new();
    ctx.emit_frame_size(&mut code);
    assert!(ctx.patch_frame_sizes(&mut code).is_ok());
    assert_eq!(code, [OP_I32_CONST, 0x80, 0x88, 0x80, 0x80, 0x00]);
}

#[test]
fn integer_narrowing_masks_unsigned_and_sign_extends_signed() {
    let sema = Sema::new();
    let codegen = Codegen::new(&sema);

    let mut code = Vec::new();
    codegen.emit_conversion(&Type::Int, &Type::UnsignedChar, &mut code);
    assert_eq!(code.last(), Some(&OP_I32_AND));

    let mut code = Vec::new();
    codegen.emit_conversion(&Type::LongLong, &Type::UnsignedShort, &mut code);
    assert_eq!(code.first(), Some(&OP_I32_WRAP_I64));
    assert_eq!(code.last(), Some(&OP_I32_AND));

    let mut code = Vec::new();
    codegen.emit_conversion(&Type::Int, &Type::SignedChar, &mut code);
    assert_eq!(code, [OP_I32_EXTEND8_S]);

    let mut code = Vec::new();
    codegen.emit_conversion(&Type::Int, &Type::Short, &mut code);
    assert_eq!(code, [OP_I32_EXTEND16_S]);
}

#[test]
fn array_subscripts_wrap_64_bit_indices() {
    let sema = Sema::new();
    let mut codegen = Codegen::new(&sema);
    let mut ctx = context();
    ctx.bind_local(
        "values".to_string(),
        16,
        Type::Array(Box::new(Type::Int), 8),
    );
    let expr = Expr::ArraySubscript {
        array: Box::new(Expr::Identifier("values".to_string())),
        index: Box::new(Expr::IntLiteral(3, Type::LongLong)),
        pos: ExprPos::default(),
    };
    let mut code = Vec::new();
    assert!(
        codegen
            .compile_lvalue_addr(&expr, &mut ctx, &mut code)
            .is_ok()
    );
    assert!(code.contains(&OP_I32_WRAP_I64));
}

#[test]
fn copy_constructor_lookup_ignores_conversion_operators_and_scalar_constructors() {
    let mut sema = Sema::new();
    sema.register_function(FunctionSig {
        qualifiers: FunctionQualifiers::default(),
        name: "Foo::Foo".to_string(),
        mangled_name: "Foo_Foo_i".to_string(),
        return_type: Type::Void,
        param_types: vec![
            Type::Pointer(Box::new(Type::Struct("Foo".to_string()))),
            Type::Int,
        ],
        default_args: vec![None, None],
        is_static: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        declaring_class: None,
    });
    sema.register_function(FunctionSig {
        qualifiers: FunctionQualifiers::default(),
        name: "Foo::operator int".to_string(),
        mangled_name: "Foo_operator_int".to_string(),
        return_type: Type::Int,
        param_types: vec![Type::Pointer(Box::new(Type::Const(Box::new(
            Type::Struct("Foo".to_string()),
        ))))],
        default_args: vec![None],
        is_static: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        declaring_class: None,
    });

    sema.register_function(FunctionSig {
        qualifiers: FunctionQualifiers::default(),
        name: "Bar::Bar".to_string(),
        mangled_name: "Bar_Bar_R".to_string(),
        return_type: Type::Void,
        param_types: vec![
            Type::Pointer(Box::new(Type::Struct("Bar".to_string()))),
            Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(
                "Bar".to_string(),
            ))))),
        ],
        default_args: vec![None, None],
        is_static: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        declaring_class: None,
    });

    let mut codegen = Codegen::new(&sema);
    codegen.func_indices.insert("Foo_Foo_i".to_string(), 10);
    codegen.func_indices.insert("Bar_Bar_R".to_string(), 20);

    assert_eq!(codegen.find_copy_constructor("Foo", false), None);
    assert_eq!(codegen.find_copy_constructor("Foo", true), None);
    assert!(
        codegen
            .find_constructor_sig("Foo", &[Type::Struct("Foo".to_string())])
            .is_none()
    );

    assert_eq!(codegen.find_copy_constructor("Bar", false), Some(20));
    assert_eq!(codegen.find_copy_constructor("Bar", true), Some(20));
    assert!(
        codegen
            .find_constructor_sig("Bar", &[Type::Struct("Bar".to_string())])
            .is_some()
    );
}

#[test]
fn u64_max_literal_emits_full_width_i64_constant() {
    let sema = Sema::new();
    let mut codegen = Codegen::new(&sema);
    let mut ctx = context();
    let mut code = Vec::new();
    let expr = Expr::IntLiteral(u64::MAX as i128, Type::UnsignedLongLong);
    assert!(codegen.compile_literal(&expr, &mut ctx, &mut code).is_ok());
    // u64::MAX is the all-ones bit pattern: i64 -1 in signed LEB128.
    assert_eq!(code, [OP_I64_CONST, 0x7f]);
}

#[test]
fn dereferencing_pointer_to_array_does_not_emit_scalar_load() {
    let sema = Sema::new();
    let mut codegen = Codegen::new(&sema);
    let mut ctx = context();
    let mut code = Vec::new();

    let ptr_expr = Expr::Identifier("ptr".to_string());
    let deref_expr = Expr::Unary {
        op: UnaryOp::Deref,
        expr: Box::new(ptr_expr),
        pos: ExprPos { line: 1, col: 1 },
    };
    ctx.bind_local(
        "ptr".to_string(),
        16,
        Type::Pointer(Box::new(Type::Array(Box::new(Type::Int), 3))),
    );

    assert!(
        codegen
            .compile_expr(&deref_expr, &mut ctx, &mut code)
            .is_ok()
    );
    let load_count = code.iter().filter(|&&b| b == OP_I32_LOAD).count();
    assert_eq!(load_count, 1);
}

#[test]
fn copy_constructor_lookup_ignores_pointer_parameters() {
    let mut sema = Sema::new();
    sema.register_function(FunctionSig {
        qualifiers: FunctionQualifiers::default(),
        name: "Buffer::Buffer".to_string(),
        mangled_name: "Buffer_Buffer_P".to_string(),
        return_type: Type::Void,
        param_types: vec![
            Type::Pointer(Box::new(Type::Struct("Buffer".to_string()))),
            Type::Pointer(Box::new(Type::Const(Box::new(Type::Struct(
                "Buffer".to_string(),
            ))))),
        ],
        default_args: vec![None, None],
        is_static: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        declaring_class: None,
    });

    let mut codegen = Codegen::new(&sema);
    codegen
        .func_indices
        .insert("Buffer_Buffer_P".to_string(), 30);

    assert_eq!(codegen.find_copy_constructor("Buffer", false), None);
    assert_eq!(codegen.find_copy_constructor("Buffer", true), None);
    assert!(
        codegen
            .find_constructor_sig("Buffer", &[Type::Struct("Buffer".to_string())])
            .is_none()
    );
}

#[test]
fn free_dereference_operator_lvalue_calls_operator() {
    let mut sema = Sema::new();
    sema.struct_sizes.insert("Iter".to_string(), 4);
    sema.struct_aligns.insert("Iter".to_string(), 4);
    sema.register_function(FunctionSig {
        qualifiers: FunctionQualifiers::default(),
        name: "operator*".to_string(),
        mangled_name: "deref_iter".to_string(),
        return_type: Type::Reference(Box::new(Type::Int)),
        param_types: vec![Type::Struct("Iter".to_string())],
        default_args: vec![None],
        is_static: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        declaring_class: None,
    });
    let mut codegen = Codegen::new(&sema);
    codegen.func_indices.insert("deref_iter".to_string(), 42);
    let mut ctx = context();
    ctx.bind_local("it".to_string(), 16, Type::Struct("Iter".to_string()));

    let deref = Expr::Unary {
        op: UnaryOp::Deref,
        expr: Box::new(Expr::Identifier("it".to_string())),
        pos: ExprPos { line: 1, col: 1 },
    };
    assert!(codegen.is_struct_lvalue(&deref, &ctx));
    let mut code = Vec::new();
    assert!(
        codegen
            .compile_lvalue_addr(&deref, &mut ctx, &mut code)
            .is_ok()
    );
    assert!(code.contains(&OP_CALL));
}

#[test]
fn test_codegen_reinterpret_cast_pointer_to_int_and_back() -> Result<(), Box<dyn std::error::Error>>
{
    let code = r#"
        int main() {
            int val = 0x1234;
            int* ptr = &val;
            unsigned int addr = reinterpret_cast<unsigned int>(ptr);
            int* ptr2 = reinterpret_cast<int*>(addr);
            return (*ptr2 == 0x1234) ? 0 : 1;
        }
    "#;
    let wasm = crate::compile(code)?;
    assert!(!wasm.is_empty());
    Ok(())
}

#[test]
fn test_codegen_reinterpret_cast_reference_lvalue() {
    let sema = Sema::new();
    let mut codegen = Codegen::new(&sema);
    let mut ctx = context();
    ctx.bind_local("x".to_string(), 8, Type::Int);
    let cast = Expr::Cast {
        kind: CastKind::Reinterpret,
        target_type: Type::Reference(Box::new(Type::Int)),
        expr: Box::new(Expr::Identifier("x".to_string())),
    };
    let mut code = Vec::new();
    assert!(
        codegen
            .compile_lvalue_addr(&cast, &mut ctx, &mut code)
            .is_ok()
    );
    let mut expected = Vec::new();
    assert!(
        codegen
            .compile_lvalue_addr(&Expr::Identifier("x".to_string()), &mut ctx, &mut expected)
            .is_ok()
    );
    assert_eq!(code, expected);
}
