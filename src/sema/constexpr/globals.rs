//! Registration of namespace-scope constexpr values used in constant
//! expressions and non-type template arguments.

use super::values::ConstPointer;
use crate::diagnostics::ErrorKind;
use crate::sema::*;

pub(in crate::sema) fn opt_unless_static_assert<T>(
    result: Result<T, CompileError>,
) -> Result<Option<T>, CompileError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(err)
            if err.kind == ErrorKind::Internal
                || (!matches!(
                    err.kind,
                    ErrorKind::IncompleteType | ErrorKind::Substitution
                ) && err.message.starts_with("static assertion failed")) =>
        {
            Err(err)
        }
        Err(_) => Ok(None),
    }
}

impl Sema {
    /// Registers one constexpr global in declaration order and returns the
    /// map keys it wrote. A value becomes visible only once its declaration
    /// has been reached, while earlier values remain available to later
    /// initializers (for example `constexpr bool b = !a;`).
    pub(in crate::sema) fn register_constexpr_global(
        &mut self,
        decl: &Decl,
        probe_calls: bool,
    ) -> Result<Vec<String>, CompileError> {
        let mut written = Vec::new();
        let Decl::GlobalVar { name, ty, init, .. } = decl else {
            return Ok(written);
        };
        let Some(init) = init else {
            return Ok(written);
        };
        // A trait-derived initializer needs the instantiated member value,
        // and pointer comparisons need the already-registered pointer values.
        let pointers = self.static_pointer_values.clone();
        let sizes = self.struct_sizes.clone();
        let floats = self.static_float_values.clone();
        let constants = self.static_const_values.clone();
        let steps = std::cell::Cell::new(0);
        let env = super::eval::ConstexprEnv {
            struct_sizes: Some(&sizes),
            constants: Some(&constants),
            pointers: Some(&pointers),
            floats: Some(&floats),
            namespace: name.rsplit_once("::").map(|(scope, _)| scope),
            steps: Some(&steps),
            ..Default::default()
        };
        let scoped_env = super::eval::ConstexprEnv {
            constants: Some(&self.static_const_values),
            sema: Some(self),
            ..env
        };
        let mut integral = opt_unless_static_assert(
            super::eval::eval_integral_constexpr_with_env(init, scoped_env),
        )?;
        if integral.is_none()
            && ty.is_const()
            && let Some(wrapped) = super::calls::wrap_user_conversion(init, ty, scoped_env)
        {
            integral = opt_unless_static_assert(super::eval::eval_integral_constexpr_with_env(
                &wrapped, scoped_env,
            ))?;
        }
        if integral.is_none()
            && probe_calls
            && ty.is_const()
            && !ty.is_floating()
            && !ty.is_pointer()
            && crate::sema::templates::non_type::expr_contains_call(init)
        {
            let saved_open = self.open_namespaces.clone();
            let saved_line = self.current_line;
            let saved_col = self.current_col;
            let mut probe = self.clone();
            if let Some(ns) = env.namespace {
                probe.open_namespace_prefixes(ns);
            }
            let mut analyzed_init = init.clone();
            if opt_unless_static_assert(probe.analyze_expr(&mut analyzed_init))?.is_some() {
                steps.set(0);
                let probe_env = super::eval::ConstexprEnv {
                    struct_sizes: Some(&probe.struct_sizes),
                    constants: Some(&probe.static_const_values),
                    pointers: Some(&probe.static_pointer_values),
                    floats: Some(&probe.static_float_values),
                    namespace: env.namespace,
                    steps: Some(&steps),
                    sema: Some(&probe),
                    ..Default::default()
                };
                integral = opt_unless_static_assert(
                    super::eval::eval_integral_constexpr_with_env(&analyzed_init, probe_env),
                )?;
                // Preserve template instantiations from successful probes so
                // subsequent globals reuse them, while failed probes stay
                // isolated in the discarded clone.
                if integral.is_some() {
                    probe.open_namespaces = saved_open;
                    probe.current_line = saved_line;
                    probe.current_col = saved_col;
                    *self = probe;
                }
            }
        }
        let floating = if ty.is_const() && ty.is_floating() {
            let scoped_env = super::eval::ConstexprEnv {
                constants: Some(&self.static_const_values),
                sema: Some(self),
                ..env
            };
            opt_unless_static_assert(super::floating_point::eval_float(init, scoped_env))?
        } else {
            None
        };
        let value = integral.or_else(|| {
            let spelling = crate::parser::types::arrays::expr_to_dependent_str(init)?;
            self.eval_dependent_nontype(&spelling)
        });
        if ty.is_const()
            && let Some(value) = value
        {
            self.static_const_values.insert(name.clone(), value);
            written.push(name.clone());
        }
        self.insert_pointer_constant(name, ty, init, &env);
        if let Some(value) = floating {
            self.static_float_values.insert(name.clone(), value);
        }
        self.register_constexpr_object(name, ty, init, env);
        Ok(written)
    }

    fn register_constexpr_object(
        &mut self,
        name: &str,
        ty: &Type,
        init: &Expr,
        env: super::eval::ConstexprEnv<'_>,
    ) {
        if !ty.is_const() {
            return;
        }
        self.register_constexpr_array(name, ty, init, env);
        self.register_constexpr_struct(name, ty, init, env);
    }

    fn register_constexpr_array(
        &mut self,
        name: &str,
        ty: &Type,
        init: &Expr,
        env: super::eval::ConstexprEnv<'_>,
    ) {
        if matches!(ty.strip_const(), Type::Array(..))
            && let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } =
                init
        {
            let mut values = HashMap::default();
            let mut float_values = HashMap::default();
            for (index, value) in elements.iter().enumerate() {
                if let Ok(value) = super::eval::eval_integral_constexpr_with_env(value, env) {
                    values.insert(format!("[{}]", index), value);
                } else if let Ok(value) = super::floating_point::eval_float(value, env) {
                    float_values.insert(format!("[{}]", index), value);
                }
            }
            if !float_values.is_empty() {
                self.insert_float_array_values(name, float_values);
            }
            if !values.is_empty() {
                self.insert_array_values(name, values);
                self.static_pointer_values
                    .insert(name.to_string(), ConstPointer::Object(name.to_string(), 0));
            }
        }
    }

    fn register_constexpr_struct(
        &mut self,
        name: &str,
        ty: &Type,
        init: &Expr,
        env: super::eval::ConstexprEnv<'_>,
    ) {
        let Type::Struct(class) = ty.strip_const() else {
            return;
        };
        let mut values = HashMap::default();
        match init {
            Expr::TypedInitList { elements, .. } | Expr::InitializerList { elements, .. } => {
                let ctor_env = super::eval::ConstexprEnv {
                    sema: Some(self),
                    ..env
                };
                // A brace init of a class with constructors selects one
                // (possibly through a user conversion, e.g. `B{L()}` with
                // `B(int)`); evaluate its fields instead of zipping fields
                // against the raw elements.
                let candidates: Vec<crate::ast::decl::FunctionDecl> = self
                    .constexpr_functions
                    .get(&format!("{class}::{class}"))
                    .map(|list| {
                        list.iter()
                            .filter(|d| d.qualifiers.is_constexpr)
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                let mut ctor_values = None;
                if !candidates.is_empty() {
                    let refs: Vec<_> = candidates.iter().collect();
                    let arg_types = elements
                        .iter()
                        .map(|e| super::types::local_expression_type(e, ctor_env))
                        .collect::<Option<Vec<_>>>();
                    let picked = arg_types.as_ref().and_then(|tys| {
                        super::overloads::select_overload(&refs, tys, elements, self)
                    });
                    let decl = match picked {
                        Some(decl) => Some((decl.clone(), elements.clone())),
                        None => refs.iter().find_map(|cand| {
                            let wrapped: Vec<Expr> = elements
                                .iter()
                                .zip(cand.params.iter())
                                .map(|(e, p)| {
                                    super::calls::wrap_user_conversion(e, &p.ty, ctor_env)
                                        .unwrap_or_else(|| e.clone())
                                })
                                .collect();
                            let tys = wrapped
                                .iter()
                                .map(|e| super::types::local_expression_type(e, ctor_env))
                                .collect::<Option<Vec<_>>>()?;
                            super::overloads::select_overload(&refs, &tys, &wrapped, self)
                                .filter(|d| std::ptr::eq(*d, *cand))
                                .map(|d| (d.clone(), wrapped))
                        }),
                    };
                    if let Some((decl, args)) = decl
                        && let Some(fields) =
                            super::calls::eval_constructor_fields(&decl, &args, ctor_env)
                    {
                        ctor_values = Some(fields.ints);
                        self.expand_nested_constructor_fields(
                            class,
                            &decl,
                            ctor_values.as_mut().unwrap(),
                            ctor_env,
                        );
                    }
                }
                if let Some(ctor_values) = ctor_values {
                    values = ctor_values;
                } else {
                    let fields = self
                        .struct_layouts
                        .get(class)
                        .map(|layout| layout.fields.clone())
                        .unwrap_or_default();
                    for (field, value) in fields.iter().zip(elements) {
                        if let Ok(value) = super::eval::eval_integral_constexpr_with_env(value, env)
                        {
                            values.insert(field.name.clone(), value);
                        } else if let Ok(value) = super::floating_point::eval_float(value, env) {
                            self.insert_float_field(name, &field.name, value);
                        }
                    }
                }
            }
            Expr::Call { callee, args, .. } => {
                let Expr::Identifier(ctor) = &**callee else {
                    return;
                };
                let key = format!("{}::{}", class, ctor);
                let decl = self
                    .constexpr_functions
                    .get(&key)
                    .and_then(|list| list.first())
                    .cloned();
                if let Some(decl) = decl {
                    let ctor_env = super::eval::ConstexprEnv {
                        sema: Some(self),
                        ..env
                    };
                    if let Some(fields) =
                        super::calls::eval_constructor_fields(&decl, args, ctor_env)
                    {
                        values = fields.ints;
                    }
                    let ctor_env = super::eval::ConstexprEnv {
                        sema: Some(self),
                        ..env
                    };
                    self.expand_nested_constructor_fields(class, &decl, &mut values, ctor_env);
                    self.expand_array_fields(class, &decl, &mut values);
                    let ctor_env = super::eval::ConstexprEnv {
                        sema: Some(self),
                        ..env
                    };
                    for (field, value) in
                        super::floating_point::eval_constructor_float_fields(&decl, args, ctor_env)
                    {
                        self.insert_float_field(name, &field, value);
                    }
                }
            }
            Expr::Identifier(source) => {
                if let Some(fields) = self.static_object_values.get(source).cloned() {
                    values = fields;
                }
                let float_fields = self
                    .static_object_float_values
                    .get(source)
                    .cloned()
                    .unwrap_or_default();
                for (field, value) in float_fields {
                    self.insert_float_field(name, &field, value);
                }
            }
            _ => {}
        }
        if !values.is_empty() {
            self.insert_object_values(name, class, values);
        }
    }

    pub(in crate::sema) fn expand_nested_constructor_fields(
        &self,
        class: &str,
        decl: &crate::ast::decl::FunctionDecl,
        values: &mut HashMap<String, i128>,
        env: super::eval::ConstexprEnv<'_>,
    ) {
        let Some(layout) = self.struct_layouts.get(class) else {
            return;
        };
        for (field, initializers, _) in &decl.ctor_initializers {
            let is_base = layout.base_classes.iter().any(|base| base == field);
            let subclass = if is_base {
                field
            } else {
                let Some(member) = layout.fields.iter().find(|item| item.name == *field) else {
                    continue;
                };
                let crate::ast::types::Type::Struct(class) = member.ty.strip_const() else {
                    continue;
                };
                class
            };
            let Some(subctor) = self
                .constexpr_functions
                .get(&format!("{}::{}", subclass, subclass))
                .and_then(|list| list.first())
            else {
                continue;
            };
            let Some(init) = initializers.first() else {
                continue;
            };
            let Some(value) = self.constructor_initializer_value(init, values) else {
                continue;
            };
            let arg = crate::ast::expr::Expr::IntLiteral(value, crate::ast::types::Type::Int);
            if let Some(subfields) =
                super::calls::eval_constructor_fields(subctor, std::slice::from_ref(&arg), env)
            {
                for (name, value) in subfields.ints {
                    let key = if is_base {
                        name
                    } else {
                        format!("{}.{}", field, name)
                    };
                    values.insert(key, value);
                }
            }
        }
    }

    pub(in crate::sema) fn expand_array_fields(
        &self,
        class: &str,
        decl: &crate::ast::decl::FunctionDecl,
        values: &mut HashMap<String, i128>,
    ) {
        let Some(layout) = self.struct_layouts.get(class) else {
            return;
        };
        for (field, initializers, _) in &decl.ctor_initializers {
            let Some(member) = layout.fields.iter().find(|item| item.name == *field) else {
                continue;
            };
            let crate::ast::types::Type::Array(..) = member.ty.strip_const() else {
                continue;
            };
            for (index, element) in initializers.iter().enumerate() {
                let Some(value) = self.constructor_initializer_value(element, values) else {
                    continue;
                };
                values.insert(format!("{}[{}]", field, index), value);
            }
        }
    }

    fn constructor_initializer_value(
        &self,
        expr: &Expr,
        values: &HashMap<String, i128>,
    ) -> Option<i128> {
        match expr {
            Expr::Identifier(param) => values.get(param).copied(),
            _ => super::eval::eval_integral_constexpr(expr, Some(&self.struct_sizes)).ok(),
        }
    }

    fn insert_float_array_values(&mut self, name: &str, values: HashMap<String, f64>) {
        for (key, value) in values {
            self.static_object_float_values
                .entry(name.to_string())
                .or_default()
                .insert(key.clone(), value);
        }
    }

    fn insert_float_field(&mut self, object: &str, field: &str, value: f64) {
        self.static_object_float_values
            .entry(object.to_string())
            .or_default()
            .insert(field.to_string(), value);
    }

    fn insert_array_values(&mut self, name: &str, values: HashMap<String, i128>) {
        self.static_object_values.insert(name.to_string(), values);
    }

    fn insert_object_values(&mut self, name: &str, class: &str, values: HashMap<String, i128>) {
        let _ = class;
        self.static_object_values.insert(name.to_string(), values);
    }

    /// Re-registers a pointer constant from the analysed initializer. Analysis
    /// rewrites `&S::f` to its mangled method name, which codegen also sees.
    pub(in crate::sema) fn register_pointer_global(&mut self, decl: &Decl) {
        let Decl::GlobalVar { name, ty, init, .. } = decl else {
            return;
        };
        let Some(init) = init else {
            return;
        };
        let is_pointer = ty.is_pointer()
            || matches!(ty.strip_const(), Type::Nullptr | Type::MemberPointer { .. });
        if !ty.is_const() || !is_pointer {
            return;
        }
        let steps = std::cell::Cell::new(0);
        let env = super::eval::ConstexprEnv {
            struct_sizes: Some(&self.struct_sizes),
            constants: Some(&self.static_const_values),
            pointers: Some(&self.static_pointer_values),
            sema: Some(self),
            steps: Some(&steps),
            ..Default::default()
        };
        if let Some(pointer) = ConstPointer::from_expr(init, &env) {
            self.static_pointer_values.insert(name.to_string(), pointer);
        }
    }

    fn insert_pointer_constant(
        &mut self,
        name: &str,
        ty: &Type,
        init: &Expr,
        env: &super::eval::ConstexprEnv<'_>,
    ) {
        let is_pointer = ty.is_pointer()
            || matches!(ty.strip_const(), Type::Nullptr | Type::MemberPointer { .. });
        if ty.is_const()
            && is_pointer
            && let Some(pointer) = ConstPointer::from_expr(init, env)
        {
            self.static_pointer_values.insert(name.to_string(), pointer);
        }
    }

    /// Collects every namespace-scope constexpr value, including ones declared
    /// later, for `static_assert` evaluation. `static_assert` has always folded
    /// against the whole program's constants; only NTTP folding is
    /// declaration-ordered. The pre-pass removes just the constexpr-global keys
    /// afterwards, keeping class-template constants registered while evaluating
    /// initializers (their instantiations stay cached and will not re-register).
    pub(in crate::sema) fn collect_constexpr_globals(
        &mut self,
        declarations: &[Decl],
    ) -> Result<crate::collections::HashMap<String, i128>, CompileError> {
        let mut written = Vec::new();
        for decl in declarations {
            written.extend(self.register_constexpr_global(decl, true)?);
        }
        let all = self.static_const_values.clone();
        for key in written {
            self.static_const_values.remove(&key);
        }
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_unless_static_assert_propagates_internal_and_static_assert_only() {
        let internal = CompileError::new("boom", 1, 1).with_kind(ErrorKind::Internal);
        assert!(opt_unless_static_assert::<()>(Err(internal)).is_err());

        let sa = CompileError::new("static assertion failed: x", 1, 1);
        assert!(opt_unless_static_assert::<()>(Err(sa)).is_err());

        let non_const = CompileError::new("expression is not an integer constant expression", 1, 1);
        assert!(matches!(
            opt_unless_static_assert::<()>(Err(non_const)),
            Ok(None)
        ));

        let incomplete = CompileError::incomplete_type("S", "incomplete", 1, 1);
        assert!(matches!(
            opt_unless_static_assert::<()>(Err(incomplete)),
            Ok(None)
        ));

        let subst = CompileError::new("static assertion failed: sfinae", 1, 1)
            .with_kind(ErrorKind::Substitution);
        assert!(matches!(
            opt_unless_static_assert::<()>(Err(subst)),
            Ok(None)
        ));
    }
}
