use crate::ast::expr::{Expr, UnaryOp};
use crate::ast::types::Type;
use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn analyze_subscript(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        let Expr::ArraySubscript { array, index, pos } = expr else {
            return Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expression kind"
            ));
        };

        let arr_ty = self.analyze_expr(array)?;
        let idx_ty = self.analyze_expr(index)?;
        let receiver_const = receiver_is_const_type(&arr_ty);
        let receiver_lvalue = crate::sema::overloads::adl::expr_is_lvalue(Some(array), &arr_ty);
        let clean_ty = arr_ty.strip_const();
        if let Type::Struct(sname) = clean_ty {
            // Overloaded subscript needs the class definition, even when the
            // operand type was only formed as a lazy template argument.
            let mut owner = Type::Struct(sname.clone());
            self.complete_object_type(&mut owner, pos.line, pos.col)?;
            let sname = match owner {
                Type::Struct(completed) => completed,
                _ => sname.clone(),
            };
            let sname = &sname;
            let pos = ExprPos::new(pos.line, pos.col);
            if let Some(sig) = self.select_member_overload(
                (sname, "operator[]"),
                (receiver_const, receiver_lvalue),
                &[idx_ty],
                Some(std::slice::from_ref(&**index)),
                pos,
            )? {
                self.instantiate_pending_method(&sig.mangled_name)?;
                return Ok(sig.return_type.strip_reference().clone());
            }
        }
        if let Some(inner) = clean_ty.deref_type() {
            Ok(inner.strip_reference().clone())
        } else {
            let ty_name = arr_ty.to_c_type();
            Err(CompileError::new(
                format!("Subscripted value is not an array or pointer: {ty_name}"),
                pos.line,
                pos.col,
            ))
        }
    }

    pub(in crate::sema) fn analyze_ternary(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        let Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } = expr
        else {
            return Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expression kind"
            ));
        };

        self.analyze_expr(cond)?;
        let t_ty = self.analyze_expr(then_expr)?;
        let e_ty = self.analyze_expr(else_expr)?;
        // [expr.cond]/2: a void operand must be a throw-expression.
        if matches!(t_ty.strip_reference().strip_const(), Type::Void)
            || matches!(e_ty.strip_reference().strip_const(), Type::Void)
        {
            let t_void = matches!(t_ty.strip_reference().strip_const(), Type::Void);
            let e_void = matches!(e_ty.strip_reference().strip_const(), Type::Void);
            if t_void && e_void {
                return Ok(Type::Void);
            }
            let void_branch: &Expr = if t_void { then_expr } else { else_expr };
            if !matches!(void_branch, Expr::Throw(..)) {
                let pos = then_expr.pos();
                return Err(CompileError::new(
                    "conditional expression between 'void' and non-'void' operands; the 'void' operand must be a throw-expression",
                    pos.line,
                    pos.col,
                ));
            }
            return Ok(if t_void { e_ty.clone() } else { t_ty.clone() });
        }
        if let Some(ty) = self.ternary_struct_conversion(then_expr, &t_ty, else_expr, &e_ty)? {
            return Ok(ty);
        }
        // [expr.cond]/6: a class operand converts to the other operand's type.
        let t_clean_owned = t_ty.strip_reference().strip_const().clone();
        let e_clean_owned = e_ty.strip_reference().strip_const().clone();
        if let Type::Struct(sname) = &t_clean_owned
            && !matches!(e_clean_owned, Type::Struct(_))
        {
            let pos = then_expr.pos();
            let Some(sig) =
                self.find_conversion_to(sname, &e_clean_owned, t_ty.strip_reference().is_const())
            else {
                return Err(CompileError::new(
                    format!(
                        "conditional expression between '{}' and '{}' has no conversion",
                        t_clean_owned.to_c_type(),
                        e_clean_owned.to_c_type()
                    ),
                    pos.line,
                    pos.col,
                )
                .with_kind(crate::diagnostics::ErrorKind::Substitution));
            };
            let converted = sig.return_type.strip_reference().clone();
            Sema::wrap_conversion_call(then_expr, &sig.name, pos);
            return Ok(converted.conditional_result_type(&e_clean_owned));
        }
        if let Type::Struct(sname) = &e_clean_owned
            && !matches!(t_clean_owned, Type::Struct(_))
        {
            let pos = else_expr.pos();
            let Some(sig) =
                self.find_conversion_to(sname, &t_clean_owned, e_ty.strip_reference().is_const())
            else {
                return Err(CompileError::new(
                    format!(
                        "conditional expression between '{}' and '{}' has no conversion",
                        t_clean_owned.to_c_type(),
                        e_clean_owned.to_c_type()
                    ),
                    pos.line,
                    pos.col,
                )
                .with_kind(crate::diagnostics::ErrorKind::Substitution));
            };
            let converted = sig.return_type.strip_reference().clone();
            Sema::wrap_conversion_call(else_expr, &sig.name, pos);
            return Ok(t_clean_owned.conditional_result_type(&converted));
        }
        // Two lvalue branches of one type yield an lvalue, which is what lets
        // `min`/`max` return a reference to one of their arguments.
        let t_clean = t_ty.strip_reference().strip_const();
        let e_clean = e_ty.strip_reference().strip_const();
        if t_clean == e_clean
            && crate::sema::overloads::adl::expr_is_lvalue(Some(then_expr), &t_ty)
            && crate::sema::overloads::adl::expr_is_lvalue(Some(else_expr), &e_ty)
        {
            let inner = if t_ty.strip_reference().is_const() || e_ty.strip_reference().is_const() {
                Type::Const(Box::new(t_clean.clone()))
            } else {
                t_clean.clone()
            };
            return Ok(Type::Reference(Box::new(inner)));
        }
        Ok(t_ty.conditional_result_type(&e_ty))
    }

    /// Applies `[expr.cond]/4` for class-type branches: when exactly one branch
    /// converts to the other's class type, that branch is rewritten as a
    /// list-initialization of the class and the class type becomes the result.
    fn ternary_struct_conversion(
        &mut self,
        then_expr: &mut Expr,
        t_ty: &Type,
        else_expr: &mut Expr,
        e_ty: &Type,
    ) -> Result<Option<Type>, CompileError> {
        let t_clean = t_ty.strip_reference().strip_const().clone();
        let e_clean = e_ty.strip_reference().strip_const().clone();
        let pos = then_expr.pos();
        let to_else = self.ternary_branch_conversion(then_expr, &e_clean, &t_clean, pos)?;
        let to_then = self.ternary_branch_conversion(else_expr, &t_clean, &e_clean, pos)?;
        match (to_then, to_else) {
            (Some(_), Some(_)) => Err(CompileError::new(
                format!(
                    "conditional expression is ambiguous: '{}' and '{}' convert to each other",
                    t_clean.to_c_type(),
                    e_clean.to_c_type()
                ),
                pos.line,
                pos.col,
            )),
            (Some(ty), None) | (None, Some(ty)) => Ok(Some(ty)),
            (None, None) => Ok(None),
        }
    }

    /// Rewrites `expr` as a list-initialization of `ty` when `other` converts
    /// to it through a non-explicit converting constructor.
    fn ternary_branch_conversion(
        &mut self,
        expr: &mut Expr,
        ty: &Type,
        other: &Type,
        pos: ExprPos,
    ) -> Result<Option<Type>, CompileError> {
        if !matches!(ty, Type::Struct(_)) {
            return Ok(None);
        }
        let same_class = match (ty, other) {
            (Type::Struct(a), Type::Struct(b)) => {
                crate::name::QualifiedName::new(a).matches(crate::name::QualifiedName::new(b))
            }
            _ => ty == other,
        };
        if same_class {
            return Ok(None);
        }
        let arg_ty = other.strip_reference().strip_const().decay_array();
        let Some(sig) = self.resolve_copy_init_constructor(ty, &arg_ty, Some(expr), pos)? else {
            return Ok(None);
        };
        self.check_constructor_access(ty, &sig, pos)?;
        self.implicit_ctor_calls.insert(sig.mangled_name.clone());
        self.instantiate_pending_method(&sig.mangled_name)?;
        let old = std::mem::replace(expr, Expr::IntLiteral(0, Type::Int));
        *expr = Expr::TypedInitList {
            ty: ty.clone(),
            elements: vec![old],
            pos,
        };
        Ok(Some(ty.clone()))
    }

    /// Returns true when an expression names a storage location that an
    /// assignment may modify.
    pub(in crate::sema) fn is_assignable_target(&mut self, expr: &Expr, ty: &Type) -> bool {
        if ty.is_reference() || matches!(ty.strip_reference().strip_const(), Type::Struct(_)) {
            // Class `operator=` accepts prvalue/xvalue receivers; scalar
            // prvalues still need an lvalue.
            return true;
        }
        match expr {
            Expr::Identifier(_) | Expr::MemberAccess { .. } | Expr::ArraySubscript { .. } => true,
            Expr::Binary {
                op: BinaryOp::ArrowStar,
                ..
            } => true,
            Expr::Binary {
                op: BinaryOp::DotStar,
                left,
                ..
            } => {
                let mut e = (**left).clone();
                let left_ty = self.analyze_expr(&mut e).unwrap_or(Type::Int);
                self.is_assignable_target(left, &left_ty)
            }
            Expr::Unary {
                op: UnaryOp::Deref,
                expr: inner,
                ..
            } => {
                let mut e = (**inner).clone();
                // A class `operator*` may return a proxy prvalue; only class
                // targets (handled above) can be assigned through it.
                !matches!(
                    self.analyze_expr(&mut e),
                    Ok(t) if matches!(t.strip_reference().strip_const(), Type::Struct(_))
                )
            }
            Expr::Assign { target, .. } | Expr::CompoundAssign { target, .. } => {
                self.is_assignable_target(target, ty)
            }
            _ => false,
        }
    }
}
