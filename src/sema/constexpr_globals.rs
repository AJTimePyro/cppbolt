//! Registration of namespace-scope constexpr values used in constant
//! expressions and non-type template arguments.

use super::constexpr_value::ConstPointer;
use super::*;

impl Sema {
    /// Registers one constexpr global in declaration order and returns the
    /// map keys it wrote. A value becomes visible only once its declaration
    /// has been reached, while earlier values remain available to later
    /// initializers (for example `constexpr bool b = !a;`).
    pub(super) fn register_constexpr_global(&mut self, decl: &Decl) -> Vec<String> {
        let mut written = Vec::new();
        let Decl::GlobalVar { name, ty, init, .. } = decl else {
            return written;
        };
        let Some(init) = init else {
            return written;
        };
        // A trait-derived initializer needs the instantiated member value,
        // and pointer comparisons need the already-registered pointer values.
        let pointers = self.static_pointer_values.clone();
        let sizes = self.struct_sizes.clone();
        let floats = self.static_float_values.clone();
        let steps = std::cell::Cell::new(0);
        let env = crate::sema::constexpr_eval::ConstexprEnv {
            struct_sizes: Some(&sizes),
            pointers: Some(&pointers),
            floats: Some(&floats),
            steps: Some(&steps),
            ..Default::default()
        };
        let value = crate::sema::constexpr_eval::eval_integral_constexpr_with_env(init, env)
            .ok()
            .or_else(|| {
                let spelling = crate::parser::types_array::expr_to_dependent_str(init)?;
                self.eval_dependent_nontype(&spelling)
            });
        if ty.is_const()
            && let Some(value) = value
        {
            self.static_const_values.insert(name.clone(), value);
            written.push(name.clone());
            if let Some(short) = name.rsplit("::").next() {
                self.static_const_values.insert(short.to_string(), value);
                written.push(short.to_string());
            }
        }
        self.insert_pointer_constant(name, ty, init, &env);
        if ty.is_const() && ty.strip_const().is_floating() {
            let floats = self.static_float_values.clone();
            let float_env = crate::sema::constexpr_eval::ConstexprEnv {
                struct_sizes: Some(&sizes),
                floats: Some(&floats),
                steps: Some(&steps),
                ..Default::default()
            };
            if let Ok(value) = super::constexpr_float::eval_float(init, float_env) {
                self.static_float_values.insert(name.clone(), value);
                if let Some(short) = name.rsplit("::").next() {
                    self.static_float_values.insert(short.to_string(), value);
                }
            }
        }
        self.register_constexpr_object(name, ty, init, env);
        written
    }

    fn register_constexpr_object(
        &mut self,
        name: &str,
        ty: &Type,
        init: &Expr,
        env: crate::sema::constexpr_eval::ConstexprEnv<'_>,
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
        env: crate::sema::constexpr_eval::ConstexprEnv<'_>,
    ) {
        if matches!(ty.strip_const(), Type::Array(..))
            && let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } =
                init
        {
            let mut values = HashMap::new();
            let mut float_values = HashMap::new();
            for (index, value) in elements.iter().enumerate() {
                if let Ok(value) =
                    super::constexpr_eval::eval_integral_constexpr(value, Some(&self.struct_sizes))
                {
                    values.insert(format!("[{}]", index), value);
                } else if let Ok(value) = super::constexpr_float::eval_float(value, env) {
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
                if let Some(short) = name.rsplit("::").next() {
                    self.static_pointer_values.insert(
                        short.to_string(),
                        ConstPointer::Object(short.to_string(), 0),
                    );
                }
            }
        }
    }

    fn register_constexpr_struct(
        &mut self,
        name: &str,
        ty: &Type,
        init: &Expr,
        env: crate::sema::constexpr_eval::ConstexprEnv<'_>,
    ) {
        let Type::Struct(class) = ty.strip_const() else {
            return;
        };
        let mut values = HashMap::new();
        match init {
            Expr::TypedInitList { elements, .. } | Expr::InitializerList { elements, .. } => {
                let fields = self
                    .struct_layouts
                    .get(class)
                    .map(|layout| layout.fields.clone())
                    .unwrap_or_default();
                for (field, value) in fields.iter().zip(elements) {
                    if let Ok(value) = super::constexpr_eval::eval_integral_constexpr(
                        value,
                        Some(&self.struct_sizes),
                    ) {
                        values.insert(field.name.clone(), value);
                    } else if let Ok(value) = super::constexpr_float::eval_float(value, env) {
                        self.insert_float_field(name, &field.name, value);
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
                    if let Some(fields) =
                        super::constexpr_call::eval_constructor_fields(&decl, args, env)
                    {
                        values = fields.ints;
                    }
                    self.expand_nested_constructor_fields(class, &decl, &mut values, env);
                    self.expand_array_fields(class, &decl, &mut values);
                    for (field, value) in
                        super::constexpr_float::eval_constructor_float_fields(&decl, args, env)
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

    pub(super) fn expand_nested_constructor_fields(
        &self,
        class: &str,
        decl: &crate::ast::decl::FunctionDecl,
        values: &mut HashMap<String, i128>,
        env: crate::sema::constexpr_eval::ConstexprEnv<'_>,
    ) {
        let inits = decl.ctor_initializers.clone();
        let layouts = self.struct_layouts.clone();
        let ctors = self.constexpr_functions.clone();
        for (field, initializers) in inits {
            let Some(layout) = layouts.get(class) else {
                continue;
            };
            let is_base = layout.base_classes.iter().any(|base| base == &field);
            let subclass = if is_base {
                field.clone()
            } else {
                let Some(member) = layout.fields.iter().find(|item| item.name == field) else {
                    continue;
                };
                let crate::ast::types::Type::Struct(class) = member.ty.strip_const() else {
                    continue;
                };
                class.clone()
            };
            let Some(subctor) = ctors
                .get(&format!("{}::{}", subclass, subclass))
                .and_then(|list| list.first())
                .cloned()
            else {
                continue;
            };
            let Some(init) = initializers.first() else {
                continue;
            };
            let value = match init {
                crate::ast::expr::Expr::Identifier(param) => {
                    let Some(value) = values.get(param).copied() else {
                        continue;
                    };
                    value
                }
                _ => {
                    let Ok(value) = super::constexpr_eval::eval_integral_constexpr(
                        init,
                        Some(&self.struct_sizes),
                    ) else {
                        continue;
                    };
                    value
                }
            };
            let arg =
                crate::ast::expr::Expr::IntLiteral(value as i64, crate::ast::types::Type::Int);
            if let Some(subfields) = super::constexpr_call::eval_constructor_fields(
                &subctor,
                std::slice::from_ref(&arg),
                env,
            ) {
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

    pub(super) fn expand_array_fields(
        &self,
        class: &str,
        decl: &crate::ast::decl::FunctionDecl,
        values: &mut HashMap<String, i128>,
    ) {
        for (field, initializers) in &decl.ctor_initializers {
            let Some(layout) = self.struct_layouts.get(class) else {
                continue;
            };
            let Some(member) = layout.fields.iter().find(|item| item.name == *field) else {
                continue;
            };
            let crate::ast::types::Type::Array(..) = member.ty.strip_const() else {
                continue;
            };
            for (index, element) in initializers.iter().enumerate() {
                let value = match element {
                    crate::ast::expr::Expr::Identifier(param) => {
                        let Some(value) = values.get(param).copied() else {
                            continue;
                        };
                        value
                    }
                    _ => {
                        let Ok(value) = super::constexpr_eval::eval_integral_constexpr(
                            element,
                            Some(&self.struct_sizes),
                        ) else {
                            continue;
                        };
                        value
                    }
                };
                values.insert(format!("{}[{}]", field, index), value);
            }
        }
    }

    fn insert_float_array_values(&mut self, name: &str, values: HashMap<String, f64>) {
        for (key, value) in values {
            self.static_object_float_values
                .entry(name.to_string())
                .or_default()
                .insert(key.clone(), value);
            if let Some(short) = name.rsplit("::").next() {
                self.static_object_float_values
                    .entry(short.to_string())
                    .or_default()
                    .insert(key, value);
            }
        }
    }

    fn insert_float_field(&mut self, object: &str, field: &str, value: f64) {
        self.static_object_float_values
            .entry(object.to_string())
            .or_default()
            .insert(field.to_string(), value);
        if let Some(short) = object.rsplit("::").next() {
            self.static_object_float_values
                .entry(short.to_string())
                .or_default()
                .insert(field.to_string(), value);
        }
    }

    fn insert_array_values(&mut self, name: &str, values: HashMap<String, i128>) {
        self.static_object_values
            .insert(name.to_string(), values.clone());
        if let Some(short) = name.rsplit("::").next() {
            self.static_object_values.insert(short.to_string(), values);
        }
    }

    fn insert_object_values(&mut self, name: &str, class: &str, values: HashMap<String, i128>) {
        let _ = class;
        self.static_object_values
            .insert(name.to_string(), values.clone());
        if let Some(short) = name.rsplit("::").next() {
            self.static_object_values.insert(short.to_string(), values);
        }
    }

    /// Re-registers a pointer constant from the analysed initializer. Analysis
    /// rewrites `&S::f` to its mangled method name, which codegen also sees.
    pub(super) fn register_pointer_global(&mut self, decl: &Decl) {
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
        let env = crate::sema::constexpr_eval::ConstexprEnv {
            struct_sizes: Some(&self.struct_sizes),
            constants: Some(&self.static_const_values),
            pointers: Some(&self.static_pointer_values),
            sema: Some(self),
            steps: Some(&steps),
            ..Default::default()
        };
        if let Some(pointer) = ConstPointer::from_expr(init, &env) {
            self.static_pointer_values
                .insert(name.to_string(), pointer.clone());
            if let Some(short) = name.rsplit("::").next() {
                self.static_pointer_values
                    .insert(short.to_string(), pointer);
            }
        }
    }

    fn insert_pointer_constant(
        &mut self,
        name: &str,
        ty: &Type,
        init: &Expr,
        env: &crate::sema::constexpr_eval::ConstexprEnv<'_>,
    ) {
        let is_pointer = ty.is_pointer()
            || matches!(ty.strip_const(), Type::Nullptr | Type::MemberPointer { .. });
        if ty.is_const()
            && is_pointer
            && let Some(pointer) = ConstPointer::from_expr(init, env)
        {
            self.static_pointer_values
                .insert(name.to_string(), pointer.clone());
            if let Some(short) = name.rsplit("::").next() {
                self.static_pointer_values
                    .insert(short.to_string(), pointer);
            }
        }
    }

    /// Collects every namespace-scope constexpr value, including ones declared
    /// later, for `static_assert` evaluation. `static_assert` has always folded
    /// against the whole program's constants; only NTTP folding is
    /// declaration-ordered. The pre-pass removes just the constexpr-global keys
    /// afterwards, keeping class-template constants registered while evaluating
    /// initializers (their instantiations stay cached and will not re-register).
    pub(super) fn collect_constexpr_globals(
        &mut self,
        declarations: &[Decl],
    ) -> std::collections::HashMap<String, i128> {
        let mut written = Vec::new();
        for decl in declarations {
            written.extend(self.register_constexpr_global(decl));
        }
        let all = self.static_const_values.clone();
        for key in written {
            self.static_const_values.remove(&key);
        }
        all
    }
}
