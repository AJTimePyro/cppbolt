//! Type checking for assignment and compound assignment.

use crate::sema::*;

impl Sema {
    fn analyze_braced_assign(
        &mut self,
        target_ty: &Type,
        value: &mut Box<Expr>,
        target_is_lvalue: bool,
    ) -> Result<Type, CompileError> {
        // A braced RHS prefers `operator=(initializer_list<E>)` when the
        // target declares one; otherwise it list-initializes a temporary.
        let il_overload = if let Type::Struct(sname) = target_ty.strip_const() {
            self.find_method_overloads_in_class(sname, "operator=", false)
                .into_iter()
                .find_map(|sig| {
                    (sig.param_types.len() == 2).then(|| {
                        self.extract_initializer_list_element_type(&sig.param_types[1])
                            .map(|elem| (elem, sig.param_types[1].clone(), sig.return_type))
                    })?
                })
        } else {
            None
        };
        if let Some((elem_ty, il_ty, ret_ty)) = il_overload {
            let list_pos = match &**value {
                Expr::InitializerList { elements, pos } => {
                    let mut elements = elements.clone();
                    let p = *pos;
                    self.resolve_initializer_list_elements(&elem_ty, &mut elements, p)?;
                    (elements, p)
                }
                _ => unreachable!(),
            };
            **value = Expr::TypedInitList {
                ty: il_ty,
                elements: list_pos.0,
                pos: list_pos.1,
            };
            let value_ty = self.analyze_expr(value)?;
            self.instantiate_assign_operator(
                target_ty,
                &value_ty,
                value,
                target_is_lvalue,
                list_pos.1,
            )?;
            return Ok(ret_ty);
        }
        let (resolved_ty, pos) = match &mut **value {
            Expr::InitializerList { elements, pos } => {
                let p = *pos;
                (
                    self.resolve_list_init(target_ty, elements, InitContext::CopyListAssign, p)?,
                    p,
                )
            }
            _ => unreachable!(),
        };
        if let Type::Struct(sname) = target_ty.strip_const()
            && let Some(sig) = self.select_member_overload(
                (sname, "operator="),
                (false, target_is_lvalue),
                std::slice::from_ref(&resolved_ty),
                Some(std::slice::from_ref(&**value)),
                pos,
            )?
        {
            return Ok(sig.return_type);
        }
        Ok(resolved_ty)
    }

    pub(in crate::sema) fn analyze_assign_expr(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        let Expr::Assign { target, value, pos } = expr else {
            return Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expression kind"
            ));
        };

        let raw_target_ty = self.analyze_expr_keeping_reference(target)?;
        if !self.is_assignable_target(target, &raw_target_ty) {
            return Err(CompileError::new(
                "lvalue required as left operand of assignment",
                pos.line,
                pos.col,
            ));
        }
        let target_is_lvalue =
            crate::sema::overloads::adl::expr_is_lvalue(Some(target), &raw_target_ty);
        let target_ty = raw_target_ty.strip_reference().clone();
        if target_ty.is_const() {
            let name = match &**target {
                Expr::Identifier(n) => n.as_str(),
                Expr::MemberAccess { member, .. } => member.as_str(),
                _ => "variable",
            };
            return Err(CompileError::new(
                format!("Cannot assign to variable '{name}' with const-qualified type"),
                pos.line,
                pos.col,
            ));
        }
        if matches!(&**value, Expr::InitializerList { .. }) {
            return self.analyze_braced_assign(&target_ty, value, target_is_lvalue);
        }
        let expected = is_member_pointer_address(value).then_some(&target_ty);
        let mut value_ty =
            self.with_expected_type(expected, |s| s.analyze_expr_keeping_reference(value))?;
        if let Type::Struct(sname) = value_ty.strip_reference().strip_const() {
            let is_const = value_ty.strip_reference().is_const();
            if let Some(sig) = self.find_conversion_to(sname, &target_ty, is_const) {
                self.wrap_conversion_call(value, &sig, *pos)?;
                value_ty = target_ty.clone();
            }
        }
        // A class assignment operator is the assignment; the copy-assign
        // predicate does not know about operator= overloads.
        let selected_assignment = if let Type::Struct(sname) = target_ty.strip_const() {
            self.select_member_overload(
                (sname, "operator="),
                (false, target_is_lvalue),
                std::slice::from_ref(&value_ty),
                Some(std::slice::from_ref(&**value)),
                *pos,
            )?
        } else {
            None
        };
        if selected_assignment.is_none()
            && !self.can_copy_assign(&target_ty, &value_ty, Some(value))
        {
            let msg = format!(
                "Type mismatch in assignment: cannot assign {} to {}",
                value_ty.to_c_type(),
                target_ty.to_c_type()
            );
            return Err(CompileError::new(msg, pos.line, pos.col));
        }
        self.instantiate_assign_operator(&target_ty, &value_ty, value, target_is_lvalue, *pos)?;
        Ok(selected_assignment.map_or(target_ty, |sig| sig.return_type))
    }

    pub(in crate::sema) fn analyze_compound_assign(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        let Expr::CompoundAssign {
            op,
            target,
            value,
            pos,
            ..
        } = expr
        else {
            return Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expression kind"
            ));
        };

        let target_ty = self.analyze_expr_keeping_reference(target)?;
        if !self.is_assignable_target(target, &target_ty) {
            return Err(CompileError::new(
                "lvalue required as left operand of assignment",
                pos.line,
                pos.col,
            ));
        }
        let target_is_lvalue =
            crate::sema::overloads::adl::expr_is_lvalue(Some(target), &target_ty);
        let value_ty = self.analyze_expr(value)?;
        self.instantiate_compound_assign_operator(
            &target_ty,
            &value_ty,
            *op,
            target_is_lvalue,
            *pos,
        )?;
        Ok(target_ty.strip_reference().clone())
    }

    pub(in crate::sema) fn instantiate_assign_operator(
        &mut self,
        target_ty: &Type,
        value_ty: &Type,
        value: &Expr,
        target_is_lvalue: bool,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let Type::Struct(sname) = target_ty.strip_reference().strip_const() else {
            return Ok(());
        };
        let all_overloads = self.find_method_overloads_in_class(sname, "operator=", false);
        // A user-declared copy/move assignment suppresses the implicit one,
        // even when it is ref-qualified.
        let declares_copy_or_move = all_overloads.iter().any(|sig| {
            sig.param_types.get(1).is_some_and(|p| {
                matches!(
                    p.strip_reference().strip_const(),
                    Type::Struct(v) if QualifiedName::new(v).matches(QualifiedName::new(sname))
                )
            })
        });
        if let Some(sig) = self.select_member_overload(
            (sname, "operator="),
            (false, target_is_lvalue),
            std::slice::from_ref(value_ty),
            Some(std::slice::from_ref(value)),
            pos,
        )? {
            if sig.qualifiers.is_deleted || self.deleted_functions.contains(&sig.mangled_name) {
                return Err(CompileError::new(
                    format!("use of deleted function '{}'", sig.name),
                    pos.line,
                    pos.col,
                ));
            }
            self.instantiate_pending_method(&sig.mangled_name)?;
        } else if !all_overloads.is_empty() {
            let direct = matches!(
                value_ty.strip_reference().strip_const(),
                Type::Struct(v)
                    if self.reference_types_compatible(
                        target_ty.strip_reference().strip_const(),
                        &Type::Struct(v.clone()),
                    )
            );
            // Without a user-declared copy/move assignment the implicit one
            // still applies when the value is or converts to the class.
            let converts = self
                .resolve_copy_init_constructor(
                    target_ty.strip_reference(),
                    value_ty,
                    Some(value),
                    pos,
                )?
                .is_some();
            if declares_copy_or_move || !(direct || converts) {
                Self::check_ref_qualifier_compatibility(&all_overloads, target_is_lvalue, pos)?;
            }
        }
        Ok(())
    }

    /// Instantiates a pending compound-assignment operator so codegen can
    /// resolve its function index for a class-template specialization.
    fn instantiate_compound_assign_operator(
        &mut self,
        target_ty: &Type,
        value_ty: &Type,
        op: crate::ast::expr::operators::BinaryOp,
        target_is_lvalue: bool,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let Some(symbol) = op.compound_symbol() else {
            return Ok(());
        };
        let Type::Struct(sname) = target_ty.strip_reference().strip_const() else {
            return Ok(());
        };
        let sname = sname.clone();
        let receiver = (
            crate::sema::classes::receiver::receiver_is_const_type(target_ty),
            target_is_lvalue,
        );
        let op_name = format!("operator{symbol}");
        if let Some(sig) = self.select_member_overload(
            (&sname, &op_name),
            receiver,
            std::slice::from_ref(value_ty),
            None,
            pos,
        )? {
            self.instantiate_pending_method(&sig.mangled_name)?;
        }
        Ok(())
    }
}
