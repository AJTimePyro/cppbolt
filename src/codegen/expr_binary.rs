use super::*;

impl<'a> Codegen<'a> {
    pub(super) fn compile_logical_and(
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

    pub(super) fn compile_logical_or(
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

    pub(super) fn compile_binary(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::Binary { .. } = expr else {
            return Err(self.internal_error("unexpected expression kind"));
        };

        // Walk the left-associative spine iteratively. The leftmost operand is
        // compiled once; later operands consume the previous result that is
        // already on the stack. An overloaded step may need to convert its left
        // operand to the declared parameter type. In that case the step compiles
        // its left subtree as a call argument, and the previous step is skipped
        // so no operator call runs twice.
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
        // At most one step recompiles the prefix below it; the steps under it
        // are skipped because the recompiled expression covers them.
        let recompile_at = self.recompile_step(&spine, base, ctx);

        let mut lty = self.get_expr_type(base, ctx);
        let mut lty_is_lref = self.get_expr_type_raw(base, ctx).is_lvalue_reference();
        let mut prev: Option<(BinaryOp, Type, Type, Type, bool)> = None;
        for index in (0..spine.len()).rev() {
            let (op, right, whole_left) = spine[index];
            let rty = self.get_expr_type(right, ctx);
            let (next_result, next_lref) = if let Some((pop, pl, pr, pres, plref)) = &prev {
                if pop == op && pl == &lty && pr == &rty {
                    (pres.clone(), *plref)
                } else {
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
                    let raw = self.binary_result_type(op, &lty, &rty, args_ref);
                    let res = raw.strip_reference().clone();
                    let is_lref = raw.is_lvalue_reference();
                    prev = Some((*op, lty.clone(), rty.clone(), res.clone(), is_lref));
                    (res, is_lref)
                }
            } else {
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
                let raw = self.binary_result_type(op, &lty, &rty, args_ref);
                let res = raw.strip_reference().clone();
                let is_lref = raw.is_lvalue_reference();
                prev = Some((*op, lty.clone(), rty.clone(), res.clone(), is_lref));
                (res, is_lref)
            };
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
        let is_double = *common_ty == Type::Double;
        let is_fp = matches!(common_ty, Type::Float | Type::Double);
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

    pub(super) fn emit_binary_op(op: &BinaryOp, common_ty: &Type, code: &mut Vec<u8>) {
        if *common_ty == Type::Double {
            Self::emit_f64_binary_op(op, code);
        } else if matches!(common_ty, Type::Float) {
            Self::emit_f32_binary_op(op, code);
        } else if matches!(common_ty, Type::LongLong | Type::UnsignedLongLong) {
            Self::emit_i64_binary_op(op, code, !common_ty.is_signed());
        } else {
            Self::emit_i32_binary_op(op, code, !common_ty.is_signed());
        }
    }

    fn emit_f64_binary_op(op: &BinaryOp, code: &mut Vec<u8>) {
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

    fn emit_f32_binary_op(op: &BinaryOp, code: &mut Vec<u8>) {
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

    fn emit_i64_binary_op(op: &BinaryOp, code: &mut Vec<u8>, is_unsigned: bool) {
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

    fn emit_i32_binary_op(op: &BinaryOp, code: &mut Vec<u8>, is_unsigned: bool) {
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
