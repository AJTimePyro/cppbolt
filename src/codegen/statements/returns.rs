use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// Lowers `return`, including out-of-band struct results and every
    /// destructor that must run before the epilogue.
    pub(in crate::codegen) fn compile_return(
        &mut self,
        stmt: &Stmt,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let StmtKind::Return(expr_opt, constructor) = &stmt.kind else {
            return Err(self.internal_error("unexpected statement kind"));
        };

        if let Some(expr) = expr_opt {
            if let Some(constructor) = constructor {
                self.compile_return_converted_struct(expr, constructor, ctx, code)?;
            } else {
                self.compile_return_value(expr, ctx, code)?;
            }
        }

        // Epilogue: Run destructors across all active scopes in reverse order
        for scope in ctx.scope_objects.iter().rev() {
            self.emit_dtor_for_scope(scope, ctx, code);
        }

        for slot in ctx.active_exception_slots.iter().rev() {
            Self::emit_slot_load(*slot, ctx.fp_local, code);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            self.emit_destroy_exception_if_not_rethrown(ctx.scratch1, ctx, code);
        }

        if ctx.is_main {
            // A return from main still destroys namespace-scope objects.
            self.emit_global_destructors(ctx.scratch1, code);
        }

        // An explicit return still destroys members and bases, like falling
        // off the end of a destructor body.
        if ctx.is_dtor
            && let Some(cls) = ctx.current_class.clone()
        {
            let func_name = ctx.current_func_name.clone();
            self.emit_member_destructors(&func_name, &cls, ctx.line, ctx.col, code)?;
        }
        self.emit_base_destructors(ctx, code);

        // Epilogue: restore stack pointer from the saved SP slot.
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_GLOBAL_SET);
        write_u32(code, 0);

        if expr_opt.is_some() {
            self.emit_return_value_load(ctx, code);
        }

        code.push(OP_RETURN);

        Ok(())
    }

    fn compile_return_value(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let synthetic;
        let expr = match expr {
            Expr::InitializerList { elements, pos } => {
                synthetic = Expr::TypedInitList {
                    ty: ctx.return_type.strip_reference().strip_const().clone(),
                    elements: elements.clone(),
                    pos: *pos,
                };
                &synthetic
            }
            _ => expr,
        };
        let ty = self.get_expr_type(expr, ctx);
        if ctx.is_reference_return {
            self.compile_lvalue_addr(expr, ctx, code)?;
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.ret_temp_i32);
            self.emit_clean_temporaries(ctx, code);
            return Ok(());
        }
        if let Type::Struct(sname) = ty.strip_const() {
            return self.compile_return_struct(expr, sname, ctx, code);
        }
        self.compile_expr(expr, ctx, code)?;
        self.emit_conversion(&ty, &ctx.return_type, code);
        if let Some(local) = return_local(&ctx.return_type, ctx) {
            code.push(OP_LOCAL_SET);
            write_u32(code, local);
        }
        self.emit_clean_temporaries(ctx, code);
        Ok(())
    }

    /// Structs are returned out of band: the result buffer is heap-allocated
    /// and its address is the Wasm return value.
    fn compile_return_converted_struct(
        &mut self,
        expr: &Expr,
        constructor: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let (Expr::Call { args, .. }, Type::Struct(sname)) = (expr, ctx.return_type.strip_const())
        else {
            return Err(self.internal_error("invalid converting return"));
        };
        let Some(&size) = self.sema.struct_sizes.get(sname) else {
            return Err(self.internal_error("missing return struct layout"));
        };
        let Some(&idx) = self.func_indices.get(constructor) else {
            return Err(self.internal_error("missing converting constructor"));
        };
        let sig = self
            .find_sig_by_mangled(constructor)
            .ok_or_else(|| self.internal_error("missing converting constructor signature"))?;
        let vtables = self.vtable_installs(sname);
        let slot = ctx.alloc_frame(4, 4)?;
        code.push(OP_I32_CONST);
        write_i32(code, size as i32);
        code.push(OP_CALL);
        write_u32(code, self.func_indices["malloc"]);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.ret_temp_i32);
        Self::emit_slot_store(slot, ctx.fp_local, ctx.ret_temp_i32, code);
        self.emit_vtable_stores(&vtables, code, |code| {
            Self::emit_slot_load(slot, ctx.fp_local, code);
        });
        Self::emit_slot_load(slot, ctx.fp_local, code);
        self.compile_call_arguments_and_deactivate_byval(args, &sig.param_types, 1, ctx, code)?;
        code.push(OP_CALL);
        write_u32(code, idx);
        Self::emit_slot_load(slot, ctx.fp_local, code);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.ret_temp_i32);
        self.emit_clean_temporaries(ctx, code);
        Ok(())
    }

    fn compile_return_struct(
        &mut self,
        expr: &Expr,
        sname: &str,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let size = self
            .sema
            .struct_sizes
            .get(sname)
            .copied()
            .ok_or_else(|| self.internal_error("missing struct layout"))?;
        let is_xvalue = self.is_expr_xvalue(expr, ctx);
        let is_aggregate = matches!(
            expr,
            Expr::InitializerList { .. } | Expr::TypedInitList { .. }
        );
        if self.return_needs_copy(expr, is_xvalue, ctx) || is_aggregate {
            self.emit_return_buffer_alloc(size, ctx, code);
            let ctor = if is_aggregate {
                self.emit_aggregate_return_source(expr, sname, size, ctx, code)?
            } else {
                self.compile_lvalue_addr(expr, ctx, code)?;
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch1);
                self.return_copy_constructor(expr, sname, is_xvalue, ctx)
            };
            self.emit_return_buffer_copy(sname, size, ctor, ctx, code)?;
            self.emit_clean_temporaries(ctx, code);
            return Ok(());
        }
        self.compile_expr(expr, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.ret_temp_i32);
        if let Some(pos) = ctx
            .temp_objects
            .iter()
            .rposition(|(s, _, _, _)| QualifiedName::new(s).matches(QualifiedName::new(sname)))
        {
            let temp = ctx.temp_objects.remove(pos);
            if let Some(idx) = temp.3 {
                self.emit_mark_cleanup_inactive(idx, ctx, code);
            }
        }
        self.emit_clean_temporaries(ctx, code);
        Ok(())
    }

    fn emit_return_buffer_alloc(
        &mut self,
        size: usize,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_I32_CONST);
        write_i32(code, size as i32);
        code.push(OP_CALL);
        write_u32(code, self.func_indices["malloc"]);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.ret_temp_i32);
    }

    /// Initializes a frame local from an aggregate prvalue and leaves its
    /// address in `scratch1`, returning the constructor that moves it into the
    /// result buffer. Going through the local initializer keeps in-place
    /// member construction (including non-movable members) working.
    fn emit_aggregate_return_source(
        &mut self,
        expr: &Expr,
        sname: &str,
        size: usize,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<Option<u32>, CompileError> {
        let align = self.sema.struct_layouts[sname].align as u32;
        let size = u32::try_from(size).map_err(|_| self.internal_error("object is too large"))?;
        let offset = ctx.alloc_frame(size, align)?;
        self.compile_aggregate_local(&Type::Struct(sname.to_string()), expr, offset, ctx, code)?;
        // The local is a real object: destroy it after the copy, and on unwind.
        let clean_idx = if let Some(dtor_idx) = self.lookup_struct_dtor(sname) {
            Some(ctx.register_cleanup(dtor_idx, offset, false)?)
        } else {
            None
        };
        if let Some(scope) = ctx.scope_objects.last_mut() {
            scope.push((
                format!("<return {sname}>"),
                Type::Struct(sname.to_string()),
                offset,
                clean_idx,
            ));
        }
        if let Some(idx) = clean_idx {
            self.emit_mark_cleanup_active(idx, ctx, code);
        }
        self.emit_local_address(offset, ctx, code);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Ok(self
            .find_move_constructor(sname, true)
            .or_else(|| self.find_copy_constructor(sname, false)))
    }

    fn return_copy_constructor(
        &mut self,
        expr: &Expr,
        sname: &str,
        is_xvalue: bool,
        ctx: &FunctionContext,
    ) -> Option<u32> {
        let expr_ty = self.get_expr_type(expr, ctx);
        let raw_ty = self.get_expr_type_raw(expr, ctx);
        let is_const = expr_ty.strip_reference().is_const();
        let is_local_var = if let Expr::Identifier(name) = expr {
            ctx.var_offsets.contains_key(name) && !raw_ty.is_reference() && !is_const
        } else {
            false
        };
        if is_xvalue || is_local_var {
            self.find_move_constructor(sname, true)
                .or_else(|| self.find_copy_constructor(sname, is_const))
        } else {
            self.find_copy_constructor(sname, is_const)
        }
    }

    fn emit_return_buffer_copy(
        &mut self,
        sname: &str,
        size: usize,
        ctor: Option<u32>,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some(ctor_idx) = ctor {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.ret_temp_i32);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_CALL);
            write_u32(code, ctor_idx);
        } else if !self.sema.is_move_only_struct(sname) {
            crate::codegen::objects::cleanup::emit_struct_byte_copy(
                size,
                0,
                crate::codegen::objects::cleanup::ByteCopyAddr::Local(ctx.ret_temp_i32),
                crate::codegen::objects::cleanup::ByteCopyAddr::Local(ctx.scratch1),
                code,
            );
        } else {
            return Err(self.internal_error("cannot copy move-only struct on return"));
        }
        Ok(())
    }

    /// Whether the returned struct must be copied into the result buffer
    /// rather than handed off. A ternary's value is a prvalue, but a selected
    /// branch may be an lvalue, so its address cannot be returned as-is.
    fn return_needs_copy(&self, expr: &Expr, is_xvalue: bool, ctx: &FunctionContext) -> bool {
        self.is_struct_lvalue(expr, ctx) || is_xvalue || matches!(expr, Expr::Ternary { .. })
    }

    fn emit_return_value_load(&mut self, ctx: &mut FunctionContext, code: &mut Vec<u8>) {
        if ctx.is_reference_return {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.ret_temp_i32);
        } else if let Some(local) = return_local(&ctx.return_type, ctx) {
            code.push(OP_LOCAL_GET);
            write_u32(code, local);
        }
    }
}

/// The frame local that holds a return value of `ty`.
///
/// Reference returns use `ret_temp_i32` directly and are handled by the caller.
pub(in crate::codegen) fn return_local(ty: &Type, ctx: &FunctionContext) -> Option<u32> {
    match ty.strip_const() {
        Type::Void => None,
        Type::LongLong | Type::UnsignedLongLong => Some(ctx.ret_temp_i64),
        Type::MemberPointer { member_type, .. }
            if matches!(member_type.strip_const(), Type::Function { .. }) =>
        {
            Some(ctx.ret_temp_i64)
        }
        Type::Double | Type::LongDouble => Some(ctx.ret_temp_f64),
        Type::Float => Some(ctx.scratch_f32),
        _ => Some(ctx.ret_temp_i32),
    }
}
