//! Semantic analysis for return statements.

use crate::sema::*;

impl Sema {
    /// Analyzes a `return` statement against the current function return type.
    pub(in crate::sema) fn analyze_return(
        &mut self,
        expr_opt: &mut Option<Expr>,
        constructor: &mut Option<String>,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        if constructor.is_some() {
            return Ok(());
        }
        let Some(expr) = expr_opt else { return Ok(()) };
        if let Some(mut expected) = self.current_func_return_type.clone() {
            // Method signatures only form class specializations; returning by
            // value requires the complete type before analyzing the expression
            // or checking converting constructors.
            if matches!(expected.strip_const(), Type::Struct(_)) {
                self.complete_object_type(&mut expected, line, col)?;
            }
            let ret_ty = self.analyze_return_expr(expr, line, col)?;
            self.check_return_against_expected(
                expr,
                constructor,
                expected,
                ret_ty,
                ExprPos::new(line, col),
            )?;
        } else {
            let ret_ty = self.analyze_return_expr(expr, line, col)?;
            self.current_func_return_type = Some(self.deduced_return_type(ret_ty));
        }
        Ok(())
    }

    /// Checks a return expression against an already deduced return type,
    /// applying the implicit conversions a concrete return type allows.
    fn check_return_against_expected(
        &mut self,
        expr: &mut Expr,
        constructor: &mut Option<String>,
        expected: Type,
        mut ret_ty: Type,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        if self.current_func_decltype_auto {
            // Every return of a decltype(auto) function must have exactly the
            // type the first one deduced; no conversions apply.
            if expected == ret_ty {
                return Ok(());
            }
            return Err(CompileError::new(
                format!(
                    "Return type mismatch: expected {}, found {}",
                    expected.to_c_type(),
                    ret_ty.to_c_type()
                ),
                pos.line,
                pos.col,
            ));
        }
        if matches!(
            expr,
            Expr::InitializerList { .. } | Expr::TypedInitList { .. }
        ) {
            return Ok(());
        }
        if let Type::Struct(sname) = ret_ty.strip_reference().strip_const() {
            let is_const = ret_ty.strip_reference().is_const();
            if let Some(sig) = self.find_conversion_to(sname, &expected, is_const) {
                self.wrap_conversion_call(expr, &sig, pos)?;
                ret_ty = expected.clone();
            }
        }
        let ctor = self.resolve_copy_init_constructor(&expected, &ret_ty, Some(expr), pos)?;
        if let Some(sig) = &ctor {
            self.check_constructor_access(&expected, sig, pos)?;
            self.instantiate_pending_method(&sig.mangled_name)?;
            if let Type::Struct(class) = expected.strip_const()
                && !self.is_same_class_arg(class, std::slice::from_ref(&ret_ty))
            {
                if sig.qualifiers.is_deleted {
                    return Err(CompileError::new(
                        format!("Call to deleted constructor of '{class}'"),
                        pos.line,
                        pos.col,
                    ));
                }
                let mut args = vec![std::mem::replace(expr, Expr::BoolLiteral(false))];
                self.convert_call_args(&mut args, Self::member_call_params(sig).0, &[ret_ty], pos)?;
                self.fill_constructor_defaults(sig, &mut args)?;
                *expr = Expr::Call {
                    callee: Box::new(Expr::Identifier(class.clone())),
                    args,
                    pos,
                    dependent: false,
                };
                *constructor = Some(sig.mangled_name.clone());
                return Ok(());
            }
        }
        if ctor.is_none() && !self.can_return_value(&expected, &ret_ty, expr) {
            return Err(CompileError::new(
                format!(
                    "Return type mismatch: expected {}, found {}",
                    expected.to_c_type(),
                    ret_ty.to_c_type()
                ),
                pos.line,
                pos.col,
            ));
        }
        Ok(())
    }

    /// `auto` strips references and cv-qualifiers; `decltype(auto)` keeps the
    /// exact type of the return expression.
    fn deduced_return_type(&self, ret_ty: Type) -> Type {
        if self.current_func_decltype_auto {
            ret_ty
        } else {
            ret_ty.strip_reference().strip_const().clone()
        }
    }

    fn analyze_return_expr(
        &mut self,
        expr: &mut Expr,
        line: usize,
        col: usize,
    ) -> Result<Type, CompileError> {
        match expr {
            Expr::InitializerList { elements, pos } => {
                let Some(expected) = self.current_func_return_type.clone() else {
                    return Err(CompileError::new(
                        "cannot deduce return type from initializer list",
                        line,
                        col,
                    ));
                };
                self.resolve_list_init(&expected, elements, InitContext::CopyListInitReturn, *pos)
            }
            Expr::TypedInitList {
                ty: explicit_ty,
                elements,
                pos,
            } => {
                let p = *pos;
                self.deduce_typed_init_list(explicit_ty, elements, p)?;
                let resolved =
                    self.resolve_list_init(explicit_ty, elements, InitContext::DirectList, p)?;
                // Codegen reads the type back from the initializer, so it must
                // be the resolved class, not the source spelling (e.g. an alias).
                *explicit_ty = resolved.clone();
                Ok(resolved)
            }
            _ => {
                let expected = if is_member_pointer_address(expr) {
                    self.current_func_return_type.clone()
                } else {
                    None
                };
                self.with_expected_type(expected.as_ref(), |s| {
                    s.analyze_expr_keeping_reference(expr)
                })
            }
        }
    }

    fn can_return_value(&self, expected: &Type, ret_ty: &Type, expr: &Expr) -> bool {
        let is_same_struct = match (
            expected.strip_reference().strip_const(),
            ret_ty.strip_reference().strip_const(),
        ) {
            (Type::Struct(s1), Type::Struct(s2)) => {
                QualifiedName::new(s1).matches(QualifiedName::new(s2))
            }
            _ => false,
        };
        let is_local_var = if let Expr::Identifier(name) = expr {
            self.scopes.iter().rev().any(|s| s.vars.contains_key(name))
        } else {
            false
        };
        if is_local_var
            && is_same_struct
            && !expected.is_reference()
            && !ret_ty.is_reference()
            && !ret_ty.strip_reference().is_const()
        {
            true
        } else {
            self.can_copy_init_assign(expected, ret_ty, Some(expr))
        }
    }
}
