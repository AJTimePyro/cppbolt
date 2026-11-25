//! Explicit declarations of variable template specializations.

use super::*;

impl Parser {
    pub(super) fn parse_variable_instantiation(
        &mut self,
        pos: (usize, usize),
    ) -> Result<Decl, CompileError> {
        let unsupported = || {
            CompileError::new(
                "explicit template instantiation is not supported yet",
                pos.0,
                pos.1,
            )
        };
        if matches!(self.peek(), TokenKind::KwClass | TokenKind::KwStruct) {
            return Err(unsupported());
        }
        let mut pattern = None;
        let decls = self.parse_global_or_func(Some(&mut pattern))?;
        let ([Decl::GlobalVar { name, ty, init, .. }], Some(args)) = (decls.as_slice(), pattern)
        else {
            return Err(unsupported());
        };
        if init.is_some() {
            return Err(CompileError::new(
                "initializer in explicit variable template instantiation",
                pos.0,
                pos.1,
            ));
        }
        Ok(Decl::Template(TemplateDecl {
            params: Vec::new(),
            namespace: self.current_namespace.join("::"),
            kind: TemplateKind::VariableInstantiation(name.clone(), ty.clone(), args),
            line: pos.0,
            col: pos.1,
        }))
    }

    pub(super) fn parse_out_of_class_variable(
        &mut self,
        params: Vec<TemplateParam>,
        pos: (usize, usize),
    ) -> Result<Vec<Decl>, CompileError> {
        self.advance();
        self.expect(TokenKind::Lt)?;
        let inner = self.parse_template_params()?;
        let member = self.parse_template_function(inner, pos.0, pos.1);
        self.active_type_params.pop();
        let member = member?;
        let [Decl::Template(member)] = member.as_slice() else {
            return Err(CompileError::new(
                "expected a member variable template declaration",
                pos.0,
                pos.1,
            ));
        };
        if !matches!(&member.kind, TemplateKind::Variable(name, _, _, Some(_)) if name.contains("::"))
        {
            return Err(CompileError::new(
                "expected a qualified member variable template partial specialization",
                pos.0,
                pos.1,
            ));
        }
        Ok(vec![Decl::Template(TemplateDecl {
            params,
            namespace: member.namespace.clone(),
            kind: TemplateKind::OutOfClassVariable {
                member: Box::new(member.clone()),
                owner_parameter_names: Vec::new(),
            },
            line: pos.0,
            col: pos.1,
        })])
    }
}
