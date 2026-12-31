//! Synthesis of implicit copy and move operations for structs.

use crate::sema::*;

pub(crate) fn synthesize_copy_operations(
    name: &str,
    base_classes: &[String],
    fields: &[StructFieldDecl],
    methods: &mut Vec<FunctionDecl>,
) {
    if is_copy_suppressed(name, methods) {
        return;
    }
    synthesize_copy_constructor(name, base_classes, fields, methods);
    synthesize_copy_assignment(name, base_classes, fields, methods);
}

fn is_copy_suppressed(name: &str, methods: &[FunctionDecl]) -> bool {
    let short = QualifiedName::new(name).class_short_name();
    methods.iter().any(|method| {
        // An implicitly-declared move member does not suppress the implicitly
        // declared copy members ([class.copy.ctor]/8).
        !method.qualifiers.is_implicit
            && (is_constructor_name(&method.name, name, short) || method.name == "operator=")
            && special_member_param(method, short).is_some_and(Type::is_rvalue_reference)
    })
}

pub(crate) fn synthesize_move_operations(
    name: &str,
    base_classes: &[String],
    fields: &[StructFieldDecl],
    methods: &mut Vec<FunctionDecl>,
) {
    if is_move_suppressed(name, methods) {
        return;
    }
    synthesize_move_constructor(name, base_classes, fields, methods);
    synthesize_move_assignment(name, base_classes, fields, methods);
}

/// Only user-declared members suppress the implicit move operations: a
/// synthesized destructor or copy member does not ([class.copy.ctor]/8).
fn is_move_suppressed(name: &str, methods: &[FunctionDecl]) -> bool {
    let short = QualifiedName::new(name).class_short_name();
    methods.iter().any(|method| {
        !method.qualifiers.is_implicit
            && (method.name.starts_with('~')
                || ((is_constructor_name(&method.name, name, short) || method.name == "operator=")
                    && special_member_param(method, short).is_some()))
    })
}

fn is_constructor_name(method: &str, name: &str, short: &str) -> bool {
    method == name || method == short || QualifiedName::new(method).class_short_name() == short
}

fn special_member_param<'a>(method: &'a FunctionDecl, short: &str) -> Option<&'a Type> {
    let [param] = method.params.as_slice() else {
        return None;
    };
    let ty = param.ty.strip_const();
    match ty {
        Type::Reference(inner) | Type::RvalueReference(inner)
            if matches!(inner.strip_const(), Type::Struct(name)
                if QualifiedName::new(name).class_short_name() == short) =>
        {
            Some(ty)
        }
        _ => None,
    }
}

fn ctor_initializers(
    base_classes: &[String],
    fields: &[StructFieldDecl],
    param_name: &str,
    is_move: bool,
) -> Vec<(String, Vec<Expr>, bool)> {
    let mut initializers: Vec<_> = base_classes
        .iter()
        .map(|base| {
            let source = Expr::Identifier(param_name.to_string());
            let source = if is_move {
                move_source(source, Type::Struct(base.clone()))
            } else {
                source
            };
            (base.clone(), vec![source], false)
        })
        .collect();
    initializers.extend(fields.iter().map(|(name, ty, _)| {
        let source = Expr::MemberAccess {
            object: Box::new(Expr::Identifier(param_name.to_string())),
            member: name.clone(),
            is_arrow: false,
            pos: ExprPos::new(0, 0),
        };
        let source = if is_move {
            move_source(source, ty.clone())
        } else {
            source
        };
        (name.clone(), vec![source], false)
    }));
    initializers
}

fn move_source(expr: Expr, ty: Type) -> Expr {
    Expr::Cast {
        kind: CastKind::Static,
        target_type: Type::RvalueReference(Box::new(ty)),
        expr: Box::new(expr),
    }
}

pub(crate) fn synthesize_defaulted_methods(
    name: &str,
    base_classes: &[String],
    fields: &[StructFieldDecl],
    methods: &mut [FunctionDecl],
) {
    let short = QualifiedName::new(name).class_short_name();
    for m in methods.iter_mut() {
        if !m.qualifiers.is_defaulted || m.body.is_some() {
            continue;
        }
        if m.name.starts_with('~') {
            m.qualifiers.is_noexcept = true;
            m.body = Some(Stmt::new(StmtKind::Compound(vec![]), m.line, m.col));
            continue;
        }
        let is_ctor = is_constructor_name(&m.name, name, short);
        if is_ctor && m.params.is_empty() {
            m.body = Some(Stmt::new(StmtKind::Compound(vec![]), m.line, m.col));
            continue;
        }
        if m.params.len() == 1 {
            if m.params[0].name.is_empty() {
                m.params[0].name = "o".to_string();
            }
            let pname = m.params[0].name.clone();
            let is_rval = matches!(m.params[0].ty.strip_const(), Type::RvalueReference(_));
            if is_ctor {
                m.ctor_initializers = ctor_initializers(base_classes, fields, &pname, is_rval);
                m.body = Some(Stmt::new(StmtKind::Compound(vec![]), m.line, m.col));
            } else if m.name == "operator=" {
                let stmts = synthesize_assignment_body(base_classes, fields, is_rval, &pname);
                m.body = Some(Stmt::new(StmtKind::Compound(stmts), m.line, m.col));
            }
        }
    }
}

fn synthesize_copy_constructor(
    name: &str,
    base_classes: &[String],
    fields: &[StructFieldDecl],
    methods: &mut Vec<FunctionDecl>,
) {
    let short = QualifiedName::new(name).class_short_name();
    let has_copy_ctor = methods.iter().any(|method| {
        is_constructor_name(&method.name, name, short)
            && special_member_param(method, short).is_some_and(Type::is_lvalue_reference)
    });
    if !has_copy_ctor {
        let param_ty = Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(
            name.to_string(),
        )))));
        let initializers = ctor_initializers(base_classes, fields, "o", false);
        methods.push(synthesized_special_member(
            name,
            Type::Void,
            Some(param_ty),
            vec![],
            initializers,
        ));
    }
}

fn synthesize_move_constructor(
    name: &str,
    base_classes: &[String],
    fields: &[StructFieldDecl],
    methods: &mut Vec<FunctionDecl>,
) {
    let param_ty = Type::RvalueReference(Box::new(Type::Struct(name.to_string())));
    let initializers = ctor_initializers(base_classes, fields, "o", true);
    methods.push(synthesized_special_member(
        name,
        Type::Void,
        Some(param_ty),
        vec![],
        initializers,
    ));
}

fn synthesize_copy_assignment(
    name: &str,
    base_classes: &[String],
    fields: &[StructFieldDecl],
    methods: &mut Vec<FunctionDecl>,
) {
    let short = QualifiedName::new(name).class_short_name();
    let has_copy_assign = methods.iter().any(|method| {
        method.name == "operator="
            && special_member_param(method, short).is_some_and(Type::is_lvalue_reference)
    });
    if !has_copy_assign {
        let param_ty = Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(
            name.to_string(),
        )))));
        let body_stmts = synthesize_assignment_body(base_classes, fields, false, "o");
        methods.push(synthesized_special_member(
            "operator=",
            Type::Reference(Box::new(Type::Struct(name.to_string()))),
            Some(param_ty),
            body_stmts,
            vec![],
        ));
    }
}

fn synthesize_move_assignment(
    name: &str,
    base_classes: &[String],
    fields: &[StructFieldDecl],
    methods: &mut Vec<FunctionDecl>,
) {
    let param_ty = Type::RvalueReference(Box::new(Type::Struct(name.to_string())));
    let body_stmts = synthesize_assignment_body(base_classes, fields, true, "o");
    methods.push(synthesized_special_member(
        "operator=",
        Type::Reference(Box::new(Type::Struct(name.to_string()))),
        Some(param_ty),
        body_stmts,
        vec![],
    ));
}

pub(in crate::sema) fn synthesized_special_member(
    name: &str,
    return_type: Type,
    param_type: Option<Type>,
    body: Vec<Stmt>,
    ctor_initializers: Vec<(String, Vec<Expr>, bool)>,
) -> FunctionDecl {
    FunctionDecl {
        qualifiers: FunctionQualifiers {
            is_implicit: true,
            ..FunctionQualifiers::default()
        },
        noexcept_expr: None,
        substituted_noexcept_expr: None,
        name: name.to_string(),
        return_type,
        params: param_type
            .into_iter()
            .map(|ty| Param {
                name: "o".to_string(),
                ty,
                default_val: None,
                is_pack: false,
            })
            .collect(),
        body: Some(Stmt::new(StmtKind::Compound(body), 0, 0)),
        is_virtual: false,
        is_pure_virtual: false,
        is_const: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        is_static: false,
        ctor_initializers,
        template_params: vec![],
        line: 0,
        col: 0,
    }
}

fn synthesize_assignment_body(
    base_classes: &[String],
    fields: &[StructFieldDecl],
    is_move: bool,
    param_name: &str,
) -> Vec<Stmt> {
    let mut body_stmts = Vec::new();
    for base in base_classes {
        let base_struct = Type::Struct(base.clone());
        let val_target_ty = if is_move {
            Type::RvalueReference(Box::new(base_struct))
        } else {
            Type::Reference(Box::new(Type::Const(Box::new(base_struct))))
        };
        body_stmts.push(Stmt::new(
            StmtKind::Expr(Expr::Assign {
                target: Box::new(Expr::Cast {
                    kind: CastKind::Static,
                    target_type: Type::Reference(Box::new(Type::Struct(base.clone()))),
                    expr: Box::new(Expr::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(Expr::This),
                        pos: ExprPos::new(0, 0),
                    }),
                }),
                value: Box::new(Expr::Cast {
                    kind: CastKind::Static,
                    target_type: val_target_ty,
                    expr: Box::new(Expr::Identifier(param_name.to_string())),
                }),
                pos: ExprPos::new(0, 0),
            }),
            0,
            0,
        ));
    }
    for (fname, ftype, _) in fields {
        let rval_expr = Expr::MemberAccess {
            object: Box::new(Expr::Identifier(param_name.to_string())),
            member: fname.clone(),
            is_arrow: false,
            pos: ExprPos::new(0, 0),
        };
        let value = if is_move {
            move_source(rval_expr, ftype.clone())
        } else {
            rval_expr
        };
        body_stmts.push(Stmt::new(
            StmtKind::Expr(Expr::Assign {
                target: Box::new(Expr::MemberAccess {
                    object: Box::new(Expr::This),
                    member: fname.clone(),
                    is_arrow: true,
                    pos: ExprPos::new(0, 0),
                }),
                value: Box::new(value),
                pos: ExprPos::new(0, 0),
            }),
            0,
            0,
        ));
    }
    let result = Expr::Unary {
        op: UnaryOp::Deref,
        expr: Box::new(Expr::This),
        pos: ExprPos::new(0, 0),
    };
    body_stmts.push(Stmt::new(StmtKind::Return(Some(result), None), 0, 0));
    body_stmts
}
