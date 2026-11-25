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
        let steps = std::cell::Cell::new(0);
        let env = crate::sema::constexpr_eval::ConstexprEnv {
            struct_sizes: Some(&self.struct_sizes),
            pointers: Some(&pointers),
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
        self.insert_pointer_constant(name, ty, init);
        if ty.is_const()
            && let Type::Struct(class) = ty.strip_const()
            && let Expr::TypedInitList { elements, .. } | Expr::InitializerList { elements, .. } =
                init
        {
            let fields = self
                .struct_layouts
                .get(class)
                .map(|layout| layout.fields.clone())
                .unwrap_or_default();
            let mut values = HashMap::new();
            for (field, value) in fields.iter().zip(elements) {
                if let Ok(value) = crate::sema::constexpr_eval::eval_integral_constexpr(
                    value,
                    Some(&self.struct_sizes),
                ) {
                    values.insert(field.name.clone(), value);
                }
            }
            if !values.is_empty() {
                self.static_object_values
                    .insert(name.clone(), values.clone());
                if let Some(short) = name.rsplit("::").next() {
                    self.static_object_values.insert(short.to_string(), values);
                }
            }
        }
        written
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
        self.insert_pointer_constant(name, ty, init);
    }

    fn insert_pointer_constant(&mut self, name: &str, ty: &Type, init: &Expr) {
        let is_pointer = ty.is_pointer()
            || matches!(ty.strip_const(), Type::Nullptr | Type::MemberPointer { .. });
        if ty.is_const()
            && is_pointer
            && let Some(pointer) = ConstPointer::from_expr(init, Some(&self.static_pointer_values))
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
