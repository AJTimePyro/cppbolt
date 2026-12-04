//! Alpha-renaming equivalence and default merging for redeclared function templates.

use super::template_match_args::equivalent_template_params;
use crate::ast::decl::{FunctionDecl, Param};
use crate::ast::expr::{Expr, ExprPos};
use crate::ast::template::TemplateParam;
use crate::ast::types::Type;
use std::collections::HashMap;

pub(super) struct RenameMap {
    types: HashMap<String, String>,
    templates: HashMap<String, String>,
    expr_names: HashMap<String, String>,
    strip_pos: bool,
}

impl RenameMap {
    fn canonical(tparams: &[TemplateParam], fparams: &[Param]) -> Self {
        let mut map = Self {
            types: HashMap::new(),
            templates: HashMap::new(),
            expr_names: HashMap::new(),
            strip_pos: true,
        };
        for (index, param) in tparams.iter().enumerate() {
            if param.name.is_empty() {
                continue;
            }
            let target = format!("__tparam_{index}");
            map.insert_template_param(&param.name, target, param.template_params.is_some());
        }
        for (index, param) in fparams.iter().enumerate() {
            if !param.name.is_empty() {
                map.expr_names
                    .insert(param.name.clone(), format!("__fparam_{index}"));
            }
        }
        map
    }

    fn between(
        from: (&FunctionDecl, &[TemplateParam]),
        to: (&FunctionDecl, &[TemplateParam]),
    ) -> Self {
        let mut map = Self {
            types: HashMap::new(),
            templates: HashMap::new(),
            expr_names: HashMap::new(),
            strip_pos: false,
        };
        for (src, dst) in from.1.iter().zip(to.1.iter()) {
            if !src.name.is_empty() && !dst.name.is_empty() {
                map.insert_template_param(
                    &src.name,
                    dst.name.clone(),
                    src.template_params.is_some(),
                );
            }
        }
        for (src, dst) in from.0.params.iter().zip(to.0.params.iter()) {
            if !src.name.is_empty() && !dst.name.is_empty() {
                map.expr_names.insert(src.name.clone(), dst.name.clone());
            }
        }
        map
    }

    fn insert_template_param(&mut self, name: &str, target: String, is_template: bool) {
        self.types.insert(name.to_string(), target.clone());
        if is_template {
            self.templates.insert(name.to_string(), target.clone());
        }
        self.expr_names.insert(name.to_string(), target);
    }

    fn pos(&self, pos: ExprPos) -> ExprPos {
        if self.strip_pos {
            ExprPos::default()
        } else {
            pos
        }
    }
}

pub(super) fn same_function_template_signature(
    left: (&FunctionDecl, &[TemplateParam]),
    right: (&FunctionDecl, &[TemplateParam]),
) -> bool {
    let (d1, p1) = left;
    let (d2, p2) = right;
    if d1.params.len() != d2.params.len()
        || d1.qualifiers != d2.qualifiers
        || d1.is_const != d2.is_const
        || d1.ref_qualifier != d2.ref_qualifier
        || !equivalent_template_params(p1, p2)
    {
        return false;
    }
    let m1 = RenameMap::canonical(p1, &d1.params);
    let m2 = RenameMap::canonical(p2, &d2.params);
    if rename_type(&d1.return_type, &m1) != rename_type(&d2.return_type, &m2) {
        return false;
    }
    if d1
        .params
        .iter()
        .zip(&d2.params)
        .any(|(a, b)| a.is_pack != b.is_pack || rename_type(&a.ty, &m1) != rename_type(&b.ty, &m2))
    {
        return false;
    }
    match (&d1.noexcept_expr, &d2.noexcept_expr) {
        (Some(e1), Some(e2)) => rename_expr(e1, &m1) == rename_expr(e2, &m2),
        (None, None) => true,
        _ => false,
    }
}

pub(super) fn merge_template_defaults(
    source: (&FunctionDecl, &[TemplateParam]),
    target: (&mut FunctionDecl, &mut [TemplateParam]),
) {
    let map = RenameMap::between(source, (target.0, target.1));
    merge_param_defaults(source.1, target.1, &map);
    for (src, dst) in source.0.params.iter().zip(target.0.params.iter_mut()) {
        if dst.default_val.is_none()
            && let Some(def) = &src.default_val
        {
            dst.default_val = Some(rename_expr(def, &map));
        }
    }
}

fn merge_param_defaults(source: &[TemplateParam], target: &mut [TemplateParam], map: &RenameMap) {
    for (src, dst) in source.iter().zip(target.iter_mut()) {
        if dst.default_type.is_none()
            && let Some(def) = &src.default_type
        {
            dst.default_type = Some(rename_type(def, map));
        }
        if let (Some(src_inner), Some(dst_inner)) = (
            src.template_params.as_deref(),
            dst.template_params.as_deref_mut(),
        ) {
            let mut inner_map = RenameMap {
                types: map.types.clone(),
                templates: map.templates.clone(),
                expr_names: map.expr_names.clone(),
                strip_pos: false,
            };
            for (s, d) in src_inner.iter().zip(dst_inner.iter()) {
                if !s.name.is_empty() && !d.name.is_empty() {
                    inner_map.insert_template_param(
                        &s.name,
                        d.name.clone(),
                        s.template_params.is_some(),
                    );
                }
            }
            merge_param_defaults(src_inner, dst_inner, &inner_map);
        }
    }
}

fn rename_words(text: &str, names: &HashMap<String, String>) -> String {
    if names.is_empty() {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let is_start = |b: u8| b.is_ascii_alphabetic() || b == b'_';
    let is_cont = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if is_start(bytes[i]) {
            let start = i;
            i += 1;
            while i < bytes.len() && is_cont(bytes[i]) {
                i += 1;
            }
            let qualified = start >= 2 && &bytes[start - 2..start] == b"::";
            let ident = &text[start..i];
            if !qualified && let Some(replacement) = names.get(ident) {
                out.push_str(replacement);
            } else {
                out.push_str(ident);
            }
        } else {
            let ch = text[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn rename_qualified_or_template(name: &str, map: &RenameMap) -> String {
    if let Some((open, close)) = name.find('<').zip(name.rfind('>'))
        && open < close
    {
        let (base, inside, suffix) = (&name[..open], &name[open + 1..close], &name[close + 1..]);
        let new_base = if let Some(t) = map.templates.get(base) {
            t.clone()
        } else {
            rename_qualified_head(base, map)
        };
        let new_inside = rename_words(inside, &map.types);
        return format!("{new_base}<{new_inside}>{suffix}");
    }
    rename_qualified_head(name, map)
}

fn rename_qualified_head(name: &str, map: &RenameMap) -> String {
    if let Some((base, rest)) = name.split_once("::")
        && let Some(t) = map.types.get(base)
    {
        return format!("{t}::{rest}");
    }
    name.to_string()
}

fn rename_type(ty: &Type, map: &RenameMap) -> Type {
    match ty {
        Type::TypeParam(name) => {
            Type::TypeParam(map.types.get(name).cloned().unwrap_or_else(|| name.clone()))
        }
        Type::Struct(name) => Type::Struct(rename_qualified_or_template(name, map)),
        Type::DependentNested(name) => {
            Type::DependentNested(rename_qualified_or_template(name, map))
        }
        Type::DependentNonType(text) => Type::DependentNonType(rename_words(text, &map.expr_names)),
        Type::TemplateInstance { name, args } => Type::TemplateInstance {
            name: map
                .templates
                .get(name)
                .cloned()
                .unwrap_or_else(|| rename_qualified_or_template(name, map)),
            args: args.iter().map(|a| rename_type(a, map)).collect(),
        },
        Type::Const(inner) => Type::Const(Box::new(rename_type(inner, map))),
        Type::Pointer(inner) => Type::Pointer(Box::new(rename_type(inner, map))),
        Type::Reference(inner) => Type::Reference(Box::new(rename_type(inner, map))),
        Type::RvalueReference(inner) => Type::RvalueReference(Box::new(rename_type(inner, map))),
        Type::Array(inner, size) => Type::Array(Box::new(rename_type(inner, map)), *size),
        Type::DependentArray(inner, bound) => Type::DependentArray(
            Box::new(rename_type(inner, map)),
            rename_words(bound, &map.expr_names),
        ),
        Type::PackExpansion(inner) => Type::PackExpansion(Box::new(rename_type(inner, map))),
        Type::Aligned(inner, align) => Type::Aligned(Box::new(rename_type(inner, map)), *align),
        Type::DependentAlignas(inner, pack) => Type::DependentAlignas(
            Box::new(rename_type(inner, map)),
            map.types.get(pack).cloned().unwrap_or_else(|| pack.clone()),
        ),
        Type::Decltype {
            expr,
            parenthesized,
            alias,
        } => Type::Decltype {
            expr: Box::new(rename_expr(expr, map)),
            parenthesized: *parenthesized,
            alias: alias.clone(),
        },
        Type::Function {
            return_type,
            param_types,
            qualifiers,
        } => Type::Function {
            return_type: Box::new(rename_type(return_type, map)),
            param_types: param_types.iter().map(|p| rename_type(p, map)).collect(),
            qualifiers: *qualifiers,
        },
        Type::MemberPointer {
            class_name,
            member_type,
        } => Type::MemberPointer {
            class_name: rename_qualified_or_template(class_name, map),
            member_type: Box::new(rename_type(member_type, map)),
        },
        Type::BoundMemberFunction {
            class_name,
            member_type,
        } => Type::BoundMemberFunction {
            class_name: rename_qualified_or_template(class_name, map),
            member_type: Box::new(rename_type(member_type, map)),
        },
        Type::TypedNonType(v, inner) => Type::TypedNonType(*v, Box::new(rename_type(inner, map))),
        _ => ty.clone(),
    }
}

fn rename_expr(expr: &Expr, map: &RenameMap) -> Expr {
    match expr {
        Expr::Identifier(name) => Expr::Identifier(if name.contains('<') || name.contains("::") {
            rename_qualified_or_template(name, map)
        } else {
            map.expr_names
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.clone())
        }),
        Expr::Cast {
            kind,
            target_type,
            expr,
        } => Expr::Cast {
            kind: *kind,
            target_type: rename_type(target_type, map),
            expr: Box::new(rename_expr(expr, map)),
        },
        Expr::SizeofType(ty) => Expr::SizeofType(rename_type(ty, map)),
        Expr::AlignofType(ty) => Expr::AlignofType(rename_type(ty, map)),
        Expr::IsEmptyType(ty) => Expr::IsEmptyType(rename_type(ty, map)),
        Expr::SizeofExpr(inner) => Expr::SizeofExpr(Box::new(rename_expr(inner, map))),
        Expr::Delete {
            expr,
            is_array,
            is_global,
        } => Expr::Delete {
            expr: Box::new(rename_expr(expr, map)),
            is_array: *is_array,
            is_global: *is_global,
        },
        Expr::SizeofPack { name, pos } => Expr::SizeofPack {
            name: map
                .expr_names
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.clone()),
            pos: map.pos(*pos),
        },
        Expr::PackExpansion { pattern, pos } => Expr::PackExpansion {
            pattern: Box::new(rename_expr(pattern, map)),
            pos: map.pos(*pos),
        },
        Expr::Noexcept(inner, pos) => {
            Expr::Noexcept(Box::new(rename_expr(inner, map)), map.pos(*pos))
        }
        Expr::Throw(inner, pos) => Expr::Throw(
            inner.as_ref().map(|e| Box::new(rename_expr(e, map))),
            map.pos(*pos),
        ),
        _ => rename_op_expr(expr, map),
    }
}

fn rename_op_expr(expr: &Expr, map: &RenameMap) -> Expr {
    match expr {
        Expr::Binary {
            op,
            left,
            right,
            pos,
        } => Expr::Binary {
            op: *op,
            left: Box::new(rename_expr(left, map)),
            right: Box::new(rename_expr(right, map)),
            pos: map.pos(*pos),
        },
        Expr::Unary { op, expr, pos } => Expr::Unary {
            op: *op,
            expr: Box::new(rename_expr(expr, map)),
            pos: map.pos(*pos),
        },
        Expr::Assign { target, value, pos } => Expr::Assign {
            target: Box::new(rename_expr(target, map)),
            value: Box::new(rename_expr(value, map)),
            pos: map.pos(*pos),
        },
        Expr::CompoundAssign {
            op,
            target,
            value,
            pos,
        } => Expr::CompoundAssign {
            op: *op,
            target: Box::new(rename_expr(target, map)),
            value: Box::new(rename_expr(value, map)),
            pos: map.pos(*pos),
        },
        Expr::ArraySubscript { array, index, pos } => Expr::ArraySubscript {
            array: Box::new(rename_expr(array, map)),
            index: Box::new(rename_expr(index, map)),
            pos: map.pos(*pos),
        },
        Expr::MemberAccess {
            object,
            member,
            is_arrow,
            pos,
        } => Expr::MemberAccess {
            object: Box::new(rename_expr(object, map)),
            member: member.clone(),
            is_arrow: *is_arrow,
            pos: map.pos(*pos),
        },
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => Expr::Ternary {
            cond: Box::new(rename_expr(cond, map)),
            then_expr: Box::new(rename_expr(then_expr, map)),
            else_expr: Box::new(rename_expr(else_expr, map)),
        },
        _ => rename_call_and_init_expr(expr, map),
    }
}

fn rename_call_and_init_expr(expr: &Expr, map: &RenameMap) -> Expr {
    match expr {
        Expr::Call {
            callee,
            args,
            pos,
            dependent,
        } => Expr::Call {
            callee: Box::new(rename_expr(callee, map)),
            args: args.iter().map(|a| rename_expr(a, map)).collect(),
            pos: map.pos(*pos),
            dependent: *dependent,
        },
        Expr::InitializerList { elements, pos } => Expr::InitializerList {
            elements: elements.iter().map(|e| rename_expr(e, map)).collect(),
            pos: map.pos(*pos),
        },
        Expr::TypedInitList { ty, elements, pos } => Expr::TypedInitList {
            ty: rename_type(ty, map),
            elements: elements.iter().map(|e| rename_expr(e, map)).collect(),
            pos: map.pos(*pos),
        },
        Expr::New {
            ty,
            args,
            is_array,
            array_size,
            placement,
            is_global,
        } => Expr::New {
            ty: rename_type(ty, map),
            args: args.iter().map(|a| rename_expr(a, map)).collect(),
            is_array: *is_array,
            array_size: array_size.as_ref().map(|e| Box::new(rename_expr(e, map))),
            placement: placement.iter().map(|e| rename_expr(e, map)).collect(),
            is_global: *is_global,
        },
        Expr::FoldExpr {
            op,
            left,
            right,
            pos,
        } => Expr::FoldExpr {
            op: *op,
            left: left.as_ref().map(|e| Box::new(rename_expr(e, map))),
            right: right.as_ref().map(|e| Box::new(rename_expr(e, map))),
            pos: map.pos(*pos),
        },
        _ => expr.clone(),
    }
}

pub(super) fn equivalent_template_types(
    left: (&[TemplateParam], &Type),
    right: (&[TemplateParam], &Type),
) -> bool {
    equivalent_template_params(left.0, right.0)
        && rename_type(left.1, &RenameMap::canonical(left.0, &[]))
            == rename_type(right.1, &RenameMap::canonical(right.0, &[]))
}

pub(super) fn merge_class_template_param_defaults(
    source: &[TemplateParam],
    target: &mut [TemplateParam],
) {
    let mut map = RenameMap::canonical(&[], &[]);
    map.strip_pos = false;
    for (src, dst) in source.iter().zip(target.iter()) {
        if !src.name.is_empty() && !dst.name.is_empty() {
            map.insert_template_param(&src.name, dst.name.clone(), src.template_params.is_some());
        }
    }
    merge_param_defaults(source, target, &map);
}
