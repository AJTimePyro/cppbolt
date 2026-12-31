use crate::codegen::*;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_stmt(
        &mut self,
        stmt: &Stmt,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // Lowering errors that cannot name an expression report the position
        // of the statement being lowered.
        self.current_line = stmt.line;
        self.current_col = stmt.col;
        ctx.line = stmt.line;
        ctx.col = stmt.col;
        // A compound block has its own budget, so a nested `if` with its
        // block costs one statement level and one block level.
        if let StmtKind::Compound(stmts) = &stmt.kind {
            let _guard = self.depth.blocks().enter(stmt.line, stmt.col)?;
            return self.compile_compound_stmt(stmts, ctx, code);
        }
        let _guard = self.depth.statements().enter(stmt.line, stmt.col)?;
        match &stmt.kind {
            StmtKind::VarDecl { .. } => self.compile_var_decl(stmt, ctx, code)?,
            StmtKind::VarDeclGroup(stmts) => {
                // One declaration, one scope: the declarators are compiled in
                // the scope that already surrounds this statement.
                for stmt in stmts {
                    self.compile_stmt(stmt, ctx, code)?;
                }
            }
            StmtKind::Expr(expr) => self.compile_expr_stmt(expr, ctx, code)?,
            StmtKind::If {
                branches,
                else_stmt,
                ..
            } => self.compile_if_stmt(branches, else_stmt, ctx, code)?,
            StmtKind::While { cond, body } => self.compile_while_stmt(cond, body, ctx, code)?,
            StmtKind::DoWhile { body, cond } => {
                self.compile_do_while_stmt(body, cond, ctx, code)?
            }
            StmtKind::For { .. } => self.compile_for(stmt, ctx, code)?,
            StmtKind::Switch { .. } => self.compile_switch(stmt, ctx, code)?,
            StmtKind::Break => self.compile_break_stmt(ctx, code)?,
            StmtKind::Continue => self.compile_continue_stmt(ctx, code)?,
            StmtKind::Return { .. } => self.compile_return(stmt, ctx, code)?,
            StmtKind::Throw(expr_opt) => self.compile_throw_stmt(expr_opt, ctx, code)?,
            StmtKind::Try { try_body, catches } => {
                self.compile_try_stmt(try_body, catches, ctx, code)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn compile_compound_stmt(
        &mut self,
        stmts: &[Stmt],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        ctx.enter_scope();
        ctx.scope_objects.push(Vec::new());
        for s in stmts {
            self.compile_stmt(s, ctx, code)?;
        }
        let objs = ctx.scope_objects.pop().unwrap_or_default();
        self.emit_dtor_for_scope(&objs, ctx, code);
        ctx.exit_scope();
        Ok(())
    }

    fn compile_expr_stmt(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let ty = self.get_expr_type(expr, ctx);
        self.compile_expr(expr, ctx, code)?;
        if ty != Type::Void {
            code.push(OP_DROP);
        }
        self.emit_clean_temporaries(ctx, code);
        Ok(())
    }

    fn compile_if_stmt(
        &mut self,
        branches: &[(Expr, Box<Stmt>)],
        else_stmt: &Option<Box<Stmt>>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // Emit the chain as nested `if` blocks without recursing once per branch.
        for (index, (cond, then_stmt)) in branches.iter().enumerate() {
            self.compile_cond(cond, ctx, code)?;
            self.emit_clean_temporaries(ctx, code);
            code.push(OP_IF);
            code.push(0x40);
            self.current_block_depth += 1;
            self.compile_stmt(then_stmt, ctx, code)?;

            if index + 1 < branches.len() || else_stmt.is_some() {
                code.push(OP_ELSE);
            }
        }

        if let Some(else_s) = else_stmt {
            self.compile_stmt(else_s, ctx, code)?;
        }

        for _ in branches {
            code.push(OP_END);
            self.current_block_depth -= 1;
        }
        Ok(())
    }

    fn compile_while_stmt(
        &mut self,
        cond: &Expr,
        body: &Stmt,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        code.push(OP_BLOCK);
        code.push(0x40); // break target
        let break_target_abs = self.current_block_depth;
        self.current_block_depth += 1;

        code.push(OP_LOOP);
        code.push(0x40); // continue target
        let continue_target_abs = self.current_block_depth;
        self.current_block_depth += 1;

        self.loop_depths.push((
            break_target_abs,
            continue_target_abs,
            ctx.scope_objects.len(),
            ctx.active_exception_slots.len(),
        ));

        self.compile_loop_cond(cond, break_target_abs, ctx, code)?;

        self.compile_stmt(body, ctx, code)?;

        code.push(OP_BR);
        write_u32(code, self.current_block_depth - 1 - continue_target_abs);

        self.loop_depths.pop();

        code.push(OP_END); // loop end
        self.current_block_depth -= 1;

        code.push(OP_END); // block end
        self.current_block_depth -= 1;
        Ok(())
    }

    fn compile_do_while_stmt(
        &mut self,
        body: &Stmt,
        cond: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        code.push(OP_BLOCK);
        code.push(0x40);
        let break_target_abs = self.current_block_depth;
        self.current_block_depth += 1;

        code.push(OP_LOOP);
        code.push(0x40);
        let loop_target_abs = self.current_block_depth;
        self.current_block_depth += 1;

        code.push(OP_BLOCK);
        code.push(0x40);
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

        code.push(OP_END);
        self.current_block_depth -= 1;

        self.compile_cond(cond, ctx, code)?;
        self.emit_clean_temporaries(ctx, code);
        code.push(OP_BR_IF);
        write_u32(code, self.current_block_depth - 1 - loop_target_abs);

        code.push(OP_END);
        self.current_block_depth -= 1;

        code.push(OP_END);
        self.current_block_depth -= 1;
        Ok(())
    }

    fn compile_break_stmt(
        &mut self,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some(&(break_target_abs, _, loop_scope_depth, loop_exn_depth)) =
            self.loop_depths.last()
        {
            for scope in ctx.scope_objects[loop_scope_depth..].iter().rev() {
                self.emit_dtor_for_scope(scope, ctx, code);
            }
            for slot in ctx.active_exception_slots[loop_exn_depth..].iter().rev() {
                Self::emit_slot_load(*slot, ctx.fp_local, code);
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch1);
                self.emit_destroy_exception_if_not_rethrown(ctx.scratch1, ctx, code);
                Self::emit_slot_zero(*slot, ctx.fp_local, code);
            }
            code.push(OP_BR);
            write_u32(code, self.current_block_depth - 1 - break_target_abs);
        }
        Ok(())
    }

    fn compile_continue_stmt(
        &mut self,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some((_, continue_target_abs, loop_scope_depth, loop_exn_depth)) = self
            .loop_depths
            .iter()
            .rev()
            .copied()
            .find(|(_, target, _, _)| *target != 0)
        {
            for scope in ctx.scope_objects[loop_scope_depth..].iter().rev() {
                self.emit_dtor_for_scope(scope, ctx, code);
            }
            for slot in ctx.active_exception_slots[loop_exn_depth..].iter().rev() {
                Self::emit_slot_load(*slot, ctx.fp_local, code);
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch1);
                self.emit_destroy_exception_if_not_rethrown(ctx.scratch1, ctx, code);
                Self::emit_slot_zero(*slot, ctx.fp_local, code);
            }
            code.push(OP_BR);
            write_u32(code, self.current_block_depth - 1 - continue_target_abs);
        }
        Ok(())
    }

    pub(in crate::codegen) fn compile_reference_local(
        &mut self,
        init_expr: &Expr,
        declared_ty: &Type,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let src_ty = if let (Some(target), Expr::InitializerList { elements, .. }) =
            (declared_ty.deref_type(), init_expr)
            && let Type::Struct(sname) = target.strip_const()
        {
            self.compile_struct_value_call(sname, elements, true, ctx, code)?;
            target.clone()
        } else {
            self.compile_lvalue_addr(init_expr, ctx, code)?;
            self.get_expr_type(init_expr, ctx)
        };
        if let (Some(target), Some(source)) = (
            declared_ty.deref_type(),
            src_ty.deref_type().or(Some(&src_ty)),
        ) {
            self.emit_base_adjustment(target, source, code);
        }
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, offset);

        Ok(())
    }
}
