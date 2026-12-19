//! Registration and nested propagation of member variable templates.

use crate::sema::templates::deduction::arguments::{
    parse_types_list_with_params, split_template_call_name,
};
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::templates::specialization::arguments::equivalent_template_params;
use crate::sema::templates::substitution::{substitute_expr, substitute_function, substitute_type};
use crate::sema::*;

fn header_matches_pattern(
    header: &[TemplateParam],
    args: &str,
    known: &[String],
    param_names: &[String],
) -> Result<bool, CompileError> {
    let written = parse_types_list_with_params(args, known, param_names)?;
    Ok(written.len() == header.len()
        && written.iter().zip(header).all(|(arg, param)| {
            let (arg, expanded) = match arg {
                Type::PackExpansion(inner) => (inner.as_ref(), true),
                arg => (arg, false),
            };
            expanded == param.is_pack
                && matches!(arg, Type::TypeParam(n) | Type::DependentNonType(n) if n == &param.name)
        }))
}

fn find_nested_class_owner<'a>(
    owner: &'a TemplateClass,
    short_name: &str,
) -> Option<(&'a TemplateClass, &'a [TemplateParam])> {
    owner.nested_structs.iter().find_map(|decl| {
        if let Decl::Template(TemplateDecl {
            params,
            kind: TemplateKind::Class(inner),
            ..
        }) = decl
            && QualifiedName::new(&inner.name).class_short_name() == short_name
        {
            Some((inner, params.as_slice()))
        } else {
            None
        }
    })
}

fn has_primary_variable_member(owner: &TemplateClass, member_name: &str) -> bool {
    owner.nested_structs.iter().any(|decl| {
        matches!(decl, Decl::Template(TemplateDecl {
            kind: TemplateKind::Variable(name, _, _, None), ..
        }) if QualifiedName::new(name).class_short_name() == member_name)
    })
}

fn substitute_variable_decl(
    decl: &TemplateDecl,
    outer_params: &[TemplateParam],
    mapping: &HashMap<String, TemplateArg>,
    injected: Option<(&str, &Type)>,
) -> Result<TemplateDecl, CompileError> {
    let TemplateKind::Variable(name, ty, init, pattern) = &decl.kind else {
        return Ok(decl.clone());
    };
    let mut var_map = mapping.clone();
    for param in outer_params.iter().chain(&decl.params) {
        var_map.remove(&param.name);
    }
    let mut subst_ty = substitute_type(ty, &var_map, injected)?;
    crate::sema::templates::substitution::functions::mark_dependent_nested(
        ty,
        &mut subst_ty,
        &var_map,
    );
    let mut subst_init = init.clone();
    if let Some(expr) = &mut subst_init {
        substitute_expr(expr, &var_map, injected)?;
    }
    let mut subst_params = decl.params.clone();
    crate::sema::templates::deduction::defaults::substitute_template_param_defaults(
        &mut subst_params,
        &var_map,
        injected,
    )?;
    let subst_pattern = pattern
        .as_ref()
        .map(|args| {
            args.iter()
                .map(|arg| substitute_type(arg, &var_map, injected))
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?;
    Ok(TemplateDecl {
        params: subst_params,
        kind: TemplateKind::Variable(name.clone(), subst_ty, subst_init, subst_pattern),
        namespace: decl.namespace.clone(),
        line: decl.line,
        col: decl.col,
    })
}

pub(in crate::sema) type SubstClassMembers = (
    Vec<StructFieldDecl>,
    Vec<FunctionDecl>,
    Vec<(String, Type, Option<Expr>)>,
);

pub(in crate::sema) fn substitute_template_class_members(
    inner: &TemplateClass,
    mapping: &HashMap<String, TemplateArg>,
    injected: Option<(&str, &Type)>,
) -> Result<SubstClassMembers, CompileError> {
    let mut subst_fields = Vec::new();
    for (fname, fty, finit) in &inner.fields {
        let mut init = finit.clone();
        if let Some((expr, _, _)) = &mut init {
            substitute_expr(expr, mapping, injected)?;
        }
        subst_fields.push((
            fname.clone(),
            substitute_type(fty, mapping, injected)?,
            init,
        ));
    }
    let mut subst_methods = Vec::new();
    for m in &inner.methods {
        subst_methods.push(substitute_function(m, mapping, injected, None)?);
    }
    let mut subst_static = Vec::new();
    for (sname, sty, sinit) in &inner.static_fields {
        let mut init = sinit.clone();
        if let Some(expr) = &mut init {
            substitute_expr(expr, mapping, injected)?;
        }
        subst_static.push((
            sname.clone(),
            substitute_type(sty, mapping, injected)?,
            init,
        ));
    }
    Ok((subst_fields, subst_methods, subst_static))
}

fn substitute_nested_class_template(
    decl: &TemplateDecl,
    outer_params: &[TemplateParam],
    mapping: &HashMap<String, TemplateArg>,
    injected: Option<(&str, &Type)>,
) -> Result<TemplateDecl, CompileError> {
    let TemplateKind::Class(inner) = &decl.kind else {
        return Ok(decl.clone());
    };
    let mut class_map = mapping.clone();
    for param in outer_params.iter().chain(&decl.params) {
        class_map.remove(&param.name);
    }
    let (subst_fields, subst_methods, subst_static) =
        substitute_template_class_members(inner, &class_map, injected)?;
    let subst_nested =
        substitute_nested_decls(&inner.nested_structs, &decl.params, &class_map, injected)?;
    let mut subst_params = decl.params.clone();
    crate::sema::templates::deduction::defaults::substitute_template_param_defaults(
        &mut subst_params,
        &class_map,
        injected,
    )?;
    Ok(TemplateDecl {
        params: subst_params,
        kind: TemplateKind::Class(TemplateClass {
            fields: subst_fields,
            methods: subst_methods,
            static_fields: subst_static,
            nested_structs: subst_nested,
            ..inner.clone()
        }),
        namespace: decl.namespace.clone(),
        line: decl.line,
        col: decl.col,
    })
}

pub(in crate::sema) fn substitute_nested_decls(
    decls: &[Decl],
    outer_params: &[TemplateParam],
    mapping: &HashMap<String, TemplateArg>,
    injected: Option<(&str, &Type)>,
) -> Result<Vec<Decl>, CompileError> {
    let mut out = Vec::with_capacity(decls.len());
    for decl in decls {
        let next = match decl {
            Decl::Template(t) if matches!(t.kind, TemplateKind::Variable(..)) => Decl::Template(
                substitute_variable_decl(t, outer_params, mapping, injected)?,
            ),
            Decl::Template(t) if matches!(t.kind, TemplateKind::Alias(..)) => {
                let TemplateKind::Alias(name, ty) = &t.kind else {
                    unreachable!();
                };
                let mut alias_map = mapping.clone();
                for param in &t.params {
                    alias_map.remove(&param.name);
                }
                let mut params = t.params.clone();
                crate::sema::templates::deduction::defaults::substitute_template_param_defaults(
                    &mut params,
                    &alias_map,
                    injected,
                )?;
                Decl::Template(TemplateDecl {
                    params,
                    kind: TemplateKind::Alias(
                        name.clone(),
                        substitute_type(ty, &alias_map, injected)?,
                    ),
                    ..t.clone()
                })
            }
            Decl::Template(t) if matches!(t.kind, TemplateKind::Class(..)) => Decl::Template(
                substitute_nested_class_template(t, outer_params, mapping, injected)?,
            ),
            _ => decl.clone(),
        };
        out.push(next);
    }
    Ok(out)
}

struct ParsedOwnerChain<'a> {
    head: String,
    target_owners: Vec<String>,
    headers: Vec<&'a [TemplateParam]>,
    member_name: &'a str,
}

fn parse_out_of_class_owner_chain<'a>(
    outer: &'a TemplateDecl,
    member: &'a TemplateDecl,
    owner_headers: &'a [Vec<TemplateParam>],
    known: &[String],
) -> Result<ParsedOwnerChain<'a>, CompileError> {
    let invalid_owner = || {
        CompileError::new(
            "member variable template definition does not match an enclosing class template",
            outer.line,
            outer.col,
        )
    };
    let TemplateKind::Variable(name, ..) = &member.kind else {
        return Err(invalid_owner());
    };
    let (owner, member_name) = Sema::split_static_member_name(name).ok_or_else(invalid_owner)?;
    let segments: Vec<_> = QualifiedName::new(owner).segments().collect();
    let Some(first_tmpl) = segments.iter().position(|seg| seg.contains('<')) else {
        return Err(invalid_owner());
    };
    let owner_steps = &segments[first_tmpl..];
    if owner_steps.len() != owner_headers.len() {
        return Err(invalid_owner());
    }
    let Some((head, args)) = split_template_call_name(owner_steps[0]) else {
        return Err(invalid_owner());
    };
    let prefix = segments[..first_tmpl].join("::");
    let raw_head = if prefix.is_empty() {
        head.to_string()
    } else {
        format!("{prefix}::{head}")
    };
    let plain_head = QualifiedName::new(&raw_head).plain().to_string();
    let head = if prefix.is_empty() && !outer.namespace.is_empty() {
        let local_head = format!("{}::{plain_head}", outer.namespace);
        if known.contains(&local_head) {
            local_head
        } else {
            plain_head
        }
    } else {
        plain_head
    };
    let mut visible_names: Vec<String> = owner_headers[0].iter().map(|p| p.name.clone()).collect();
    if !header_matches_pattern(&owner_headers[0], args, known, &visible_names)? {
        return Err(invalid_owner());
    }
    let mut target_owners = Vec::with_capacity(owner_steps.len().saturating_sub(1));
    let mut headers = vec![owner_headers[0].as_slice()];
    for (step, header) in owner_steps[1..].iter().zip(&owner_headers[1..]) {
        let Some((step_head, step_args)) = split_template_call_name(step) else {
            return Err(invalid_owner());
        };
        visible_names.extend(header.iter().map(|p| p.name.clone()));
        if !header_matches_pattern(header, step_args, known, &visible_names)? {
            return Err(invalid_owner());
        }
        target_owners.push(step_head.to_string());
        headers.push(header.as_slice());
    }
    Ok(ParsedOwnerChain {
        head,
        target_owners,
        headers,
        member_name,
    })
}

impl Sema {
    pub(in crate::sema) fn instantiate_out_of_class_variable_decl(
        &mut self,
        decl: &TemplateDecl,
        inst_name: &str,
        mapping: &HashMap<String, TemplateArg>,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let TemplateKind::OutOfClassVariable {
            member,
            owner_headers,
            owner_parameter_names,
            target_owners,
        } = &decl.kind
        else {
            return Ok(());
        };
        let (Some(header), Some(owner_names)) =
            (owner_headers.first(), owner_parameter_names.first())
        else {
            return Ok(());
        };
        let outer: HashMap<String, TemplateArg> = header
            .iter()
            .zip(owner_names)
            .filter_map(|(param, name)| {
                mapping
                    .get(name)
                    .cloned()
                    .map(|arg| (param.name.clone(), arg))
            })
            .collect();
        let Some((next_owner, rest_targets)) = target_owners.split_first() else {
            return self.register_member_variable_template(member, inst_name, &outer, pos);
        };
        let subst_member = substitute_variable_decl(member, &[], &outer, None)?;
        let mut remaining_headers = owner_headers[1..].to_vec();
        for rem in &mut remaining_headers {
            crate::sema::templates::deduction::defaults::substitute_template_param_defaults(
                rem, &outer, None,
            )?;
        }
        let next_decl = Decl::Template(TemplateDecl {
            params: remaining_headers.first().cloned().unwrap_or_default(),
            namespace: decl.namespace.clone(),
            kind: TemplateKind::OutOfClassVariable {
                member: Box::new(subst_member),
                owner_headers: remaining_headers,
                owner_parameter_names: owner_parameter_names[1..].to_vec(),
                target_owners: rest_targets.to_vec(),
            },
            line: decl.line,
            col: decl.col,
        });
        let target_key = format!("{inst_name}::{next_owner}");
        let plain_key = QualifiedName::new(&target_key).plain().to_string();
        if let Some((class, _)) = self.class_templates.get_mut(&target_key) {
            class.nested_structs.push(next_decl.clone());
        }
        if plain_key != target_key
            && let Some((class, _)) = self.class_templates.get_mut(&plain_key)
        {
            class.nested_structs.push(next_decl);
        }
        Ok(())
    }

    pub(in crate::sema) fn attach_out_of_class_variable_template(
        &mut self,
        outer: &TemplateDecl,
        member: &TemplateDecl,
    ) -> Result<(), CompileError> {
        let TemplateKind::OutOfClassVariable { owner_headers, .. } = &outer.kind else {
            return Err(CompileError::new(
                "member variable template definition does not match an enclosing class template",
                outer.line,
                outer.col,
            ));
        };
        if owner_headers.iter().all(|h| h.is_empty()) {
            return self
                .attach_explicit_member_variable_specialization(member, (outer.line, outer.col));
        }
        let known = self.class_templates.keys().cloned().collect::<Vec<_>>();
        let chain = parse_out_of_class_owner_chain(outer, member, owner_headers, &known)?;
        let mut attached = false;
        for (class, params) in self.class_templates.values_mut() {
            if QualifiedName::new(&class.name).plain() != chain.head
                || !equivalent_template_params(params, chain.headers[0])
            {
                continue;
            }
            let mut all_owner_names = vec![params.iter().map(|p| p.name.clone()).collect()];
            let mut current: &TemplateClass = class;
            let mut chain_ok = true;
            for (step_head, header) in chain.target_owners.iter().zip(&chain.headers[1..]) {
                let Some((inner, inner_params)) = find_nested_class_owner(current, step_head)
                else {
                    chain_ok = false;
                    break;
                };
                if !equivalent_template_params(inner_params, header) {
                    chain_ok = false;
                    break;
                }
                all_owner_names.push(inner_params.iter().map(|p| p.name.clone()).collect());
                current = inner;
            }
            if !chain_ok {
                continue;
            }
            // A static data member's out-of-class definition is the one
            // definition of the object ([class.static.data]/3): attach its
            // initializer to the member instead of making a variable template.
            let static_index = current
                .static_fields
                .iter()
                .position(|(name, _, _)| name == chain.member_name);
            if let Some(index) = static_index {
                if let TemplateKind::Variable(_, _, Some(init), _) = &member.kind {
                    class.static_fields[index].2 = Some(init.clone());
                }
                attached = true;
                continue;
            }
            if !has_primary_variable_member(current, chain.member_name) {
                return Err(CompileError::new(
                    format!(
                        "member variable template '{}' has no primary declaration",
                        chain.member_name
                    ),
                    outer.line,
                    outer.col,
                ));
            }
            let mut nested = outer.clone();
            nested.kind = TemplateKind::OutOfClassVariable {
                member: Box::new(member.clone()),
                owner_headers: owner_headers.clone(),
                owner_parameter_names: all_owner_names,
                target_owners: chain.target_owners.clone(),
            };
            class.nested_structs.push(Decl::Template(nested));
            attached = true;
        }
        if !attached {
            return Err(CompileError::new(
                "member variable template definition does not match an enclosing class template",
                outer.line,
                outer.col,
            ));
        }
        Ok(())
    }

    /// Attaches `template<class T> NT A<T>::s{...};` to the static data member
    /// of `A`. A single header parses as a variable template whose owner is
    /// written with the definition's own parameters, so the owner matches a
    /// class template when the argument count matches and every argument is
    /// one of those parameters.
    pub(in crate::sema) fn attach_out_of_class_static_field(
        &mut self,
        params: &[TemplateParam],
        name: &str,
        init: &Option<Expr>,
    ) -> bool {
        let Some((owner, member)) = Self::split_static_member_name(name) else {
            return false;
        };
        let Some((head, args_str)) = split_template_call_name(owner) else {
            return false;
        };
        let known = self.class_templates.keys().cloned().collect::<Vec<_>>();
        let param_names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
        let Ok(args) = parse_types_list_with_params(args_str, &known, &param_names) else {
            return false;
        };
        let plain_head = QualifiedName::new(head).plain().to_string();
        for (class, class_params) in self.class_templates.values_mut() {
            if QualifiedName::new(&class.name).plain() != plain_head
                || class_params.len() != args.len()
                || !args.iter().all(|arg| matches!(arg, Type::TypeParam(_)))
            {
                continue;
            }
            if let Some(index) = class
                .static_fields
                .iter()
                .position(|(field, _, _)| field == member)
            {
                if let Some(init) = init {
                    class.static_fields[index].2 = Some(init.clone());
                }
                return true;
            }
        }
        false
    }
}
