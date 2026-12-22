use super::BinaryTypes;
use crate::codegen::*;

struct BinaryStep<'a> {
    op: &'a BinaryOp,
    lty: &'a Type,
    rty: &'a Type,
    whole_left: &'a Expr,
    right: &'a Expr,
    lty_is_lref: bool,
}

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_logical_and(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::Binary {
            op: BinaryOp::LogicalAnd,
            left,
            right,
            ..
        } = expr
        else {
            return Err(self.internal_error("unexpected expression kind"));
        };

        self.compile_cond(left, ctx, code)?;
        code.push(OP_IF);
        code.push(TYPE_I32);
        self.compile_cond(right, ctx, code)?;
        code.push(OP_I32_EQZ);
        code.push(OP_I32_EQZ);
        code.push(OP_ELSE);
        code.push(OP_I32_CONST);
        write_i32(code, 0);
        code.push(OP_END);

        Ok(())
    }

    pub(in crate::codegen) fn compile_logical_or(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::Binary {
            op: BinaryOp::LogicalOr,
            left,
            right,
            ..
        } = expr
        else {
            return Err(self.internal_error("unexpected expression kind"));
        };

        self.compile_cond(left, ctx, code)?;
        code.push(OP_IF);
        code.push(TYPE_I32);
        code.push(OP_I32_CONST);
        write_i32(code, 1);
        code.push(OP_ELSE);
        self.compile_cond(right, ctx, code)?;
        code.push(OP_I32_EQZ);
        code.push(OP_I32_EQZ);
        code.push(OP_END);

        Ok(())
    }

    pub(in crate::codegen) fn compile_binary(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::Binary { .. } = expr else {
            return Err(self.internal_error("unexpected expression kind"));
        };
        let mut spine: Vec<(&BinaryOp, &Expr, &Expr)> = Vec::new();
        let mut cur = expr;
        while let Expr::Binary {
            op, left, right, ..
        } = cur
        {
            if matches!(
                op,
                BinaryOp::LogicalAnd
                    | BinaryOp::LogicalOr
                    | BinaryOp::DotStar
                    | BinaryOp::ArrowStar
            ) {
                break;
            }
            spine.push((op, right, left));
            cur = left;
        }
        let base = cur;
        let recompile_at = self.recompile_step(&spine, base, ctx);
        self.emit_binary_spine(&spine, base, recompile_at, ctx, code)
    }

    fn binary_step_result(
        &mut self,
        step: BinaryStep<'_>,
        prev: &mut Option<(BinaryOp, Type, Type, bool, bool, Type, bool)>,
    ) -> (Type, bool) {
        let left_lval = step.whole_left.is_lvalue() || step.lty_is_lref;
        let right_lval = step.right.is_lvalue();
        if let Some((pop, pl, pr, pl_lval, pr_lval, pres, plref)) = prev
            && pop == step.op
            && pl == step.lty
            && pr == step.rty
            && *pl_lval == left_lval
            && *pr_lval == right_lval
        {
            return (pres.clone(), *plref);
        }
        let needs_args = matches!(step.lty.strip_const(), Type::Struct(_) | Type::Enum(_))
            || matches!(step.rty.strip_const(), Type::Struct(_) | Type::Enum(_));
        let score_args;
        let args_ref = if needs_args {
            score_args = self.binary_score_args(step.whole_left, step.right, step.lty_is_lref);
            Some(score_args.as_slice())
        } else {
            None
        };
        let raw = self.binary_result_type(step.op, step.lty, step.rty, args_ref);
        let res = raw.strip_reference().clone();
        let is_lref = raw.is_lvalue_reference();
        *prev = Some((
            *step.op,
            step.lty.clone(),
            step.rty.clone(),
            left_lval,
            right_lval,
            res.clone(),
            is_lref,
        ));
        (res, is_lref)
    }

    fn binary_score_args(&self, whole_left: &Expr, right: &Expr, lty_is_lref: bool) -> [Expr; 2] {
        let left_arg = if whole_left.is_lvalue() || lty_is_lref {
            Expr::Identifier(String::new())
        } else {
            Expr::IntLiteral(0, Type::Int)
        };
        [left_arg, right.clone()]
    }

    fn emit_binary_spine(
        &mut self,
        spine: &[(&BinaryOp, &Expr, &Expr)],
        base: &Expr,
        recompile_at: Option<usize>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let mut lty = self.get_expr_type(base, ctx);
        let mut lty_is_lref = self.get_expr_type_raw(base, ctx).is_lvalue_reference();
        let mut prev = None;
        for index in (0..spine.len()).rev() {
            let (op, right, whole_left) = spine[index];
            let rty = self.get_expr_type(right, ctx);
            let (next_result, next_lref) = self.binary_step_result(
                BinaryStep {
                    op,
                    lty: &lty,
                    rty: &rty,
                    whole_left,
                    right,
                    lty_is_lref,
                },
                &mut prev,
            );
            if recompile_at.is_some_and(|step| index > step) {
                lty = next_result;
                lty_is_lref = next_lref;
                continue;
            }
            let left = if index + 1 == spine.len() {
                Some(base)
            } else if recompile_at == Some(index) {
                Some(whole_left)
            } else {
                None
            };
            self.emit_binary_node(
                BinaryTypes {
                    op,
                    left_ty: &lty,
                    right_ty: &rty,
                    left_expr: whole_left,
                    left_is_lref: lty_is_lref,
                },
                left,
                right,
                ctx,
                code,
            )?;
            lty = next_result;
            lty_is_lref = next_lref;
        }
        Ok(())
    }

    /// Rejects a class operand that resolved to no operator: a class object
    /// must never be lowered through the builtin scalar paths.
    fn check_class_operand_operator(
        &self,
        op: &BinaryOp,
        lty: &Type,
        rty: &Type,
    ) -> Result<(), CompileError> {
        let class_operand = match (
            lty.strip_reference().strip_const(),
            rty.strip_reference().strip_const(),
        ) {
            (Type::Struct(s), _) => Some(s.as_str()),
            (_, Type::Struct(s)) => Some(s.as_str()),
            _ => None,
        };
        if let Some(sname) = class_operand
            && let Some(op_str) = op.op_name()
            && !self
                .sema
                .operator_template_declared_for_class(sname, op_str)
        {
            return Err(self.internal_error("no matching operator for class operands"));
        }
        Ok(())
    }

    fn emit_binary_node(
        &mut self,
        types: BinaryTypes<'_>,
        left: Option<&Expr>,
        right: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let BinaryTypes {
            op,
            left_ty: lty,
            right_ty: rty,
            left_expr: _,
            left_is_lref: _,
        } = types;
        let pointer_diff_elem = self.pointer_difference_element(op, lty, rty)?;
        if self.emit_overloaded_binary_node(types, left, right, ctx, code)? {
            return Ok(());
        }
        if *op == BinaryOp::Comma {
            return self.emit_comma_node(lty, left, right, ctx, code);
        }
        self.check_class_operand_operator(op, lty, rty)?;
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
            && (matches!(lty.strip_const(), Type::MemberPointer { .. })
                || matches!(rty.strip_const(), Type::MemberPointer { .. }))
        {
            return self.compile_member_pointer_eq_ne(
                MemberPointerCmp {
                    op,
                    lty,
                    rty,
                    left,
                    right,
                },
                ctx,
                code,
            );
        }
        let lraw = lty.strip_const();
        let rraw = rty.strip_const();
        let is_shift = matches!(op, BinaryOp::Shl | BinaryOp::Shr);
        let pointer_arithmetic = matches!(op, BinaryOp::Add | BinaryOp::Sub)
            && (((lty.is_pointer() || lty.is_array()) && rty.is_integer())
                || (*op == BinaryOp::Add
                    && (rty.is_pointer() || rty.is_array())
                    && lty.is_integer()));
        let common_ty = if pointer_arithmetic
            || ((lty.is_pointer() || lty.is_array()) && (rty.is_pointer() || rty.is_array()))
        {
            Type::UnsignedInt
        } else if is_shift {
            promote_integer(lraw)
        } else {
            arithmetic_common_type(lraw, rraw)
        };
        if let Some(left) = left {
            self.compile_expr(left, ctx, code)?;
        }
        Self::emit_operand_conversion(lraw, &common_ty, code);
        self.compile_expr(right, ctx, code)?;
        Self::emit_operand_conversion(rraw, &common_ty, code);
        self.emit_pointer_arithmetic_scaling(op, lty, rty, ctx, code);

        Self::emit_binary_op(op, &common_ty, code);
        if let Some(elem_size) = pointer_diff_elem
            && elem_size > 1
        {
            code.push(OP_I32_CONST);
            write_i32(code, elem_size);
            code.push(OP_I32_DIV_S);
        }

        Ok(())
    }

    fn emit_comma_node(
        &mut self,
        lty: &Type,
        left: Option<&Expr>,
        right: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some(left_expr) = left {
            self.compile_expr(left_expr, ctx, code)?;
        }
        if *lty != Type::Void {
            code.push(OP_DROP);
        }
        self.compile_expr(right, ctx, code)
    }

    fn emit_pointer_arithmetic_scaling(
        &mut self,
        op: &BinaryOp,
        lty: &Type,
        rty: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        if (lty.is_pointer() || lty.is_array())
            && rty.is_integer()
            && (op == &BinaryOp::Add || op == &BinaryOp::Sub)
        {
            let esize = lty
                .deref_type()
                .map(|d| d.size_of(&self.sema.struct_sizes))
                .unwrap_or(4)
                .max(1) as i32;
            code.push(OP_I32_CONST);
            write_i32(code, esize);
            code.push(OP_I32_MUL);
        } else if (rty.is_pointer() || rty.is_array()) && lty.is_integer() && op == &BinaryOp::Add {
            let esize = rty
                .deref_type()
                .map(|d| d.size_of(&self.sema.struct_sizes))
                .unwrap_or(4)
                .max(1) as i32;
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_CONST);
            write_i32(code, esize);
            code.push(OP_I32_MUL);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
        }
    }

    fn pointer_difference_element(
        &self,
        op: &BinaryOp,
        lty: &Type,
        rty: &Type,
    ) -> Result<Option<i32>, CompileError> {
        if *op == BinaryOp::Sub && lty.decay_array().is_pointer() && rty.decay_array().is_pointer()
        {
            let size = lty
                .decay_array()
                .deref_type()
                .map(|inner| inner.size_of(&self.sema.struct_sizes))
                .unwrap_or(1)
                .max(1);
            Ok(Some(i32::try_from(size).map_err(|_| {
                self.internal_error("pointer element is too large")
            })?))
        } else {
            Ok(None)
        }
    }

    fn emit_operand_conversion(raw: &Type, common_ty: &Type, code: &mut Vec<u8>) {
        let is_double = matches!(common_ty, Type::Double | Type::LongDouble);
        let is_fp = matches!(common_ty, Type::Float | Type::Double | Type::LongDouble);
        let is_i64 = matches!(common_ty, Type::LongLong | Type::UnsignedLongLong);
        if is_double {
            if matches!(raw, Type::Float) {
                code.push(OP_F64_PROMOTE_F32);
            } else if matches!(raw, Type::LongLong | Type::UnsignedLongLong) {
                code.push(if raw.is_signed() {
                    OP_F64_CONVERT_I64_S
                } else {
                    OP_F64_CONVERT_I64_U
                });
            } else if raw.is_integer() {
                code.push(if raw.is_signed() {
                    OP_F64_CONVERT_I32_S
                } else {
                    OP_F64_CONVERT_I32_U
                });
            }
        } else if is_fp {
            if matches!(raw, Type::LongLong | Type::UnsignedLongLong) {
                code.push(if raw.is_signed() {
                    OP_F32_CONVERT_I64_S
                } else {
                    OP_F32_CONVERT_I64_U
                });
            } else if raw.is_integer() {
                code.push(if raw.is_signed() {
                    OP_F32_CONVERT_I32_S
                } else {
                    OP_F32_CONVERT_I32_U
                });
            }
        } else if is_i64 {
            if !matches!(raw, Type::LongLong | Type::UnsignedLongLong) {
                code.push(if raw.is_signed() {
                    OP_I64_EXTEND_I32_S
                } else {
                    OP_I64_EXTEND_I32_U
                });
            }
        } else if matches!(raw, Type::LongLong | Type::UnsignedLongLong) {
            code.push(OP_I32_WRAP_I64);
        }
    }

    pub(in crate::codegen) fn emit_binary_op(op: &BinaryOp, common_ty: &Type, code: &mut Vec<u8>) {
        if matches!(common_ty, Type::Double | Type::LongDouble) {
            Self::emit_f64_binary_op(op, code);
        } else if matches!(common_ty, Type::Float) {
            Self::emit_f32_binary_op(op, code);
        } else if matches!(common_ty, Type::LongLong | Type::UnsignedLongLong) {
            Self::emit_i64_binary_op(op, code, !common_ty.is_signed());
        } else {
            Self::emit_i32_binary_op(op, code, !common_ty.is_signed());
        }
    }
}
