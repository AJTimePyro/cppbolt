use super::emit_context::{
    ArrayNewSetup, ArrayPlacement, PLACE_NONALLOCATING, PLACE_NONE, PLACE_NOTHROW, PLACE_USER,
};
use super::*;

impl<'a> Codegen<'a> {
    pub(super) fn compile_array_new(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::New {
            ty,
            args,
            array_size,
            placement,
            is_global,
            ..
        } = expr
        else {
            return Err(self.internal_error("unexpected expression kind"));
        };
        let elem_size = i32::try_from(ty.size_of(&self.sema.struct_sizes))
            .map_err(|_| self.internal_error("array element is too large"))?;
        if elem_size <= 0 {
            return Err(self.internal_error("array element has no size"));
        }
        let placement_types: Vec<Type> = placement
            .iter()
            .map(|p| self.get_expr_type(p, ctx))
            .collect();
        let (place_kind, nothrow, nonallocating) =
            self.classify_array_placement(ty, *is_global, placement, &placement_types)?;
        let has_struct = if let Type::Struct(sname) = ty.strip_const() {
            Some(sname.clone())
        } else {
            None
        };

        let align = ty.align_of(&self.sema.struct_aligns) as i32;
        let header = if nonallocating {
            0
        } else {
            Self::array_header(align as usize)
        };
        let input = ArrayNewSetup {
            elem_size,
            align,
            header,
            place_kind,
            nothrow,
            nonallocating,
            is_global: *is_global,
        };
        let placement = ArrayPlacement {
            exprs: placement,
            types: &placement_types,
            array_size: array_size.as_deref(),
        };
        let slots = self.emit_array_new_setup(ty, input, placement, ctx, code)?;
        match has_struct {
            Some(sname) => self.compile_array_new_struct(&sname, slots, args, ctx, code)?,
            None => self.compile_array_new_plain(ty, slots, args, ctx, code)?,
        }
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        Ok(())
    }

    fn compile_array_new_struct(
        &mut self,
        sname: &str,
        slots: ArraySlots,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ArraySlots {
            header,
            base_slot,
            idx_slot,
            ..
        } = slots;
        self.emit_array_struct_alloc(&slots, ctx, code)?;
        if slots.nothrow {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_IF);
            code.push(0x40);
        }
        let user_slot = ctx.alloc_frame(4, 4)?;
        Self::emit_slot_store(user_slot, ctx.fp_local, ctx.scratch1, code);
        // Elements constructed so far, used by the constructor-failure guard.
        Self::emit_slot_store(idx_slot, ctx.fp_local, ctx.scratch2, code);

        let guarded = self.find_constructor(sname, &[]).is_some() || !args.is_empty();
        if guarded {
            self.emit_array_ctor_guard_open(code);
        }
        self.emit_array_arg_constructors(sname, &slots, (args, user_slot), ctx, code)?;

        let ctor_idx = self.find_constructor(sname, &[]);
        let v_tables = self.vtable_installs(sname);
        if ctor_idx.is_some() || !v_tables.is_empty() || args.is_empty() {
            self.emit_array_element_loop(
                ArrayLoop {
                    sname: sname.to_string(),
                    v_tables,
                    slots,
                    start_idx: args.len() as i32,
                    user_slot,
                },
                ctx,
                code,
            )?;
        }
        if guarded {
            self.emit_array_ctor_guard_close(sname, &slots, user_slot, ctx, code);
        }
        if slots.nothrow {
            code.push(OP_END);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_IF);
            code.push(0x40);
            self.emit_array_reload_user_ptr(base_slot, header, ctx, code);
            code.push(OP_END);
        } else {
            self.emit_array_reload_user_ptr(base_slot, header, ctx, code);
        }
        Ok(())
    }

    fn emit_array_struct_alloc(
        &mut self,
        slots: &ArraySlots,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ArraySlots {
            count_slot,
            base_slot,
            size_slot,
            place_kind,
            header,
            ..
        } = *slots;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch_i64);
        code.push(OP_I32_WRAP_I64);
        code.push(OP_I32_CONST);
        write_i32(code, header);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2);
        Self::emit_slot_store(size_slot, ctx.fp_local, ctx.scratch2, code);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        self.emit_array_alloc_call(*slots, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        if place_kind == PLACE_NONE {
            self.emit_new_null_check(code, ctx.scratch1, ctx)?;
        }
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, base_slot);

        if place_kind != PLACE_NONALLOCATING {
            if slots.nothrow {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.scratch1);
                code.push(OP_IF);
                code.push(0x40);
            }
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, count_slot);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, 0);
            if slots.nothrow {
                code.push(OP_END);
            }
        }

        if slots.nothrow {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_IF);
            code.push(0x40);
        }
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_CONST);
        write_i32(code, header);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        if slots.nothrow {
            code.push(OP_END);
        }
        Ok(())
    }

    pub(super) fn emit_array_elem_ptr(
        &self,
        user_slot: u32,
        elem_size: i32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, user_slot);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.ret_temp_i32);
        code.push(OP_I32_CONST);
        write_i32(code, elem_size);
        code.push(OP_I32_MUL);
        code.push(OP_I32_ADD);
    }

    fn emit_array_reload_user_ptr(
        &self,
        base_slot: u32,
        header: i32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, base_slot);
        code.push(OP_I32_CONST);
        write_i32(code, header);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
    }

    fn compile_array_new_plain(
        &mut self,
        ty: &Type,
        slots: ArraySlots,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ArraySlots {
            elem_size,
            base_slot,
            nothrow,
            ..
        } = slots;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch_i64);
        code.push(OP_I32_WRAP_I64);
        self.emit_array_alloc_call(slots, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        if slots.place_kind == PLACE_NONE {
            self.emit_new_null_check(code, ctx.scratch1, ctx)?;
        }

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, base_slot);

        if nothrow {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_IF);
            code.push(0x40);
        }
        for (i, arg) in args.iter().enumerate() {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, base_slot);
            code.push(OP_I32_CONST);
            write_i32(code, (i as i32) * elem_size);
            code.push(OP_I32_ADD);

            let val_ty = self.get_expr_type(arg, ctx);
            self.compile_expr(arg, ctx, code)?;
            self.emit_conversion(&val_ty, ty, code);
            self.emit_store(ty, 0, code);
        }

        if !args.is_empty() {
            self.emit_array_plain_zero_loop(ty, &slots, args.len(), ctx, code);
        }
        if nothrow {
            code.push(OP_END);
        }

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, base_slot);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Ok(())
    }

    pub(super) fn classify_array_placement(
        &self,
        ty: &Type,
        is_global: bool,
        placement: &[Expr],
        placement_types: &[Type],
    ) -> Result<(u8, bool, bool), CompileError> {
        let nothrow = placement.len() == 1 && placement_types[0].to_c_type().contains("nothrow_t");
        let nonallocating = if placement.len() == 1 && !nothrow {
            let pty = placement_types[0].strip_const().strip_reference();
            let pointer_like = matches!(pty, Type::Pointer(_) | Type::Array(_, _));
            if pointer_like {
                let sig = self.sema.resolve_new_allocation_sig(
                    ty,
                    (true, is_global),
                    placement,
                    placement_types,
                    ExprPos::default(),
                )?;
                match sig {
                    None => true,
                    Some(s) => {
                        s.param_types.len() == 2
                            && !s.is_static
                            && matches!(
                                s.param_types[1].strip_const().strip_reference(),
                                Type::Pointer(inner) if matches!(**inner, Type::Void)
                            )
                    }
                }
            } else {
                false
            }
        } else {
            false
        };
        let kind = if nonallocating {
            PLACE_NONALLOCATING
        } else if nothrow {
            PLACE_NOTHROW
        } else if !placement.is_empty() {
            PLACE_USER
        } else {
            PLACE_NONE
        };
        Ok((kind, nothrow, nonallocating))
    }
}
