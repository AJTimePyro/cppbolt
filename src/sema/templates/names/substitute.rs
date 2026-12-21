//! Template name substitution and string manipulation utilities.

use crate::ast::{TemplateParam, types::Type};
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::Sema;
use crate::sema::templates::deduction::argument_match::format_template_arg;
use crate::sema::templates::packs::expand::TemplateArg;

pub(in crate::sema) fn complete_template_head_arguments(
    name: &str,
    params: &[TemplateParam],
    args: &[Type],
    enclosing: &HashMap<String, TemplateArg>,
    pos: (usize, usize),
) -> Result<Vec<Type>, CompileError> {
    let pos = if pos == (0, 0) {
        params.first().map_or(pos, |param| (param.line, param.col))
    } else {
        pos
    };
    crate::sema::templates::deduction::defaults::complete_template_args(
        name,
        params,
        args,
        pos,
        |_, default, bound| {
            let mut mapping = enclosing.clone();
            for param in params {
                mapping.remove(&param.name);
            }
            mapping.extend(bound.clone());
            crate::sema::templates::substitution::substitute_type(default, &mapping, None)
        },
    )
}

pub(in crate::sema) fn resolve_template_head_instance_args(
    name: &str,
    params: &[TemplateParam],
    args: &[Type],
    enclosing: &HashMap<String, TemplateArg>,
    pos: (usize, usize),
) -> Result<Vec<Type>, CompileError> {
    let pos = if pos == (0, 0) {
        params.first().map_or(pos, |param| (param.line, param.col))
    } else {
        pos
    };
    let mut resolved = if args.len() != params.len() {
        complete_template_head_arguments(name, params, args, enclosing, pos)?
    } else {
        args.to_vec()
    };
    let struct_sizes = HashMap::default();
    for (index, arg) in resolved.iter_mut().enumerate() {
        let Some(param) = params
            .get(index)
            .or_else(|| params.last().filter(|p| p.is_pack))
        else {
            continue;
        };
        let Some(param_ty) = &param.param_type else {
            continue;
        };
        let formal_ty =
            crate::sema::templates::substitution::substitute_type(param_ty, enclosing, None)?;
        crate::sema::templates::deduction::arguments::validate_nontype_narrowing(
            &formal_ty,
            arg,
            &struct_sizes,
            pos,
        )?;
        let target = formal_ty.strip_const();
        if *target != Type::Auto
            && target.is_integer()
            && !matches!(target, Type::Enum(_))
            && let Type::NonType(value) | Type::TypedNonType(value, _) = arg
        {
            *arg = crate::sema::constexpr::eval::integral_template_argument(*value, &formal_ty);
        }
    }
    Ok(resolved)
}

pub fn substitute_template_name(
    name: &str,
    mapping: &HashMap<String, TemplateArg>,
) -> Result<String, CompileError> {
    substitute_template_name_with_sema(name, mapping, None, (0, 0))
}

pub(in crate::sema) fn substitute_template_name_with_sema(
    name: &str,
    mapping: &HashMap<String, TemplateArg>,
    sema: Option<&mut Sema>,
    pos: (usize, usize),
) -> Result<String, CompileError> {
    let (Some(open), Some(close)) = (name.find('<'), name.rfind('>')) else {
        return Ok(name.to_string());
    };
    if open >= close {
        return Ok(name.to_string());
    }
    let (base, inside, suffix) = (&name[..open], &name[open + 1..close], &name[close + 1..]);
    let mut result = inside.to_string();
    for (param, arg) in mapping {
        let value = format_template_arg(arg);
        result = match arg.pack_len() {
            Some(len) => substitute_pack_string(result, param, arg, &value, len),
            None => {
                let result = substitute_array_reference(result, param, arg);
                replace_whole_word(&result, param, &value)
            }
        };
    }
    let mut clean = clean_template_arg_string(&result);
    let subst_base = match mapping.get(base) {
        Some(TemplateArg::Template(name, params)) => {
            let mut args =
                crate::sema::templates::deduction::arguments::parse_types_list(&clean, &[])?;
            if let Some(sema) = sema {
                sema.resolve_nontype_template_args(params, &mut args, pos)?;
            }
            let resolved = resolve_template_head_instance_args(base, params, &args, mapping, pos)?;
            clean = resolved
                .iter()
                .map(Type::to_c_type)
                .collect::<Vec<_>>()
                .join(", ");
            name.clone()
        }
        Some(TemplateArg::Type(target)) if !target.to_c_type().contains('<') => target.to_c_type(),
        _ => {
            if let Some((owner, member)) = base.split_once("::")
                && let Some(TemplateArg::Type(target)) = mapping.get(owner)
            {
                format!("{}::{member}", target.to_c_type())
            } else {
                base.to_string()
            }
        }
    };
    Ok(format!("{}<{}>{}", subst_base, clean, suffix))
}

/// Replaces `T&`/`T&&` with the parenthesized declarator form when `T` is an
/// array: `T[N]&` is not a valid spelling, while `T (&)[N]` is.
fn substitute_array_reference(text: String, param: &str, arg: &TemplateArg) -> String {
    let TemplateArg::Type(ty) = arg else {
        return text;
    };
    if !matches!(
        ty.strip_const(),
        Type::Array(_, _) | Type::DependentArray(_, _)
    ) {
        return text;
    }
    let mut result = text;
    for (pattern, is_rvalue) in [
        (format!("{param}&&"), true),
        (format!("{param} &&"), true),
        (format!("{param}&"), false),
        (format!("{param} &"), false),
    ] {
        if result.contains(&pattern) {
            let rendered = crate::sema::templates::substitution::alignment::collapse_reference(
                is_rvalue,
                ty.clone(),
            )
            .to_c_type();
            result = result.replace(&pattern, &rendered);
        }
    }
    result
}

fn substitute_pack_string(
    result: String,
    param: &str,
    arg: &TemplateArg,
    joined: &str,
    pack_len: usize,
) -> String {
    let sizeof_pack = format!("sizeof...({param})");
    let sizeof_pack_space = format!("sizeof... ({param})");
    let len_str = pack_len.to_string();
    let mut res = result;
    if res.contains(&sizeof_pack) {
        res = res.replace(&sizeof_pack, &len_str);
    }
    if res.contains(&sizeof_pack_space) {
        res = res.replace(&sizeof_pack_space, &len_str);
    }
    if let TemplateArg::TypePack(types) = arg {
        for (pat, is_rv) in [
            (format!("{param}&&..."), true),
            (format!("{param} &&..."), true),
            (format!("{param}&..."), false),
            (format!("{param} &..."), false),
        ] {
            if res.contains(&pat) {
                let expanded = types
                    .iter()
                    .map(|t| {
                        crate::sema::templates::substitution::alignment::collapse_reference(
                            is_rv,
                            t.clone(),
                        )
                        .to_c_type()
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                res = res.replace(&pat, &expanded);
            }
        }
    }
    let with_ellipsis = format!("{param}...");
    let with_space = format!("{param} ...");
    if joined.is_empty() {
        for pat in [
            format!(", {with_ellipsis}"),
            format!(",{with_ellipsis}"),
            format!("{with_ellipsis}, "),
            format!("{with_ellipsis},"),
            format!(", {with_space}"),
            format!(",{with_space}"),
            format!("{with_space}, "),
            format!("{with_space},"),
        ] {
            if res.contains(&pat) {
                res = res.replace(&pat, "");
            }
        }
    }
    if res.contains(&with_ellipsis) {
        res.replace(&with_ellipsis, joined)
    } else if res.contains(&with_space) {
        res.replace(&with_space, joined)
    } else {
        replace_whole_word(&res, param, joined)
    }
}

fn clean_template_arg_string(s: &str) -> String {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    for c in s.chars() {
        match c {
            '<' => {
                depth += 1;
                current.push(c);
            }
            '>' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            ',' if depth == 0 => {
                let trimmed = current.trim();
                if !trimmed.is_empty() {
                    parts.push(simplify_arg_str(trimmed));
                }
                current.clear();
            }
            _ => current.push(c),
        }
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        parts.push(simplify_arg_str(trimmed));
    }
    parts.join(", ")
}

fn simplify_arg_str(part: &str) -> String {
    let mut lexer = crate::lexer::Lexer::new(part);
    if let Ok(tokens) = lexer.tokenize() {
        let mut parser = crate::parser::Parser::new(tokens);
        if let Ok(expr) = parser.parse_expr()
            && parser.peek() == &crate::lexer::TokenKind::Eof
            && let Ok(val) = crate::sema::constexpr::eval::eval_integral_constexpr(&expr, None)
        {
            return crate::sema::constexpr::eval::typed_nontype_arg(&expr, val, None).to_c_type();
        }
    }
    part.to_string()
}

pub(crate) fn replace_whole_word(text: &str, word: &str, replacement: &str) -> String {
    if word.is_empty() {
        return text.to_string();
    }
    let mut result = String::new();
    let mut remainder = text;
    while let Some(idx) = remainder.find(word) {
        let bytes = remainder.as_bytes();
        let not_qualified = !(idx >= 2 && &bytes[idx - 2..idx] == b"::");
        let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        let before_ok = not_qualified && (idx == 0 || !is_ident(bytes[idx - 1]));
        let after_idx = idx + word.len();
        let after_ok = after_idx == bytes.len() || !is_ident(bytes[after_idx]);
        if before_ok && after_ok {
            result.push_str(&remainder[..idx]);
            result.push_str(replacement);
        } else {
            result.push_str(&remainder[..after_idx]);
        }
        remainder = &remainder[after_idx..];
    }
    result.push_str(remainder);
    result
}

/// Textually substitutes template parameters inside a dependent non-type
/// argument spelling that cannot be re-parsed as an expression.
pub(crate) fn substitute_dependent_text(
    text: &str,
    mapping: &HashMap<String, TemplateArg>,
) -> String {
    let mut result = text.to_string();
    for (param, arg) in mapping {
        let value = format_template_arg(arg);
        result = match arg.pack_len() {
            Some(len) => substitute_pack_string(result, param, arg, &value, len),
            None => replace_whole_word(&result, param, &value),
        };
    }
    result
}
