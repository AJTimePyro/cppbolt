//! Overload selection for calls folded during constant evaluation.

use super::constexpr_bindings::Bindings;
use super::constexpr_call::INVALID;
use super::constexpr_eval::{ConstexprEnv, constant_type};
use crate::ast::expr::Expr;
use crate::diagnostics::CompileError;

/// Resolves an object name to its class and field prefix. A pointer local
/// aliases the object it points at, so member calls through it share identity.
fn local_object_for_member(object: &str, env: ConstexprEnv<'_>) -> Option<(String, String)> {
    let locals = env.locals?;
    if let Some(class) = locals.objects.get(object) {
        return Some((class.clone(), object.to_string()));
    }
    if let Some(super::constexpr_value::ConstPointer::Object(target, 0)) =
        locals.pointers.get(object)
        && let Some(class) = locals.objects.get(target)
    {
        return Some((class.clone(), target.clone()));
    }
    None
}

fn resolve_local_member(
    object: &str,
    member: &str,
    env: ConstexprEnv<'_>,
) -> Option<(String, Option<Bindings>)> {
    let (class, target) = local_object_for_member(object, env)?;
    let prefix = format!("{}.", target);
    let ints: std::collections::HashMap<String, i128> = env
        .locals
        .map(|locals| {
            locals
                .ints
                .iter()
                .filter_map(|(key, value)| {
                    key.strip_prefix(&prefix)
                        .map(|suffix| (suffix.to_string(), *value))
                })
                .collect()
        })
        .unwrap_or_default();
    Some((
        format!("{}::{}", class, member),
        Some(Bindings {
            ints,
            ..Default::default()
        }),
    ))
}

pub(super) fn resolve_callee(
    callee: &Expr,
    sema: &super::Sema,
    env: ConstexprEnv<'_>,
) -> Result<(String, Option<Bindings>), CompileError> {
    let pos = callee.pos();
    let invalid = || CompileError::new(INVALID, pos.line, pos.col);
    match callee {
        Expr::Identifier(name) => Ok((name.clone(), None)),
        Expr::MemberAccess {
            object: object_expr,
            member,
            ..
        } => match &**object_expr {
            Expr::Identifier(object) => {
                if let Some(result) = resolve_local_member(object, member, env) {
                    return Ok(result);
                }
                let object_fields = sema
                    .static_object_values
                    .get(object)
                    .map(|fields| Bindings {
                        ints: fields.clone(),
                        ..Default::default()
                    });
                let class = sema
                    .global_vars
                    .get(object)
                    .and_then(|var| match var.ty.strip_const() {
                        crate::ast::types::Type::Struct(class) => Some(class.clone()),
                        _ => None,
                    })
                    .ok_or_else(invalid)?;
                Ok((format!("{}::{}", class, member), object_fields))
            }
            Expr::Call {
                callee: constructor,
                args,
                ..
            } => {
                let Expr::Identifier(class) = &**constructor else {
                    return Err(invalid());
                };
                let decl = sema
                    .constexpr_functions
                    .get(&format!("{}::{}", class, class))
                    .and_then(|list| list.first())
                    .ok_or_else(invalid)?;
                let fields = super::constexpr_call::eval_constructor_fields(decl, args, env)
                    .ok_or_else(invalid)?;
                Ok((format!("{}::{}", class, member), Some(fields)))
            }
            _ => Err(invalid()),
        },
        _ => Err(CompileError::new(
            "unsupported callee in constant expression",
            pos.line,
            pos.col,
        )),
    }
}

pub(super) fn select_overload<'a>(
    candidates: &'a [crate::ast::decl::FunctionDecl],
    arg_types: &[crate::ast::types::Type],
    args: &[Expr],
    sema: &super::Sema,
) -> Option<&'a crate::ast::decl::FunctionDecl> {
    let mut chosen = None;
    for func in candidates {
        if !func.qualifiers.is_constexpr {
            continue;
        }
        let mut types = arg_types.to_vec();
        for param in func.params.iter().skip(types.len()) {
            let Some(default) = &param.default_val else {
                break;
            };
            types.push(constant_type(default, Some(sema)).unwrap_or(crate::ast::types::Type::Int));
        }
        if types.len() != func.params.len() {
            continue;
        }
        let params: Vec<_> = func.params.iter().map(|param| param.ty.clone()).collect();
        let Ok(score) = sema.score_arguments(&params, &types, Some(args)) else {
            continue;
        };
        if chosen.as_ref().is_none_or(|(best, _)| score < *best) {
            chosen = Some((score, func));
        }
    }
    chosen.map(|(_, func)| func)
}
