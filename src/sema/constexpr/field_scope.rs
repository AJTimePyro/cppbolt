//! Scoped constant field values for local constexpr objects.

use crate::ast::expr::Expr;
use crate::sema::*;

pub(crate) struct ScopedFields {
    pub(crate) ints: Vec<(String, i128)>,
    pub(crate) floats: Vec<(String, f64)>,
}

impl Sema {
    pub(crate) fn record_constexpr_object_fields(
        &mut self,
        owner: (&str, &str),
        init: &Expr,
        constants: &crate::collections::HashMap<String, i128>,
        scoped: &mut ScopedFields,
    ) {
        let (name, class) = owner;
        let values = &mut scoped.ints;
        let float_values = &mut scoped.floats;
        if let Expr::Identifier(source) = init {
            let prefix = format!("{source}.");
            values.extend(constants.iter().filter_map(|(key, value)| {
                Some((format!("{name}.{}", key.strip_prefix(&prefix)?), *value))
            }));
            float_values.extend(
                self.local_float_constants()
                    .iter()
                    .filter_map(|(key, value)| {
                        Some((format!("{name}.{}", key.strip_prefix(&prefix)?), *value))
                    }),
            );
            return;
        }
        if let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } = init
        {
            let fields = self
                .struct_layouts
                .get(class)
                .map(|l| l.fields.clone())
                .unwrap_or_default();
            for (field, element) in fields.iter().zip(elements) {
                if field.ty.is_floating()
                    && let Ok(value) = super::floating_point::eval_float_with_sema(
                        element,
                        self,
                        &self.local_float_constants(),
                    )
                {
                    float_values.push((format!("{name}.{}", field.name), value));
                } else if let Ok(value) =
                    super::eval::eval_constexpr_with_sema(element, self, Some(constants))
                {
                    values.push((format!("{name}.{}", field.name), value));
                }
            }
        } else if let Expr::Call { callee, args, .. } = init
            && let Expr::Identifier(ctor) = &**callee
            && ctor == class
            && let Some(decl) = self
                .constexpr_functions
                .get(&format!("{}::{}", class, class))
                .and_then(|list| list.first())
                .cloned()
        {
            let step_budget = std::cell::Cell::new(0);
            let env = super::eval::ConstexprEnv {
                struct_sizes: Some(&self.struct_sizes),
                constants: Some(constants),
                struct_aligns: Some(&self.struct_aligns),
                pointers: Some(&self.static_pointer_values),
                floats: Some(&self.static_float_values),
                sema: Some(self),
                steps: Some(&step_budget),
                ..Default::default()
            };
            if let Some(fields) = super::calls::eval_constructor_fields(&decl, args, env) {
                let mut flat = fields.ints;
                self.expand_nested_constructor_fields(class, &decl, &mut flat, env);
                self.expand_array_fields(class, &decl, &mut flat);
                values.extend(flat.into_iter().map(|(f, v)| (format!("{name}.{f}"), v)));
            }
            float_values.extend(self.constructor_float_fields((name, class), &decl, args, env));
        }
    }

    /// Expands floating fields of a constexpr constructor into scoped values.
    fn constructor_float_fields(
        &self,
        owner: (&str, &str),
        decl: &crate::ast::decl::FunctionDecl,
        args: &[Expr],
        env: super::eval::ConstexprEnv<'_>,
    ) -> Vec<(String, f64)> {
        let (name, class) = owner;
        let mut float_values = Vec::new();
        let step_budget = std::cell::Cell::new(0);
        let env = super::eval::ConstexprEnv {
            steps: Some(&step_budget),
            ..env
        };
        let param_floats = super::floating_point::eval_constructor_float_fields(decl, args, env);
        for (field, value) in &param_floats {
            float_values.push((format!("{name}.{field}"), *value));
        }
        let mut param_frame = super::bindings::LocalFrame::default();
        param_frame.scopes.push_scope();
        let heap_cell = std::cell::RefCell::new(super::heap::ConstHeap::default());
        for (field, value) in &param_floats {
            if let Some(id) = heap_cell.borrow_mut().alloc(
                Type::Double,
                false,
                super::heap::ConstValue::Float(*value),
            ) {
                param_frame.scopes.bind(field.clone(), id);
            }
        }
        let mut local_floats = self.static_float_values.clone();
        local_floats.extend(param_floats);
        let param_env = super::eval::ConstexprEnv {
            struct_sizes: Some(&self.struct_sizes),
            constants: env.constants,
            floats: Some(&local_floats),
            heap: Some(&heap_cell),
            sema: Some(self),
            steps: Some(&step_budget),
            ..Default::default()
        };
        float_values.extend(self.expand_float_subobjects((
            name,
            class,
            decl,
            param_env,
            &mut param_frame,
        )));
        float_values
    }

    /// Expands base, nested and array floating fields of a constructor.
    fn expand_float_subobjects(
        &self,
        ctx: (
            &str,
            &str,
            &crate::ast::decl::FunctionDecl,
            super::eval::ConstexprEnv<'_>,
            &mut super::bindings::LocalFrame,
        ),
    ) -> Vec<(String, f64)> {
        let (name, class, decl, param_env, param_frame) = ctx;
        let mut float_values = Vec::new();
        let layout = self.struct_layouts.get(class);
        float_values.extend(self.expand_base_float_fields((name, class, decl, param_env)));
        let mut arrays = Vec::new();
        for (field, initializers, _) in &decl.ctor_initializers {
            let Some(member) =
                layout.and_then(|layout| layout.fields.iter().find(|item| item.name == *field))
            else {
                continue;
            };
            match member.ty.strip_const() {
                Type::Struct(subclass) if !initializers.is_empty() => {
                    if let Some(subctor) = self
                        .constexpr_functions
                        .get(&format!("{subclass}::{subclass}"))
                        .and_then(|list| list.first())
                    {
                        for (subname, value) in super::floating_point::eval_constructor_float_fields(
                            subctor,
                            initializers,
                            param_env,
                        ) {
                            float_values.push((format!("{name}.{field}.{subname}"), value));
                        }
                    }
                }
                Type::Array(..) => arrays.push((field, initializers)),
                _ => {}
            }
        }
        // Evaluate nested constructors before arrays with the shared step budget.
        for (field, initializers) in arrays {
            for (index, element) in initializers.iter().enumerate() {
                if let Ok(value) = super::bindings::with_frame(param_env, param_frame, |env| {
                    super::floating_point::eval_float(element, env)
                }) {
                    float_values.push((format!("{name}.{field}[{index}]"), value));
                }
            }
        }
        float_values
    }
    /// Expands floating fields of base subobjects.
    fn expand_base_float_fields(
        &self,
        ctx: (
            &str,
            &str,
            &crate::ast::decl::FunctionDecl,
            super::eval::ConstexprEnv<'_>,
        ),
    ) -> Vec<(String, f64)> {
        let (name, class, decl, param_env) = ctx;
        let layout = self.struct_layouts.get(class).cloned();
        let mut float_values = Vec::new();
        for base in layout
            .as_ref()
            .map(|layout| layout.base_classes.clone())
            .unwrap_or_default()
        {
            let initializers = decl
                .ctor_initializers
                .iter()
                .find(|(field, _, _)| *field == base)
                .map(|(_, args, _)| args);
            let Some(initializers) = initializers.filter(|args| !args.is_empty()) else {
                continue;
            };
            let Some(subctor) = self
                .constexpr_functions
                .get(&format!("{}::{}", base, base))
                .and_then(|list| list.first())
                .cloned()
            else {
                continue;
            };
            for (subname, value) in super::floating_point::eval_constructor_float_fields(
                &subctor,
                initializers,
                param_env,
            ) {
                float_values.push((format!("{name}.{subname}"), value));
            }
        }
        float_values
    }
}
