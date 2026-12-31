//! Default-member-initializer checking shared by struct registration.

use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn check_field_default_init(
        &mut self,
        fname: &str,
        fty: &Type,
        init_expr: &mut Expr,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let (init_ty, is_list) = match init_expr {
            Expr::InitializerList { elements, pos } => (
                self.resolve_list_init(fty, elements, InitContext::CopyListInitVar, *pos)?,
                true,
            ),
            Expr::TypedInitList {
                ty: explicit_ty,
                elements,
                pos,
            } => (
                self.resolve_list_init(explicit_ty, elements, InitContext::DirectList, *pos)?,
                true,
            ),
            _ => (self.analyze_expr_keeping_reference(init_expr)?, false),
        };
        if !is_list
            && let Some(sig) = self.resolve_copy_init_constructor(
                fty,
                &init_ty,
                Some(init_expr),
                ExprPos::new(pos.0, pos.1),
            )?
        {
            self.check_constructor_access(fty, &sig, ExprPos::new(pos.0, pos.1))?;
            self.instantiate_pending_method(&sig.mangled_name)?;
        }
        if !is_list && !self.can_copy_init_assign(fty, &init_ty, Some(init_expr)) {
            return Err(CompileError::new(
                format!(
                    "cannot initialize field '{}' of type '{}' with expression of type '{}'",
                    fname,
                    fty.to_c_type(),
                    init_ty.to_c_type()
                ),
                pos.0,
                pos.1,
            ));
        }
        Ok(())
    }
}
