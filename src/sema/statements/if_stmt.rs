//! `if` statement analysis, including `if constexpr`.

use crate::sema::*;

impl Sema {
    /// Analyzes an `if` / `else if` chain.
    ///
    /// Outside a template, `if constexpr` still checks the discarded
    /// substatement, so both are analyzed here. During instantiation the
    /// discarded one was already dropped by substitution.
    pub(super) fn analyze_if(
        &mut self,
        branches: &mut [(Expr, Box<Stmt>)],
        else_stmt: &mut Option<Box<Stmt>>,
        is_constexpr: bool,
    ) -> Result<(), CompileError> {
        for (index, (cond, then_stmt)) in branches.iter_mut().enumerate() {
            self.analyze_expr(cond)?;
            if is_constexpr
                && index == 0
                && self.current_template_identity.is_none()
                && self.fold_nontype_expression(cond).is_err()
            {
                return Err(CompileError::new(
                    "constexpr if condition is not a constant expression",
                    self.current_line,
                    self.current_col,
                ));
            }
            self.analyze_stmt(then_stmt)?;
        }
        if let Some(el) = else_stmt {
            self.analyze_stmt(el)?;
        }
        Ok(())
    }
}
