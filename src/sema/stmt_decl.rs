//! Analysis of variable declarations.

use super::*;

/// The parts of a variable declaration that the analysis needs.
pub(crate) struct VarDecl<'e, 't> {
    /// The declared name.
    pub(crate) name: &'e mut String,
    /// The declared type, updated when the type is deduced.
    pub(crate) ty: &'t mut Type,
    /// The initializer, if any.
    pub(crate) init: &'e mut Option<Expr>,
    /// Whether the variable has static storage duration.
    pub(crate) is_static: bool,
    /// The line of the declaration.
    pub(crate) line: usize,
    /// The column of the declaration.
    pub(crate) col: usize,
}

impl Sema {
    /// Analyzes a variable declaration and registers the variable.
    pub(super) fn analyze_var_decl(&mut self, decl: VarDecl<'_, '_>) -> Result<(), CompileError> {
        let VarDecl {
            name,
            ty,
            init,
            is_static,
            line,
            col,
        } = decl;
        self.current_line = line;
        self.current_col = col;
        if let Some(init_expr) = init.as_mut()
            && let Some(inst) = self.deduce_class_template_from_init(
                ty,
                init_expr,
                crate::ast::expr::ExprPos::new(line, col),
            )
        {
            *ty = Type::Struct(inst.clone());
            match init_expr {
                Expr::Call { callee, .. } => {
                    if let Expr::Identifier(n) = &mut **callee {
                        *n = inst;
                    }
                }
                Expr::TypedInitList { ty, .. } => *ty = Type::Struct(inst),
                _ => {}
            }
        }
        self.resolve_and_instantiate_type(ty, line, col)?;
        if let Type::Struct(sname) = ty.strip_const()
            && let Some(layout) = self.struct_layouts.get(sname)
            && layout.is_abstract
        {
            return Err(CompileError::new(
                format!("Variable type '{}' is an abstract class", sname),
                line,
                col,
            ));
        }
        if let Some(scope) = self.scopes.last()
            && scope.vars.contains_key(name)
        {
            return Err(CompileError::new(
                format!("Redefinition of variable '{}'", name),
                line,
                col,
            ));
        }
        if let Type::Array(elem, crate::ast::types::UNBOUNDED_ARRAY) = ty.clone()
            && let Some(
                Expr::InitializerList { elements: list, .. }
                | Expr::TypedInitList { elements: list, .. },
            ) = init
        {
            *ty = Type::Array(elem, list.len());
        }
        if let Some(init_expr) = init {
            self.analyze_var_init(name, ty, init_expr, line, col)?;
        } else if let Type::Struct(sname) = ty.strip_const()
            && let Some(sig) = self.find_constructor_for(sname, &[], None)
        {
            self.instantiate_pending_method(&sig.mangled_name)?;
        }
        if !is_static {
            self.record_local_constant(name, ty, init.as_ref());
        }
        if is_static {
            self.declare_static_var(name, ty, line, col)?;
        } else {
            self.declare_local_var(name, ty, line, col)?;
        }
        Ok(())
    }

    /// Records a local const variable's value, or a constexpr object's field
    /// and array element values, so a later `static_assert` can read them.
    fn record_local_constant(&mut self, name: &str, ty: &Type, init: Option<&Expr>) {
        // An array of const elements carries constness on the element type.
        let element_const = matches!(ty, Type::Array(elem, _) if elem.is_const());
        if !ty.is_const() && !element_const {
            return;
        }
        let Some(init) = init else {
            return;
        };
        let constants = self.local_constants();
        let mut values = Vec::new();
        let stripped = ty.strip_const();
        if stripped.is_floating() {
            let floats = self.local_float_constants();
            let steps = std::cell::Cell::new(0);
            let env = super::constexpr_eval::ConstexprEnv {
                struct_sizes: Some(&self.struct_sizes),
                floats: Some(&floats),
                sema: Some(self),
                steps: Some(&steps),
                ..Default::default()
            };
            if let Ok(value) = super::constexpr_float::eval_float(init, env)
                && let Some(scope) = self.scopes.last_mut()
            {
                scope.float_values.insert(name.to_string(), value);
            }
            return;
        }
        if let Type::Struct(class) = stripped {
            self.record_constexpr_object_fields(name, class, init, &constants, &mut values);
        } else if let Type::Array(..) = stripped
            && let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } =
                init
        {
            for (index, element) in elements.iter().enumerate() {
                if let Ok(value) =
                    super::constexpr_eval::eval_constexpr_with_sema(element, self, Some(&constants))
                {
                    values.push((format!("{name}[{index}]"), value));
                }
            }
        } else if stripped.is_integer()
            && let Ok(value) =
                super::constexpr_eval::eval_constexpr_with_sema(init, self, Some(&constants))
        {
            values.push((name.to_string(), value));
        }
        if let Some(scope) = self.scopes.last_mut() {
            for (key, value) in values {
                scope.const_values.insert(key, value);
            }
        }
    }

    /// Records field values of a local constexpr object, from either an
    /// aggregate initializer or a constexpr constructor call.
    fn record_constexpr_object_fields(
        &mut self,
        name: &str,
        class: &str,
        init: &Expr,
        constants: &std::collections::HashMap<String, i128>,
        values: &mut Vec<(String, i128)>,
    ) {
        if let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } = init
        {
            let fields = self
                .struct_layouts
                .get(class)
                .map(|layout| layout.fields.clone())
                .unwrap_or_default();
            for (field, element) in fields.iter().zip(elements) {
                if let Ok(value) =
                    super::constexpr_eval::eval_constexpr_with_sema(element, self, Some(constants))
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
            let env = super::constexpr_eval::ConstexprEnv {
                struct_sizes: Some(&self.struct_sizes),
                constants: Some(constants),
                struct_aligns: Some(&self.struct_aligns),
                pointers: Some(&self.static_pointer_values),
                floats: Some(&self.static_float_values),
                sema: Some(self),
                steps: Some(&step_budget),
                ..Default::default()
            };
            if let Some(fields) = super::constexpr_call::eval_constructor_fields(&decl, args, env) {
                let mut flat = fields.ints;
                self.expand_nested_constructor_fields(class, &decl, &mut flat, env);
                self.expand_array_fields(class, &decl, &mut flat);
                values.extend(
                    flat.into_iter()
                        .map(|(field, value)| (format!("{name}.{field}"), value)),
                );
            }
        }
    }

    pub(super) fn resolve_var_init_type(
        &mut self,
        ty: &mut Type,
        init_expr: &mut Expr,
    ) -> Result<(Type, bool), CompileError> {
        match init_expr {
            Expr::InitializerList { elements, pos } => {
                let context = if elements.is_empty() {
                    InitContext::ValueInit
                } else {
                    InitContext::CopyListInitVar
                };
                Ok((self.resolve_list_init(ty, elements, context, *pos)?, true))
            }
            Expr::TypedInitList {
                ty: explicit_ty,
                elements,
                pos,
            } => {
                let context = if elements.is_empty() {
                    InitContext::ValueInit
                } else {
                    InitContext::DirectList
                };
                let target = if *ty == Type::Auto {
                    explicit_ty.clone()
                } else {
                    ty.clone()
                };
                let res = self.resolve_list_init(&target, elements, context, *pos)?;
                if *ty == Type::Auto {
                    *ty = res.clone();
                }
                Ok((res, true))
            }
            _ => {
                let previous = self.in_initializer;
                self.in_initializer = true;
                let expected: Option<&Type> = is_member_pointer_address(init_expr).then_some(&*ty);
                let result = self
                    .with_expected_type(expected, |s| s.analyze_expr_keeping_reference(init_expr));
                self.in_initializer = previous;
                Ok((result?, false))
            }
        }
    }

    /// Checks the initializer of a variable and completes its type.
    fn analyze_var_init(
        &mut self,
        name: &str,
        ty: &mut Type,
        init_expr: &mut Expr,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let (mut init_ty, is_list_init) = self.resolve_var_init_type(ty, init_expr)?;
        if let Type::Struct(sname) = init_ty.strip_reference().strip_const() {
            let is_const = init_ty.strip_reference().is_const();
            if let Some(sig) = self.find_conversion_to(sname, ty, is_const) {
                Self::wrap_conversion_call(init_expr, &sig.name, ExprPos::new(line, col));
                init_ty = ty.clone();
            }
        }
        deduce_auto_type(ty, &init_ty);
        if !is_list_init && !self.can_assign_expr(ty, &init_ty, Some(init_expr)) {
            if ty.is_rvalue_reference() {
                return Err(CompileError::new(
                    format!(
                        "cannot bind rvalue reference of type '{}' to lvalue of type '{}'",
                        ty.to_c_type(),
                        init_ty.to_c_type()
                    ),
                    line,
                    col,
                ));
            }
            return Err(CompileError::new(
                format!(
                    "cannot initialize variable '{}' of type {} with {}",
                    name,
                    ty.to_c_type(),
                    init_ty.to_c_type()
                ),
                line,
                col,
            ));
        }
        if let Type::Struct(sname) = ty.strip_const() {
            let is_same_struct = matches!(
            init_ty.strip_reference().strip_const(),
            Type::Struct(init_s) if QualifiedName::new(init_s).matches(QualifiedName::new(sname))
            );
            if let Some(sig) = self.find_constructor_for(
                sname,
                std::slice::from_ref(&init_ty),
                Some(std::slice::from_ref(init_expr)),
            ) {
                self.instantiate_pending_method(&sig.mangled_name)?;
            } else if let Some(sig) = self.try_instantiate_member_template_constructor(
                sname,
                std::slice::from_ref(&init_ty),
                std::slice::from_ref(init_expr),
                ExprPos::new(line, col),
            )? {
                self.instantiate_pending_method(&sig.mangled_name)?;
            } else if is_same_struct && init_expr.is_lvalue() && self.is_move_only_struct(sname) {
                return Err(CompileError::new(
                    format!(
                        "cannot initialize variable '{}' of type {} with {}",
                        name,
                        ty.to_c_type(),
                        init_ty.to_c_type()
                    ),
                    line,
                    col,
                ));
            }
        }
        Ok(())
    }

    /// Registers a variable with static storage duration.
    fn declare_static_var(
        &mut self,
        name: &str,
        ty: &Type,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let function = self.current_func_name.as_deref().unwrap_or("");
        let global_name = crate::name::static_local_name(function, line, col, name);
        let sym = VarSymbol {
            name: global_name.clone(),
            ty: ty.clone(),
            is_global: true,
            is_param: false,
            stack_offset: 0,
        };
        self.global_vars.insert(global_name.clone(), sym.clone());
        let Some(scope) = self.scopes.last_mut() else {
            return Err(CompileError::new(
                "internal compiler error: missing variable scope",
                line,
                col,
            )
            .with_kind(crate::diagnostics::ErrorKind::Internal));
        };
        scope.vars.insert(name.to_string(), sym);
        self.var_try_depths.insert(name.to_string(), self.try_depth);
        Ok(())
    }

    /// Registers a variable with automatic storage duration.
    pub(super) fn declare_catch_param(
        &mut self,
        name: &str,
        ty: &Type,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        self.declare_local_var_with_param(name, ty, true, line, col)
    }

    pub(super) fn declare_local_var(
        &mut self,
        name: &str,
        ty: &Type,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        self.declare_local_var_with_param(name, ty, false, line, col)
    }

    fn declare_local_var_with_param(
        &mut self,
        name: &str,
        ty: &Type,
        is_param: bool,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let var_size = ty.size_of(&self.struct_sizes) as i32;
        self.current_frame_size += (var_size + 3) & !3; // Align to 4
        let sym = VarSymbol {
            name: name.to_string(),
            ty: ty.clone(),
            is_global: false,
            is_param,
            stack_offset: -self.current_frame_size,
        };
        let Some(scope) = self.scopes.last_mut() else {
            return Err(CompileError::new(
                "internal compiler error: missing variable scope",
                line,
                col,
            )
            .with_kind(crate::diagnostics::ErrorKind::Internal));
        };
        scope.vars.insert(name.to_string(), sym);
        self.var_try_depths.insert(name.to_string(), self.try_depth);
        Ok(())
    }
}

pub(super) fn deduce_auto_type(ty: &mut Type, init_ty: &Type) {
    if *ty == Type::Auto {
        *ty = init_ty.strip_reference().decay_array();
    } else if let Type::Const(inner) = ty
        && **inner == Type::Auto
    {
        *ty = Type::Const(Box::new(init_ty.strip_reference().decay_array()));
    } else if let Type::Pointer(inner) = ty
        && **inner == Type::Auto
    {
        *ty = Type::Pointer(Box::new(
            init_ty
                .deref_type()
                .cloned()
                .unwrap_or_else(|| init_ty.strip_reference().clone()),
        ));
    } else if let Type::Reference(inner) = ty {
        if **inner == Type::Auto {
            *ty = Type::Reference(Box::new(init_ty.strip_reference().clone()));
        } else if let Type::Const(c_inner) = &**inner
            && **c_inner == Type::Auto
        {
            *ty = Type::Reference(Box::new(Type::Const(Box::new(
                init_ty.strip_reference().clone(),
            ))));
        }
    } else if let Type::RvalueReference(inner) = ty {
        if **inner == Type::Auto {
            *ty = Type::RvalueReference(Box::new(init_ty.strip_reference().clone()));
        } else if let Type::Const(c_inner) = &**inner
            && **c_inner == Type::Auto
        {
            *ty = Type::RvalueReference(Box::new(Type::Const(Box::new(
                init_ty.strip_reference().clone(),
            ))));
        }
    }
}
