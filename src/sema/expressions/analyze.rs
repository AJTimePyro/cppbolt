use crate::sema::*;

mod class_members;

impl Sema {
    pub fn analyze_expr(&mut self, expr: &mut Expr) -> Result<Type, CompileError> {
        let _guard = self
            .depth
            .expressions()
            .enter(self.current_line, self.current_col)?;
        let ty = self.analyze_expr_raw(expr)?;
        Ok(ty.strip_reference().clone())
    }

    /// Analyzes an expression and keeps a reference type.
    ///
    /// The caller needs the reference to tell an lvalue from a prvalue, so
    /// the type is returned before the reference is dropped.
    pub(in crate::sema) fn analyze_expr_keeping_reference(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        let _guard = self
            .depth
            .expressions()
            .enter(self.current_line, self.current_col)?;
        self.analyze_expr_raw(expr)
    }
    pub(in crate::sema) fn analyze_expr_raw(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        let std_type_info = || {
            Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(
                "std::type_info".to_string(),
            )))))
        };
        let char_array =
            |elem: Type, len: usize| Type::Array(Box::new(Type::Const(Box::new(elem))), len + 1);
        match expr {
            Expr::IntLiteral(_, ty) | Expr::FloatLiteral(_, ty) => Ok(ty.clone()),
            Expr::BoolLiteral(_) => Ok(Type::Bool),
            Expr::CharLiteral(_) => Ok(Type::Char),
            Expr::WideCharLiteral(_) => Ok(Type::WideChar),
            Expr::U16CharLiteral(_) => Ok(Type::Char16),
            Expr::U32CharLiteral(_) => Ok(Type::Char32),
            Expr::StringLiteral(s) => Ok(char_array(Type::Char, s.len())),
            Expr::FuncName { name, .. } => Ok(char_array(Type::Char, name.len())),
            Expr::WideStringLiteral(s) => Ok(char_array(Type::WideChar, s.chars().count())),
            Expr::U16StringLiteral(s) => {
                Ok(char_array(Type::Char16, crate::ast::expr::utf16_len(s)))
            }
            Expr::U32StringLiteral(s) => Ok(char_array(Type::Char32, s.chars().count())),
            Expr::TypeidType(ty) => {
                self.uses_rtti = true;
                let mut ty = ty.clone();
                self.resolve_and_instantiate_type(&mut ty, self.current_line, self.current_col)?;
                Ok(std_type_info())
            }
            Expr::TypeidExpr(operand) => {
                self.uses_rtti = true;
                self.analyze_expr_keeping_reference(operand)?;
                Ok(std_type_info())
            }
            Expr::This => self.analyze_this_expr(expr),
            Expr::New { .. } => self.analyze_new(expr),
            Expr::Delete { expr, .. } => {
                self.analyze_expr(expr)?;
                Ok(Type::Void)
            }
            Expr::Identifier { .. } => self.analyze_identifier(expr),
            Expr::Binary { .. } => self.analyze_binary(expr),
            Expr::Unary { .. } => self.analyze_unary(expr),
            Expr::Assign { .. } => self.analyze_assign_expr(expr),
            Expr::CompoundAssign { .. } => self.analyze_compound_assign(expr),
            Expr::Call { .. } => self.analyze_call(expr),
            Expr::ArraySubscript { .. } => self.analyze_subscript(expr),
            Expr::MemberAccess { .. } => self.analyze_member(expr),
            Expr::Ternary { .. } => self.analyze_ternary(expr),
            Expr::Cast {
                kind,
                target_type,
                expr,
            } => self.analyze_cast(*kind, target_type, expr),
            Expr::SizeofType(..)
            | Expr::SizeofExpr(..)
            | Expr::Noexcept(..)
            | Expr::Throw(..)
            | Expr::AlignofType(..)
            | Expr::IsEmptyType(..)
            | Expr::SizeofPack { .. } => self.analyze_type_query_expr(expr),
            Expr::InitializerList { .. } | Expr::TypedInitList { .. } => {
                self.analyze_initializer(expr)
            }
            Expr::Lambda { .. } => self.analyze_lambda(expr),
            Expr::PackExpansion { pos, .. } | Expr::FoldExpr { pos, .. } => Err(CompileError::new(
                "pack expansion does not contain any unexpanded parameter packs",
                pos.line,
                pos.col,
            )),
        }
    }

    fn analyze_this_expr(&mut self, expr: &mut Expr) -> Result<Type, CompileError> {
        if let Some(context) = self.lambda_this.last().cloned() {
            *expr = super::lambda_this::lambda_this_access(
                &context,
                ExprPos::new(self.current_line, self.current_col),
            );
            return self.analyze_expr(expr);
        }
        let Some(cls) = self
            .current_class
            .as_ref()
            .filter(|_| !self.current_func_lacks_this)
        else {
            return Err(CompileError::new(
                "'this' cannot be used outside of member function",
                self.current_line,
                self.current_col,
            ));
        };
        let struct_ty = if self.current_func_is_const {
            Type::Const(Box::new(Type::Struct(cls.clone())))
        } else {
            Type::Struct(cls.clone())
        };
        Ok(Type::Pointer(Box::new(struct_ty)))
    }

    fn require_complete_query_type(
        &mut self,
        ty: &mut Type,
        op: &str,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        self.complete_object_type(ty, pos.0, pos.1)?;
        if ty.checked_size_of(&self.struct_sizes).is_none() {
            let name = ty
                .base_record_name()
                .map_or_else(|| ty.to_c_type(), str::to_owned);
            return Err(CompileError::incomplete_type(
                name,
                format!(
                    "invalid application of '{op}' to an incomplete type '{}'",
                    ty.to_c_type()
                ),
                pos.0,
                pos.1,
            ));
        }
        Ok(())
    }

    fn analyze_type_query_expr(&mut self, expr: &mut Expr) -> Result<Type, CompileError> {
        match expr {
            Expr::SizeofType(ty) => {
                let pos = (self.current_line, self.current_col);
                if !self.resolve_sizeof_variable_template(ty, pos)? {
                    self.resolve_and_instantiate_type(ty, pos.0, pos.1)?;
                    self.require_complete_query_type(ty, "sizeof", pos)?;
                }
                Ok(Type::UnsignedInt)
            }
            Expr::SizeofExpr(expr) => {
                self.analyze_unevaluated_expr(expr)?;
                Ok(Type::UnsignedInt)
            }
            Expr::Noexcept(expr, _) => {
                self.analyze_unevaluated_expr(expr)?;
                Ok(Type::Bool)
            }
            Expr::Throw(expr_opt, pos) => {
                if let Some(inner) = expr_opt {
                    let ty = self.analyze_expr(inner)?;
                    self.validate_throw_expr(inner, &ty, pos.line, pos.col)?;
                }
                Ok(Type::Void)
            }
            Expr::AlignofType(ty) => {
                let pos = (self.current_line, self.current_col);
                self.resolve_and_instantiate_type(ty, pos.0, pos.1)?;
                self.require_complete_query_type(ty, "alignof", pos)?;
                Ok(Type::UnsignedInt)
            }
            Expr::IsEmptyType(ty) => {
                let pos = (self.current_line, self.current_col);
                self.resolve_and_instantiate_type(ty, pos.0, pos.1)?;
                self.complete_object_type(ty, pos.0, pos.1)?;
                let _ = self.is_empty_type(ty, pos)?;
                Ok(Type::Bool)
            }
            Expr::SizeofPack { name, pos } => Err(CompileError::new(
                format!("'{name}' does not refer to the name of a parameter pack"),
                pos.line,
                pos.col,
            )),
            _ => Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected type query expression"
            )),
        }
    }

    pub(in crate::sema) fn check_ambiguous_name(&self, name: &str) -> Result<(), CompileError> {
        let mut providers: Vec<String> = Vec::new();
        if self.using_target(name).is_some() {
            providers.push("a using-declaration".to_string());
        }
        let mut seen: Vec<&str> = Vec::new();
        for ns in &self.open_namespaces {
            if seen.contains(&ns.as_str()) {
                continue;
            }
            if self.global_vars.contains_key(&format!("{}::{}", ns, name)) {
                seen.push(ns);
                providers.push(ns.clone());
            }
        }
        // Nested namespaces: inner hides outer, not ambiguous.
        let ns_providers: Vec<String> = providers
            .iter()
            .filter(|p| *p != "a using-declaration")
            .cloned()
            .collect();
        if ns_providers.len() > 1 {
            let mut filtered = ns_providers.clone();
            filtered.retain(|p| {
                !ns_providers.iter().any(|o| {
                    o.len() > p.len()
                        && o.starts_with(p)
                        && o.as_bytes().get(p.len()) == Some(&b':')
                })
            });
            if filtered.len() > 1
                || (filtered.len() == 1 && providers.iter().any(|p| p == "a using-declaration"))
            {
                return Err(CompileError::new(
                    format!("reference to '{}' is ambiguous", name),
                    self.current_line,
                    self.current_col,
                ));
            }
        } else if providers.len() > 1 {
            return Err(CompileError::new(
                format!("reference to '{}' is ambiguous", name),
                self.current_line,
                self.current_col,
            ));
        }
        Ok(())
    }

    pub(in crate::sema) fn analyze_identifier(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        let Expr::Identifier(name) = expr else {
            return Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expression kind"
            ));
        };
        // Resolution rewrites both the expression and the name it started
        // from, so it works on an owned copy and writes the name back. When
        // resolution replaced the expression, the replacement is authoritative
        // and the stale name must not overwrite it.
        let original = name.clone();
        let mut name = name.clone();
        let result = self.resolve_identifier(expr, &mut name);
        if let Expr::Identifier(stored) = expr
            && *stored == original
        {
            stored.clone_from(&name);
        }
        result
    }

    fn resolve_identifier(
        &mut self,
        expr: &mut Expr,
        name: &mut String,
    ) -> Result<Type, CompileError> {
        if name == "__func__"
            && let Some(func_name) = self.current_func_name.as_deref()
        {
            let short = func_name.rsplit("::").next().unwrap_or(func_name);
            let owner = self
                .current_func_key
                .as_deref()
                .unwrap_or(func_name)
                .to_string();
            let ty = Type::Array(Box::new(Type::Const(Box::new(Type::Char))), short.len() + 1);
            *expr = Expr::FuncName {
                owner,
                name: short.to_string(),
            };
            return Ok(ty);
        }
        // A local variable shadows a type alias of the same spelling
        // (e.g. a variable named `ios` vs the std::ios typedef). Inside a
        // class the instance-field check below must still win over a
        // namespace-scope variable, so only locals (and globals outside
        // any class) short-circuit here.
        if !name.contains("::")
            && self.resolve_alias_in_qualified_name(name) != *name
            && let Some(var) = self.lookup_var(name)
            && (!var.is_global || self.current_class.is_none())
        {
            if var.is_global && *name != var.name {
                *name = var.name.clone();
            }
            return Ok(var.ty.clone());
        }
        let resolved = self.resolve_alias_in_qualified_name(name);
        if resolved != *name {
            *name = resolved;
        }

        if let Some((member, ty)) = self.resolve_unqualified_instance_field(name) {
            *expr = member;
            return Ok(ty);
        }
        if !name.starts_with("::") {
            self.check_ambiguous_name(name)?;
        }
        if let Some((class_part, member)) = Self::split_static_member_name(name)
            && !class_part.is_empty()
            && let Some(owner) =
                self.ensure_class_instantiated(class_part, self.current_line, self.current_col)?
        {
            *name = format!("{owner}::{member}");
        }
        if let Some(ty) = self.resolve_variable_template_use(
            name,
            (self.current_line, self.current_col),
            self.unevaluated_operand,
        )? {
            if let Some(var) = self.global_vars.get(name) {
                name.clone_from(&var.name);
            }
            return Ok(ty);
        }
        if name.starts_with("::") {
            return self.resolve_remaining_identifier(expr, name);
        }
        if let Some(var) = self.lookup_var(name) {
            if var.is_global && *name != var.name {
                *name = var.name.clone();
            }
            Ok(var.ty.clone())
        } else if let Some((val, enum_ty)) = self.enumerator_value_and_type(name) {
            *expr = Expr::IntLiteral(val, enum_ty.clone());
            Ok(enum_ty)
        } else {
            self.resolve_remaining_identifier(expr, name)
        }
    }
}
