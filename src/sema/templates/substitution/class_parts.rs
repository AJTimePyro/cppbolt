//! Substitution for class-template methods, static fields and friend declarations.

use crate::ast::decl::{Decl, FriendType, FunctionDecl};
use crate::ast::expr::Expr;
use crate::ast::template::TemplateClass;
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::sema::templates::packs::expand::TemplateArg;

use super::expressions::substitute_expr;
use super::functions::{SubstContext, substitute_function_with_sema};
use super::types::{
    resolve_initializer_operands, substitute_fields, substitute_static_asserts,
    substitute_type_full, substitute_using_members,
};

fn substitute_methods(
    template_class: &TemplateClass,
    mapping: &HashMap<String, TemplateArg>,
    injected: Option<(&str, &Type)>,
    sub: &mut SubstContext<'_>,
) -> Result<Vec<FunctionDecl>, CompileError> {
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
    Ok(methods)
}

pub(super) fn substitute_struct_static_fields(
    template_class: &TemplateClass,
    mapping: &HashMap<String, TemplateArg>,
    injected: Option<(&str, &Type)>,
    sub: &mut SubstContext<'_>,
) -> Result<Vec<(String, Type, Option<Expr>)>, CompileError> {
    let mut static_fields = Vec::new();
    for (sname, sty, sinit) in &template_class.static_fields {
        let mut init = sinit.clone();
        if let Some(init_expr) = &mut init {
            substitute_expr(init_expr, mapping, injected)?;
            resolve_initializer_operands(init_expr, sub.sema.as_deref_mut(), sub.pos)?;
        }
        static_fields.push((sname.clone(), substitute_type_full(sty, sub)?, init));
    }
    Ok(static_fields)
}

pub(super) fn substitute_friend_types(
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
    let methods = substitute_methods(template_class, mapping, injected, &mut sub)?;

    let static_fields = super::class_parts::substitute_struct_static_fields(
        template_class,
        mapping,
        injected,
        &mut sub,
    )?;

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
        base_virtual: template_class.base_virtual.clone(),
        fields,
        methods,
        static_fields,
        private_members: template_class.private_members.clone(),
        protected_members: template_class.protected_members.clone(),
        mutable_members: template_class.mutable_members.clone(),
        using_members: substitute_using_members(&template_class.using_members, mapping, injected)?,
        inherited_ctor_bases: super::alignment::substitute_base_classes(
            &template_class.inherited_ctor_bases,
            mapping,
            line,
            col,
        )?,
        nested_structs: Vec::new(),
        static_asserts,
        friend_types: super::class_parts::substitute_friend_types(
            &template_class.friend_types,
            mapping,
            &mut sub,
        )?,
        alignment,
        is_forward: false,
        line,
        col,
    })
}
