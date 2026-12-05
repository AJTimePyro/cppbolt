//! Explicit instantiation definitions of variable templates.

use super::instantiate::VariableInstantiation;
use crate::sema::templates::deduction::arguments::{
    parse_types_list_with_params, split_template_call_name,
};
use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn analyze_explicit_variable_instantiation(
        &mut self,
        decl: &TemplateDecl,
        name: &str,
        mut declared: Type,
        args: &[Type],
    ) -> Result<(), CompileError> {
        let pos = (decl.line, decl.col);
        let previous = self
            .current_func_name
            .replace(format!("{}::", decl.namespace));
        let result = (|| {
            let (canonical, actual) = self
                .instantiate_variable_template_id(
                    name,
                    |_| Ok(args.to_vec()),
                    pos,
                    VariableInstantiation::ExplicitDefinition,
                )?
                .ok_or_else(|| {
                    CompileError::new(
                        format!("'{name}' does not name a variable template"),
                        pos.0,
                        pos.1,
                    )
                })?;
            let (base, _) =
                crate::sema::templates::deduction::arguments::split_template_call_name(&canonical)
                    .ok_or_else(|| {
                        CompileError::internal("missing variable template arguments", pos.0, pos.1)
                    })?;
            let mut owner = base;
            while let Some((head, _)) = Self::split_static_member_name(owner) {
                if !head.contains('<') && !self.struct_layouts.contains_key(head) {
                    break;
                }
                owner = head;
            }
            let namespace = Self::split_static_member_name(owner).map_or("", |(ns, _)| ns);
            if (!name.contains("::") && decl.namespace != namespace)
                || (!decl.namespace.is_empty()
                    && decl.namespace != namespace
                    && !namespace
                        .strip_prefix(&decl.namespace)
                        .is_some_and(|rest| rest.starts_with("::")))
            {
                return Err(CompileError::new(
                    "explicit variable template instantiation outside an enclosing namespace",
                    pos.0,
                    pos.1,
                ));
            }
            self.resolve_and_instantiate_type(&mut declared, pos.0, pos.1)?;
            if declared != actual {
                return Err(CompileError::new(
                    format!(
                        "explicit variable template instantiation declares {}, expected {}",
                        declared.to_c_type(),
                        actual.to_c_type()
                    ),
                    pos.0,
                    pos.1,
                ));
            }
            Ok(())
        })();
        self.current_func_name = previous;
        result
    }

    /// Registers `template <> template <> constexpr int S<int>::v<char> = ...`.
    /// The empty headers name a concrete enclosing specialization, so the
    /// normal pattern-based owner chain does not apply.
    pub(in crate::sema) fn attach_explicit_member_variable_specialization(
        &mut self,
        member: &TemplateDecl,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let TemplateKind::Variable(name, ty, init, pattern) = &member.kind else {
            return Ok(());
        };
        let invalid = || {
            CompileError::new(
                "member variable template definition does not match an enclosing class template",
                pos.0,
                pos.1,
            )
        };
        let (owner, suffix) = name.rsplit_once("::").ok_or_else(invalid)?;
        let (class_base, owner_args) = split_template_call_name(owner).ok_or_else(invalid)?;
        let (_, member_args) = split_template_call_name(suffix).unwrap_or((suffix, ""));
        let known = self.class_templates.keys().cloned().collect::<Vec<_>>();
        let args = parse_types_list_with_params(owner_args, &known, &[])?;
        let instance = self.instantiate_class_template(class_base, &args, pos.0, pos.1)?;
        let full_name = format!("{instance}::{suffix}");
        let pattern_args = if let Some(p) = pattern {
            Some(p.clone())
        } else if !member_args.is_empty() {
            Some(parse_types_list_with_params(member_args, &known, &[])?)
        } else {
            None
        };
        self.register_variable_template(
            &full_name,
            (Vec::new(), ty.clone(), init.clone()),
            pattern_args.as_deref(),
            pos,
            true,
        )?;
        let spec = TemplateDecl {
            params: Vec::new(),
            namespace: member.namespace.clone(),
            kind: TemplateKind::Variable(full_name, ty.clone(), init.clone(), pattern.clone()),
            line: member.line,
            col: member.col,
        };
        self.resolve_explicit_variable_specialization(&spec)
    }
}
