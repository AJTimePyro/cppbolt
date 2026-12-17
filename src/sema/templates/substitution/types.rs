//! Template AST substitution: clones and replaces template type parameters
//! with concrete argument types across types, expressions, statements, and declarations.
use super::alignment::collapse_reference;
use super::expressions::substitute_expr;
use super::functions::{SubstContext, substitute_function_with_sema};
use super::injected::mentions_injected_class;
use crate::ast::FriendType;
use crate::sema::Sema;

use crate::ast::decl::Decl;
use crate::ast::expr::Expr;
use crate::ast::template::TemplateClass;
use crate::ast::types::{FunctionQualifiers, Type};
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::templates::names::substitute::substitute_template_name;
use crate::sema::templates::packs::expand::{TemplateArg, expand_type_list};

pub fn substitute_type(
    ty: &Type,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
) -> Result<Type, CompileError> {
    let mut ctx = SubstContext {
        mapping,
        injected_class,
        pos: (0, 0),
        struct_aligns: None,
        sema: None,
    };
    substitute_type_full(ty, &mut ctx)
}

/// `substitute_type` with Sema-backed resolution for dependent bounds.
pub fn substitute_type_with_sema(
    ty: &Type,
    mapping: &HashMap<String, TemplateArg>,
    injected_class: Option<(&str, &Type)>,
    sema: Option<&mut crate::sema::Sema>,
) -> Result<Type, CompileError> {
    let mut ctx = SubstContext {
        mapping,
        injected_class,
        pos: (0, 0),
        struct_aligns: None,
        sema,
    };
    substitute_type_full(ty, &mut ctx)
}
/// `(is a template-template parameter, is a pack)` for each parameter of the
/// template `name`, when Sema knows the template.
fn template_param_kinds(ctx: &mut SubstContext<'_>, name: &str) -> Vec<(bool, bool)> {
    ctx.sema
        .as_deref_mut()
        .and_then(|sema| sema.named_template(name))
        .map(|(_, params)| {
            params
                .iter()
                .map(|p| (p.template_params.is_some(), p.is_pack))
                .collect()
        })
        .unwrap_or_default()
}

fn param_at(kinds: &[(bool, bool)], i: usize) -> (bool, bool) {
    kinds
        .get(i)
        .copied()
        .or_else(|| kinds.last().copied().filter(|(_, is_pack)| *is_pack))
        .unwrap_or((false, false))
}

fn substitute_template_instance(
    name: &str,
    args: &[Type],
    ctx: &mut SubstContext<'_>,
) -> Result<Type, CompileError> {
    let mut args = expand_type_list(args, ctx.mapping, ctx.pos)?;
    // Nested arguments are expanded without the injected-class-name context,
    // so a bare injected name (`ptr<self>`) survives as a template name. Apply
    // it with an empty mapping: the arguments are already substituted, and
    // mapping them twice could rewrite a name that a parameter resolved to.
    // Only a subtree that mentions the injected name is walked; re-substituting
    // every argument doubles the work per nesting level. A template-template
    // argument keeps the template meaning ([temp.local]/1).
    if let Some((class, _)) = ctx.injected_class {
        let base = class.split('<').next().unwrap_or(class);
        let short = base.rsplit_once("::").map_or(base, |(_, s)| s);
        let param_kinds = template_param_kinds(ctx, name);
        let empty = HashMap::default();
        for (i, arg) in args.iter_mut().enumerate() {
            if param_at(&param_kinds, i).0 || !mentions_injected_class(arg, short) {
                continue;
            }
            let mut nested = SubstContext {
                mapping: &empty,
                injected_class: ctx.injected_class,
                pos: ctx.pos,
                struct_aligns: None,
                sema: ctx.sema.as_deref_mut(),
            };
            *arg = substitute_type_full(arg, &mut nested)?;
        }
    }
    // The parameter's defaults are visible before substituting the bound head.
    let subst_name = if let Some(TemplateArg::Template(template, params)) = ctx.mapping.get(name) {
        if let Some(sema) = ctx.sema.as_deref_mut() {
            sema.resolve_nontype_template_args(params, &mut args, ctx.pos)?;
        }
        args = crate::sema::templates::names::substitute::resolve_template_head_instance_args(
            name,
            params,
            &args,
            ctx.mapping,
            ctx.pos,
        )?;
        template.clone()
    } else if name.contains('<') {
        substitute_template_name(name, ctx.mapping)?
    } else if let Some((base, member)) = name.split_once("::")
        && let Some(TemplateArg::Type(target)) = ctx.mapping.get(base)
    {
        format!("{}::{}", target.to_c_type(), member)
    } else {
        name.to_string()
    };
    Ok(Type::TemplateInstance {
        name: subst_name,
        args,
    })
}

/// Explicit template arguments are a non-deduced context: substitute them
/// into the function parameters first, so `f<double>(1)` converts the argument
/// instead of conflicting with a deduction of `int`.
pub fn substitute_explicit_params(
    func: &crate::ast::decl::FunctionDecl,
    explicit: &HashMap<String, TemplateArg>,
) -> crate::ast::decl::FunctionDecl {
    let mut decl = func.clone();
    for param in &mut decl.params {
        param.ty = substitute_type(&param.ty, explicit, None).unwrap_or_else(|_| param.ty.clone());
    }
    decl
}

pub fn substitute_type_full(ty: &Type, ctx: &mut SubstContext<'_>) -> Result<Type, CompileError> {
    if let Some(res) = substitute_modified_type(ty, ctx)? {
        return Ok(res);
    }
    match ty {
        Type::TypeParam(name) => {
            super::alignment::substitute_type_param(name, ty, ctx.mapping, ctx.pos)
        }
        Type::Struct(name) => substitute_struct_type(name, ctx),
        Type::TemplateInstance { name, args } => substitute_template_instance(name, args, ctx),
        Type::Decltype {
            expr,
            parenthesized,
            alias,
        } => {
            let mut substituted = (**expr).clone();
            substitute_expr(&mut substituted, ctx.mapping, ctx.injected_class)?;
            Ok(Type::Decltype {
                expr: Box::new(substituted),
                parenthesized: *parenthesized,
                alias: alias.clone(),
            })
        }
        Type::DependentArray(inner, param_name) => {
            let subst_inner = substitute_type_full(inner, ctx)?;
            let size = super::array_bounds::evaluate_dependent_array_size(
                param_name,
                ctx.mapping,
                ctx.injected_class,
                ctx.sema.as_deref_mut(),
            )?;
            Ok(Type::Array(Box::new(subst_inner), size))
        }
        Type::Function {
            return_type,
            param_types,
            ..
        } => substitute_function_type(return_type, param_types, ctx),
        Type::PackExpansion(inner) => Ok(Type::PackExpansion(Box::new(substitute_type_full(
            inner, ctx,
        )?))),
        Type::DependentAlignas(inner, pack_name) => super::alignment::substitute_dependent_alignas(
            inner,
            pack_name,
            ctx.mapping,
            ctx.injected_class,
            ctx.struct_aligns,
        ),
        Type::Aligned(inner, align) => Ok(Type::Aligned(
            Box::new(substitute_type_full(inner, ctx)?),
            *align,
        )),
        Type::DependentNonType(expr_str)
            if expr_str.starts_with(crate::sema::templates::packs::expand::ADDRESS_ARG_PREFIX) =>
        {
            Ok(ty.clone())
        }
        Type::DependentNonType(expr_str) => {
            super::non_type::evaluate_dependent_nontype(expr_str, ctx.mapping, ctx.injected_class)
        }
        _ => Ok(ty.clone()),
    }
}

fn substitute_modified_type(
    ty: &Type,
    ctx: &mut SubstContext<'_>,
) -> Result<Option<Type>, CompileError> {
    let mut sub = ctx.without_aligns();
    match ty {
        Type::DependentNested(name) => Ok(Some(match substitute_struct_type(name, &mut sub)? {
            Type::Struct(name) => Type::DependentNested(name),
            ty => ty,
        })),
        Type::Const(inner) => {
            let subst = substitute_type_full(inner, &mut sub)?;
            if subst.is_reference() {
                Ok(Some(subst))
            } else {
                Ok(Some(Type::Const(Box::new(subst))))
            }
        }
        Type::Pointer(inner) => Ok(Some(Type::Pointer(Box::new(substitute_type_full(
            inner, &mut sub,
        )?)))),
        Type::Reference(inner) => Ok(Some(collapse_reference(
            false,
            substitute_type_full(inner, &mut sub)?,
        ))),
        Type::RvalueReference(inner) => Ok(Some(collapse_reference(
            true,
            substitute_type_full(inner, &mut sub)?,
        ))),
        Type::Array(inner, size) => Ok(Some(Type::Array(
            Box::new(substitute_type_full(inner, &mut sub)?),
            *size,
        ))),
        Type::MemberPointer {
            class_name,
            member_type,
        } => {
            let cls = match sub.mapping.get(class_name) {
                Some(TemplateArg::Type(Type::Struct(s) | Type::TypeParam(s))) => s.clone(),
                _ => class_name.clone(),
            };
            let mty = substitute_type_full(member_type, &mut sub)?;
            Ok(Some(Type::MemberPointer {
                class_name: cls,
                member_type: Box::new(mty),
            }))
        }
        _ => Ok(None),
    }
}

fn substitute_function_type(
    return_type: &Type,
    param_types: &[Type],
    ctx: &mut SubstContext<'_>,
) -> Result<Type, CompileError> {
    let subst_params =
        crate::sema::templates::packs::expand::expand_type_list(param_types, ctx.mapping, (0, 0))?;
    let mut sub = SubstContext {
        mapping: ctx.mapping,
        injected_class: ctx.injected_class,
        pos: (0, 0),
        struct_aligns: None,
        sema: ctx.sema.as_deref_mut(),
    };
    Ok(Type::Function {
        return_type: Box::new(substitute_type_full(return_type, &mut sub)?),
        param_types: subst_params,
        qualifiers: FunctionQualifiers::default(),
    })
}

fn substitute_struct_type(name: &str, ctx: &mut SubstContext<'_>) -> Result<Type, CompileError> {
    let mapping = ctx.mapping;
    let injected_class = ctx.injected_class;
    if let Some((c, target_ty)) = injected_class {
        let base_c = c.split('<').next().unwrap_or(c);
        let base_short_c = base_c.rsplit_once("::").map(|(_, s)| s).unwrap_or(base_c);
        let matches_injected = if name.contains('<') {
            c.contains('<')
                && (name == c
                    || crate::QualifiedName::new(c).matches(crate::QualifiedName::new(name)))
        } else {
            name == base_c
                || name == base_short_c
                || crate::QualifiedName::new(base_c).matches(crate::QualifiedName::new(name))
        };
        if matches_injected {
            return Ok(target_ty.clone());
        }
    }
    if let Some(TemplateArg::Type(target)) = mapping.get(name) {
        return Ok(target.clone());
    }
    if let Some((target, member)) = name.split_once("::").and_then(|(base, member)| {
        mapping
            .get(base)
            .and_then(|t| t.as_type())
            .map(|t| (t, member))
    }) {
        let base_str = target.to_c_type();
        let subst_member = if member.contains('<') {
            crate::sema::templates::names::substitute::substitute_template_name_with_sema(
                member,
                mapping,
                ctx.sema.as_deref_mut(),
                ctx.pos,
            )?
        } else {
            member.to_string()
        };
        return Ok(Type::Struct(format!("{}::{}", base_str, subst_member)));
    }
    if name.contains('<') {
        return crate::sema::templates::names::substitute::substitute_template_name_with_sema(
            name,
            mapping,
            ctx.sema.as_deref_mut(),
            ctx.pos,
        )
        .map(Type::Struct);
    }
    Ok(Type::Struct(name.to_string()))
}

/// Resolves dependent `sizeof`/`alignof` operands left in a substituted member
/// initializer, reporting a missing nested type at the instantiation site.
fn resolve_initializer_operands(
    expr: &mut Expr,
    sema: Option<&mut crate::sema::Sema>,
    (line, col): (usize, usize),
) -> Result<(), CompileError> {
    let Some(sema) = sema else {
        return Ok(());
    };
    super::array_bounds::resolve_sizeof_operands(expr, sema, "in initializer").map_err(
        |mut error| {
            if error.line == 0 && error.col == 0 {
                error.line = line;
                error.col = col;
            }
            error
        },
    )
}

fn substitute_fields(
    fields: &[crate::ast::decl::StructFieldDecl],
    injected: Option<(&str, &Type)>,
    (line, col): (usize, usize),
    sub: &mut SubstContext<'_>,
) -> Result<Vec<crate::ast::decl::StructFieldDecl>, CompileError> {
    let mapping = sub.mapping;
    let mut result = Vec::new();
    for (fname, fty, finit) in fields {
        let mut init = finit.clone();
        if let Some((init_expr, _, _)) = &mut init {
            substitute_expr(init_expr, mapping, injected)?;
            resolve_initializer_operands(init_expr, sub.sema.as_deref_mut(), (line, col))?;
        }
        let subst_fty = substitute_type_full(fty, sub).map_err(|mut e| {
            if e.line == 0 && e.col == 0 {
                e.line = line;
                e.col = col;
            }
            e
        })?;
        result.push((fname.clone(), subst_fty, init));
    }
    Ok(result)
}

pub(in crate::sema) fn substitute_static_asserts(
    asserts: &[crate::ast::StaticAssertDecl],
    mapping: &HashMap<String, TemplateArg>,
    injected: Option<(&str, &Type)>,
    sema: Option<&mut Sema>,
    pos: (usize, usize),
) -> Result<Vec<crate::ast::StaticAssertDecl>, CompileError> {
    let mut out = asserts.to_vec();
    let mut sema = sema;
    for sa in &mut out {
        substitute_expr(&mut sa.condition, mapping, injected)?;
        resolve_initializer_operands(&mut sa.condition, sema.as_deref_mut(), pos)?;
    }
    Ok(out)
}

pub fn substitute_struct(
    template_class: &TemplateClass,
    instantiated_name: &str,
    ctx: &mut SubstContext<'_>,
) -> Result<Decl, CompileError> {
    let (line, col) = ctx.pos;
    let mapping = ctx.mapping;
    let target_ty = Type::Struct(instantiated_name.to_string());
    let injected = Some((template_class.name.as_str(), &target_ty));
    let mut sub = SubstContext {
        mapping,
        injected_class: injected,
        pos: ctx.pos,
        struct_aligns: ctx.struct_aligns,
        sema: ctx.sema.as_deref_mut(),
    };

    let fields = substitute_fields(&template_class.fields, injected, (line, col), &mut sub)?;

    let mut methods = Vec::new();
    for m in &template_class.methods {
        methods.push(substitute_function_with_sema(
            m,
            mapping,
            injected,
            None,
            sub.sema.as_deref_mut(),
        )?);
    }

    let mut static_fields = Vec::new();
    for (sname, sty, sinit) in &template_class.static_fields {
        let mut init = sinit.clone();
        if let Some(init_expr) = &mut init {
            substitute_expr(init_expr, mapping, injected)?;
            resolve_initializer_operands(init_expr, sub.sema.as_deref_mut(), sub.pos)?;
        }
        static_fields.push((sname.clone(), substitute_type_full(sty, &mut sub)?, init));
    }

    let base_classes = super::alignment::substitute_base_classes(
        &template_class.base_classes,
        mapping,
        line,
        col,
    )?;
    let alignment = template_class
        .alignment
        .as_ref()
        .map(|ty| substitute_type_full(ty, &mut sub))
        .transpose()?;
    let static_asserts = substitute_static_asserts(
        &template_class.static_asserts,
        mapping,
        injected,
        sub.sema.as_deref_mut(),
        sub.pos,
    )?;

    Ok(Decl::StructDecl {
        name: instantiated_name.to_string(),
        is_class: template_class.is_class,
        is_final: template_class.is_final,
        base_classes,
        base_access: template_class.base_access.clone(),
        fields,
        methods,
        static_fields,
        private_members: template_class.private_members.clone(),
        mutable_members: template_class.mutable_members.clone(),
        inherited_ctor_bases: super::alignment::substitute_base_classes(
            &template_class.inherited_ctor_bases,
            mapping,
            line,
            col,
        )?,
        nested_structs: Vec::new(),
        static_asserts,
        friend_types: substitute_friend_types(&template_class.friend_types, mapping, &mut sub)?,
        alignment,
        is_forward: false,
        line,
        col,
    })
}

/// Substitutes the template parameters of each friend type declaration.
fn substitute_friend_types(
    friend_types: &[FriendType],
    mapping: &HashMap<String, TemplateArg>,
    ctx: &mut SubstContext<'_>,
) -> Result<Vec<FriendType>, CompileError> {
    friend_types
        .iter()
        .map(|friend| match friend {
            FriendType::AllSpecializations(name) => Ok(FriendType::AllSpecializations(
                crate::sema::templates::names::substitute::substitute_template_name(name, mapping)?,
            )),
            FriendType::Type(ty) => Ok(FriendType::Type(substitute_type_full(ty, ctx)?)),
        })
        .collect()
}
