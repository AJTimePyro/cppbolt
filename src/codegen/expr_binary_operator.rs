//! Lowering of overloaded binary operators.

use super::*;

/// One overloaded operator call.
pub(super) struct OperatorCall<'e> {
    /// The operator name, e.g. `operator+`.
    pub(super) op_name: &'e str,
    /// The type of the left operand.
    pub(super) left_ty: &'e Type,
    /// The type of the right operand.
    pub(super) right_ty: &'e Type,
    /// Operand expressions, used to rank reference parameters by value category.
    pub(super) call_args: Option<&'e [Expr]>,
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
    pub(super) fn recompile_step(
        &self,
        spine: &[(&BinaryOp, &Expr, &Expr)],
        base: &Expr,
        ctx: &FunctionContext,
    ) -> Option<usize> {
        let mut lty = self.get_expr_type(base, ctx);
        let mut lty_is_lref = self.get_expr_type_raw(base, ctx).is_lvalue_reference();
        let mut step = None;
        let mut prev: Option<(BinaryOp, Type, Type, bool, Type, bool)> = None;
        for index in (0..spine.len()).rev() {
            let (op, right, whole_left) = spine[index];
            let rty = self.get_expr_type(right, ctx);
            if let Some((pop, pl, pr, pstack, pres, plref)) = &prev {
                if pop == op && pl == &lty && pr == &rty {
                    if !*pstack {
                        step = Some(index);
                    }
                    lty = pres.clone();
                    lty_is_lref = *plref;
                    continue;
                }
            }
            let needs_args = matches!(lty.strip_const(), Type::Struct(_) | Type::Enum(_))
                || matches!(rty.strip_const(), Type::Struct(_) | Type::Enum(_));
            let score_args;
            let args_ref = if needs_args {
                let left_arg = if whole_left.is_lvalue() || lty_is_lref {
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
    pub(super) fn binary_operator_sig(
        &self,
        op_name: &str,
        lty: &Type,
        rty: &Type,
        args: Option<&[Expr]>,
    ) -> Option<(u32, FunctionSig)> {
        if let Type::Struct(sname) = lty.strip_const()
            && let Some(found) = self.find_method(sname, op_name, std::slice::from_ref(rty))
        {
            return Some(found);
        }
        self.find_free_operator_sig(op_name, lty, rty, args)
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
        self.find_function_real(name, &arg_types, args)
            .or_else(|| self.find_function_real(&format!("std::{}", name), &arg_types, args))
            .or_else(|| self.find_adl_friend_operator(name, &arg_types, args))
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

    pub(super) fn emit_overloaded_binary_node(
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
            let left_arg = if left_expr.is_lvalue() || left_is_lref {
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
            call_args: _,
        } = *call;
        let clean_lty = lty.strip_const();
        if let Type::Struct(sname) = clean_lty
            && let Some((m_idx, sig)) = self.find_method(sname, op_name, std::slice::from_ref(rty))
        {
            if let Some(left) = left {
                self.compile_lvalue_addr(left, ctx, code)?;
            }
            let param_ty = sig.param_types.get(1);
            let is_r = param_ty.map(|p| p.is_reference()).unwrap_or(false);
            if is_r {
                self.compile_lvalue_addr(right, ctx, code)?;
            } else {
                self.compile_expr(right, ctx, code)?;
                if let Some(pty) = param_ty {
                    self.emit_conversion(rty, pty, code);
                }
            }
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
        let is_r0 = param_ty0.map(|p| p.is_reference()).unwrap_or(false);
        if let Some(left) = left {
            if matches!(left, Expr::Binary { .. }) {
                // A recompiled chain prefix goes through the normal call
                // argument path so user-defined conversions are applied.
                self.compile_call_arg(left, param_ty0, ctx, code)?;
            } else if is_r0 {
                self.compile_lvalue_addr(left, ctx, code)?;
            } else {
                self.compile_expr(left, ctx, code)?;
                if let Some(pty) = param_ty0 {
                    self.emit_conversion(lty, pty, code);
                }
            }
        }
        let param_ty1 = sig.param_types.get(1);
        let is_r1 = param_ty1.map(|p| p.is_reference()).unwrap_or(false);
        if is_r1 {
            self.compile_lvalue_addr(right, ctx, code)?;
        } else {
            self.compile_expr(right, ctx, code)?;
            if let Some(pty) = param_ty1 {
                self.emit_conversion(rty, pty, code);
            }
        }
        code.push(OP_CALL);
        write_u32(code, f_idx);
        self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
        Ok(true)
    }

    pub(super) fn emit_f64_binary_op(op: &BinaryOp, code: &mut Vec<u8>) {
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

    pub(super) fn emit_f32_binary_op(op: &BinaryOp, code: &mut Vec<u8>) {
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

    pub(super) fn emit_i64_binary_op(op: &BinaryOp, code: &mut Vec<u8>, is_unsigned: bool) {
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

    pub(super) fn emit_i32_binary_op(op: &BinaryOp, code: &mut Vec<u8>, is_unsigned: bool) {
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
