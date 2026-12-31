//! Function-level template AST substitution.

use super::expressions::substitute_expr;
use super::statements::substitute_stmt_with_sema;
use crate::ast::decl::{FunctionDecl, Param};
use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::collections::{HashMap, HashSet};
use crate::diagnostics::{CompileError, SubstitutionFailure};
use crate::sema::templates::names::substitute::substitute_template_name;
use crate::sema::templates::packs::expand::{
    TemplateArg, build_slice_mapping, collect_packs_in_expr, collect_packs_in_type,
    pack_element_name, rename_pack_identifiers, validate_pack_lengths,
};

/// Substitution inputs shared by the type, parameter and declaration helpers.
/// Bundling them keeps the public entry points within the argument limit.
pub struct SubstContext<'a> {
    pub mapping: &'a HashMap<String, TemplateArg>,
    pub injected_class: Option<(&'a str, &'a Type)>,
    pub pos: (usize, usize),
    pub struct_aligns: Option<&'a HashMap<String, usize>>,
    pub sema: Option<&'a mut crate::sema::Sema>,
}

impl<'a> SubstContext<'a> {
    /// Reborrow with a different mapping (e.g. one slice of a pack).
    pub(in crate::sema) fn with_mapping<'b>(
        &'b mut self,
        mapping: &'b HashMap<String, TemplateArg>,
    ) -> SubstContext<'b> {
        SubstContext {
            mapping,
            injected_class: self.injected_class,
            pos: self.pos,
            struct_aligns: self.struct_aligns,
            sema: self.sema.as_deref_mut(),
        }
    }

    /// Reborrow without struct alignment data, as nested type substitution does.
    pub(in crate::sema) fn without_aligns(&mut self) -> SubstContext<'_> {
        SubstContext {
            mapping: self.mapping,
            injected_class: self.injected_class,
            pos: self.pos,
            struct_aligns: None,
            sema: self.sema.as_deref_mut(),
        }
    }
}

fn substitute_func_name(func_name: &str, injected_class: Option<(&str, &Type)>) -> String {
    if let Some((cname, target_ty)) = injected_class {
        let short_cname = cname.rsplit_once("::").map(|(_, s)| s).unwrap_or(cname);
        let base_cname = short_cname.split('<').next().unwrap_or(short_cname);
        if func_name == cname || func_name == short_cname || func_name == base_cname {
            return target_ty.to_c_type();
        }
        if func_name == format!("~{}", cname)
            || func_name == format!("~{}", short_cname)
            || func_name == format!("~{}", base_cname)
        {
            return format!("~{}", target_ty.to_c_type());
        }
    }
    func_name.to_string()
}

/// A qualified type whose base mentions a template parameter is dependent:
/// resolving it may fail in the immediate context and discard the candidate.
fn is_dependent_qualified_name(name: &str, mapping: &HashMap<String, TemplateArg>) -> bool {
    let Some((base, _)) = name.rsplit_once("::") else {
        return false;
    };
    if mapping.contains_key(base) {
        return true;
    }
    let Some(open) = base.find('<') else {
        return false;
    };
    let args = &base[open + 1..base.rfind('>').unwrap_or(base.len())];
    args.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|part| mapping.contains_key(part))
}

/// Records dependent qualified names formed by substitution so type resolution
/// can reject a missing nested type as a substitution failure.
pub(in crate::sema) fn mark_dependent_nested(
    original: &Type,
    substituted: &mut Type,
    mapping: &HashMap<String, TemplateArg>,
) {
    let dependent_name = match (original, &*substituted) {
        (Type::Struct(orig), Type::Struct(name)) if is_dependent_qualified_name(orig, mapping) => {
            Some(name.clone())
        }
        _ => None,
    };
    if let Some(name) = dependent_name {
        *substituted = Type::DependentNested(name);
        return;
    }
    match (original, substituted) {
        (Type::Const(a), Type::Const(b))
        | (Type::Pointer(a), Type::Pointer(b))
        | (Type::Reference(a), Type::Reference(b))
        | (Type::RvalueReference(a), Type::RvalueReference(b))
        | (Type::PackExpansion(a), Type::PackExpansion(b))
        | (Type::DependentArray(a, _), Type::DependentArray(b, _))
        | (Type::Array(a, _), Type::Array(b, _)) => mark_dependent_nested(a, b, mapping),
        (
            Type::Function {
                return_type: a,
                param_types: ap,
                ..
            },
            Type::Function {
                return_type: b,
                param_types: bp,
                ..
            },
        ) => {
            mark_dependent_nested(a, b, mapping);
            for (orig, subst) in ap.iter().zip(bp.iter_mut()) {
                mark_dependent_nested(orig, subst, mapping);
            }
        }
        (
            Type::MemberPointer { member_type: a, .. },
            Type::MemberPointer { member_type: b, .. },
        )
        | (
            Type::BoundMemberFunction { member_type: a, .. },
            Type::BoundMemberFunction { member_type: b, .. },
        )
        | (Type::Aligned(a, _), Type::Aligned(b, _))
        | (Type::DependentAlignas(a, _), Type::DependentAlignas(b, _)) => {
            mark_dependent_nested(a, b, mapping);
        }
        (Type::AlignedToType(a, aa), Type::AlignedToType(b, ba)) => {
            mark_dependent_nested(a, b, mapping);
            mark_dependent_nested(aa, ba, mapping);
        }
        (Type::TemplateInstance { args: a, .. }, Type::TemplateInstance { args: b, .. }) => {
            for (orig, subst) in a.iter().zip(b.iter_mut()) {
                mark_dependent_nested(orig, subst, mapping);
            }
        }
        (Type::Decltype { expr: a, .. }, Type::Decltype { expr: b, .. }) => {
            mark_expr_dependent_nested(a, b, mapping);
        }
        _ => {}
    }
}

/// Marks nested names formed by substitution inside a `decltype` operand, so
/// a missing nested type becomes a substitution failure rather than being
/// silently treated as a struct name.
fn mark_expr_dependent_nested(
    original: &Expr,
    substituted: &mut Expr,
    mapping: &HashMap<String, TemplateArg>,
) {
    // Only `sizeof`/`alignof` carry a type in the patterns that reach here.
    if let (Expr::SizeofType(a), Expr::SizeofType(b))
    | (Expr::AlignofType(a), Expr::AlignofType(b))
    | (Expr::IsEmptyType(a), Expr::IsEmptyType(b)) = (original, substituted)
    {
        mark_dependent_nested(a, b, mapping);
    }
}

fn substitute_param_type(
    ty: &Type,
    map: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    mark_dependent: bool,
    sema: Option<&mut crate::sema::Sema>,
) -> Result<Type, CompileError> {
    let mut ctx = SubstContext {
        mapping: map,
        injected_class,
        pos: (0, 0),
        struct_aligns: None,
        sema,
    };
    let mut subst = super::types::substitute_type_full(ty, &mut ctx)?;
    if mark_dependent {
        mark_dependent_nested(ty, &mut subst, map);
    }
    Ok(subst)
}

fn substitute_params(
    params: &[Param],
    unbound_pack_names: &HashSet<String>,
    mark_dependent: bool,
    ctx: &mut SubstContext<'_>,
) -> Result<Vec<Param>, CompileError> {
    let mapping = ctx.mapping;
    let injected_class = ctx.injected_class;
    let mut result = Vec::new();
    for p in params {
        if p.is_pack {
            let mut still_free = HashSet::default();
            collect_packs_in_type(&p.ty, unbound_pack_names, &mut still_free);
            if !still_free.is_empty() {
                result.push(Param {
                    name: p.name.clone(),
                    ty: substitute_param_type(
                        &p.ty,
                        mapping,
                        injected_class,
                        mark_dependent,
                        ctx.sema.as_deref_mut(),
                    )?,
                    default_val: None,
                    is_pack: true,
                });
                continue;
            }
            let mut known = HashSet::default();
            collect_packs_in_type(&p.ty, &mapping.keys().cloned().collect(), &mut known);
            let pack_len = known
                .iter()
                .find_map(|k| mapping.get(k).and_then(|a| a.pack_len()))
                .unwrap_or(0);
            for i in 0..pack_len {
                let subst_map = build_slice_mapping(mapping, &known, i);
                let ty = substitute_param_type(
                    &p.ty,
                    &subst_map,
                    injected_class,
                    mark_dependent,
                    ctx.sema.as_deref_mut(),
                )?;
                let stripped = match ty {
                    Type::PackExpansion(inner) => *inner,
                    other => other,
                };
                result.push(Param {
                    name: pack_element_name(&p.name, i),
                    ty: stripped,
                    default_val: None,
                    is_pack: false,
                });
            }
        } else {
            let mut default_val = p.default_val.clone();
            if let Some(def) = &mut default_val {
                substitute_expr(def, mapping, injected_class)?;
            }
            result.push(Param {
                name: p.name.clone(),
                ty: substitute_param_type(
                    &p.ty,
                    mapping,
                    injected_class,
                    mark_dependent,
                    ctx.sema.as_deref_mut(),
                )?,
                default_val,
                is_pack: false,
            });
        }
    }
    Ok(result)
}

fn substitute_ctor_initializers(
    initializers: &[(String, Vec<Expr>, bool)],
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<Vec<(String, Vec<Expr>, bool)>, CompileError> {
    let mut result = Vec::new();
    for (m, inits, is_brace) in initializers {
        if let Some(base_name) = m.strip_suffix("...") {
            let mut known = HashSet::default();
            for init in inits {
                collect_packs_in_expr(init, &mapping.keys().cloned().collect(), &mut known);
            }
            if mapping.get(base_name).is_some_and(|a| a.is_pack()) {
                known.insert(base_name.to_string());
            } else {
                for (k, v) in mapping {
                    if v.is_pack() && (base_name == k || base_name.contains(k)) {
                        known.insert(k.clone());
                    }
                }
            }
            let pack_len = validate_pack_lengths(&known, mapping, crate::ast::ExprPos::default())?;
            for i in 0..pack_len {
                let subst_map = build_slice_mapping(mapping, &known, i);
                let mut subst_inits = inits.clone();
                for init in &mut subst_inits {
                    rename_pack_identifiers(init, &known, mapping, i);
                    substitute_expr(init, &subst_map, injected_class)?;
                }
                let inst_base = if let Some(TemplateArg::Type(ty)) = mapping.get(base_name) {
                    ty.to_c_type()
                } else if let Some(TemplateArg::TypePack(types)) = mapping.get(base_name) {
                    types
                        .get(i)
                        .map(|t| t.to_c_type())
                        .unwrap_or_else(|| base_name.to_string())
                } else {
                    substitute_template_name(base_name, &subst_map)?
                };
                result.push((inst_base, subst_inits, *is_brace));
            }
        } else {
            let mut subst_inits = inits.clone();
            let known: HashSet<String> = mapping
                .iter()
                .filter(|(_, v)| v.is_pack())
                .map(|(k, _)| k.clone())
                .collect();
            let has_unexpanded_member_pack = subst_inits.iter().any(|init| {
                if let Expr::PackExpansion { pattern, .. } = init {
                    let mut packs = HashSet::default();
                    collect_packs_in_expr(pattern, &known, &mut packs);
                    packs.is_empty()
                } else {
                    false
                }
            });
            if !has_unexpanded_member_pack {
                subst_inits =
                    crate::sema::templates::packs::expand::expand_expr_list(&subst_inits, mapping)?;
            } else {
                for init in &mut subst_inits {
                    substitute_expr(init, mapping, injected_class)?;
                }
            }
            if injected_class.is_some() {
                for init in &mut subst_inits {
                    substitute_expr(init, mapping, injected_class)?;
                }
            }
            result.push((
                super::non_type::substitute_ctor_initializer_name(m, mapping)?,
                subst_inits,
                *is_brace,
            ));
        }
    }
    Ok(result)
}

fn substitute_signature(
    func: &FunctionDecl,
    new_name: Option<String>,
    mark_dependent: bool,
    ctx: &mut SubstContext<'_>,
) -> Result<(FunctionDecl, HashMap<String, TemplateArg>), CompileError> {
    let injected_class = ctx.injected_class;
    let (remaining, active_mapping) = prepare_signature_mapping(func, ctx.mapping, injected_class)?;
    let mapping = &active_mapping;
    let unbound_pack_names: HashSet<String> = func
        .template_params
        .iter()
        .filter(|p| p.is_pack && !mapping.contains_key(&p.name))
        .map(|p| p.name.clone())
        .collect();
    let mut active_ctx = ctx.with_mapping(mapping);
    let mut return_type = super::types::substitute_type_full(&func.return_type, &mut active_ctx)?;
    if mark_dependent {
        mark_dependent_nested(&func.return_type, &mut return_type, mapping);
    }
    let (qualifiers, substituted_noexcept_expr) = super::function_defaults::noexcept_for_signature(
        func,
        mapping,
        injected_class,
        active_ctx.sema.as_deref(),
    );
    let name = new_name.unwrap_or_else(|| {
        if func.name.starts_with("operator ") {
            format!("operator {}", return_type.to_c_type())
        } else {
            substitute_func_name(&func.name, injected_class)
        }
    });
    let decl = FunctionDecl {
        qualifiers,
        name,
        return_type,
        params: substitute_params(
            &func.params,
            &unbound_pack_names,
            mark_dependent,
            &mut active_ctx,
        )?,
        body: func.body.clone(),
        is_virtual: func.is_virtual,
        is_pure_virtual: func.is_pure_virtual,
        is_const: func.is_const,
        is_explicit: func.is_explicit,
        ref_qualifier: func.ref_qualifier,
        is_static: func.is_static,
        ctor_initializers: func.ctor_initializers.clone(),
        template_params: remaining,
        noexcept_expr: func.noexcept_expr.clone(),
        substituted_noexcept_expr,
        line: func.line,
        col: func.col,
    };
    Ok((decl, active_mapping))
}

fn prepare_signature_mapping(
    func: &FunctionDecl,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<
    (
        Vec<crate::sema::TemplateParam>,
        HashMap<String, TemplateArg>,
    ),
    CompileError,
> {
    let mut remaining = Vec::new();
    let mut active_mapping = mapping.clone();
    let known_keys: HashSet<String> = mapping.keys().cloned().collect();
    for p in func.params.iter().filter(|p| p.is_pack) {
        let mut known = HashSet::default();
        collect_packs_in_type(&p.ty, &known_keys, &mut known);
        if let Some(arg) = known.iter().next().and_then(|k| mapping.get(k)) {
            active_mapping.insert(p.name.clone(), arg.clone());
        }
    }
    for p in &func.template_params {
        if injected_class.is_some() {
            remaining.push(p.clone());
            active_mapping.remove(&p.name);
        } else if !mapping.contains_key(&p.name) {
            remaining.push(p.clone());
        }
    }
    super::function_defaults::defaults(&mut remaining, &active_mapping, injected_class)?;
    Ok((remaining, active_mapping))
}

/// Substitutes a declaration's body and constructor initializers. Errors here
/// are genuine semantic errors, not substitution failures.
pub fn substitute_function_body(
    func: &mut FunctionDecl,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<(), CompileError> {
    substitute_function_body_with_sema(func, mapping, injected_class, None)
}

pub fn substitute_function_body_with_sema(
    func: &mut FunctionDecl,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    sema: Option<&mut crate::sema::Sema>,
) -> Result<(), CompileError> {
    func.ctor_initializers =
        substitute_ctor_initializers(&func.ctor_initializers, mapping, injected_class)?;
    if let Some(body_stmt) = &mut func.body {
        substitute_stmt_with_sema(body_stmt, mapping, injected_class, sema)?;
    }
    Ok(())
}

/// Signature-only substitution for overload candidate formation. The returned
/// mapping includes pack names introduced by the declaration and is needed when
/// the chosen candidate's body is substituted later.
pub fn substitute_function_signature(
    func: &FunctionDecl,
    mapping: &HashMap<String, TemplateArg>,
    new_name: Option<String>,
    sema: Option<&mut crate::sema::Sema>,
) -> Result<(FunctionDecl, HashMap<String, TemplateArg>), SubstitutionFailure> {
    let mut ctx = SubstContext {
        mapping,
        injected_class: None,
        pos: (0, 0),
        struct_aligns: None,
        sema,
    };
    substitute_signature(func, new_name, true, &mut ctx).map_err(Into::into)
}

pub fn substitute_function(
    func: &FunctionDecl,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    new_name: Option<String>,
) -> Result<FunctionDecl, CompileError> {
    substitute_function_with_sema(func, mapping, injected_class, new_name, None)
}

pub fn substitute_function_with_sema(
    func: &FunctionDecl,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    new_name: Option<String>,
    mut sema: Option<&mut crate::sema::Sema>,
) -> Result<FunctionDecl, CompileError> {
    let mut signature_ctx = SubstContext {
        mapping,
        injected_class,
        pos: (0, 0),
        struct_aligns: None,
        sema: sema.as_deref_mut(),
    };
    let (mut decl, active_mapping) =
        substitute_signature(func, new_name, false, &mut signature_ctx)?;
    substitute_function_body_with_sema(&mut decl, &active_mapping, injected_class, sema)?;
    Ok(decl)
}
