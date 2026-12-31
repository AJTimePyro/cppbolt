use crate::sema::constexpr::eval::eval_constexpr_with_sema;
use crate::sema::constexpr::eval::eval_constexpr_with_sema_and_floats;
use crate::sema::constexpr::floating_point::eval_float_condition;
use crate::sema::declarations::records::desugar_function_try_block;
use crate::sema::*;

impl Sema {
    pub(in crate::sema) fn analyze_function(
        &mut self,
        func: &mut FunctionDecl,
    ) -> Result<(), CompileError> {
        self.analyze_function_with_key(func, None)
    }

    pub(in crate::sema) fn analyze_function_with_key(
        &mut self,
        func: &mut FunctionDecl,
        key_override: Option<String>,
    ) -> Result<(), CompileError> {
        let prev_func_return_type = self.current_func_return_type.take();
        let prev_decltype_auto = self.current_func_decltype_auto;
        let prev_func_name = self.current_func_name.take();
        let prev_func_key = self.current_func_key.take();
        let prev_func_const = self.current_func_is_const;
        let prev_lacks_this = self.current_func_lacks_this;
        let prev_frame_size = self.current_frame_size;
        let saved_scopes = std::mem::take(&mut self.scopes);
        let saved_loop_depth = std::mem::take(&mut self.loop_depth);
        let saved_switch_depth = std::mem::take(&mut self.switch_depth);
        let saved_var_try_depths = std::mem::take(&mut self.var_try_depths);
        let saved_open_namespaces = self.open_namespaces.clone();
        self.open_lookup_context_namespace(&func.name);
        self.current_func_decltype_auto = func.return_type == Type::DecltypeAuto;
        self.current_func_return_type =
            (!matches!(func.return_type, Type::Auto | Type::DecltypeAuto))
                .then(|| func.return_type.clone());
        self.current_func_name = Some(func.name.clone());
        self.current_func_key = Some(key_override.unwrap_or_else(|| {
            format!(
                "{}({})@{}:{}",
                func.name,
                func.params
                    .iter()
                    .map(|p| p.ty.to_c_type())
                    .collect::<Vec<_>>()
                    .join(","),
                func.line,
                func.col,
            )
        }));
        self.current_func_is_const = func.is_const;
        self.current_func_lacks_this = !func.params.iter().any(|p| p.name == "this");
        self.current_frame_size = 0;
        self.enter_scope();

        let previous_evaluation = std::mem::take(&mut self.unevaluated_operand);
        let result = self.analyze_function_body(func);
        self.unevaluated_operand = previous_evaluation;

        self.scopes = saved_scopes;
        self.loop_depth = saved_loop_depth;
        self.switch_depth = saved_switch_depth;
        self.var_try_depths = saved_var_try_depths;
        self.open_namespaces = saved_open_namespaces;
        self.current_frame_size = prev_frame_size;
        self.current_func_is_const = prev_func_const;
        self.current_func_lacks_this = prev_lacks_this;
        if result.is_ok() && matches!(func.return_type, Type::Auto | Type::DecltypeAuto) {
            func.return_type = self.current_func_return_type.take().unwrap_or(Type::Void);
        }
        self.current_func_decltype_auto = prev_decltype_auto;
        self.current_func_return_type = prev_func_return_type;
        self.current_func_name = prev_func_name;
        self.current_func_key = prev_func_key;
        result
    }

    fn analyze_function_body(&mut self, func: &mut FunctionDecl) -> Result<(), CompileError> {
        let mut param_offset = 0;
        for param in &mut func.params {
            self.resolve_and_instantiate_type(&mut param.ty, func.line, func.col)?;
            param_offset += 4;
            let sym = VarSymbol {
                name: param.name.clone(),
                ty: param.ty.clone(),
                is_global: false,
                is_param: true,
                stack_offset: param_offset,
            };
            let Some(scope) = self.scopes.last_mut() else {
                return Err(crate::internal_error!(
                    func.line,
                    func.col,
                    "missing function scope"
                ));
            };
            scope.vars.insert(param.name.clone(), sym);
        }

        let is_ctor = self.current_class.as_deref().is_some_and(|cls| {
            let short = crate::name::QualifiedName::new(cls).class_short_name();
            let short_base = short.split('<').next().unwrap_or(short);
            let func_base = func.name.split('<').next().unwrap_or(&func.name);
            func.name == cls
                || func.name == short
                || (!short_base.is_empty() && func_base == short_base)
        });
        if is_ctor && let Some(cls) = self.current_class.clone() {
            self.instantiate_constructor_dependencies(&cls, func)?;
        }
        let is_dtor = self.current_class.as_deref().is_some_and(|cls| {
            let short = crate::name::QualifiedName::new(cls).class_short_name();
            func.name == format!("~{cls}") || func.name == format!("~{short}")
        });
        if let Some(body) = &mut func.body {
            desugar_function_try_block(is_ctor, is_dtor, body)?;
            self.with_try_depth(0, |s| s.analyze_stmt(body))?;
        }
        Ok(())
    }

    fn desugar_stmt(&mut self, stmt: &mut Stmt) -> Result<(), CompileError> {
        if let StmtKind::RangeFor { .. } = stmt.kind {
            *stmt = self.desugar_range_for(stmt.clone())?;
        }
        if let StmtKind::StructuredBinding { .. } = stmt.kind {
            *stmt = self.desugar_structured_binding(stmt.clone())?;
        }
        Ok(())
    }

    /// Analyzes one statement.
    ///
    /// Every statement kind is handled by its own helper so that this
    /// function stays a dispatcher.
    pub(in crate::sema) fn analyze_stmt(&mut self, stmt: &mut Stmt) -> Result<(), CompileError> {
        self.desugar_stmt(stmt)?;
        // A compound block has its own budget, so a nested `if` with its
        // block costs one statement level and one block level.
        if let StmtKind::Compound(stmts) = &mut stmt.kind {
            let _guard = self.depth.blocks().enter(stmt.line, stmt.col)?;
            self.current_line = stmt.line;
            self.current_col = stmt.col;
            return self.analyze_compound(stmts);
        }
        let _guard = self.depth.statements().enter(stmt.line, stmt.col)?;
        self.current_line = stmt.line;
        self.current_col = stmt.col;
        if self.analyze_simple_stmt(&mut stmt.kind)? {
            return Ok(());
        }
        match &mut stmt.kind {
            StmtKind::Compound(stmts) => self.analyze_compound(stmts)?,
            StmtKind::VarDecl {
                name,
                ty,
                init,
                is_direct,
                is_static,
            } => {
                self.analyze_var_decl(VarDecl {
                    name,
                    ty,
                    init,
                    is_direct: *is_direct,
                    is_static: *is_static,
                    line: stmt.line,
                    col: stmt.col,
                })?;
            }
            StmtKind::VarDeclGroup(stmts) => {
                for stmt in stmts {
                    self.analyze_stmt(stmt)?;
                }
            }
            StmtKind::If { .. }
            | StmtKind::While { .. }
            | StmtKind::DoWhile { .. }
            | StmtKind::For { .. }
            | StmtKind::Switch { .. } => {
                self.analyze_flow_stmt(&mut stmt.kind, stmt.line, stmt.col)?;
            }
            StmtKind::Break => self.analyze_break(stmt.line, stmt.col)?,
            StmtKind::Continue => self.analyze_continue(stmt.line, stmt.col)?,
            StmtKind::Case(expr, val) => {
                *val = self.eval_const_int_expr(expr, stmt.line, stmt.col)?;
            }
            StmtKind::Default
            | StmtKind::Empty
            | StmtKind::UsingNamespace(_)
            | StmtKind::UsingDecl(_)
            | StmtKind::NamespaceAlias { .. }
            | StmtKind::TypeAlias { .. }
            | StmtKind::Expr(_) => {}
            StmtKind::StaticAssert { condition, message } => {
                self.analyze_local_static_assert(condition, message, stmt.line, stmt.col)?
            }
            StmtKind::Return(expr_opt, constructor) => {
                self.analyze_return(expr_opt, constructor, stmt.line, stmt.col)?
            }
            StmtKind::Throw(expr_opt) => self.analyze_throw(expr_opt, stmt.line, stmt.col)?,
            StmtKind::Try { try_body, catches } => {
                self.analyze_try_stmt(try_body, catches, stmt.line, stmt.col)?;
            }
            StmtKind::RangeFor { .. } => unreachable!("RangeFor is desugared before dispatch"),
            StmtKind::StructuredBinding { .. } => {
                unreachable!("StructuredBinding is desugared before dispatch")
            }
        }
        Ok(())
    }

    fn analyze_throw(
        &mut self,
        expr_opt: &mut Option<Expr>,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        if let Some(expr) = expr_opt {
            let ty = self.analyze_expr(expr)?;
            self.validate_throw_expr(expr, &ty, line, col)?;
        }
        Ok(())
    }

    fn analyze_try_stmt(
        &mut self,
        try_body: &mut Stmt,
        catches: &mut [CatchClause],
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let depth = self.try_depth + 1;
        self.with_try_depth(depth, |s| s.analyze_stmt(try_body))?;
        let num_catches = catches.len();
        for (i, clause) in catches.iter_mut().enumerate() {
            if clause.param.is_none() && i + 1 < num_catches {
                return Err(CompileError::new(
                    "catch-all handler (...) must be the last handler for its try block",
                    clause.body.line,
                    clause.body.col,
                ));
            }
            self.enter_scope();
            if let Some((ty, name)) = &mut clause.param {
                self.resolve_and_instantiate_type(ty, line, col)?;
                self.validate_catch_type(ty, line, col)?;
                if !name.is_empty() {
                    self.declare_catch_param(name, ty, line, col)?;
                }
            }
            self.analyze_stmt(&mut clause.body)?;
            self.exit_scope();
        }
        Ok(())
    }

    /// Handles the control-flow statements.
    ///
    /// Returns true when the statement was handled here.
    fn analyze_flow_stmt(
        &mut self,
        kind: &mut StmtKind,
        line: usize,
        col: usize,
    ) -> Result<bool, CompileError> {
        match kind {
            StmtKind::If {
                branches,
                else_stmt,
                is_constexpr,
            } => {
                self.analyze_if(branches, else_stmt, *is_constexpr)?;
            }
            StmtKind::While { cond, body } => {
                self.analyze_while(cond, body)?;
            }
            StmtKind::DoWhile { body, cond } => {
                self.analyze_do_while(body, cond)?;
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                self.analyze_for(init, cond, step, body)?;
            }
            StmtKind::Switch { expr, body } => {
                self.analyze_switch(expr, body, line, col)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Handles the statements that need no dedicated analysis.
    ///
    /// Returns true when the statement was handled here.
    fn analyze_simple_stmt(&mut self, kind: &mut StmtKind) -> Result<bool, CompileError> {
        match kind {
            StmtKind::NamespaceAlias { alias, target } => {
                self.record_local_namespace_alias(
                    alias,
                    target,
                    self.current_line,
                    self.current_col,
                )?;
            }
            StmtKind::UsingNamespace(ns) => {
                let resolved = self.resolve_alias_in_qualified_name(ns);
                self.open_namespaces.push(resolved);
            }
            StmtKind::UsingDecl(name) => {
                let resolved = self.resolve_alias_in_qualified_name(name);
                let short = resolved.split("::").last().unwrap_or(&resolved).to_string();
                self.record_using(short, resolved);
            }
            StmtKind::TypeAlias { name, ty } => {
                self.resolve_and_instantiate_type(ty, self.current_line, self.current_col)?;
                if let Some(scope) = self.scopes.last_mut() {
                    scope.type_aliases.insert(name.clone(), ty.clone());
                }
            }
            StmtKind::Expr(expr) => {
                self.analyze_expr(expr)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Analyzes the statements of a compound statement.
    fn analyze_compound(&mut self, stmts: &mut [Stmt]) -> Result<(), CompileError> {
        self.enter_scope();
        for s in stmts {
            self.analyze_stmt(s)?;
        }
        self.exit_scope();
        Ok(())
    }

    /// Analyzes a `while` loop.
    fn analyze_while(&mut self, cond: &mut Expr, body: &mut Stmt) -> Result<(), CompileError> {
        self.analyze_contextual_bool(cond)?;
        self.loop_depth += 1;
        let res = self.analyze_stmt(body);
        self.loop_depth -= 1;
        res
    }

    /// Analyzes a `do` / `while` loop.
    fn analyze_do_while(&mut self, body: &mut Stmt, cond: &mut Expr) -> Result<(), CompileError> {
        self.loop_depth += 1;
        let res = self.analyze_stmt(body);
        self.loop_depth -= 1;
        res?;
        self.analyze_contextual_bool(cond)?;
        Ok(())
    }

    /// Analyzes a `for` loop.
    fn analyze_for(
        &mut self,
        init: &mut Option<Box<Stmt>>,
        cond: &mut Option<Expr>,
        step: &mut Option<Expr>,
        body: &mut Stmt,
    ) -> Result<(), CompileError> {
        self.enter_scope();
        if let Some(init_s) = init {
            self.analyze_stmt(init_s)?;
        }
        if let Some(cond_e) = cond {
            self.analyze_contextual_bool(cond_e)?;
        }
        if let Some(step_e) = step {
            self.analyze_expr(step_e)?;
        }
        self.loop_depth += 1;
        let res = self.analyze_stmt(body);
        self.loop_depth -= 1;
        self.exit_scope();
        res
    }

    /// Analyzes a `switch` statement and its body.
    fn analyze_switch(
        &mut self,
        expr: &mut Expr,
        body: &mut Stmt,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let ty = self.analyze_expr(expr)?;
        if !ty.is_integer() {
            return Err(CompileError::new(
                "Switch expression must be an integer",
                line,
                col,
            ));
        }
        self.switch_depth += 1;
        let res = self.analyze_stmt(body);
        self.switch_depth -= 1;
        res
    }

    /// Checks that a `break` appears inside a loop or a switch.
    fn analyze_break(&mut self, line: usize, col: usize) -> Result<(), CompileError> {
        if self.loop_depth == 0 && self.switch_depth == 0 {
            return Err(CompileError::new(
                "'break' statement not in loop or switch statement",
                line,
                col,
            ));
        }
        Ok(())
    }

    /// Checks that a `continue` appears inside a loop.
    fn analyze_continue(&mut self, line: usize, col: usize) -> Result<(), CompileError> {
        if self.loop_depth == 0 {
            return Err(CompileError::new(
                "'continue' statement not in loop statement",
                line,
                col,
            ));
        }
        Ok(())
    }

    fn analyze_local_static_assert(
        &mut self,
        condition: &Expr,
        message: &Option<String>,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        // Expression analysis instantiates template references and rewrites
        // calls to their resolved targets before constant evaluation.
        let mut analyzed = condition.clone();
        let analyze_err = self.analyze_expr(&mut analyzed).err();
        self.fold_sizeof_members(&mut analyzed);
        let constants = self.local_constants();
        let floats = self.local_float_constants();
        let value =
            eval_constexpr_with_sema_and_floats(&analyzed, self, Some(&constants), &floats, None);
        let value =
            value.or_else(|_| eval_float_condition(&analyzed, self, &floats, None).map(i128::from));
        match value {
            Ok(0) => {
                let suffix = message
                    .as_ref()
                    .map(|text| format!(": {text}"))
                    .unwrap_or_default();
                Err(CompileError::new(
                    format!("static assertion failed{suffix}"),
                    line,
                    col,
                ))
            }
            Ok(_) => Ok(()),
            Err(_) => {
                if let Some(err) = analyze_err
                    && err.line != 0
                    && err.message.starts_with("static assertion failed")
                {
                    return Err(err);
                }
                Err(CompileError::new(
                    "static assertion condition is not a constant expression",
                    line,
                    col,
                ))
            }
        }
    }

    pub(in crate::sema) fn eval_const_int_expr(
        &mut self,
        expr: &mut Expr,
        line: usize,
        col: usize,
    ) -> Result<i64, CompileError> {
        let _ = self.analyze_expr(expr)?;
        let mut constants = self.static_const_values.clone();
        for (name, value) in &self.enum_values {
            constants.insert(name.clone(), *value);
        }
        eval_constexpr_with_sema(expr, self, Some(&constants))
            .map(|value| value as i64)
            .map_err(|error| {
                if error.message.contains("division by zero")
                    || error.message.contains("evaluation limit")
                {
                    error
                } else {
                    CompileError::new("Case value must be integer constant", line, col)
                }
            })
    }
}
