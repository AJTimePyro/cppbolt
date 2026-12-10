use super::frame::frame_too_large;
use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_function(
        &mut self,
        f: &FunctionDecl,
        body: &Stmt,
        class_name: Option<String>,
    ) -> Result<FuncBody, CompileError> {
        let mut code = Vec::new();
        let max_catch = super::frame::max_catch_depth(body, 0);
        let (locals, mut ctx) = Self::function_context(f, class_name.as_deref(), max_catch);
        self.current_scratch1.set(ctx.scratch1);
        self.current_scratch_i64.set(ctx.scratch_i64);

        Self::emit_prologue(&mut ctx, &mut code);

        if ctx.is_main {
            self.compile_global_initializers(&mut ctx, &mut code)?;
        }

        let needs_unwind = class_name.is_some()
            || ctx.is_main
            || f.qualifiers.is_noexcept
            || f.params
                .iter()
                .any(|p| matches!(p.ty.strip_const(), Type::Struct(_)))
            || crate::codegen::exceptions::unwind::stmt_can_throw_or_call(body);

        if needs_unwind {
            Self::emit_unwind_enter(&mut code);
        }

        self.bind_parameters(f, &mut ctx, &mut code)?;
        self.compile_function_body(f, body, class_name.as_deref(), &mut ctx, &mut code)?;

        // Destroy locals still live in the body's root scope.
        let root_objs = ctx.scope_objects.pop().unwrap_or_default();
        self.emit_dtor_for_scope(&root_objs, &ctx, &mut code);

        if let Some(ref cls) = class_name {
            self.emit_member_destructors(&f.name, cls, f.line, f.col, &mut code)?;
            self.emit_base_destructors(&ctx, &mut code);
        }

        if ctx.is_main {
            self.emit_global_destructors(ctx.scratch1, &mut code);
        }

        if let Some(ref cls) = class_name
            && Self::is_constructor_name(&f.name, cls)
        {
            code.push(OP_I64_CONST);
            crate::wasm::write_i64(&mut code, 0);
            code.push(OP_LOCAL_SET);
            write_u32(&mut code, ctx.cleanup_mask_local);
            for &off in &ctx.cleanup_mask_extra_offsets {
                code.push(OP_LOCAL_GET);
                write_u32(&mut code, ctx.fp_local);
                code.push(OP_I64_CONST);
                crate::wasm::write_i64(&mut code, 0);
                code.push(OP_I64_STORE);
                write_u32(&mut code, 3);
                write_u32(&mut code, off);
            }
        }

        if needs_unwind {
            self.emit_unwind_exit(f.qualifiers.is_noexcept, &mut ctx, &mut code);
        }

        Self::emit_epilogue(f, &mut ctx, &mut code)?;
        Ok((locals, code))
    }

    /// Constructors initialize their bases and members as part of the guarded
    /// body when their function-try-block must cover those initializers.
    fn compile_function_body(
        &mut self,
        f: &FunctionDecl,
        body: &Stmt,
        class_name: Option<&str>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some(cls) = class_name {
            let is_ctor = Self::is_constructor_name(&f.name, cls);
            if is_ctor && matches!(body.kind, StmtKind::Try { .. }) {
                self.compile_constructor_function_try_block(f, cls, body, ctx, code)
            } else {
                self.compile_constructor_prologue(f, cls, ctx, code)?;
                self.compile_stmt(body, ctx, code)
            }
        } else {
            self.compile_stmt(body, ctx, code)
        }
    }

    fn emit_unwind_enter(code: &mut Vec<u8>) {
        code.push(OP_BLOCK);
        code.push(0x40);
        code.push(OP_BLOCK);
        code.push(TYPE_EXNREF);
        code.push(OP_TRY_TABLE);
        code.push(0x40);
        code.push(0x01);
        code.push(0x03); // catch_all_ref
        write_u32(code, 0);
    }

    fn emit_unwind_exit(&self, is_noexcept: bool, ctx: &mut FunctionContext, code: &mut Vec<u8>) {
        code.push(OP_BR);
        write_u32(code, 2);
        code.push(OP_END);
        code.push(OP_UNREACHABLE);
        code.push(OP_END);
        self.emit_function_unwind_handler(is_noexcept, ctx, code);
        code.push(OP_END);
    }

    fn emit_prologue(ctx: &mut FunctionContext, code: &mut Vec<u8>) {
        // Save the incoming SP, reserve the frame, then align the frame base.
        // The saved SP is stored at fp+0 so epilogues restore the exact caller SP.
        code.push(OP_GLOBAL_GET);
        write_u32(code, 0);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        ctx.emit_frame_size(code);
        code.push(OP_I32_SUB);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.fp_local);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        ctx.emit_frame_align_mask(code);
        code.push(OP_I32_AND);
        code.push(OP_I32_SUB);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.fp_local);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, 0);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_GLOBAL_SET);
        write_u32(code, 0);

        // Keep the reserved low page untouched: a frame that would cross it
        // traps instead of corrupting null-page storage.
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_CONST);
        write_i32(code, memory_layout::LOCAL_FRAME_GUARD);
        code.push(OP_I32_LT_S);
        code.push(OP_IF);
        code.push(0x40);
        code.push(OP_UNREACHABLE);
        code.push(OP_END);
        ctx.prologue_end = code.len();
    }

    fn bind_parameters(
        &mut self,
        f: &FunctionDecl,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // Copy parameter locals into the frame; the body addresses locals
        // relative to the frame pointer.
        for (i, p) in f.params.iter().enumerate() {
            let psize = u32::try_from(p.ty.size_of(&self.sema.struct_sizes))
                .map_err(|_| self.internal_error("parameter is too large"))?;
            let palign = u32::try_from(p.ty.align_of(&self.sema.struct_aligns))
                .unwrap_or(4)
                .max(4);
            let offset = ctx.alloc_frame(psize, palign)?;
            ctx.bind_param(p.name.clone(), offset, p.ty.clone());

            if let Type::Struct(sname) = p.ty.strip_const() {
                code.push(OP_LOCAL_GET);
                write_u32(code, i as u32);
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch1);
                self.emit_copy_struct(sname, offset, ctx, code)?;
                let clean_idx = if let Some(dtor_idx) = self.lookup_struct_dtor(sname) {
                    let idx = ctx.register_cleanup(dtor_idx, offset, false)?;
                    self.emit_mark_cleanup_active(idx, ctx, code);
                    Some(idx)
                } else {
                    None
                };
                let Some(scope) = ctx.scope_objects.last_mut() else {
                    return Err(self.internal_error("missing object scope"));
                };
                scope.push((p.name.clone(), p.ty.clone(), offset, clean_idx));
            } else {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                code.push(OP_LOCAL_GET);
                write_u32(code, i as u32);
                self.emit_store(&p.ty, offset, code);
            }
        }
        Ok(())
    }

    fn emit_epilogue(
        f: &FunctionDecl,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // Round the final frame to its maximum local alignment; all frame-size
        // placeholders are patched after this point.
        let frame_align = ctx.max_frame_align.max(16);
        let frame_size = ctx
            .next_local_offset
            .checked_add(frame_align - 1)
            .map(|size| size & !(frame_align - 1))
            .ok_or_else(|| frame_too_large(ctx.line, ctx.col))?;
        ctx.frame_size = i32::try_from(frame_size)
            .map_err(|_| crate::internal_error!(ctx.line, ctx.col, "frame too large"))?;

        // Epilogue: restore stack pointer from the saved SP slot.
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_GLOBAL_SET);
        write_u32(code, 0);

        if f.name == "main" {
            // Falling off the end of main returns 0 even if scratch locals
            // reused the return slot.
            code.push(OP_I32_CONST);
            write_i32(code, 0);
        } else if let Some(local) =
            crate::codegen::statements::returns::return_local(&f.return_type, ctx)
        {
            code.push(OP_LOCAL_GET);
            write_u32(code, local);
        }

        code.push(OP_END);
        ctx.insert_cleanup_mask_init(code);
        ctx.insert_temp_slot_init(code);
        ctx.patch_frame_sizes(code)?;
        Ok(())
    }

    pub(in crate::codegen) fn emit_register_global_dtor(
        &mut self,
        sname: &str,
        obj_offset: u32,
        code: &mut Vec<u8>,
    ) {
        let Some(&dtor_table_idx) = self.dtor_table_indices.get(sname) else {
            return;
        };
        let node_offset = (self.next_data_offset + 3) & !3;
        self.next_data_offset = node_offset + 12;

        // Node layout: [0]: dtor table idx, [4]: object ptr, [8]: next node ptr.
        for (field_off, val) in [(0, dtor_table_idx), (4, obj_offset)] {
            code.push(OP_I32_CONST);
            write_i32(code, node_offset as i32);
            code.push(OP_I32_CONST);
            write_i32(code, val as i32);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, field_off);
        }

        code.push(OP_I32_CONST);
        write_i32(code, node_offset as i32);
        code.push(OP_I32_CONST);
        write_i32(code, self.dtor_head_offset as i32);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, 8);

        code.push(OP_I32_CONST);
        write_i32(code, self.dtor_head_offset as i32);
        code.push(OP_I32_CONST);
        write_i32(code, node_offset as i32);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, 0);
    }

    pub(in crate::codegen) fn emit_global_destructors(&self, scratch: u32, code: &mut Vec<u8>) {
        // Destroy namespace-scope and initialized static-local objects in
        // reverse construction-completion order.
        if self.dtor_table_indices.is_empty() {
            return;
        }
        code.push(OP_BLOCK);
        code.push(0x40);
        code.push(OP_LOOP);
        code.push(0x40);

        code.push(OP_I32_CONST);
        write_i32(code, self.dtor_head_offset as i32);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_LOCAL_SET);
        write_u32(code, scratch);

        code.push(OP_LOCAL_GET);
        write_u32(code, scratch);
        code.push(OP_I32_EQZ);
        code.push(OP_BR_IF);
        write_u32(code, 1);

        code.push(OP_I32_CONST);
        write_i32(code, self.dtor_head_offset as i32);
        code.push(OP_LOCAL_GET);
        write_u32(code, scratch);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 8);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, 0);

        code.push(OP_LOCAL_GET);
        write_u32(code, scratch);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 4);
        code.push(OP_LOCAL_GET);
        write_u32(code, scratch);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_CALL_INDIRECT);
        write_u32(code, self.t_i32_v);
        write_u32(code, 0);

        code.push(OP_BR);
        write_u32(code, 0);
        code.push(OP_END);
        code.push(OP_END);
    }
}
