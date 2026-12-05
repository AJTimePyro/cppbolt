use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_for(
        &mut self,
        stmt: &Stmt,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let StmtKind::For {
            init,
            cond,
            step,
            body,
        } = &stmt.kind
        else {
            return Err(self.internal_error("unexpected statement kind"));
        };

        ctx.enter_scope();
        if let Some(i) = init {
            self.compile_stmt(i, ctx, code)?;
        }

        code.push(OP_BLOCK);
        code.push(0x40); // break target
        let break_target_abs = self.current_block_depth;
        self.current_block_depth += 1;

        code.push(OP_LOOP);
        code.push(0x40); // loop body
        let loop_header_abs = self.current_block_depth;
        self.current_block_depth += 1;

        if let Some(c) = cond {
            self.compile_cond(c, ctx, code)?;
            self.emit_clean_temporaries(ctx, code);
            code.push(OP_I32_EQZ);
            code.push(OP_BR_IF);
            write_u32(code, self.current_block_depth - 1 - break_target_abs);
        }

        code.push(OP_BLOCK);
        code.push(0x40); // continue target
        let continue_target_abs = self.current_block_depth;
        self.current_block_depth += 1;

        self.loop_depths.push((
            break_target_abs,
            continue_target_abs,
            ctx.scope_objects.len(),
            ctx.active_exception_slots.len(),
        ));

        self.compile_stmt(body, ctx, code)?;

        self.loop_depths.pop();

        code.push(OP_END); // end continue target
        self.current_block_depth -= 1;

        if let Some(s) = step {
            let ty = self.get_expr_type(s, ctx);
            self.compile_expr(s, ctx, code)?;
            if ty != Type::Void {
                code.push(OP_DROP);
            }
            self.emit_clean_temporaries(ctx, code);
        }

        code.push(OP_BR);
        write_u32(code, self.current_block_depth - 1 - loop_header_abs);

        code.push(OP_END); // end loop
        self.current_block_depth -= 1;

        code.push(OP_END); // end block
        self.current_block_depth -= 1;

        ctx.exit_scope();
        Ok(())
    }
}
