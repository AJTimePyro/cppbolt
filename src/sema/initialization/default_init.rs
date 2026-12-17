//! Default construction and default argument filling.

use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn default_constructor_init(
        &mut self,
        ty: &Type,
        pos: ExprPos,
    ) -> Result<Option<Expr>, CompileError> {
        let Type::Struct(class) = ty.strip_const() else {
            return Ok(None);
        };
        let Some(sig) = self.find_constructor_for(class, &[], None) else {
            // [class.default.ctor]/5: a class whose subobjects cannot be
            // default-constructed has a deleted implicit default constructor.
            if crate::sema::default_ctor_blocked(self, class, 0) {
                return Err(CompileError::new(
                    format!("Call to deleted constructor of '{class}'"),
                    pos.line,
                    pos.col,
                ));
            }
            return Ok(None);
        };
        if sig.qualifiers.is_deleted || self.deleted_functions.contains(&sig.mangled_name) {
            return Err(CompileError::new(
                format!("Call to deleted constructor of '{class}'"),
                pos.line,
                pos.col,
            ));
        }
        self.instantiate_pending_method(&sig.mangled_name)?;
        let mut args = Vec::new();
        self.fill_constructor_defaults(&sig, &mut args)?;
        Ok((!args.is_empty()).then(|| Expr::Call {
            callee: Box::new(Expr::Identifier(class.clone())),
            args,
            pos,
            dependent: false,
        }))
    }

    /// Fills in the default arguments of a constructor call.
    ///
    /// The default expressions are analyzed like ordinary arguments.
    pub(in crate::sema) fn fill_constructor_defaults(
        &mut self,
        sig: &FunctionSig,
        args: &mut Vec<Expr>,
    ) -> Result<(), CompileError> {
        let given = args.len();
        let last = sig.param_types.len().saturating_sub(1);
        for index in given..last {
            if let Some(Some(default)) = sig.default_args.get(index + 1) {
                args.push(default.clone());
            }
        }
        self.analyze_default_arguments(sig, &mut args[given..])
    }
}
