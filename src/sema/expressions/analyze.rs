use crate::sema::classes::member_set::{MemberFilter, MemberKind, MemberLookup};
use crate::sema::*;

/// A `Class::member` id-expression resolved against the class hierarchy.
enum QualifiedClassMember {
    /// Canonical symbol name and type of a static data member.
    Static(String, Type),
    /// Folded value and enum type of an enumerator.
    Enumerator(i64, Type),
}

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
        match expr {
            Expr::IntLiteral(_, ty) => Ok(ty.clone()),
            Expr::FloatLiteral(_, ty) => Ok(ty.clone()),
            Expr::BoolLiteral(_) => Ok(Type::Bool),
            Expr::CharLiteral(_) => Ok(Type::Char),
            Expr::StringLiteral(s) => Ok(Type::Array(
                Box::new(Type::Const(Box::new(Type::Char))),
                s.len() + 1,
            )),
            Expr::This => {
                if let Some(context) = self.lambda_this.last().cloned() {
                    *expr = super::lambda_this::lambda_this_access(
                        &context,
                        ExprPos::new(self.current_line, self.current_col),
                    );
                    return self.analyze_expr(expr);
                }
                if self.current_func_lacks_this {
                    return Err(CompileError::new(
                        "'this' cannot be used outside of member function",
                        self.current_line,
                        self.current_col,
                    ));
                }
                if let Some(cls) = &self.current_class {
                    let struct_ty = if self.current_func_is_const {
                        Type::Const(Box::new(Type::Struct(cls.clone())))
                    } else {
                        Type::Struct(cls.clone())
                    };
                    Ok(Type::Pointer(Box::new(struct_ty)))
                } else {
                    Err(CompileError::new(
                        "'this' cannot be used outside of member function",
                        self.current_line,
                        self.current_col,
                    ))
                }
            }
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

    fn require_complete_query_type(
        &mut self,
        ty: &mut Type,
        op: &str,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        self.complete_object_type(ty, pos.0, pos.1)?;
        if ty.checked_size_of(&self.struct_sizes).is_none() {
            return Err(CompileError::new(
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
                self.resolve_and_instantiate_type(ty, self.current_line, self.current_col)?;
                let _ = self.is_empty_type(ty, (self.current_line, self.current_col))?;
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
        if let Some((class_part, _)) = Self::split_static_member_name(name)
            && !class_part.is_empty()
        {
            self.ensure_class_instantiated(class_part, self.current_line, self.current_col)?;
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
            return self.analyze_global_identifier(name);
        }
        if let Some(var) = self.lookup_var(name) {
            if var.is_global && *name != var.name {
                *name = var.name.clone();
            }
            Ok(var.ty.clone())
        } else if let Some(&val) = self.enum_values.get(name) {
            let enum_ty = self
                .enum_types
                .get(name)
                .map(|t| self.enum_type(t))
                .unwrap_or(Type::Int);
            *expr = Expr::IntLiteral(val as i128, enum_ty.clone());
            Ok(enum_ty)
        } else if let Some(member) = self.resolve_qualified_class_member(name)? {
            match member {
                QualifiedClassMember::Static(qual, ty) => {
                    *name = qual;
                    Ok(ty)
                }
                QualifiedClassMember::Enumerator(value, ty) => {
                    *expr = Expr::IntLiteral(value as i128, ty.clone());
                    Ok(ty)
                }
            }
        } else if let Some(cls) = self.current_class.clone() {
            let owned_name = name.clone();
            self.analyze_class_member_identifier(expr, &cls, &owned_name)
        } else if let Some(ty) = self.resolve_function_identifier(name) {
            Ok(ty)
        } else {
            Err(CompileError::unresolved_name(
                format!("Undeclared variable or identifier '{}'", name),
                self.current_line,
                self.current_col,
            ))
        }
    }

    /// Resolves a `Class::member` id-expression where the class part names a
    /// class in the hierarchy: a static data member or an enumerator of a base
    /// class ([expr.ref]/2, [class.member.lookup]/4, /9).
    fn resolve_qualified_class_member(
        &mut self,
        name: &str,
    ) -> Result<Option<QualifiedClassMember>, CompileError> {
        let Some((head, rest)) = name.split_once("::") else {
            return Ok(None);
        };
        let head_class = if self.struct_layouts.contains_key(head) {
            head.to_string()
        } else if let Some(alias) = QualifiedName::new(head).implicit_alias()
            && self.struct_layouts.contains_key(alias.as_ref())
        {
            alias.into_owned()
        } else {
            return Ok(None);
        };
        let pos = ExprPos::new(self.current_line, self.current_col);
        let (naming_class, member) = self.resolve_qualified_member_target(&head_class, rest);
        if let Some((qual, ty)) = self.resolve_member_static_variable(&naming_class, member, pos)? {
            return Ok(Some(QualifiedClassMember::Static(qual, ty)));
        }
        if let MemberLookup::Found { decls, .. } =
            self.member_lookup(&naming_class, member, MemberFilter::All)
            && decls.len() == 1
            && let MemberKind::Enumerator(qual) = &decls[0].kind
            && let Some(value) = self.enum_values.get(qual).copied()
        {
            let ty = self
                .enum_types
                .get(qual)
                .map(|t| self.enum_type(t))
                .unwrap_or(Type::Int);
            return Ok(Some(QualifiedClassMember::Enumerator(value, ty)));
        }
        Ok(None)
    }

    fn analyze_global_identifier(&self, name: &mut String) -> Result<Type, CompileError> {
        let global_name = name.strip_prefix("::").unwrap_or(name);
        if let Some(var) = self
            .global_vars
            .get(global_name)
            .or_else(|| self.lookup_var(global_name))
        {
            return Ok(var.ty.clone());
        }
        self.resolve_function_identifier(name).ok_or_else(|| {
            CompileError::unresolved_name(
                format!("Undeclared variable or identifier '{}'", name),
                self.current_line,
                self.current_col,
            )
        })
    }

    fn resolve_unqualified_instance_field(&self, name: &str) -> Option<(Expr, Type)> {
        let class = self.current_class.as_deref()?;
        if self.current_func_lacks_this
            || name.contains("::")
            || self
                .scopes
                .iter()
                .any(|scope| scope.vars.contains_key(name) || scope.using_decls.contains_key(name))
        {
            return None;
        }
        let field = self.find_field_in_class(class, name)?;
        let mut ty = field.ty;
        if self.current_func_is_const && !field.is_mutable && !ty.is_reference() && !ty.is_const() {
            ty = Type::Const(Box::new(ty));
        }
        let member = Expr::MemberAccess {
            object: Box::new(Expr::This),
            member: name.to_string(),
            is_arrow: true,
            pos: ExprPos::new(self.current_line, self.current_col),
        };
        Some((member, ty))
    }

    /// Resolves an identifier against the current class's members.
    fn analyze_class_member_identifier(
        &mut self,
        expr: &mut Expr,
        cls: &str,
        name: &str,
    ) -> Result<Type, CompileError> {
        if let Some(context) = self.lambda_this.last().cloned()
            && let Some(fld) = self.find_field_in_class(&context.class, name)
        {
            let pos = ExprPos::new(self.current_line, self.current_col);
            *expr = Expr::MemberAccess {
                object: Box::new(super::lambda_this::lambda_member_object(&context, pos)),
                member: name.to_string(),
                is_arrow: !context.is_copy,
                pos,
            };
            let mut ret_ty = fld.ty.clone();
            if context.is_const && !fld.is_mutable && !ret_ty.is_reference() && !ret_ty.is_const() {
                ret_ty = Type::Const(Box::new(ret_ty));
            }
            return Ok(ret_ty);
        }
        if let Some(ty) = self.resolve_class_scope_constant(expr, cls, name) {
            return Ok(ty);
        }
        if self.find_method_in_class(cls, name).is_some()
            || self.functions.contains_key(name)
            || self
                .functions
                .contains_key(QualifiedName::new(name).alternate().as_ref())
        {
            return Ok(Type::Function {
                return_type: Box::new(Type::Int),
                param_types: Vec::new(),
                qualifiers: FunctionQualifiers::default(),
            });
        }
        // A nested class is in the scope of its enclosing classes, so a member
        // of `S::I` can name `S`'s statics unqualified ([basic.scope.class]/1).
        let mut scope = QualifiedName::new(cls).parent();
        while let Some(current) = scope {
            if let Some(ty) = self.resolve_class_scope_constant(expr, &current, name) {
                return Ok(ty);
            }
            scope = QualifiedName::new(&current).parent();
        }
        Err(CompileError::unresolved_name(
            format!("Undeclared variable or identifier '{}'", name),
            self.current_line,
            self.current_col,
        ))
    }

    /// Resolves `name` as a static data member or enumerator declared in
    /// `class`, rewriting `expr` to its qualified spelling or folded value.
    fn resolve_class_scope_constant(
        &mut self,
        expr: &mut Expr,
        class: &str,
        name: &str,
    ) -> Option<Type> {
        let qual = format!("{}::{}", class, name);
        if let Some(var) = self.lookup_var(&qual) {
            let var = var.clone();
            if let Some(val) = self.static_const_values.get(&qual).copied() {
                *expr = Expr::IntLiteral(val, var.ty.clone());
            } else {
                *expr = Expr::Identifier(qual);
            }
            return Some(var.ty.clone());
        }
        if let Some(&val) = self.enum_values.get(&qual) {
            let enum_ty = self
                .enum_types
                .get(&qual)
                .map(|t| self.enum_type(t))
                .unwrap_or(Type::Int);
            *expr = Expr::IntLiteral(val as i128, enum_ty.clone());
            return Some(enum_ty);
        }
        None
    }
}
