use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// Finds the best constructor overload for `arg_types`.
    ///
    /// Constructors are registered with the implicit `this` parameter in
    /// `param_types`, so argument matching starts at index 1. Lower conversion
    /// scores win; user-defined conversions are the last resort.
    pub fn find_constructor_sig(
        &self,
        class_name: &str,
        arg_types: &[Type],
    ) -> Option<(u32, FunctionSig)> {
        self.find_constructor_sig_with_args(class_name, arg_types, None)
    }

    pub fn find_constructor_sig_with_args(
        &self,
        class_name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
    ) -> Option<(u32, FunctionSig)> {
        self.find_constructor_sig_impl(class_name, arg_types, args, false)
    }

    /// Like `find_constructor_sig`, but skips the class's own copy/move
    /// constructors. Used for conversions between distinct types, where a
    /// bogusly-viable self copy constructor would recurse forever.
    pub fn find_constructor_sig_excluding_self(
        &self,
        class_name: &str,
        arg_types: &[Type],
    ) -> Option<(u32, FunctionSig)> {
        self.find_constructor_sig_impl(class_name, arg_types, None, true)
    }

    fn find_constructor_sig_impl(
        &self,
        class_name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
        exclude_self_param: bool,
    ) -> Option<(u32, FunctionSig)> {
        let short_name = QualifiedName::new(class_name).class_short_name();
        let q1 = format!("{}::{}", class_name, short_name);
        let q2 = format!(
            "{}::{short_name}",
            QualifiedName::new(class_name).alternate()
        );
        let mut saw_declared_constructor = false;
        for qual_name in &[&q1, &q2] {
            let Some(sigs) = self.sema.functions.get(*qual_name) else {
                continue;
            };
            saw_declared_constructor = true;
            let Some(sig) = self.best_constructor_overload(
                class_name,
                sigs,
                arg_types,
                args,
                exclude_self_param,
            ) else {
                continue;
            };
            if let Some(&idx) = self.func_indices.get(&sig.mangled_name) {
                return Some((idx, sig));
            }
            // Recompute the mangled name from the resolved signature: the
            // stored spelling can differ (e.g. injected-class-name params).
            {
                let params: Vec<crate::ast::decl::Param> = sig
                    .param_types
                    .iter()
                    .map(|ty| crate::ast::decl::Param {
                        name: String::new(),
                        ty: ty.clone(),
                        default_val: None,
                        is_pack: false,
                    })
                    .collect();
                let recomputed = self.sema.mangle_method(
                    qual_name,
                    &params,
                    sig.ref_qualifier,
                    sig.qualifiers.is_variadic,
                );
                if let Some(&idx) = self.func_indices.get(&recomputed).or_else(|| {
                    self.func_indices
                        .get(&QualifiedName::new(&recomputed).alternate().into_owned())
                }) {
                    return Some((idx, sig));
                }
            }
            // The un-mangled key is only unambiguous when the class has a
            // single declared constructor.
            if sigs.len() == 1
                && let Some(&idx) = self
                    .func_indices
                    .get(&format!("{}_{}", class_name, short_name))
            {
                return Some((idx, sig));
            }
        }
        if !saw_declared_constructor && arg_types.is_empty() {
            self.default_constructor_sig(class_name, short_name)
        } else {
            None
        }
    }

    /// Finds an explicit copy constructor for `class_name` that can bind an
    /// argument with the given constness.
    pub fn find_copy_constructor(&self, class_name: &str, is_source_const: bool) -> Option<u32> {
        let short_name = QualifiedName::new(class_name).class_short_name();
        let q1 = format!("{class_name}::{short_name}");
        let q2 = format!(
            "{}::{short_name}",
            QualifiedName::new(class_name).alternate()
        );
        let mut best_idx = None;
        let mut best_is_exact = false;
        for qual_name in [&q1, &q2] {
            let Some(sigs) = self.sema.functions.get(qual_name) else {
                continue;
            };
            for sig in sigs {
                let Some(param_is_const) = copy_constructor_param_const(sig, class_name) else {
                    continue;
                };
                if is_source_const && !param_is_const {
                    continue;
                }
                let idx = self
                    .func_indices
                    .get(&sig.mangled_name)
                    .copied()
                    .or_else(|| {
                        self.func_indices
                            .get(&format!("{class_name}_{short_name}"))
                            .copied()
                    });
                let Some(idx) = idx else {
                    continue;
                };
                if !is_source_const && !param_is_const {
                    return Some(idx);
                }
                if best_idx.is_none() || (!best_is_exact && param_is_const == is_source_const) {
                    best_idx = Some(idx);
                    best_is_exact = param_is_const == is_source_const;
                }
            }
        }
        best_idx
    }

    /// Finds a move constructor for `class_name`. Copy-initialization must
    /// exclude explicit constructors.
    pub fn find_move_constructor(&self, class_name: &str, allow_explicit: bool) -> Option<u32> {
        let short_name = QualifiedName::new(class_name).class_short_name();
        let q1 = format!("{class_name}::{short_name}");
        let q2 = format!(
            "{}::{short_name}",
            QualifiedName::new(class_name).alternate()
        );
        for qual_name in [&q1, &q2] {
            let Some(sigs) = self.sema.functions.get(qual_name) else {
                continue;
            };
            for sig in sigs {
                if !move_constructor_matches(sig, class_name)
                    || (!allow_explicit && sig.is_explicit)
                {
                    continue;
                }
                if let Some(&idx) = self.func_indices.get(&sig.mangled_name) {
                    return Some(idx);
                }
                if let Some(&idx) = self.func_indices.get(&format!("{class_name}_{short_name}")) {
                    return Some(idx);
                }
            }
        }
        None
    }

    /// Picks the lowest-cost constructor overload.
    ///
    /// A constructor may take fewer arguments than it has parameters when the
    /// omitted ones have default values.
    fn best_constructor_overload(
        &self,
        class_name: &str,
        sigs: &[FunctionSig],
        arg_types: &[Type],
        args: Option<&[Expr]>,
        exclude_self_param: bool,
    ) -> Option<FunctionSig> {
        let is_copy_init = arg_types.len() == 1
            && matches!(
            arg_types[0].strip_const().strip_reference(),
            Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(class_name))
            );
        let mut best_sig = None;
        let mut best_score = usize::MAX;
        for sig in sigs {
            if is_copy_init
                && copy_constructor_param_const(sig, class_name).is_none()
                && !move_constructor_matches(sig, class_name)
            {
                continue;
            }
            if exclude_self_param
                && let Some(Type::Struct(pname)) = sig
                    .param_types
                    .get(1)
                    .map(|p| p.strip_reference().strip_const().clone())
                && QualifiedName::new(&pname).matches(QualifiedName::new(class_name))
            {
                continue;
            }
            let params = if !sig.param_types.is_empty() {
                &sig.param_types[1..]
            } else {
                &[]
            };
            let defaults = if !sig.default_args.is_empty() {
                &sig.default_args[1..]
            } else {
                &[]
            };
            if arg_types.len() > params.len() {
                continue;
            }
            // Every omitted argument needs a default value.
            if defaults.len() < params.len()
                || !defaults[arg_types.len()..].iter().all(|d| d.is_some())
            {
                continue;
            }
            // Only the given arguments are scored; the omitted ones have
            // default values.
            let Some(score) =
                self.score_overload_params(&params[..arg_types.len()], arg_types, args, false)
            else {
                continue;
            };
            // Prefer the overload with the fewest defaulted arguments.
            let score = score + (params.len() - arg_types.len()) * 100;
            if score < best_score {
                best_score = score;
                best_sig = Some(sig.clone());
            }
        }
        best_sig
    }

    /// Finds a free operator function whose first parameter binds `operand`.
    /// Candidate names include the operand's associated namespace so a
    /// dependent unary operator can bind to a namespace-scope overload.
    pub fn find_free_operator(&self, name: &str, operand: &Type) -> Option<(u32, FunctionSig)> {
        for qualified in crate::codegen::calls::lookup::candidate_function_names(
            name,
            std::slice::from_ref(operand),
        ) {
            let Some(sigs) = self.sema.functions.get(&qualified) else {
                continue;
            };
            if let Some(sig) = FunctionSig::best_unary_operator(sigs, operand) {
                let index = self
                    .func_indices
                    .get(&sig.mangled_name)
                    .copied()
                    .or_else(|| self.func_indices.get(&qualified).copied())?;
                return Some((index, sig.clone()));
            }
        }
        None
    }

    // The receiver address is already on the stack for both constructor calls.
    pub(in crate::codegen) fn emit_ctor_call(
        &mut self,
        (index, sig): (u32, &FunctionSig),
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let full_args = self.constructor_arguments(sig, args);
        self.compile_call_arguments_from(
            &full_args,
            (&sig.param_types, sig.qualifiers.is_variadic),
            1,
            ctx,
            code,
        )?;
        code.push(OP_CALL);
        write_u32(code, index);
        Ok(())
    }

    pub(in crate::codegen) fn emit_ctor_call_with_caller_cleanup(
        &mut self,
        (index, sig): (u32, &FunctionSig),
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let full_args = self.constructor_arguments(sig, args);
        let temp_count_before = ctx.temp_objects.len();
        self.compile_call_arguments_from(
            &full_args,
            (&sig.param_types, sig.qualifiers.is_variadic),
            1,
            ctx,
            code,
        )?;
        code.push(OP_CALL);
        write_u32(code, index);
        // A mem-initializer is a full-expression: the argument temporaries
        // end right after the constructor call.
        self.emit_clean_temporaries_since(temp_count_before, ctx, code);
        Ok(())
    }

    /// The arguments of a constructor call with the default arguments filled
    /// in.
    pub fn constructor_arguments(&self, sig: &FunctionSig, args: &[Expr]) -> Vec<Expr> {
        let mut full: Vec<Expr> = args.to_vec();
        let params = if !sig.param_types.is_empty() {
            &sig.param_types[1..]
        } else {
            &[]
        };
        let defaults = if !sig.default_args.is_empty() {
            &sig.default_args[1..]
        } else {
            &[]
        };
        for index in args.len()..params.len() {
            if let Some(Some(default)) = defaults.get(index) {
                full.push(default.clone());
            }
        }
        full
    }

    /// The implicit default constructor of a class, if it has one.
    fn default_constructor_sig(
        &self,
        class_name: &str,
        short_name: &str,
    ) -> Option<(u32, FunctionSig)> {
        let idx = self
            .func_indices
            .get(&format!("{}_{}", class_name, short_name))
            .or_else(|| {
                self.func_indices
                    .get(&format!("std::{}_{}", class_name, short_name))
            })
            .or_else(|| {
                self.func_indices.get(&format!(
                    "{}_{}",
                    QualifiedName::new(class_name).plain(),
                    short_name
                ))
            })
            .copied()?;
        Some((
            idx,
            FunctionSig {
                qualifiers: FunctionQualifiers::default(),
                name: format!("{}_{}", class_name, short_name),
                mangled_name: format!("{}_{}", class_name, short_name),
                return_type: Type::Void,
                param_types: vec![Type::Pointer(Box::new(Type::Struct(
                    class_name.to_string(),
                )))],
                default_args: vec![],
                is_static: false,
                is_explicit: false,
                ref_qualifier: RefQualifier::None,
                declaring_class: None,
            },
        ))
    }

    /// Returns only the function index of the selected constructor.
    pub fn find_constructor(&self, class_name: &str, arg_types: &[Type]) -> Option<u32> {
        self.find_constructor_sig(class_name, arg_types)
            .map(|(idx, _)| idx)
    }

    pub(in crate::codegen) fn emit_field_init_or_zero(
        &mut self,
        fld: &crate::sema::StructField,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some(init) = &fld.default_init {
            let expr = unpack_single_element_init(init);
            self.compile_converted_value(expr, &fld.ty, ctx, code)?;
        } else {
            self.emit_zero_value(&fld.ty, code);
        }
        Ok(())
    }
}

pub(in crate::codegen) fn unpack_single_element_init(expr: &Expr) -> &Expr {
    match expr {
        Expr::InitializerList { elements, .. } if elements.len() == 1 => &elements[0],
        other => other,
    }
}

/// Returns `Some(is_const)` if `sig` is a copy constructor for `class_name`.
fn copy_constructor_param_const(sig: &FunctionSig, class_name: &str) -> Option<bool> {
    if sig.param_types.len() < 2 || !sig.param_types[1].is_lvalue_reference() {
        return None;
    }
    let inner = sig.param_types[1].deref_type()?;
    if !matches!(
    inner.strip_const(),
    Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(class_name))
    ) {
        return None;
    }
    let defaults = sig.default_args.get(1..).unwrap_or_default();
    if defaults.len() < sig.param_types.len() - 1
        || defaults
            .get(1..)
            .is_some_and(|rest| !rest.iter().all(|d| d.is_some()))
    {
        return None;
    }
    Some(inner.is_const())
}

fn move_constructor_matches(sig: &FunctionSig, class_name: &str) -> bool {
    if sig.param_types.len() < 2 || !sig.param_types[1].is_rvalue_reference() {
        return false;
    }
    let Some(inner) = sig.param_types[1].deref_type() else {
        return false;
    };
    if !matches!(
    inner.strip_const(),
    Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(class_name))
    ) {
        return false;
    }
    let defaults = sig.default_args.get(1..).unwrap_or_default();
    defaults.len() >= sig.param_types.len() - 1
        && defaults
            .get(1..)
            .is_none_or(|rest| rest.iter().all(|d| d.is_some()))
}
