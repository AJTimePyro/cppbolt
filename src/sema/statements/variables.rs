//! Analysis of variable declarations.

use crate::sema::constexpr::field_scope::ScopedFields;
use crate::sema::*;

/// The parts of a variable declaration that the analysis needs.
pub(crate) struct VarDecl<'e, 't> {
    /// The declared name.
    pub(crate) name: &'e mut String,
    /// The declared type, updated when the type is deduced.
    pub(crate) ty: &'t mut Type,
    /// The initializer, if any.
    pub(crate) init: &'e mut Option<Expr>,
    pub(crate) is_direct: bool,
    /// Whether the variable has static storage duration.
    pub(crate) is_static: bool,
    /// The line of the declaration.
    pub(crate) line: usize,
    /// The column of the declaration.
    pub(crate) col: usize,
}

fn try_list_ctad(
    sema: &mut Sema,
    init: &mut Option<Expr>,
    ty: &mut Type,
) -> Result<bool, CompileError> {
    if let Some(Expr::TypedInitList {
        ty: list_ty,
        elements,
        pos,
    }) = init.as_mut()
    {
        let before = list_ty.clone();
        sema.deduce_typed_init_list(list_ty, elements, *pos)?;
        if *list_ty != before {
            *ty = list_ty.clone();
            return Ok(true);
        }
    }
    Ok(false)
}

impl Sema {
    /// [dcl.init.string]/2: a char array may be initialized by a string
    /// literal that fits, including its terminating null.
    pub(in crate::sema) fn string_literal_fits_array(ty: &Type, init: &Expr) -> bool {
        let (count, fits) = match init {
            Expr::StringLiteral(text) => (
                text.len(),
                matches!(
                    ty.strip_const(),
                    Type::Array(elem, _)
                        if matches!(
                            elem.strip_const(),
                            Type::Char | Type::SignedChar | Type::UnsignedChar
                        )
                ),
            ),
            Expr::WideStringLiteral(text) => (
                text.chars().count(),
                matches!(ty.strip_const(), Type::Array(elem, _) if matches!(elem.strip_const(), Type::WideChar)),
            ),
            Expr::U16StringLiteral(text) => (
                crate::ast::expr::utf16_len(text),
                matches!(ty.strip_const(), Type::Array(elem, _) if matches!(elem.strip_const(), Type::Char16)),
            ),
            Expr::U32StringLiteral(text) => (
                text.chars().count(),
                matches!(ty.strip_const(), Type::Array(elem, _) if matches!(elem.strip_const(), Type::Char32)),
            ),
            _ => return false,
        };
        matches!(ty.strip_const(), Type::Array(_, len) if *len > count) && fits
    }

    /// Analyzes a variable declaration and registers the variable.
    pub(in crate::sema) fn analyze_var_decl(
        &mut self,
        decl: VarDecl<'_, '_>,
    ) -> Result<(), CompileError> {
        let VarDecl {
            name,
            ty,
            init,
            is_direct,
            is_static,
            line,
            col,
        } = decl;
        self.current_line = line;
        self.current_col = col;
        let pre_type_name = match ty.strip_const() {
            Type::Struct(s) | Type::DependentNested(s) => Some(s.clone()),
            Type::TemplateInstance { .. } => Some(ty.strip_const().to_c_type()),
            _ => None,
        };
        self.resolve_var_decl_type(name, ty, init, line, col)?;
        if is_direct
            && let Some(pre) = pre_type_name
            && let Some(init_expr) = init.as_mut()
            && let Expr::Call { callee, args, .. } = init_expr
            && args.len() == 1
            && let Expr::Identifier(callee_name) = &mut **callee
            && crate::name::QualifiedName::new(callee_name)
                .matches(crate::name::QualifiedName::new(&pre))
        {
            match ty.strip_const() {
                Type::Struct(resolved) => *callee_name = resolved.clone(),
                Type::TemplateInstance { .. } => *callee_name = ty.strip_const().to_c_type(),
                Type::Array(_, _) => {}
                _ => {
                    if let Some(arg) = args.pop() {
                        *init_expr = arg;
                    }
                }
            }
        }
        if let Some(init_expr) = init {
            self.analyze_var_init(name, ty, init_expr, is_direct, (line, col))?;
        } else {
            *init = self.default_constructor_init(ty, ExprPos::new(line, col))?;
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

    /// Deduces and resolves a declaration's type, rejects abstract types and
    /// redeclarations, and completes an unbounded array bound.
    fn resolve_var_decl_type(
        &mut self,
        name: &str,
        ty: &mut Type,
        init: &mut Option<Expr>,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        let handled_list = try_list_ctad(self, init, ty)?;
        if !handled_list
            && let Some(init_expr) = init.as_mut()
            && let Some(inst) = self.deduce_class_template_from_init(
                ty,
                init_expr,
                crate::ast::expr::ExprPos::new(line, col),
            )?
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
        // An object definition needs a complete type even when the resolver
        // only formed its identity (a lazy template argument).
        self.complete_object_type(ty, line, col)?;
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
        if let Type::Array(elem, crate::ast::types::UNBOUNDED_ARRAY) = ty.clone() {
            match init {
                Some(
                    Expr::InitializerList { elements: list, .. }
                    | Expr::TypedInitList { elements: list, .. },
                ) => *ty = Type::Array(elem, list.len()),
                // [dcl.init.string]/2: the bound of a char array includes the null.
                Some(Expr::StringLiteral(text)) => *ty = Type::Array(elem, text.len() + 1),
                Some(Expr::WideStringLiteral(text) | Expr::U32StringLiteral(text)) => {
                    *ty = Type::Array(elem, text.chars().count() + 1)
                }
                Some(Expr::U16StringLiteral(text)) => {
                    *ty = Type::Array(elem, crate::ast::expr::utf16_len(text) + 1)
                }
                _ => {}
            }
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
        let mut float_values = Vec::new();
        let stripped = ty.strip_const();
        if stripped.is_floating() {
            let floats = self.local_float_constants();
            let steps = std::cell::Cell::new(0);
            let env = crate::sema::constexpr::eval::ConstexprEnv {
                struct_sizes: Some(&self.struct_sizes),
                floats: Some(&floats),
                sema: Some(self),
                steps: Some(&steps),
                ..Default::default()
            };
            if let Ok(value) = crate::sema::constexpr::floating_point::eval_float(init, env)
                && let Some(scope) = self.scopes.last_mut()
            {
                scope.float_values.insert(name.to_string(), value);
            }
            return;
        }
        if let Type::Struct(class) = stripped {
            let mut scoped = ScopedFields {
                ints: values,
                floats: float_values,
            };
            self.record_constexpr_object_fields((name, class), init, &constants, &mut scoped);
            values = scoped.ints;
            float_values = scoped.floats;
        } else if let Type::Array(..) = stripped
            && let Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } =
                init
        {
            for (index, element) in elements.iter().enumerate() {
                if let Ok(value) = crate::sema::constexpr::eval::eval_constexpr_with_sema(
                    element,
                    self,
                    Some(&constants),
                ) {
                    values.push((format!("{name}[{index}]"), value));
                } else if let Ok(value) =
                    crate::sema::constexpr::floating_point::eval_float_with_sema(
                        element,
                        self,
                        &self.local_float_constants(),
                    )
                {
                    float_values.push((format!("{name}[{index}]"), value));
                }
            }
        } else if stripped.is_integer()
            && let Ok(value) =
                crate::sema::constexpr::eval::eval_constexpr_with_sema(init, self, Some(&constants))
        {
            values.push((name.to_string(), value));
        }
        if let Some(scope) = self.scopes.last_mut() {
            for (key, value) in values {
                scope.const_values.insert(key, value);
            }
            for (key, value) in float_values {
                scope.float_values.insert(key, value);
            }
        }
    }

    /// Records field values of a local constexpr object, from either an
    /// aggregate initializer or a constexpr constructor call.
    pub(in crate::sema) fn resolve_var_init_type(
        &mut self,
        ty: &mut Type,
        init_expr: &mut Expr,
    ) -> Result<(Type, bool), CompileError> {
        match init_expr {
            Expr::InitializerList { elements, pos } => Ok((
                self.resolve_list_init(ty, elements, InitContext::CopyListInitVar, *pos)?,
                true,
            )),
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
        is_direct: bool,
        (line, col): (usize, usize),
    ) -> Result<(), CompileError> {
        let (mut init_ty, is_list_init) = self.resolve_var_init_type(ty, init_expr)?;
        if !is_list_init && Self::string_literal_fits_array(ty, init_expr) {
            return Ok(());
        }
        if let Type::Struct(sname) = init_ty.strip_reference().strip_const() {
            let is_const = init_ty.strip_reference().is_const();
            if let Some(sig) = self.find_conversion_to(sname, ty, is_const) {
                self.wrap_conversion_call(init_expr, &sig, ExprPos::new(line, col))?;
                init_ty = ty.clone();
            }
        }
        deduce_auto_type(ty, &init_ty);
        let pos = ExprPos::new(line, col);
        let resolved_copy_ctor = if !is_list_init {
            self.resolve_copy_init_constructor(ty, &init_ty, Some(init_expr), pos)?
        } else {
            None
        };
        let init_ok = if is_direct {
            self.can_assign_expr(ty, &init_ty, Some(init_expr))
        } else {
            self.can_copy_init_assign(ty, &init_ty, Some(init_expr))
        };
        if !is_list_init && !init_ok {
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
        if let Some(sig) = resolved_copy_ctor {
            self.check_constructor_access(ty, &sig, pos)?;
            self.instantiate_pending_method(&sig.mangled_name)?;
        } else if let Type::Struct(sname) = ty.strip_const() {
            let is_same_struct = matches!(
            init_ty.strip_reference().strip_const(),
            Type::Struct(init_s) if QualifiedName::new(init_s).matches(QualifiedName::new(sname))
            );
            if is_same_struct && init_expr.is_lvalue() && self.is_move_only_struct(sname) {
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
        let scope = crate::name::static_local_scope(self.current_class.as_deref(), function);
        let global_name = crate::name::static_local_name(&scope, line, col, name);
        let sym = VarSymbol {
            name: global_name.clone(),
            ty: ty.clone(),
            is_global: true,
            is_param: false,
            stack_offset: 0,
        };
        self.global_vars.insert(global_name.clone(), sym.clone());
        self.bind_scoped_var(name, sym, line, col)
    }

    /// Registers a variable with automatic storage duration.
    pub(in crate::sema) fn declare_catch_param(
        &mut self,
        name: &str,
        ty: &Type,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        self.declare_local_var_with_param(name, ty, true, line, col)
    }

    pub(in crate::sema) fn declare_local_var(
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
        let var_size = ty.checked_size_of(&self.struct_sizes).ok_or_else(|| {
            let rec_name = ty
                .base_record_name()
                .map_or_else(|| ty.to_c_type(), str::to_owned);
            CompileError::incomplete_type(
                rec_name,
                format!(
                    "variable '{}' has incomplete type '{}'",
                    name,
                    ty.to_c_type()
                ),
                line,
                col,
            )
        })? as i32;
        self.current_frame_size += (var_size + 3) & !3; // Align to 4
        let sym = VarSymbol {
            name: name.to_string(),
            ty: ty.clone(),
            is_global: false,
            is_param,
            stack_offset: -self.current_frame_size,
        };
        self.bind_scoped_var(name, sym, line, col)
    }

    fn bind_scoped_var(
        &mut self,
        name: &str,
        sym: VarSymbol,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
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

pub(in crate::sema) fn deduce_auto_type(ty: &mut Type, init_ty: &Type) {
    if *ty == Type::DecltypeAuto {
        *ty = init_ty.clone();
    } else if *ty == Type::Auto {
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
