//! Unary operator analysis helpers.

use crate::sema::*;

impl Sema {
    /// Contextually converts a condition expression to bool: a class operand
    /// with `operator bool` is wrapped so the conversion method is
    /// instantiated; a plain `operator bool` call in codegen would otherwise
    /// miss the pending template instantiation.
    pub(in crate::sema) fn analyze_contextual_bool(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        let ty = self.analyze_expr(expr)?;
        let pos = ExprPos::new(self.current_line, self.current_col);
        if let Type::Struct(sname) = ty.strip_const() {
            let receiver_const = receiver_is_const_type(&ty);
            if let Some(sig) =
                self.find_method_in_class_for_receiver(sname, "operator bool", receiver_const)
            {
                self.wrap_conversion_call(expr, &sig, pos)?;
                return Ok(Type::Bool);
            }
        }
        Ok(ty)
    }

    /// Resolves `&Class::member` to a member-pointer type, rewriting the
    /// operand to the selected overload when one is found.
    pub(in crate::sema) fn resolve_member_pointer_address(
        &mut self,
        op: UnaryOp,
        expr: &mut Box<Expr>,
        pos: ExprPos,
    ) -> Result<Option<Type>, CompileError> {
        if op != UnaryOp::AddrOf {
            return Ok(None);
        }
        let Expr::Identifier(name) = expr.as_ref() else {
            return Ok(None);
        };
        let Some(resolved) = self.try_resolve_member_pointer_address(name, pos)? else {
            return Ok(None);
        };
        if let Some(operand_name) = resolved.operand_name {
            // Taking the address of a template-specialization method must
            // force its deferred instantiation so codegen can emit it.
            if let Some((_, mangled)) = operand_name.split_once("@@") {
                self.instantiate_pending_method(mangled)?;
            }
            if let Expr::Identifier(name) = &mut **expr {
                *name = operand_name;
            }
        }
        Ok(Some(resolved.ty))
    }

    pub(in crate::sema) fn analyze_deref(
        &mut self,
        ty: &Type,
        pos: ExprPos,
        dependent: bool,
    ) -> Result<Type, CompileError> {
        // Overloaded dereference needs the class definition, even when the
        // operand type was only formed as a lazy template argument.
        let mut owner = ty.clone();
        self.complete_object_type(&mut owner, pos.line, pos.col)?;
        let ty = &owner;
        if let Some(inner) = ty.deref_type() {
            Ok(inner.clone())
        } else if let Some(sig) = self.find_unary_operator(UnaryOp::Deref, ty, dependent) {
            self.instantiate_pending_method(&sig.mangled_name)?;
            Ok(sig.return_type)
        } else {
            Err(CompileError::new(
                format!("Cannot dereference non-pointer type {}", ty.to_c_type()),
                pos.line,
                pos.col,
            ))
        }
    }

    pub(in crate::sema) fn analyze_addr_of(
        &mut self,
        ty: &Type,
        dependent: bool,
    ) -> Result<Type, CompileError> {
        if let Type::Pointer(inner) = ty
            && let Type::Function { .. } = &**inner
        {
            return Ok(ty.clone());
        }
        if let Some(sig) = self.find_unary_operator(UnaryOp::AddrOf, ty, dependent) {
            self.instantiate_pending_method(&sig.mangled_name)?;
            return Ok(sig.return_type);
        }
        // `&r` names the referred-to object, not the reference
        // ([expr.unary.op] p3): a qualifier on the reference itself is
        // meaningless, while the referent's qualifiers are kept.
        let referent = ty.strip_const();
        let target = if matches!(referent, Type::Reference(_) | Type::RvalueReference(_)) {
            referent
        } else {
            ty
        };
        Ok(Type::Pointer(Box::new(target.strip_reference().clone())))
    }

    pub(in crate::sema) fn analyze_unary_incdec(
        &mut self,
        op: &UnaryOp,
        ty: &Type,
        pos: ExprPos,
    ) -> Result<Type, CompileError> {
        if let Type::Struct(sname) = ty.strip_const() {
            let m_name = if matches!(op, UnaryOp::PreInc | UnaryOp::PostInc) {
                "operator++"
            } else {
                "operator--"
            };
            let count = if matches!(op, UnaryOp::PreInc | UnaryOp::PreDec) {
                1
            } else {
                2
            };
            let receiver_const = receiver_is_const_type(ty);
            if let Some(sig) =
                self.find_method_with_param_count(sname, m_name, count, receiver_const)
            {
                let _ = self.instantiate_pending_method(&sig.mangled_name);
                return Ok(sig.return_type);
            }
            return Err(CompileError::new(
                format!("no matching '{}' for type '{}'", m_name, ty.to_c_type()),
                pos.line,
                pos.col,
            ));
        }
        Ok(ty.clone())
    }

    /// A member operator of the operand's class wins over a free operator
    /// function. Only a class operand can name an operator, so built-in
    /// operators are never shadowed by an overload.
    pub(in crate::sema) fn find_unary_operator(
        &mut self,
        op: UnaryOp,
        operand: &Type,
        dependent: bool,
    ) -> Option<FunctionSig> {
        let name = match op {
            UnaryOp::Neg => "operator-",
            UnaryOp::Not => "operator!",
            UnaryOp::BitNot => "operator~",
            UnaryOp::Plus => "operator+",
            UnaryOp::AddrOf => "operator&",
            UnaryOp::Deref => "operator*",
            _ => return None,
        };
        let Type::Struct(class_name) = operand.strip_const() else {
            return None;
        };
        let receiver_const = receiver_is_const_type(operand);
        if let Some(sig) = self.find_method_in_class_for_receiver(class_name, name, receiver_const)
        {
            return Some(sig);
        }
        self.find_free_operator(name, operand, dependent)
    }

    /// Finds a free operator function whose first parameter binds `operand`.
    /// Lookup follows the same dependence rules as an ordinary call.
    pub(in crate::sema) fn find_free_operator(
        &mut self,
        name: &str,
        operand: &Type,
        dependent: bool,
    ) -> Option<FunctionSig> {
        let sigs = self.find_call_candidates(name, std::slice::from_ref(operand), dependent)?;
        FunctionSig::best_unary_operator(&sigs, operand).cloned()
    }

    pub(in crate::sema) fn analyze_unary(&mut self, expr: &mut Expr) -> Result<Type, CompileError> {
        let Expr::Unary { op, expr, pos } = expr else {
            return Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expression kind"
            ));
        };

        if let Some(ty) = self.resolve_member_pointer_address(*op, expr, *pos)? {
            return Ok(ty);
        }

        let ty = self.analyze_expr(expr)?;
        let dependent = self.expression_is_dependent(*pos);
        match op {
            UnaryOp::Not => {
                if let Type::Struct(sname) = ty.strip_const() {
                    if let Some(sig) = self.find_unary_operator(UnaryOp::Not, &ty, dependent) {
                        self.instantiate_pending_method(&sig.mangled_name)?;
                        return Ok(sig.return_type);
                    }
                    // `!x` may also use a contextual conversion to bool.
                    let receiver_const = receiver_is_const_type(&ty);
                    if let Some(sig) = self.find_method_in_class_for_receiver(
                        sname,
                        "operator bool",
                        receiver_const,
                    ) {
                        self.instantiate_pending_method(&sig.mangled_name)?;
                        self.wrap_conversion_call(expr, &sig, *pos)?;
                        return Ok(Type::Bool);
                    }
                    if !dependent && self.current_template_identity.is_some() {
                        return Err(CompileError::unresolved_name(
                            "invalid argument type to unary expression",
                            pos.line,
                            pos.col,
                        ));
                    }
                }
                Ok(Type::Bool)
            }
            UnaryOp::Deref => self.analyze_deref(&ty, *pos, dependent),
            UnaryOp::AddrOf => {
                if matches!(ty.strip_reference().strip_const(), Type::Void) {
                    return Err(CompileError::new(
                        "cannot take the address of an expression of type 'void'",
                        pos.line,
                        pos.col,
                    ));
                }
                // [expr.unary.op]: the built-in address-of requires an
                // lvalue; an overloaded operator& may still be called on
                // a prvalue (the proxy-reference idiom).
                // declval<T&>() analyzes to a decayed type, so the
                // reference-keeping type decides lvalue-ness for it.
                let ref_ty = if expr.is_lvalue() {
                    ty.clone()
                } else {
                    let mut probe = expr.clone();
                    self.analyze_expr_keeping_reference(&mut probe)
                        .unwrap_or_else(|_| ty.clone())
                };
                if !dependent
                    && !expr.is_lvalue()
                    && !matches!(ref_ty, Type::Reference(_))
                    && self
                        .find_unary_operator(UnaryOp::AddrOf, &ty, dependent)
                        .is_none()
                {
                    return Err(CompileError::new(
                        "lvalue required as unary & operand",
                        pos.line,
                        pos.col,
                    ));
                }
                self.analyze_addr_of(&ty, dependent)
            }
            UnaryOp::BitNot | UnaryOp::Neg | UnaryOp::Plus => {
                // A class operand may name an overloaded operator.
                if let Some(sig) = self.find_unary_operator(*op, &ty, dependent) {
                    self.instantiate_pending_method(&sig.mangled_name)?;
                    return Ok(sig.return_type);
                }
                if *op == UnaryOp::Plus
                    && let Type::Struct(sname) = ty.strip_const()
                    && let Some(conv_sig) =
                        self.find_method_in_class_for_receiver(sname, "__to_fn_ptr", ty.is_const())
                {
                    self.wrap_conversion_call(expr, &conv_sig, *pos)?;
                    return Ok(conv_sig.return_type);
                }
                if matches!(ty.strip_const(), Type::Struct(_)) {
                    return Err(CompileError::new(
                        "invalid argument type to unary expression",
                        pos.line,
                        pos.col,
                    ));
                }
                Ok(ty.integer_promotion())
            }
            UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec => {
                self.analyze_unary_incdec(op, &ty, *pos)
            }
        }
    }
}
