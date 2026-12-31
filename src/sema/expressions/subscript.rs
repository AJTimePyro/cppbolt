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

        self.analyze_contextual_bool(cond)?;
        let t_ty = self.analyze_expr_keeping_reference(then_expr)?;
        let e_ty = self.analyze_expr_keeping_reference(else_expr)?;
        if let Some(ty) = self.ternary_void_operand(then_expr, else_expr, &t_ty, &e_ty)? {
            return Ok(ty);
        }
        if let Some(ty) = self.ternary_struct_conversion(then_expr, &t_ty, else_expr, &e_ty)? {
            return Ok(ty);
        }
        if let Some(ty) =
            self.ternary_class_operand_conversion(then_expr, else_expr, &t_ty, &e_ty)?
        {
            return Ok(ty);
        }
        // Two lvalue branches of one type yield an lvalue, which is what lets
        // `min`/`max` return a reference to one of their arguments.
        let t_clean = t_ty.strip_reference().strip_const();
        let e_clean = e_ty.strip_reference().strip_const();
        let branch_is_lvalue = |expr: &Expr, ty: &Type| {
            let check_ty = if matches!(expr, Expr::MemberAccess { .. }) && ty.is_rvalue_reference()
            {
                ty.strip_reference()
            } else {
                ty
            };
            crate::sema::overloads::adl::expr_is_lvalue(Some(expr), check_ty)
        };
        if t_clean == e_clean
            && branch_is_lvalue(then_expr, &t_ty)
            && branch_is_lvalue(else_expr, &e_ty)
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

    /// [expr.cond]/2: a void operand is only valid as a throw-expression.
    fn ternary_void_operand(
        &self,
        then_expr: &Expr,
        else_expr: &Expr,
        t_ty: &Type,
        e_ty: &Type,
    ) -> Result<Option<Type>, CompileError> {
        let t_void = matches!(t_ty.strip_reference().strip_const(), Type::Void);
        let e_void = matches!(e_ty.strip_reference().strip_const(), Type::Void);
        if !t_void && !e_void {
            return Ok(None);
        }
        if t_void && e_void {
            return Ok(Some(Type::Void));
        }
        let void_branch = if t_void { then_expr } else { else_expr };
        if !matches!(void_branch, Expr::Throw(..)) {
            let pos = then_expr.pos();
            return Err(CompileError::new(
                "conditional expression between 'void' and non-'void' operands; the 'void' operand must be a throw-expression",
                pos.line,
                pos.col,
            ));
        }
        Ok(Some(if t_void { e_ty.clone() } else { t_ty.clone() }))
    }

    /// [expr.cond]/6: a class operand converts to the other operand's type.
    fn ternary_class_operand_conversion(
        &mut self,
        then_expr: &mut Expr,
        else_expr: &mut Expr,
        t_ty: &Type,
        e_ty: &Type,
    ) -> Result<Option<Type>, CompileError> {
        let t_clean = t_ty.strip_reference().strip_const().clone();
        let e_clean = e_ty.strip_reference().strip_const().clone();
        let (is_then, source_ty) = match (&t_clean, &e_clean) {
            (Type::Struct(_), other) if !matches!(other, Type::Struct(_)) => (true, t_ty),
            (other, Type::Struct(_)) if !matches!(other, Type::Struct(_)) => (false, e_ty),
            _ => return Ok(None),
        };
        let source = if is_then { &t_clean } else { &e_clean };
        let target = if is_then { &e_clean } else { &t_clean };
        let Type::Struct(sname) = source else {
            return Ok(None);
        };
        let expr = if is_then { then_expr } else { else_expr };
        let pos = expr.pos();
        let Some(sig) =
            self.find_conversion_to(sname, target, source_ty.strip_reference().is_const())
        else {
            return Err(CompileError::new(
                format!(
                    "conditional expression between '{}' and '{}' has no conversion",
                    t_clean.to_c_type(),
                    e_clean.to_c_type()
                ),
                pos.line,
                pos.col,
            )
            .with_kind(crate::diagnostics::ErrorKind::Substitution));
        };
        let converted = sig.return_type.strip_reference().clone();
        self.wrap_conversion_call(expr, &sig, pos)?;
        Ok(Some(converted.conditional_result_type(target)))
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
