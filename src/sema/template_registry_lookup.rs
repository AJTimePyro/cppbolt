//! Non-type template argument resolution and nested-type lookup.

use super::pack_expansion::TemplateArg;
use super::template_deduce::{parse_types_list, split_template_call_name};
use super::template_nested_lookup::{
    count_base_paths, declares_member_alias, nested_type_declarers, selected_class_definition,
};
use super::*;
use crate::diagnostics::ErrorKind;
use crate::name::QualifiedName;
use std::collections::HashSet;

impl Sema {
    /// Splits `Trait<Args...>::member` at the last `::` that is not nested
    /// inside template argument brackets.
    pub(super) fn split_static_member_name(name: &str) -> Option<(&str, &str)> {
        let bytes = name.as_bytes();
        let mut depth = 0i32;
        let mut i = bytes.len();
        while i > 0 {
            i -= 1;
            match bytes[i] {
                b'>' => depth += 1,
                b'<' => depth -= 1,
                b':' if i + 1 < bytes.len() && bytes[i + 1] == b':' && depth == 0 => {
                    return Some((&name[..i], &name[i + 2..]));
                }
                _ => {}
            }
        }
        None
    }

    /// Evaluates a dependent non-type argument expression (for example
    /// `!is_integral<int>::value`) using the constants of instantiated static
    /// const members that are in scope.
    pub(super) fn eval_dependent_nontype(&mut self, expr_str: &str) -> Option<i128> {
        self.resolve_nontype_expression(expr_str, None, (self.current_line, self.current_col))
            .ok()
            .and_then(|arg| match arg {
                Type::NonType(value) | Type::TypedNonType(value, _) => Some(value),
                _ => None,
            })
    }

    pub(super) fn resolve_nontype_expression(
        &mut self,
        expr_str: &str,
        mapping: Option<&HashMap<String, TemplateArg>>,
        pos: (usize, usize),
    ) -> Result<Type, CompileError> {
        let invalid = || {
            CompileError::new(
                "template argument for non-type parameter must be a constant expression",
                pos.0,
                pos.1,
            )
            .with_kind(ErrorKind::Substitution)
        };
        let wrapped = format!("({expr_str})");
        let tokens = crate::lexer::Lexer::new(&wrapped)
            .tokenize()
            .map_err(|_| invalid())?;
        let mut parser = crate::parser::Parser::new(tokens);
        parser.allow_unknown_types = true;
        for name in self
            .class_templates
            .keys()
            .chain(self.alias_templates.keys())
            .chain(self.variable_templates.keys())
        {
            parser.register_template_name(name);
        }
        if let Some(mapping) = mapping {
            parser.active_type_params.push(
                mapping
                    .iter()
                    .filter(|(_, arg)| matches!(arg, TemplateArg::Type(_)))
                    .map(|(name, _)| name.clone())
                    .collect(),
            );
            for (name, arg) in mapping {
                if matches!(arg, TemplateArg::Template(..)) {
                    parser.register_template_name(name);
                }
            }
        }
        let mut expr = parser.parse_expr().map_err(|_| invalid())?;
        if let Some(mapping) = mapping {
            super::template_subst::substitute_expr(&mut expr, mapping, None)
                .map_err(|error| error.with_kind(ErrorKind::Substitution))?;
        }
        let value = self.fold_nontype_expr(&mut expr, pos, |_| invalid())?;
        Ok(super::constexpr_eval::typed_nontype_arg(
            &expr,
            value,
            Some(self),
        ))
    }

    pub(super) fn fold_nontype_expression(&mut self, expr: &Expr) -> Result<i128, CompileError> {
        self.fold_nontype_expr(
            &mut expr.clone(),
            (self.current_line, self.current_col),
            std::convert::identity,
        )
    }

    fn fold_nontype_expr(
        &mut self,
        expr: &mut Expr,
        pos: (usize, usize),
        map_eval_error: impl FnOnce(CompileError) -> CompileError,
    ) -> Result<i128, CompileError> {
        self.instantiate_nontype_refs(expr, pos)?;
        super::constexpr_eval::eval_constexpr_with_sema(expr, self, Some(&self.static_const_values))
            .map_err(map_eval_error)
    }

    fn instantiate_nontype_refs(
        &mut self,
        expr: &mut Expr,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        if let Expr::SizeofType(ty) = expr
            && self.resolve_sizeof_variable_template(ty, pos)?
        {
            return Ok(());
        }
        match expr {
            Expr::Identifier(name) if name.contains('<') => {
                if self
                    .instantiate_variable_template(name, self.current_line, self.current_col)?
                    .is_none()
                    && name.contains("::")
                {
                    self.resolve_static_const_nontype(name, self.current_line, self.current_col)?;
                }
            }
            Expr::Identifier(name) => {
                let plain = name.trim_start_matches("::");
                if let Some(symbol) = self.lookup_var(name)
                    && symbol.is_global
                    && self.static_const_values.contains_key(&symbol.name)
                {
                    *name = symbol.name.clone();
                } else if self.static_const_values.contains_key(plain) {
                    *name = plain.to_string();
                }
            }
            Expr::SizeofType(ty) | Expr::AlignofType(ty) => {
                self.resolve_and_instantiate_type(ty, pos.0, pos.1)?;
                if matches!(ty.strip_const(), Type::Void)
                    || matches!(ty.strip_const(), Type::Struct(name) if !self.struct_sizes.contains_key(name))
                {
                    return Err(CompileError::new(
                        "invalid type in non-type template argument",
                        pos.0,
                        pos.1,
                    )
                    .with_kind(ErrorKind::Substitution));
                }
            }
            Expr::SizeofExpr(inner) => {
                let ty = self.resolve_decltype_type(inner, true, None, pos.0, pos.1)?;
                *expr = Expr::SizeofType(ty.strip_reference().clone());
                self.instantiate_nontype_refs(expr, pos)?;
            }
            Expr::Noexcept(inner, _) => {
                self.resolve_decltype_type(inner, false, None, pos.0, pos.1)?;
                *expr = Expr::BoolLiteral(!self.is_potentially_throwing(inner));
            }
            Expr::Cast {
                target_type, expr, ..
            } => {
                self.resolve_and_instantiate_type(target_type, pos.0, pos.1)?;
                self.instantiate_nontype_refs(expr, pos)?;
            }
            Expr::Unary { expr, .. } => self.instantiate_nontype_refs(expr, pos)?,
            Expr::Binary { left, right, .. } => {
                self.instantiate_nontype_refs(left, pos)?;
                self.instantiate_nontype_refs(right, pos)?;
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.instantiate_nontype_refs(cond, pos)?;
                self.instantiate_nontype_refs(then_expr, pos)?;
                self.instantiate_nontype_refs(else_expr, pos)?;
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn resolve_bound_nontype_arg(
        &mut self,
        arg: &mut Type,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        if let Type::DependentNonType(expr) = arg {
            if let Ok(typed) = self.resolve_nontype_expression(expr, None, pos) {
                *arg = typed;
            }
            return Ok(());
        }
        if let Type::Struct(name) = arg
            && let Some(symbol) = self.lookup_var(name)
            && let Some(&value) = self.static_const_values.get(&symbol.name)
        {
            *arg = super::constexpr_eval::integral_template_argument(value, &symbol.ty);
            return Ok(());
        }
        let name = match arg {
            Type::Struct(name) => Some(name.clone()),
            Type::TemplateInstance { .. } => Some(arg.to_c_type()),
            _ => None,
        };
        self.try_resolve_nontype_arg(arg, pos.0, pos.1)?;
        if let Type::NonType(value) = arg
            && let Some(name) = name
            && let Some(symbol) = self.lookup_var(&name)
        {
            *arg = super::constexpr_eval::integral_template_argument(*value, &symbol.ty);
        }
        Ok(())
    }

    /// Folds a non-type template argument spelled as a static const member or
    /// an expression over such members into a concrete constant.
    pub(super) fn try_resolve_nontype_arg(
        &mut self,
        arg: &mut Type,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        match arg {
            Type::Struct(name) => {
                if let Some(value) = self.resolve_static_const_nontype(name, line, col)? {
                    *arg = Type::NonType(value);
                } else if let Some(value) = self.static_const_values.get(name).copied() {
                    // A namespace-scope constexpr variable used as a non-type
                    // argument parses as an opaque name; its folded value was
                    // collected with the other compile-time constants.
                    *arg = Type::NonType(value);
                } else if name.contains('<')
                    && self
                        .instantiate_variable_template(name, line, col)?
                        .is_some()
                    && let Some(value) = self.static_const_values.get(name).copied()
                {
                    *arg = Type::NonType(value);
                }
            }
            Type::DependentNonType(expr) => {
                // A fully qualified spelling like `::C::n` is parsed as a
                // dependent expression, but it names a folded constant. Try
                // the plain spelling before evaluating it as an expression.
                let plain = expr.strip_prefix("::").unwrap_or(expr);
                if let Some(value) = self.static_const_values.get(plain).copied() {
                    *arg = Type::NonType(value);
                } else if let Some(value) = self.eval_dependent_nontype(expr) {
                    *arg = Type::NonType(value);
                }
            }
            Type::TemplateInstance { .. } => {
                // A variable template reference such as `is_integral_v<T>`
                // parses as a TemplateInstance; fold it to its constant.
                let rendered = arg.to_c_type();
                if self
                    .instantiate_variable_template(&rendered, line, col)?
                    .is_some()
                    && let Some(value) = self.static_const_values.get(&rendered).copied()
                {
                    *arg = Type::NonType(value);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Evaluates a static const data member used as a non-type template
    /// argument, e.g. `std::is_integral<int>::value`. The owning class is
    /// instantiated on demand so its constant is registered first.
    pub(super) fn resolve_static_const_nontype(
        &mut self,
        name: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<i128>, CompileError> {
        let Some((class_part, member)) = Self::split_static_member_name(name) else {
            return Ok(None);
        };
        let Some((base, args_str)) = super::template_deduce::split_template_call_name(class_part)
        else {
            return Ok(None);
        };
        let known: Vec<String> = self.class_templates.keys().cloned().collect();
        let Ok(mut args) = super::template_deduce::parse_types_list(args_str, &known) else {
            return Ok(None);
        };
        // Expand alias and nested type arguments before instantiating the
        // owner, so `Trait<Alias<T>>::value` reads the right specialization.
        for arg in &mut args {
            if self.resolve_and_instantiate_type(arg, line, col).is_err() {
                return Ok(None);
            }
        }
        let inst = match self.instantiate_class_template(base, &args, line, col) {
            Ok(inst) => inst,
            Err(error)
                if error.kind == ErrorKind::Substitution
                    && error.message.starts_with("Template '") =>
            {
                return Ok(None);
            }
            Err(error) if error.kind == ErrorKind::Substitution => {
                return Err(error.with_kind(ErrorKind::Semantic));
            }
            Err(error) => return Err(error),
        };
        let plain = QualifiedName::new(&inst).plain();
        let value = self
            .static_const_values
            .get(&format!("{}::{}", inst, member))
            .copied()
            .or_else(|| {
                self.static_const_values
                    .get(&format!("{}::{}", plain, member))
                    .copied()
            });
        // The call-site spelling can omit defaults on the owning class.
        if let Some(value) = value {
            self.alias_static_fields(&inst, class_part);
            self.static_const_values.insert(name.to_string(), value);
        }
        Ok(value)
    }

    /// Resolve a nested type through the owner and, when absent there, its
    /// base classes. The search stops at a class that declares the name, so a
    /// derived member hides an inherited one.
    fn finish_nested_type_lookup(
        &self,
        owner: &str,
        member: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<(String, Option<Type>)>, CompileError> {
        let declarers = nested_type_declarers(self, owner, member);
        if declarers.len() > 1 {
            let paths: usize = declarers
                .iter()
                .map(|decl| count_base_paths(self, owner, decl, &mut HashSet::new()))
                .sum();
            if paths > 1 {
                let error = CompileError::new(
                    format!("ambiguous nested type '{}' in '{}'", member, owner),
                    line,
                    col,
                );
                return Err(if self.in_substitution_context {
                    error.with_kind(ErrorKind::Substitution)
                } else {
                    error
                });
            }
        }
        let Some(declarer) = declarers.first() else {
            return Ok(Some((owner.to_string(), None)));
        };
        let qualified = format!("{}::{}", declarer, member);
        let ty = self
            .lookup_type_alias(&qualified)
            .unwrap_or_else(|| Type::Struct(qualified.clone()));
        self.check_nested_type_access(&qualified, line, col)?;
        Ok(Some((declarer.clone(), Some(ty))))
    }

    /// Resolves a qualified name to its type. Missing nested types yield
    /// `None`; instantiation errors stay hard.
    pub(super) fn resolve_nested_type_name(
        &mut self,
        name: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<(String, Option<Type>)>, CompileError> {
        // A nested member of a concrete specialization can have a stale alias
        // registered from a different definition (for example the primary).
        // Validate it against the selected definition below instead.
        if !name.contains(">::")
            && let Some(alias) = self.lookup_type_alias(name)
        {
            self.check_nested_type_access(name, line, col)?;
            return Ok(Some((name.to_string(), Some(alias))));
        }
        if !name.contains(">::")
            && let Some((owner, member)) = name.rsplit_once("::")
        {
            return self.finish_nested_type_lookup(owner, member, line, col);
        }
        let Some(gt_pos) = name.rfind('>') else {
            return Ok(None);
        };
        if !name[gt_pos..].starts_with(">::") {
            return Ok(None);
        }
        let inst_part = &name[..gt_pos + 1];
        let Some((tmpl_name, args_str)) = split_template_call_name(inst_part) else {
            return Ok(None);
        };
        let known: Vec<String> = self
            .class_templates
            .keys()
            .chain(self.alias_templates.keys())
            .cloned()
            .collect();
        let Ok(mut args) = parse_types_list(args_str, &known) else {
            return Ok(None);
        };
        for arg in &mut args {
            // A static const member used as a non-type argument (for example
            // `is_integral<T>::value`) is a constant, not a nested type.
            self.try_resolve_nontype_arg(arg, line, col)?;
            self.resolve_and_instantiate_type(arg, line, col)?;
        }
        // An error while instantiating the base template is outside the
        // signature's immediate context, even if it names a dependent type.
        let inst = self
            .instantiate_class_template(tmpl_name, &args, line, col)
            .map_err(|error| {
                // A missing nested template is a substitution failure in the
                // immediate context; an error from instantiating an existing
                // base template stays hard.
                if error.kind == ErrorKind::Substitution && !error.message.starts_with("Template '")
                {
                    error.with_kind(ErrorKind::Semantic)
                } else {
                    error
                }
            })?;
        let member = &name[gt_pos + 3..];
        if let Some((owner, Some(ty))) = self.finish_nested_type_lookup(&inst, member, line, col)? {
            return Ok(Some((owner, Some(ty))));
        }
        if selected_class_definition(self, &inst)
            .is_some_and(|class| !declares_member_alias(&class, member))
        {
            return Ok(Some((inst, None)));
        }
        Ok(Some((inst, None)))
    }

    /// Resolves a delayed `sizeof` operand type, instantiating a qualified
    /// owner on demand when its nested type comes from a base class.
    pub(super) fn resolve_type_name_for_sizeof(
        &mut self,
        name: &str,
    ) -> Result<Option<Type>, CompileError> {
        Ok(self
            .resolve_nested_type_name(name, 0, 0)?
            .and_then(|(_, ty)| ty))
    }
}
