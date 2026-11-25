//! Explicit instantiation definitions of variable templates.

use super::template_registry_variable::VariableInstantiation;
use super::*;

impl Sema {
    pub(super) fn analyze_explicit_variable_instantiation(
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
            let (base, _) = super::template_deduce::split_template_call_name(&canonical)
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
}
