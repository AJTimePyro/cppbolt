//! Class template argument deduction from constructors and initializer lists.

use super::template_deduce::{deduce_template_arguments, fill_default_template_args};
use super::template_subst::substitute_type;
use super::*;
use crate::ast::expr::ExprPos;
use crate::ast::types::Type;
use crate::sema::pack_expansion::TemplateArg;

struct CtadInput<'a> {
    class: &'a TemplateClass,
    template_name: &'a str,
    params: &'a [TemplateParam],
    arg_types: &'a [Type],
    exprs: &'a [Expr],
    copy_list: bool,
    pos: ExprPos,
}

impl Sema {
    /// Finds a class template by its written name, including the implicit `std`
    /// namespace and a qualified spelling.
    fn ctad_template(&self, name: &str) -> Option<(String, (TemplateClass, Vec<TemplateParam>))> {
        let plain = QualifiedName::new(name).plain().to_string();
        for candidate in [name.to_string(), plain.clone(), format!("std::{plain}")] {
            if let Some(t) = self.class_templates.get(&candidate) {
                return Some((candidate, t.clone()));
            }
        }
        None
    }

    fn ctad_instantiate(
        &mut self,
        template_name: &str,
        params: &[TemplateParam],
        resolved: &[Type],
        pos: ExprPos,
    ) -> Option<String> {
        let effective =
            fill_default_template_args(template_name, params, resolved, (pos.line, pos.col))
                .ok()?;
        self.instantiate_class_template(template_name, &effective, pos.line, pos.col)
            .ok()
    }

    fn ctad_arguments(
        &mut self,
        name: &str,
        init: &mut Expr,
    ) -> Option<(Vec<Type>, Vec<Expr>, bool)> {
        match init {
            Expr::InitializerList { elements, pos } | Expr::TypedInitList { elements, pos, .. } => {
                let p = *pos;
                let (_, il_ty) = self.deduce_auto_initializer_list(elements, p).ok()?;
                let expr = Expr::TypedInitList {
                    ty: il_ty.clone(),
                    elements: elements.clone(),
                    pos: p,
                };
                let copy_list = matches!(init, Expr::InitializerList { .. });
                Some((vec![il_ty], vec![expr], copy_list))
            }
            Expr::Call { callee, args, .. }
                if matches!(&**callee, Expr::Identifier(n)
                    if QualifiedName::new(n).plain() == QualifiedName::new(name).plain()) =>
            {
                let mut types = Vec::new();
                let mut values = Vec::new();
                for a in args.iter_mut() {
                    types.push(self.analyze_expr_keeping_reference(a).ok()?);
                    values.push(a.clone());
                }
                Some((types, values, false))
            }
            _ => None,
        }
    }

    /// Range constructors deduce the element type from the iterator's pointee.
    fn ctad_range(
        &mut self,
        template_name: &str,
        params: &[TemplateParam],
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Option<String> {
        let first = arg_types.first()?.strip_reference().decay_array();
        let second = arg_types.get(1)?.strip_reference().decay_array();
        let pointee = match first {
            Type::Pointer(inner) | Type::Array(inner, _) => (*inner).clone(),
            _ => return None,
        };
        let Type::Pointer(second_inner) = second else {
            return None;
        };
        if pointee != *second_inner || params.first().is_none_or(|p| p.is_pack) {
            return None;
        }
        let mut resolved = vec![pointee.clone()];
        let mut mapping = std::collections::HashMap::new();
        mapping.insert(params[0].name.clone(), TemplateArg::Type(pointee));
        for p in params.iter().skip(1) {
            let default = p.default_type.as_ref()?;
            resolved.push(substitute_type(default, &mapping, None).ok()?);
        }
        self.ctad_instantiate(template_name, params, &resolved, pos)
    }

    fn ctad_explicit_guides(
        &mut self,
        template_name: &str,
        params: &[TemplateParam],
        arg_types: &[Type],
        exprs: &[Expr],
        pos: ExprPos,
    ) -> Option<String> {
        let plain = QualifiedName::new(template_name).plain().to_string();
        let mut guides = Vec::new();
        for key in [template_name, plain.as_str()] {
            if let Some(found) = self.function_templates.get(key) {
                guides.extend(found.iter().cloned());
            }
        }
        for (func, guide_params) in guides {
            let Type::TemplateInstance {
                name: ret,
                args: ret_args,
            } = &func.return_type
            else {
                continue;
            };
            if QualifiedName::new(ret).plain() != plain {
                continue;
            }
            let Ok(deduced) =
                deduce_template_arguments(&guide_params, &func, &[], (arg_types, exprs), pos)
            else {
                continue;
            };
            let mut resolved = Vec::new();
            let mut ok = true;
            for a in ret_args {
                match substitute_type(a, &deduced, None) {
                    Ok(ty) => resolved.push(ty),
                    Err(_) => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && let Some(inst) = self.ctad_instantiate(template_name, params, &resolved, pos) {
                return Some(inst);
            }
        }
        None
    }

    fn ctad_constructors(&self, input: &CtadInput<'_>) -> Option<Vec<Type>> {
        let short = input
            .template_name
            .rsplit("::")
            .next()
            .unwrap_or(input.template_name);
        let mut best: Option<(usize, Vec<Type>)> = None;
        for ctor in &input.class.methods {
            if (ctor.name != short && ctor.name != input.template_name)
                || (input.copy_list && ctor.is_explicit)
            {
                continue;
            }
            let mut guide = ctor.clone();
            guide.name = short.to_string();
            guide.template_params = input.params.to_vec();
            let Ok(deduced) = deduce_template_arguments(
                input.params,
                &guide,
                &[],
                (input.arg_types, input.exprs),
                input.pos,
            ) else {
                continue;
            };
            let mut resolved = Vec::new();
            let mut ok = true;
            for p in input.params {
                match deduced.get(&p.name) {
                    Some(TemplateArg::Type(ty)) => resolved.push(ty.clone()),
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && best.as_ref().is_none_or(|(s, _)| resolved.len() > *s) {
                best = Some((resolved.len(), resolved));
            }
        }
        best.map(|(_, args)| args)
    }

    /// Deduces a class template specialization from a variable initializer.
    /// Returns the instantiated class name, or `None` when the type was fully
    /// written or no constructor deduces successfully.
    pub(super) fn deduce_class_template_from_init(
        &mut self,
        written: &Type,
        init: &mut Expr,
        pos: ExprPos,
    ) -> Option<String> {
        let Type::Struct(name) = written else {
            return None;
        };
        let name = name.clone();
        let (template_name, (class, params)) = self.ctad_template(&name)?;
        let (arg_types, exprs, copy_list) = self.ctad_arguments(&name, init)?;
        if let Some(inst) = self.ctad_range(&template_name, &params, &arg_types, pos) {
            return Some(inst);
        }
        if let Some(inst) =
            self.ctad_explicit_guides(&template_name, &params, &arg_types, &exprs, pos)
        {
            return Some(inst);
        }
        let input = CtadInput {
            class: &class,
            template_name: &template_name,
            params: &params,
            arg_types: &arg_types,
            exprs: &exprs,
            copy_list,
            pos,
        };
        let deduced = self.ctad_constructors(&input)?;
        self.ctad_instantiate(&template_name, &params, &deduced, pos)
    }
}
