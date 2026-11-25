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
}
