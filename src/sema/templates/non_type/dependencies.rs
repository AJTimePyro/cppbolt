//! Resolution of names and instantiations in non-type template arguments.

use crate::diagnostics::ErrorKind;
use crate::sema::templates::resolve_types::ResolveMode;
use crate::sema::*;

impl Sema {
    /// Splits `Trait<Args...>::member` at the last `::` that is not nested
    /// inside template argument brackets.
    pub(in crate::sema) fn split_static_member_name(name: &str) -> Option<(&str, &str)> {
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
    pub(in crate::sema) fn eval_dependent_nontype(&mut self, expr_str: &str) -> Option<i128> {
        self.resolve_nontype_expression(expr_str, None, (self.current_line, self.current_col))
            .ok()
            .and_then(|arg| match arg {
                Type::NonType(value) | Type::TypedNonType(value, _) => Some(value),
                _ => None,
            })
    }

    pub(in crate::sema) fn instantiate_nontype_refs(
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
            Expr::Identifier(name) => self.resolve_nontype_identifier(name, pos)?,
            Expr::SizeofType(ty) | Expr::AlignofType(ty) | Expr::IsEmptyType(ty) => {
                self.resolve_nontype_size_query(ty, pos)?;
            }
            Expr::MemberAccess { .. } => self.resolve_member_access_refs(expr, pos)?,
            Expr::SizeofExpr(inner) => {
                let ty = self.resolve_decltype_type(inner, true, None, pos.0, pos.1)?;
                *expr = Expr::SizeofType(ty.strip_reference().clone());
                self.instantiate_nontype_refs(expr, pos)?;
            }
            Expr::Noexcept(inner, _) => {
                let is_nothrow = self.eval_noexcept_operand(inner, pos)?;
                *expr = Expr::BoolLiteral(is_nothrow);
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
            Expr::Call { callee, args, .. } => {
                if let Expr::Identifier(name) = &**callee {
                    self.instantiate_call_template(name, args, pos)?;
                } else {
                    self.instantiate_nontype_refs(callee, pos)?;
                }
                for arg in args {
                    self.instantiate_nontype_refs(arg, pos)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn resolve_nontype_identifier(
        &mut self,
        name: &mut String,
        (line, col): (usize, usize),
    ) -> Result<(), CompileError> {
        if name.contains('<')
            && self
                .instantiate_variable_template(name, line, col)?
                .is_some()
        {
            return Ok(());
        }
        if let Some(symbol) = self.resolve_nontype_static_member(name, line, col)? {
            *name = symbol.name;
        } else if let Some(symbol) = self.lookup_var(name)
            && symbol.is_global
            && self.static_const_values.contains_key(&symbol.name)
        {
            *name = symbol.name.clone();
        } else if let Some(plain) = name.strip_prefix("::")
            && self.static_const_values.contains_key(plain)
        {
            *name = plain.to_string();
        }
        Ok(())
    }

    fn resolve_nontype_size_query(
        &mut self,
        ty: &mut Type,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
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
        Ok(())
    }

    /// Instantiates a function template named by a call in a non-type
    /// argument, so its body is available to the constexpr evaluator.
    fn instantiate_call_template(
        &mut self,
        name: &str,
        args: &[Expr],
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        let Some((base, _)) =
            crate::sema::templates::deduction::arguments::split_template_call_name(name)
        else {
            return Ok(());
        };
        if self.ordinary_function_templates(base).is_empty() {
            return Ok(());
        }
        let arg_types: Vec<Type> = args
            .iter()
            .map(|arg| {
                crate::sema::constexpr::types::constant_type(arg, Some(self)).unwrap_or(Type::Int)
            })
            .collect();
        self.try_resolve_function_template_call(
            name,
            &arg_types,
            args,
            crate::ast::expr::ExprPos::new(pos.0, pos.1),
        )?;
        Ok(())
    }

    fn resolve_member_access_refs(
        &mut self,
        expr: &mut Expr,
        (line, col): (usize, usize),
    ) -> Result<(), CompileError> {
        if let Expr::MemberAccess { object, member, .. } = expr
            && let Expr::Identifier(name) = &**object
            && name.contains('<')
            && let Some(symbol) =
                self.resolve_nontype_static_member(&format!("{name}::{member}"), line, col)?
        {
            *expr = Expr::Identifier(symbol.name);
        }
        Ok(())
    }

    pub(in crate::sema) fn resolve_bound_nontype_arg(
        &mut self,
        arg: &mut Type,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        if let Type::DependentNonType(expr) = arg {
            if expr.starts_with(crate::sema::templates::packs::expand::REFERENCE_ARG_PREFIX)
                || expr.starts_with(crate::sema::templates::packs::expand::ADDRESS_ARG_PREFIX)
            {
                return Ok(());
            }
            match self.resolve_nontype_expression(expr, None, pos) {
                Ok(typed) => *arg = typed,
                // A non-constant spelling stays unresolved for later,
                // parameter-aware evaluation. A hard error, such as a failed
                // assertion in an instantiated body, must not be discarded.
                Err(error) if error.kind == ErrorKind::Substitution => {}
                Err(error) => return Err(error),
            }
            return Ok(());
        }
        if let Type::Struct(name) = arg
            && let Some(symbol) = self.lookup_var(name)
            && let Some(&value) = self.static_const_values.get(&symbol.name)
        {
            *arg = crate::sema::constexpr::eval::integral_template_argument(value, &symbol.ty);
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
            *arg = crate::sema::constexpr::eval::integral_template_argument(*value, &symbol.ty);
        }
        Ok(())
    }

    /// Folds a non-type template argument spelled as a static const member or
    /// an expression over such members into a concrete constant.
    pub(in crate::sema) fn try_resolve_nontype_arg(
        &mut self,
        arg: &mut Type,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        match arg {
            Type::Struct(name) | Type::DependentNested(name) => {
                if let Some(value) = self.resolve_static_const_nontype(name, line, col)? {
                    *arg = value;
                } else if let Some(value) = self.static_const_values.get(name).copied() {
                    // A namespace-scope constexpr variable used as a non-type
                    // argument parses as an opaque name; its folded value was
                    // collected with the other compile-time constants.
                    *arg = Type::NonType(value);
                } else if let Some(value) = self.local_constants().get(name).copied() {
                    // A local constexpr variable parses the same way.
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
    pub(in crate::sema) fn resolve_static_const_nontype(
        &mut self,
        name: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<Type>, CompileError> {
        let Some(symbol) = self.resolve_nontype_static_member(name, line, col)? else {
            return Ok(None);
        };
        Ok(self.static_const_values.get(&symbol.name).map(|&value| {
            crate::sema::constexpr::eval::integral_template_argument(value, &symbol.ty)
        }))
    }

    fn resolve_nontype_static_member(
        &mut self,
        name: &str,
        line: usize,
        col: usize,
    ) -> Result<Option<VarSymbol>, CompileError> {
        let Some((class_part, member)) = Self::split_static_member_name(name) else {
            return Ok(None);
        };
        let class_part = class_part.trim_start_matches("::");
        let inst = if let Some(formed) = self.formed_member_class(class_part) {
            formed
        } else if let Some((base, args_str)) =
            crate::sema::templates::deduction::arguments::split_template_call_name(class_part)
        {
            let Ok(mut args) = self.parse_class_template_args(args_str) else {
                return Ok(None);
            };
            // Expand alias and nested type arguments before instantiating the
            // owner, so `Trait<Alias<T>>::value` reads the right specialization.
            match self.resolve_template_arg_types_with_mode(
                base,
                &mut args,
                true,
                ResolveMode::FormClass,
                (line, col),
            ) {
                Ok(()) => {}
                Err(error) if error.kind == ErrorKind::Substitution => return Ok(None),
                Err(error) => return Err(error),
            }
            match self.instantiate_class_template(base, &args, line, col) {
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
            }
        } else {
            match self.ensure_class_instantiated(class_part, line, col) {
                Ok(Some(inst)) => inst,
                Ok(None) => return Ok(None),
                Err(error) if error.kind == ErrorKind::Substitution => {
                    return Err(error.with_kind(ErrorKind::Semantic));
                }
                Err(error) => return Err(error),
            }
        };
        Ok(self.find_static_member_symbol(&inst, member))
    }
}
