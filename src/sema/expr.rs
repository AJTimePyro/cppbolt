use super::conversion_apply::apply_conversion_function;
use super::*;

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
    pub(super) fn analyze_expr_keeping_reference(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        let _guard = self
            .depth
            .expressions()
            .enter(self.current_line, self.current_col)?;
        self.analyze_expr_raw(expr)
    }
    pub(super) fn analyze_expr_raw(&mut self, expr: &mut Expr) -> Result<Type, CompileError> {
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

    fn analyze_type_query_expr(&mut self, expr: &mut Expr) -> Result<Type, CompileError> {
        match expr {
            Expr::SizeofType(ty) => {
                let pos = (self.current_line, self.current_col);
                if !self.resolve_sizeof_variable_template(ty, pos)? {
                    self.resolve_and_instantiate_type(ty, pos.0, pos.1)?;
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
                self.resolve_and_instantiate_type(ty, self.current_line, self.current_col)?;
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

    fn try_chained_conversion(
        &mut self,
        expr: &mut Expr,
        target_type: &Type,
        sname: &str,
        is_const: bool,
        expr_ty: &Type,
    ) -> Result<Option<Type>, CompileError> {
        // A user-defined conversion may be followed by a standard
        // conversion, so `operator bool` can serve a cast to `int`.
        let plain = QualifiedName::new(sname).plain().to_string();
        let mut prefixes = vec![format!("{sname}::operator "), format!("{plain}::operator ")];
        for base in super::template_nested_lookup::class_bases(self, sname) {
            prefixes.push(format!("{base}::operator "));
            prefixes.push(format!("{}::operator ", QualifiedName::new(&base).plain()));
        }
        let mut convertible: Vec<(String, u8)> = self
            .functions
            .iter()
            .filter(|(key, _)| prefixes.iter().any(|prefix| key.starts_with(prefix)))
            .flat_map(|(_, sigs)| sigs.iter())
            .filter(|sig| {
                sig.param_types.len() == 1
                    && sig.return_type.is_scalar()
                    && self.can_assign_expr(target_type, &sig.return_type, None)
            })
            .map(|sig| {
                let from = sig.return_type.strip_reference().strip_const();
                let to = target_type.strip_reference().strip_const();
                let rank = if from == to {
                    2
                } else if self.is_promotion(from, to) {
                    1
                } else {
                    0
                };
                (sig.name.clone(), rank)
            })
            .collect();
        convertible.sort();
        convertible.dedup();
        if let Some(best_rank) = convertible.iter().map(|(_, rank)| *rank).max() {
            let best: Vec<String> = convertible
                .iter()
                .filter(|(_, rank)| *rank == best_rank)
                .map(|(name, _)| name.clone())
                .collect();
            if best.len() > 1 {
                return Err(CompileError::new(
                    format!(
                        "conversion from '{}' to '{}' is ambiguous",
                        expr_ty.to_c_type(),
                        target_type.to_c_type()
                    ),
                    self.current_line,
                    self.current_col,
                ));
            }
            if let Some(sig) = self.find_method_in_class_for_receiver(sname, &best[0], is_const) {
                return Ok(Some(apply_conversion_function(
                    self,
                    expr,
                    sig,
                    target_type,
                )?));
            }
        }
        Ok(None)
    }

    fn analyze_cast(
        &mut self,
        kind: CastKind,
        target_type: &mut Type,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        self.resolve_and_instantiate_type(target_type, self.current_line, self.current_col)?;
        let expr_ty = self.with_expected_type(Some(target_type), |s| s.analyze_expr(expr))?;
        if kind == CastKind::Reinterpret {
            if target_type.is_reference() && !expr.is_lvalue() {
                return Err(CompileError::new(
                    "reinterpret_cast to reference type requires an lvalue operand",
                    self.current_line,
                    self.current_col,
                ));
            }
            self.validate_reinterpret_cast(&expr_ty, target_type)?;
            return Ok(target_type.clone());
        }
        if let Type::Struct(sname) = expr_ty.strip_reference().strip_const() {
            let conv_name = format!("operator {}", target_type.to_c_type());
            let is_const = expr_ty.strip_reference().is_const();
            if let Some(sig) = self.find_method_in_class_for_receiver(sname, &conv_name, is_const) {
                return apply_conversion_function(self, expr, sig, target_type);
            }
            if let Some(result) =
                self.try_chained_conversion(expr, target_type, sname, is_const, &expr_ty)?
            {
                return Ok(result);
            }
        }
        let enum_explicit =
            matches!(target_type.strip_const(), Type::Enum(_)) && expr_ty.is_integer();
        if kind == CastKind::Functional
            && target_type.is_scalar()
            && !enum_explicit
            && !self.can_assign_expr(target_type, &expr_ty, Some(expr))
        {
            return Err(CompileError::new(
                format!(
                    "cannot convert '{}' to '{}' in functional cast",
                    expr_ty.to_c_type(),
                    target_type.to_c_type()
                ),
                self.current_line,
                self.current_col,
            ));
        }
        if kind == CastKind::Static {
            self.validate_static_cast(&expr_ty, target_type)?;
        }
        Ok(target_type.clone())
    }

    fn validate_static_cast(&self, src: &Type, target: &Type) -> Result<(), CompileError> {
        let src_inner = src.deref_type().or(Some(src)).map(|t| t.strip_const());
        let tgt_inner = target
            .deref_type()
            .or(Some(target))
            .map(|t| t.strip_const());
        if let (Some(Type::Struct(s_src)), Some(Type::Struct(s_tgt))) = (src_inner, tgt_inner)
            && (target.is_pointer() && src.is_pointer()
                || target.is_reference()
                    && (src.is_reference() || matches!(src.strip_const(), Type::Struct(_))))
            && s_src != s_tgt
            && !self.is_subclass(s_src, s_tgt)
            && !self.is_subclass(s_tgt, s_src)
        {
            return Err(CompileError::new(
                format!(
                    "static_cast from '{}' to '{}', which are not related by inheritance, is not allowed",
                    src.to_c_type(),
                    target.to_c_type()
                ),
                self.current_line,
                self.current_col,
            ));
        }
        Ok(())
    }

    fn validate_reinterpret_cast(&self, src: &Type, target: &Type) -> Result<(), CompileError> {
        let clean_src = src.strip_const().strip_reference();
        let clean_tgt = target.strip_const().strip_reference();
        let is_ref = target.is_reference() || src.is_reference();
        let invalid_float = !is_ref
            && (matches!(clean_src, Type::Float | Type::Double)
                || matches!(clean_tgt, Type::Float | Type::Double));
        let invalid_struct = !is_ref
            && (matches!(clean_src, Type::Struct(_)) || matches!(clean_tgt, Type::Struct(_)));
        let valid = (clean_src.is_pointer() || clean_src == &Type::Nullptr)
            && (clean_tgt.is_pointer() || clean_tgt.is_integer())
            || clean_src.is_integer() && clean_tgt.is_pointer()
            || target.is_reference();

        if invalid_float || invalid_struct || !valid {
            return Err(CompileError::new(
                format!(
                    "reinterpret_cast from '{}' to '{}' is not allowed",
                    src.to_c_type(),
                    target.to_c_type()
                ),
                self.current_line,
                self.current_col,
            ));
        }
        Ok(())
    }

    /// Reports a name that is visible through more than one using-directive
    /// or through a using-declaration and a using-directive at the same time.
    pub(super) fn check_ambiguous_name(&self, name: &str) -> Result<(), CompileError> {
        let mut providers: Vec<String> = Vec::new();
        if self.using_decls.contains_key(name) {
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

    pub(super) fn analyze_identifier(&mut self, expr: &mut Expr) -> Result<Type, CompileError> {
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
            *name = self.global_vars[name].name.clone();
            return Ok(ty);
        }
        if let Some(global_name) = name.strip_prefix("::") {
            return self.analyze_global_identifier(name, global_name);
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
                .map(|t| Type::Enum(t.clone()))
                .unwrap_or(Type::Int);
            *expr = Expr::IntLiteral(val, enum_ty.clone());
            Ok(enum_ty)
        } else if let Some(cls) = self.current_class.clone() {
            let owned_name = name.clone();
            self.analyze_class_member_identifier(expr, &cls, &owned_name)
        } else if let Some(sigs) = self.functions.get(name) {
            let sig = expected_type::select_function_sig(sigs, self.expected_type.as_ref());
            Ok(Type::Pointer(Box::new(Type::Function {
                return_type: Box::new(sig.return_type.clone()),
                param_types: sig.param_types.clone(),
                qualifiers: sig.qualifiers,
            })))
        } else {
            Err(CompileError::unresolved_name(
                format!("Undeclared variable or identifier '{}'", name),
                self.current_line,
                self.current_col,
            ))
        }
    }

    /// Resolves an identifier against the current class's members.
    fn analyze_class_member_identifier(
        &mut self,
        expr: &mut Expr,
        cls: &str,
        name: &str,
    ) -> Result<Type, CompileError> {
        if let Some(fld) = self.find_field_in_class(cls, name) {
            *expr = Expr::MemberAccess {
                object: Box::new(Expr::This),
                member: name.to_string(),
                is_arrow: true,
                pos: ExprPos::new(self.current_line, self.current_col),
            };
            let mut ret_ty = fld.ty.clone();
            if self.current_func_is_const && !ret_ty.is_reference() && !ret_ty.is_const() {
                ret_ty = Type::Const(Box::new(ret_ty));
            }
            return Ok(ret_ty);
        }
        let qual = format!("{}::{}", cls, name);
        if let Some(var) = self.lookup_var(&qual) {
            let var = var.clone();
            if let Some(val) = self.static_const_values.get(&qual).copied() {
                *expr = Expr::IntLiteral(val as i64, var.ty.clone());
            } else {
                *expr = Expr::Identifier(qual);
            }
            return Ok(var.ty.clone());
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
        Err(CompileError::unresolved_name(
            format!("Undeclared variable or identifier '{}'", name),
            self.current_line,
            self.current_col,
        ))
    }

    fn analyze_global_identifier(&self, raw: &str, name: &str) -> Result<Type, CompileError> {
        if let Some(var) = self.global_vars.get(name) {
            Ok(var.ty.clone())
        } else if let Some(var) = self.lookup_var(name) {
            Ok(var.ty.clone())
        } else if let Some(sigs) = self.functions.get(name) {
            let sig = expected_type::select_function_sig(sigs, self.expected_type.as_ref());
            Ok(Type::Pointer(Box::new(Type::Function {
                return_type: Box::new(sig.return_type.clone()),
                param_types: sig.param_types.clone(),
                qualifiers: sig.qualifiers,
            })))
        } else {
            Err(CompileError::unresolved_name(
                format!("Undeclared variable or identifier '{}'", raw),
                self.current_line,
                self.current_col,
            ))
        }
    }

    pub(super) fn analyze_initializer(&mut self, expr: &mut Expr) -> Result<Type, CompileError> {
        match expr {
            Expr::InitializerList { elements, .. } => {
                for item in elements {
                    self.analyze_expr(item)?;
                }
                Ok(Type::Void)
            }
            Expr::TypedInitList { ty, elements, pos } => {
                let p = *pos;
                self.resolve_and_instantiate_type(ty, p.line, p.col)?;
                let explicit_ty = ty.clone();
                self.resolve_list_init(&explicit_ty, elements, InitContext::DirectList, p)
            }
            _ => Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expression kind"
            )),
        }
    }
}
