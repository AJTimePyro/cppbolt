//! Explicit cast analysis.

use crate::sema::initialization::conversions::apply_conversion_function;
use crate::sema::*;

use super::cast_validation::CastInit;

impl Sema {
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
        for base in crate::sema::templates::classes::nested_lookup::class_bases(self, sname) {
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

    pub(super) fn analyze_cast(
        &mut self,
        kind: CastKind,
        target_type: &mut Type,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        self.resolve_and_instantiate_type(target_type, self.current_line, self.current_col)?;
        let expr_ty = self.with_expected_type(Some(target_type), |s| {
            s.analyze_expr_keeping_reference(expr)
        })?;
        match kind {
            CastKind::Const => {
                self.validate_const_cast(&expr_ty, target_type, expr)?;
                return Ok(target_type.clone());
            }
            CastKind::Dynamic => {
                self.validate_dynamic_cast(&expr_ty, target_type, expr)?;
                return Ok(target_type.clone());
            }
            CastKind::Reinterpret => {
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
            _ => {}
        }
        if let Some(ty) = self.try_class_conversion(expr, target_type, &expr_ty)? {
            return Ok(ty);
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
        if let Some(ty) = self.apply_cast_init(kind, target_type, expr, &expr_ty)? {
            return Ok(ty);
        }
        Ok(target_type.clone())
    }

    fn dynamic_cast_source_class(
        &self,
        expr_ty: &Type,
        target_type: &Type,
    ) -> Result<String, CompileError> {
        let err = |msg: &str| CompileError::new(msg, self.current_line, self.current_col);
        let src_clean = expr_ty.strip_reference().strip_const();
        match (target_type.is_pointer(), target_type.is_reference()) {
            (true, false) => match src_clean {
                Type::Pointer(p) => match p.strip_reference().strip_const() {
                    Type::Struct(s) => Ok(s.clone()),
                    _ => Err(err("dynamic_cast: source type is not a pointer to a class")),
                },
                _ => Err(err("dynamic_cast: source type is not a pointer to a class")),
            },
            (false, true) => match src_clean {
                Type::Struct(s) => Ok(s.clone()),
                _ => Err(err("dynamic_cast: source type is not a class lvalue")),
            },
            _ => Err(err(
                "dynamic_cast: target type is not a pointer or reference to a class",
            )),
        }
    }

    fn validate_dynamic_cast(
        &mut self,
        expr_ty: &Type,
        target_type: &Type,
        expr: &Expr,
    ) -> Result<(), CompileError> {
        self.uses_rtti = true;
        let err = |msg: String| CompileError::new(msg, self.current_line, self.current_col);
        let src_class = self.dynamic_cast_source_class(expr_ty, target_type)?;
        let clean_tgt = target_type.strip_reference().strip_const();
        let tgt_is_void =
            matches!(clean_tgt, Type::Pointer(p) if matches!(p.strip_const(), Type::Void));
        let tgt_class = if tgt_is_void {
            None
        } else {
            let inner = match clean_tgt {
                Type::Pointer(p) => p.strip_reference().strip_const(),
                other => other,
            };
            match inner {
                Type::Struct(s) => Some(s.clone()),
                _ => {
                    return Err(err(
                        "dynamic_cast: target type is not a pointer or reference to a class"
                            .to_string(),
                    ));
                }
            }
        };
        let is_const_target = |ty: &Type| match ty.strip_reference() {
            Type::Pointer(inner) => inner.is_const(),
            Type::Const(inner) => match inner.as_ref() {
                Type::Pointer(p) => p.is_const(),
                _ => true,
            },
            _ => false,
        };
        if is_const_target(expr_ty) && !is_const_target(target_type) {
            return Err(err("dynamic_cast casts away qualifiers".to_string()));
        }
        if target_type.is_reference() && !expr.is_lvalue() {
            return Err(err(
                "dynamic_cast: reference form requires a glvalue operand".to_string(),
            ));
        }
        if !self
            .struct_layouts
            .get(&src_class)
            .is_some_and(|l| l.has_vtable)
        {
            return Err(err(format!(
                "dynamic_cast: source type '{src_class}' is not polymorphic"
            )));
        }
        if let Some(tgt) = &tgt_class
            && !self.struct_layouts.contains_key(tgt)
        {
            return Err(err(format!(
                "dynamic_cast: target type '{tgt}' is incomplete"
            )));
        }
        Ok(())
    }

    /// Runs a user-defined conversion for a class operand when the target does
    /// not already bind to it.
    fn try_class_conversion(
        &mut self,
        expr: &mut Expr,
        target_type: &Type,
        expr_ty: &Type,
    ) -> Result<Option<Type>, CompileError> {
        let Type::Struct(sname) = expr_ty.strip_reference().strip_const() else {
            return Ok(None);
        };
        // A reference target that the operand already binds to needs no
        // conversion function: `static_cast<T&&>(t)` is a direct bind,
        // even when T has an `operator bool` or another conversion.
        let binds_directly = target_type.is_reference()
            && match target_type.deref_type().map(|t| t.strip_const()) {
                Some(Type::Struct(target)) => {
                    QualifiedName::new(target).matches(QualifiedName::new(sname))
                        || self.base_conversion_ok(sname, target)
                }
                _ => false,
            };
        if binds_directly {
            return Ok(None);
        }
        let is_const = expr_ty.strip_reference().is_const();
        for conv_name in
            crate::sema::initialization::assignment::conversion_name_candidates(target_type)
        {
            if let Some(sig) = self.find_method_in_class_for_receiver(sname, &conv_name, is_const) {
                return apply_conversion_function(self, expr, sig, target_type).map(Some);
            }
        }
        self.try_chained_conversion(expr, target_type, sname, is_const, expr_ty)
    }

    /// Rewrites a static, C-style or functional cast to a class type as a
    /// constructor call ([expr.static.cast]/4, [expr.cast]/4).
    fn apply_cast_init(
        &mut self,
        kind: CastKind,
        target_type: &Type,
        expr: &mut Expr,
        expr_ty: &Type,
    ) -> Result<Option<Type>, CompileError> {
        if !matches!(
            kind,
            CastKind::Static | CastKind::CStyle | CastKind::Functional
        ) {
            return Ok(None);
        }
        // C-style and functional casts share static_cast semantics for
        // pointer/reference conversions, including the virtual-base rule.
        self.validate_static_cast(expr_ty, target_type)?;
        let probe = kind == CastKind::CStyle;
        match self.try_cast_ctor_init(expr_ty, target_type, expr, probe)? {
            CastInit::Applied(ty) => Ok(Some(ty)),
            // [expr.cast]/4: a class value can only be produced by a
            // constructor; reinterpret_cast cannot name a class type.
            CastInit::NoConstructor => Err(CompileError::new(
                format!(
                    "cannot cast '{}' to '{}': no matching constructor",
                    expr_ty.to_c_type(),
                    target_type.to_c_type()
                ),
                self.current_line,
                self.current_col,
            )),
            CastInit::NotApplicable => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poly_layout(bases: Vec<String>) -> StructLayout {
        StructLayout {
            is_class: false,
            is_final: false,
            has_user_declared_constructors: false,
            base_classes: bases,
            base_access: vec![],
            base_virtual: vec![],
            virtual_bases: vec![],
            virtual_base_offsets: vec![],
            nonvirtual_size: 4,
            vbptr_offset: None,
            base_offsets: vec![],
            direct_base_offsets: vec![],
            fields: vec![],
            size: 4,
            align: 4,
            has_vtable: true,
            vtable_slots: vec![],
            vtables: vec![],
            dropped_vtables: Vec::new(),
            private_members: HashSet::default(),
            protected_members: HashSet::default(),
            is_abstract: false,
            pure_virtuals: HashSet::default(),
            final_methods: Vec::new(),
        }
    }

    #[test]
    fn dynamic_cast_rejects_casting_away_const_on_reference() {
        let mut sema = Sema::new();
        sema.struct_layouts
            .insert("B".to_string(), poly_layout(vec![]));
        sema.struct_layouts
            .insert("D".to_string(), poly_layout(vec!["B".to_string()]));
        let id = Expr::Identifier("cb".to_string());
        let const_b_ref = Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(
            "B".to_string(),
        )))));
        let d_ref = Type::Reference(Box::new(Type::Struct("D".to_string())));
        let const_d_ref = Type::Reference(Box::new(Type::Const(Box::new(Type::Struct(
            "D".to_string(),
        )))));
        let b_const_ptr = Type::Const(Box::new(Type::Pointer(Box::new(Type::Struct(
            "B".to_string(),
        )))));
        let d_ptr = Type::Pointer(Box::new(Type::Struct("D".to_string())));

        assert!(
            sema.validate_dynamic_cast(&const_b_ref, &d_ref, &id)
                .is_err()
        );
        assert!(
            sema.validate_dynamic_cast(&const_b_ref, &const_d_ref, &id)
                .is_ok()
        );
        assert!(
            sema.validate_dynamic_cast(&b_const_ptr, &d_ptr, &id)
                .is_ok()
        );
    }
}
