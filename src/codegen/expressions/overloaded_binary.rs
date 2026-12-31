//! Lowering of overloaded binary operators.

use super::BinaryTypes;
use crate::codegen::*;

/// One overloaded operator call.
pub(in crate::codegen) struct OperatorCall<'e> {
    /// The operator name, e.g. `operator+`.
    pub(in crate::codegen) op_name: &'e str,
    /// The type of the left operand.
    pub(in crate::codegen) left_ty: &'e Type,
    /// The type of the right operand.
    pub(in crate::codegen) right_ty: &'e Type,
    /// Operand expressions, used to rank reference parameters by value category.
    pub(in crate::codegen) call_args: Option<&'e [Expr]>,
}

impl<'a> Codegen<'a> {
    /// Whether a chain step can use the previous step's stack value as its
    /// left operand.
    ///
    /// An overloaded step whose stack value cannot bind to its left parameter
    /// recompiles the left subtree, because the user-defined conversion lives
    /// in the expression.
    fn binary_left_uses_stack(
        &self,
        op: &BinaryOp,
        lty: &Type,
        rty: &Type,
        args: Option<&[Expr]>,
    ) -> bool {
        let is_class = |ty: &Type| matches!(ty.strip_const(), Type::Struct(_) | Type::Enum(_));
        if !(is_class(lty) || is_class(rty)) {
            return true;
        }
        let Some(op_name) = op.op_name() else {
            return true;
        };
        let Some(param_ty) = self.operator_left_param(op_name, lty, rty, args) else {
            return false;
        };
        // A struct result sits on the stack as the address of its temporary,
        // which a reference to the same class binds as-is.
        let (Some(target), Type::Struct(result)) = (param_ty.deref_type(), lty.strip_const())
        else {
            return false;
        };
        match target.strip_const() {
            Type::Struct(param) => QualifiedName::new(param).matches(QualifiedName::new(result)),
            _ => false,
        }
    }

    /// Returns the topmost step that must recompile the prefix below it, or
    /// `None` when every step can take its left operand from the stack.
    pub(in crate::codegen) fn recompile_step(
        &self,
        spine: &[(&BinaryOp, &Expr, &Expr)],
        base: &Expr,
        ctx: &FunctionContext,
    ) -> Option<usize> {
        let mut lty = self.get_expr_type(base, ctx);
        let mut lty_is_lref = self.get_expr_type_raw(base, ctx).is_lvalue_reference();
        let mut step = None;
        type StepCache = (BinaryOp, Type, Type, bool, bool, bool, Type, bool);
        let mut prev: Option<StepCache> = None;
        for index in (0..spine.len()).rev() {
            let (op, right, whole_left) = spine[index];
            let rty = self.get_expr_type(right, ctx);
            let left_lval = self.spine_operand_lvalue(whole_left, ctx, lty_is_lref);
            let right_lval = self.is_expr_lvalue(right, ctx);
            if let Some((pop, pl, pr, pl_lval, pr_lval, pstack, pres, plref)) = &prev
                && pop == op
                && pl == &lty
                && pr == &rty
                && *pl_lval == left_lval
                && *pr_lval == right_lval
            {
                if !*pstack {
                    step = Some(index);
                }
                lty = pres.clone();
                lty_is_lref = *plref;
                continue;
            }
            let needs_args = matches!(lty.strip_const(), Type::Struct(_) | Type::Enum(_))
                || matches!(rty.strip_const(), Type::Struct(_) | Type::Enum(_));
            let score_args;
            let args_ref = if needs_args {
                let left_arg = if left_lval {
                    Expr::Identifier(String::new())
                } else {
                    Expr::IntLiteral(0, Type::Int)
                };
                score_args = [left_arg, (*right).clone()];
                Some(score_args.as_slice())
            } else {
                None
            };
            let uses_stack = self.binary_left_uses_stack(op, &lty, &rty, args_ref);
            if !uses_stack {
                step = Some(index);
            }
            let raw = self.binary_result_type(op, &lty, &rty, args_ref);
            let res = raw.strip_reference().clone();
            let is_lref = raw.is_lvalue_reference();
            prev = Some((
                *op,
                lty.clone(),
                rty.clone(),
                left_lval,
                right_lval,
                uses_stack,
                res.clone(),
                is_lref,
            ));
            lty = res;
            lty_is_lref = is_lref;
        }
        step
    }

    /// Looks up the operator a binary expression calls: the left class's
    /// member operator first, then a free operator.
    pub(in crate::codegen) fn binary_operator_sig(
        &self,
        op_name: &str,
        lty: &Type,
        rty: &Type,
        args: Option<&[Expr]>,
    ) -> Option<(u32, FunctionSig)> {
        let Type::Struct(sname) = lty.strip_const() else {
            return self.find_free_operator_sig(op_name, lty, rty, args);
        };
        let Some(member) = self.find_binary_member(sname, op_name, lty, rty, args) else {
            return self.find_free_operator_sig(op_name, lty, rty, args);
        };
        // Mirror sema: an exact free operator beats a converting member.
        if self.member_right_exact(&member.1, rty) {
            return Some(member);
        }
        match self.find_free_operator_sig(op_name, lty, rty, args) {
            Some(found) if self.free_binds_exactish(&found.1, lty, rty) => Some(found),
            _ => Some(member),
        }
    }

    fn member_right_exact(&self, sig: &FunctionSig, rty: &Type) -> bool {
        let skip = usize::from(!sig.is_static);
        sig.param_types.get(skip).is_some_and(|p| {
            p.strip_reference().strip_const().decay_array()
                == rty.strip_reference().strip_const().decay_array()
        })
    }

    fn free_binds_exactish(&self, sig: &FunctionSig, lty: &Type, rty: &Type) -> bool {
        if sig.param_types.len() != 2
            || sig.param_types[1]
                .strip_reference()
                .strip_const()
                .decay_array()
                != rty.strip_reference().strip_const().decay_array()
        {
            return false;
        }
        let param0 = sig.param_types[0].strip_reference().strip_const();
        let clean_lty = lty.strip_reference().strip_const();
        if param0 == clean_lty
            || matches!((param0, clean_lty), (Type::Struct(p), Type::Struct(l))
                if QualifiedName::new(p).matches(QualifiedName::new(l)))
        {
            return true;
        }
        let (Type::Struct(base), Type::Struct(derived)) = (param0, clean_lty) else {
            return false;
        };
        let mut seen = crate::collections::HashSet::default();
        let mut stack = vec![derived.clone()];
        while let Some(name) = stack.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            let alt = QualifiedName::new(&name).alternate().into_owned();
            let Some(layout) = self
                .sema
                .struct_layouts
                .get(&name)
                .or_else(|| self.sema.struct_layouts.get(&alt))
            else {
                continue;
            };
            for parent in &layout.base_classes {
                if QualifiedName::new(parent).matches(QualifiedName::new(base)) {
                    return true;
                }
                stack.push(parent.clone());
            }
        }
        false
    }

    fn find_binary_member(
        &self,
        class: &str,
        name: &str,
        left: &Type,
        right: &Type,
        args: Option<&[Expr]>,
    ) -> Option<(u32, FunctionSig)> {
        self.find_method_for_receiver_category(
            class,
            name,
            std::slice::from_ref(right),
            args.and_then(|args| args.get(1..)),
            (
                left.is_const(),
                args.and_then(|args| args.first())
                    .is_none_or(Expr::is_lvalue),
            ),
        )
    }

    /// Resolves a non-member operator, including hidden friends found by ADL.
    /// Using the declared signature (rather than the scalar runtime fallback)
    /// keeps the result type and call ABI in sync with the emitted call. The
    /// operand expressions carry value categories so reference binding ranks
    /// the same overload as semantic analysis.
    fn find_free_operator_sig(
        &self,
        name: &str,
        lty: &Type,
        rty: &Type,
        args: Option<&[Expr]>,
    ) -> Option<(u32, FunctionSig)> {
        let arg_types = [lty.clone(), rty.clone()];
        let found = self
            .find_function_real(name, &arg_types, args)
            .or_else(|| self.find_function_real(&format!("std::{}", name), &arg_types, args))
            .or_else(|| self.find_adl_friend_operator(name, &arg_types, args));
        // Enum operands bind only to exact-match parameters; otherwise an
        // instantiated string operator wins via an unwanted conversion chain.
        let clean = |t: &Type| t.strip_reference().strip_const().clone();
        let (cl, cr) = (clean(lty), clean(rty));
        if (matches!(cl, Type::Enum(_)) || matches!(cr, Type::Enum(_)))
            && !found.as_ref().is_some_and(|(_, sig)| {
                sig.param_types.len() == 2
                    && clean(&sig.param_types[0]) == cl
                    && clean(&sig.param_types[1]) == cr
            })
        {
            return None;
        }
        found
    }

    /// The declared type of the left parameter of the operator a step calls.
    fn operator_left_param(
        &self,
        op_name: &str,
        lty: &Type,
        rty: &Type,
        args: Option<&[Expr]>,
    ) -> Option<Type> {
        // The member call's first parameter is `this`; the free call's is the
        // left operand.
        self.binary_operator_sig(op_name, lty, rty, args)
            .and_then(|(_, sig)| sig.param_types.first().cloned())
    }

    pub(in crate::codegen) fn emit_overloaded_binary_node(
        &mut self,
        types: BinaryTypes<'_>,
        left: Option<&Expr>,
        right: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let BinaryTypes {
            op,
            left_ty: lty,
            right_ty: rty,
            left_expr,
            left_is_lref,
        } = types;
        if (matches!(lty.strip_const(), Type::Struct(_) | Type::Enum(_))
            || matches!(rty.strip_const(), Type::Struct(_) | Type::Enum(_)))
            && let Some(op_name) = op.op_name()
        {
            let left_arg = if self.spine_operand_lvalue(left_expr, ctx, left_is_lref) {
                Expr::Identifier(String::new())
            } else {
                Expr::IntLiteral(0, Type::Int)
            };
            let args = [left_arg, right.clone()];
            let call = OperatorCall {
                op_name,
                left_ty: lty,
                right_ty: rty,
                call_args: Some(&args),
            };
            if self.emit_member_operator(&call, left, right, ctx, code)? {
                return Ok(true);
            }
            if self.emit_free_operator(&call, left, right, ctx, code)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Emits a call of an overloaded member operator.
    fn emit_member_operator(
        &mut self,
        call: &OperatorCall<'_>,
        left: Option<&Expr>,
        right: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let OperatorCall {
            op_name,
            left_ty: lty,
            right_ty: rty,
            call_args,
        } = *call;
        let clean_lty = lty.strip_const();
        if let Type::Struct(sname) = clean_lty
            && let Some((m_idx, sig)) = self.find_binary_member(sname, op_name, lty, rty, call_args)
        {
            // An exact free operator wins over a converting member (sema
            // ranked it higher); defer to emit_free_operator then.
            if !self.member_right_exact(&sig, rty)
                && self
                    .find_free_operator_sig(op_name, lty, rty, call_args)
                    .is_some_and(|found| self.free_binds_exactish(&found.1, lty, rty))
            {
                return Ok(false);
            }
            if let Some(left) = left {
                self.compile_lvalue_addr(left, ctx, code)?;
            }
            let param_ty = sig.param_types.get(1);
            self.compile_call_arg(right, param_ty, ctx, code)?;
            code.push(OP_CALL);
            write_u32(code, m_idx);
            self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Emits a call of an overloaded free operator.
    fn emit_free_operator(
        &mut self,
        call: &OperatorCall<'_>,
        left: Option<&Expr>,
        right: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        let OperatorCall {
            op_name,
            left_ty: lty,
            right_ty: rty,
            call_args,
        } = *call;
        let Some((f_idx, sig)) = self.find_free_operator_sig(op_name, lty, rty, call_args) else {
            return Ok(false);
        };
        let param_ty0 = sig.param_types.first();
        if let Some(left) = left {
            self.compile_call_arg(left, param_ty0, ctx, code)?;
        }
        let param_ty1 = sig.param_types.get(1);
        self.compile_call_arg(right, param_ty1, ctx, code)?;
        code.push(OP_CALL);
        write_u32(code, f_idx);
        self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
        Ok(true)
    }

    pub(in crate::codegen) fn emit_f64_binary_op(op: &BinaryOp, code: &mut Vec<u8>) {
        match op {
            BinaryOp::Add => code.push(OP_F64_ADD),
            BinaryOp::Sub => code.push(OP_F64_SUB),
            BinaryOp::Mul => code.push(OP_F64_MUL),
            BinaryOp::Div => code.push(OP_F64_DIV),
            BinaryOp::Eq => code.push(OP_F64_EQ),
            BinaryOp::Ne => code.push(OP_F64_NE),
            BinaryOp::Lt => code.push(OP_F64_LT),
            BinaryOp::Le => code.push(OP_F64_LE),
            BinaryOp::Gt => code.push(OP_F64_GT),
            BinaryOp::Ge => code.push(OP_F64_GE),
            _ => {}
        }
    }

    pub(in crate::codegen) fn emit_f32_binary_op(op: &BinaryOp, code: &mut Vec<u8>) {
        match op {
            BinaryOp::Add => code.push(OP_F32_ADD),
            BinaryOp::Sub => code.push(OP_F32_SUB),
            BinaryOp::Mul => code.push(OP_F32_MUL),
            BinaryOp::Div => code.push(OP_F32_DIV),
            BinaryOp::Eq => code.push(OP_F32_EQ),
            BinaryOp::Ne => code.push(OP_F32_NE),
            BinaryOp::Lt => code.push(OP_F32_LT),
            BinaryOp::Le => code.push(OP_F32_LE),
            BinaryOp::Gt => code.push(OP_F32_GT),
            BinaryOp::Ge => code.push(OP_F32_GE),
            _ => {}
        }
    }

    pub(in crate::codegen) fn emit_i64_binary_op(
        op: &BinaryOp,
        code: &mut Vec<u8>,
        is_unsigned: bool,
    ) {
        match op {
            BinaryOp::Add => code.push(OP_I64_ADD),
            BinaryOp::Sub => code.push(OP_I64_SUB),
            BinaryOp::Mul => code.push(OP_I64_MUL),
            BinaryOp::Div => code.push(if is_unsigned {
                OP_I64_DIV_U
            } else {
                OP_I64_DIV_S
            }),
            BinaryOp::Rem => code.push(if is_unsigned {
                OP_I64_REM_U
            } else {
                OP_I64_REM_S
            }),
            BinaryOp::BitAnd => code.push(OP_I64_AND),
            BinaryOp::BitOr => code.push(OP_I64_OR),
            BinaryOp::BitXor => code.push(OP_I64_XOR),
            BinaryOp::Shl => code.push(OP_I64_SHL),
            BinaryOp::Shr => code.push(if is_unsigned {
                OP_I64_SHR_U
            } else {
                OP_I64_SHR_S
            }),
            BinaryOp::Eq => code.push(OP_I64_EQ),
            BinaryOp::Ne => code.push(OP_I64_NE),
            BinaryOp::Lt => code.push(if is_unsigned {
                OP_I64_LT_U
            } else {
                OP_I64_LT_S
            }),
            BinaryOp::Le => code.push(if is_unsigned {
                OP_I64_LE_U
            } else {
                OP_I64_LE_S
            }),
            BinaryOp::Gt => code.push(if is_unsigned {
                OP_I64_GT_U
            } else {
                OP_I64_GT_S
            }),
            BinaryOp::Ge => code.push(if is_unsigned {
                OP_I64_GE_U
            } else {
                OP_I64_GE_S
            }),
            _ => {}
        }
    }

    pub(in crate::codegen) fn emit_i32_binary_op(
        op: &BinaryOp,
        code: &mut Vec<u8>,
        is_unsigned: bool,
    ) {
        match op {
            BinaryOp::Add => code.push(OP_I32_ADD),
            BinaryOp::Sub => code.push(OP_I32_SUB),
            BinaryOp::Mul => code.push(OP_I32_MUL),
            BinaryOp::Div => code.push(if is_unsigned {
                OP_I32_DIV_U
            } else {
                OP_I32_DIV_S
            }),
            BinaryOp::Rem => code.push(if is_unsigned {
                OP_I32_REM_U
            } else {
                OP_I32_REM_S
            }),
            BinaryOp::BitAnd => code.push(OP_I32_AND),
            BinaryOp::BitOr => code.push(OP_I32_OR),
            BinaryOp::BitXor => code.push(OP_I32_XOR),
            BinaryOp::Shl => code.push(OP_I32_SHL),
            BinaryOp::Shr => code.push(if is_unsigned {
                OP_I32_SHR_U
            } else {
                OP_I32_SHR_S
            }),
            BinaryOp::Eq => code.push(OP_I32_EQ),
            BinaryOp::Ne => code.push(OP_I32_NE),
            BinaryOp::Lt => code.push(if is_unsigned {
                OP_I32_LT_U
            } else {
                OP_I32_LT_S
            }),
            BinaryOp::Le => code.push(if is_unsigned {
                OP_I32_LE_U
            } else {
                OP_I32_LE_S
            }),
            BinaryOp::Gt => code.push(if is_unsigned {
                OP_I32_GT_U
            } else {
                OP_I32_GT_S
            }),
            BinaryOp::Ge => code.push(if is_unsigned {
                OP_I32_GE_U
            } else {
                OP_I32_GE_S
            }),
            BinaryOp::LogicalAnd => {
                code.push(OP_I32_AND);
            }
            BinaryOp::LogicalOr => {
                code.push(OP_I32_OR);
            }
            BinaryOp::Comma => {}
            BinaryOp::DotStar | BinaryOp::ArrowStar => {
                unimplemented!("pointer-to-member operations are handled separately")
            }
        }
    }
}
