use crate::codegen::*;

pub(in crate::codegen) fn encode_wide_string_values(text: &str, elem_ty: &Type) -> Vec<i32> {
    let mut values: Vec<i32> = if matches!(elem_ty.strip_const(), Type::Char16) {
        crate::ast::expr::utf16_code_units(text)
            .into_iter()
            .map(i32::from)
            .collect()
    } else {
        text.chars().map(|c| c as i32).collect()
    };
    values.push(0);
    values
}

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn intern_string(&mut self, s: &str) -> u32 {
        if let Some(&existing) = self.string_table.get(s) {
            return existing;
        }
        let offset = (self.next_data_offset + 3) & !3;
        self.next_data_offset = offset + ((s.len() as u32 + 1 + 3) & !3);
        self.string_table.insert(s.to_string(), offset);
        offset
    }

    /// Interns the literals of a function body and its mem-initializers.
    pub(in crate::codegen) fn collect_strings_function(&mut self, f: &FunctionDecl) {
        if let Some(body) = &f.body {
            self.collect_strings_stmt(body);
        }
        for (_, args, _) in &f.ctor_initializers {
            for arg in args {
                self.collect_strings_expr(arg);
            }
        }
    }

    pub(in crate::codegen) fn collect_strings_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Compound(stmts) | StmtKind::VarDeclGroup(stmts) => {
                for s in stmts {
                    self.collect_strings_stmt(s);
                }
            }
            StmtKind::VarDecl { init: Some(e), .. } => self.collect_strings_expr(e),
            StmtKind::Expr(e) => self.collect_strings_expr(e),
            StmtKind::If {
                branches,
                else_stmt,
                ..
            } => {
                for (cond, then_stmt) in branches {
                    self.collect_strings_expr(cond);
                    self.collect_strings_stmt(then_stmt);
                }
                if let Some(el) = else_stmt {
                    self.collect_strings_stmt(el);
                }
            }
            StmtKind::While { cond, body } => {
                self.collect_strings_expr(cond);
                self.collect_strings_stmt(body);
            }
            StmtKind::DoWhile { body, cond } => {
                self.collect_strings_stmt(body);
                self.collect_strings_expr(cond);
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                if let Some(i) = init {
                    self.collect_strings_stmt(i);
                }
                if let Some(c) = cond {
                    self.collect_strings_expr(c);
                }
                if let Some(s) = step {
                    self.collect_strings_expr(s);
                }
                self.collect_strings_stmt(body);
            }
            StmtKind::Switch { expr, body } => {
                self.collect_strings_expr(expr);
                self.collect_strings_stmt(body);
            }
            StmtKind::Return(Some(e), _) => self.collect_strings_expr(e),
            StmtKind::Throw(Some(e)) => self.collect_strings_expr(e),
            StmtKind::Try { try_body, catches } => {
                self.collect_strings_stmt(try_body);
                for c in catches {
                    self.collect_strings_stmt(&c.body);
                }
            }
            _ => {}
        }
    }

    fn intern_wide_string(&mut self, elem_size: u32, s: &str) {
        let key = (elem_size, s.to_string());
        if self.wide_string_table.contains_key(&key) {
            return;
        }
        let offset = (self.next_data_offset + elem_size - 1) & !(elem_size - 1);
        let units = if elem_size == 2 {
            crate::ast::expr::utf16_len(s) as u32
        } else {
            s.chars().count() as u32
        };
        let len = elem_size * (units + 1);
        self.next_data_offset = (offset + len + 3) & !3;
        self.wide_string_table.insert(key, offset);
    }

    pub(in crate::codegen) fn collect_strings_expr(&mut self, expr: &Expr) {
        let mut stack = vec![expr];
        while let Some(expr) = stack.pop() {
            let mut children: Vec<&Expr> = Vec::new();
            match expr {
                Expr::StringLiteral(s) => {
                    self.intern_string(s);
                }
                Expr::FuncName { owner, name } => {
                    if !self.func_name_table.contains_key(owner) {
                        let offset = self.next_data_offset;
                        self.next_data_offset += (name.len() as u32 + 1 + 3) & !3;
                        self.func_name_table
                            .insert(owner.clone(), (name.clone(), offset));
                    }
                }
                Expr::WideStringLiteral(s) => self.intern_wide_string(4, s),
                Expr::U16StringLiteral(s) => self.intern_wide_string(2, s),
                Expr::U32StringLiteral(s) => self.intern_wide_string(4, s),
                Expr::Binary { left, right, .. } => {
                    children.push(left);
                    children.push(right);
                }
                Expr::Unary { expr, .. } => children.push(expr),
                Expr::Assign { target, value, .. } | Expr::CompoundAssign { target, value, .. } => {
                    children.push(target);
                    children.push(value);
                }
                Expr::Call { callee, args, .. } => {
                    children.push(callee);
                    children.extend(args.iter());
                }
                Expr::ArraySubscript { array, index, .. } => {
                    children.push(array);
                    children.push(index);
                }
                Expr::MemberAccess { object, .. } => children.push(object),
                Expr::Ternary {
                    cond,
                    then_expr,
                    else_expr,
                } => {
                    children.push(cond);
                    children.push(then_expr);
                    children.push(else_expr);
                }
                Expr::Cast { expr, .. } => children.push(expr),
                Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } => {
                    children.extend(elements.iter())
                }
                Expr::New {
                    args,
                    array_size,
                    placement,
                    ..
                } => {
                    children.extend(args.iter());
                    children.extend(array_size.as_deref());
                    children.extend(placement.iter());
                }
                Expr::Delete { expr, .. } => children.push(expr),
                Expr::Throw(inner, _) => children.extend(inner.as_deref()),
                Expr::PackExpansion { pattern, .. } => children.push(pattern),
                _ => {}
            }
            // Preserve the original left-to-right visit order so string data
            // offsets stay stable.
            stack.extend(children.into_iter().rev());
        }
    }
}
