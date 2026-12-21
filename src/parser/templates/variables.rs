//! Explicit declarations of variable template specializations.

use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn parse_variable_instantiation(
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

    pub(in crate::parser) fn parse_out_of_class_variable(
        &mut self,
        params: Vec<TemplateParam>,
        pos: (usize, usize),
    ) -> Result<Vec<Decl>, CompileError> {
        let mut headers = vec![params];
        let mut extra_frames = 0usize;
        let result = (|| {
            while self.peek() == &TokenKind::KwTemplate {
                self.advance();
                self.expect(TokenKind::Lt)?;
                let next = self.parse_template_params()?;
                extra_frames += 1;
                headers.push(next);
            }
            let Some(member_params) = headers.pop() else {
                return Err(CompileError::new(
                    "expected a member variable template declaration",
                    pos.0,
                    pos.1,
                ));
            };
            self.parse_template_function(member_params, pos.0, pos.1)
        })();
        for _ in 0..extra_frames {
            self.active_type_params.pop();
        }
        let member = result?;
        let [Decl::Template(member)] = member.as_slice() else {
            return Err(CompileError::new(
                "expected a member variable template declaration",
                pos.0,
                pos.1,
            ));
        };
        if matches!(&member.kind, TemplateKind::Function(_)) {
            // A member function template defined out of class: the outer
            // header names the class parameters, which the qualified name
            // already carries.
            return Ok(vec![Decl::Template(member.clone())]);
        }
        if !matches!(&member.kind, TemplateKind::Variable(name, _, _, _) if name.contains("::")) {
            return Err(CompileError::new(
                "expected a qualified member variable template definition",
                pos.0,
                pos.1,
            ));
        }
        let outer_params = headers.first().cloned().unwrap_or_default();
        Ok(vec![Decl::Template(TemplateDecl {
            params: outer_params,
            namespace: member.namespace.clone(),
            kind: TemplateKind::OutOfClassVariable {
                member: Box::new(member.clone()),
                owner_headers: headers,
                owner_parameter_names: Vec::new(),
                target_owners: Vec::new(),
            },
            line: pos.0,
            col: pos.1,
        })])
    }
}
