//! Overload selection for calls folded during constant evaluation.

use super::bindings::Bindings;
use super::eval::{ConstexprEnv, INVALID, constant_type};
use crate::ast::expr::Expr;
use crate::diagnostics::CompileError;
use crate::sema::Sema;

/// Resolves an object name to its class and field prefix. A pointer local
/// aliases the object it points at, so member calls through it share identity.
fn local_object_for_member(object: &str, env: ConstexprEnv<'_>) -> Option<(String, String)> {
    if let Some(class) = env.local_object(object) {
        return Some((class, object.to_string()));
    }
    if let Some(super::values::ConstPointer::Object(target, 0)) =
        env.local_pointer(object).or_else(|| env.local_ref(object))
        && let Some(class) = env.local_object(&target)
    {
        return Some((class, target));
    }
    None
}

fn resolve_local_member(
    object: &str,
    member: &str,
    env: ConstexprEnv<'_>,
) -> Option<(String, Option<Bindings>)> {
    let (class, target) = local_object_for_member(object, env)?;
    Some((
        format!("{class}::{member}"),
        Some(env.local_fields(&format!("{target}."))),
    ))
}

fn field_values<T: Copy>(
    values: Option<&crate::collections::HashMap<String, T>>,
    prefix: &str,
) -> crate::collections::HashMap<String, T> {
    values
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| Some((key.strip_prefix(prefix)?.to_owned(), *value)))
        .collect()
}

impl ConstexprEnv<'_> {
    pub(in crate::sema) fn local_fields(&self, prefix: &str) -> Bindings {
        let Some(frame) = self.locals else {
            return Bindings::default();
        };
        let frame = frame.borrow();
        Bindings {
            ints: field_values(Some(&frame.ints), prefix),
            floats: field_values(Some(&frame.floats), prefix),
            ..Default::default()
        }
    }
}

pub(in crate::sema) fn resolve_callee(
    callee: &Expr,
    sema: &Sema,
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
                let class = sema
                    .global_vars
                    .get(object)
                    .or_else(|| sema.lookup_var(object))
                    .and_then(|var| match var.ty.strip_const() {
                        crate::ast::types::Type::Struct(class) => Some(class.clone()),
                        _ => None,
                    })
                    .ok_or_else(invalid)?;
                let object_fields = Some(Bindings {
                    ints: env.object_fields(object).cloned().unwrap_or_default(),
                    floats: env
                        .lookup_in_namespace(object, |key| sema.static_object_float_values.get(key))
                        .cloned()
                        .unwrap_or_else(|| field_values(env.floats, &format!("{object}."))),
                    ..Default::default()
                });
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
                let fields =
                    super::calls::eval_constructor_fields(decl, args, env).ok_or_else(invalid)?;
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

pub(in crate::sema) fn select_overload<'a>(
    candidates: &[&'a crate::ast::decl::FunctionDecl],
    arg_types: &[crate::ast::types::Type],
    args: &[Expr],
    sema: &Sema,
) -> Option<&'a crate::ast::decl::FunctionDecl> {
    let mut chosen = None;
    for &func in candidates {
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
