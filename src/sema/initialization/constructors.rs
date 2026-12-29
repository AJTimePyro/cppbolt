//! The analysis of a constructor call: the constructor that matches the
//! arguments, the default arguments, and the copy initialization of an object
//! of the class.

use super::constructor_lookup::score_copy_init_param;
use crate::sema::*;

/// The outcome of a call that names a class.
pub(in crate::sema) enum ConstructorCall {
    /// The temporary is the argument itself, so the call is that argument.
    Elided(Expr),
    /// A constructor was selected for the arguments.
    Selected,
}

impl Sema {
    /// Analyzes a call that names a class, which is a constructor call.
    pub(in crate::sema) fn analyze_constructor_call(
        &mut self,
        class_name: &str,
        args: &mut Vec<Expr>,
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<ConstructorCall, CompileError> {
        let effective_arg_types =
            self.resolve_parenthesized_initializer_list(class_name, args, pos)?;
        let arg_types = effective_arg_types.as_deref().unwrap_or(arg_types);
        // C++17 guarantees that a prvalue of the class initializes the
        // temporary directly, so `T x(T(1))` and `T x = T(1)` construct the
        // object instead of copying it.
        if let [only] = args.as_slice()
            && matches!(arg_types[0].strip_const(), Type::Struct(other) if *other == class_name)
            && matches!(only, Expr::Call { .. })
        {
            let inner = std::mem::replace(&mut args[0], Expr::BoolLiteral(false));
            return Ok(ConstructorCall::Elided(inner));
        }
        // The arguments must match a constructor of the class.
        let chosen = self.select_constructor_sig(class_name, arg_types, args, pos)?;
        match chosen {
            Some(sig) => {
                if sig.qualifiers.is_deleted || self.deleted_functions.contains(&sig.mangled_name) {
                    return Err(CompileError::new(
                        format!("Call to deleted constructor of '{}'", class_name),
                        pos.line,
                        pos.col,
                    ));
                }
                self.check_constructor_access(&Type::Struct(class_name.to_string()), &sig, pos)?;
                let params = if sig.param_types.is_empty() {
                    &[][..]
                } else {
                    &sig.param_types[1..]
                };
                self.convert_call_args(args, params, arg_types, pos)?;
                self.fill_constructor_defaults(&sig, args)?;
                self.instantiate_pending_method(&sig.mangled_name)?;
            }
            None if !self.is_copy_initialization(class_name, arg_types) => {
                return Err(self.no_matching_constructor(class_name, pos));
            }
            None => {}
        }
        Ok(ConstructorCall::Selected)
    }

    fn resolve_parenthesized_initializer_list(
        &mut self,
        class_name: &str,
        args: &mut [Expr],
        pos: ExprPos,
    ) -> Result<Option<Vec<Type>>, CompileError> {
        if args.len() != 1 || !matches!(args.first(), Some(Expr::InitializerList { .. })) {
            return Ok(None);
        }
        let Expr::InitializerList {
            elements,
            pos: list_pos,
        } = &mut args[0]
        else {
            return Ok(None);
        };
        let Some((sig, _)) = self.find_initializer_list_constructor(class_name, elements, pos)?
        else {
            return Ok(None);
        };
        let list_ty = sig.param_types[1].strip_reference().strip_const().clone();
        let original = std::mem::take(elements);
        args[0] = Expr::TypedInitList {
            ty: list_ty.clone(),
            elements: original,
            pos: *list_pos,
        };
        Ok(Some(vec![list_ty]))
    }

    /// Finds the constructor of a class that accepts the given arguments.
    ///
    /// An exact match beats a reference binding, which beats an arithmetic
    /// conversion. Default arguments determine whether a candidate is viable.
    pub(in crate::sema) fn find_constructor_for(
        &self,
        class_name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
    ) -> Option<FunctionSig> {
        self.find_constructor_scored(class_name, arg_types, args, true)
            .map(|(sig, _)| sig)
    }

    fn constructor_candidate_names(class_name: &str) -> [String; 4] {
        let qname = QualifiedName::new(class_name);
        let short = qname.class_short_name();
        let alternate = qname.alternate();
        [
            format!("{class_name}::{short}"),
            format!("{class_name}::{class_name}"),
            format!("{alternate}::{short}"),
            format!("{alternate}::{alternate}"),
        ]
    }

    pub(in crate::sema) fn has_any_constructor(&self, class_name: &str) -> bool {
        Self::constructor_candidate_names(class_name)
            .iter()
            .any(|name| {
                self.functions
                    .get(name)
                    .is_some_and(|sigs| !sigs.is_empty())
            })
    }

    pub(crate) fn find_constructor_scored(
        &self,
        class_name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
        allow_explicit: bool,
    ) -> Option<(FunctionSig, usize)> {
        self.find_constructor_scored_excluding(class_name, arg_types, args, allow_explicit, None)
    }

    /// Like [`Self::find_constructor_scored`], but skips the constructor whose
    /// parameter types equal `exclude_params`: a delegating constructor cannot
    /// delegate to itself ([class.base.init]/6).
    pub(crate) fn find_constructor_scored_excluding(
        &self,
        class_name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
        allow_explicit: bool,
        exclude_params: Option<&[Type]>,
    ) -> Option<(FunctionSig, usize)> {
        let mut candidates: Vec<FunctionSig> = Vec::new();
        for name in Self::constructor_candidate_names(class_name) {
            if let Some(sigs) = self.functions.get(&name) {
                candidates.extend(sigs.iter().cloned());
            }
        }
        if candidates.is_empty() {
            return None;
        }
        let is_copy_init = self.is_same_class_arg(class_name, arg_types);
        let mut best: Option<(FunctionSig, usize)> = None;
        let mut best_score = usize::MAX;
        for cand in &candidates {
            if (!allow_explicit && cand.is_explicit)
                || exclude_params.is_some_and(|params| params == cand.param_types)
            {
                continue;
            }
            if let Some(score) =
                self.score_constructor_candidate(cand, arg_types, args, is_copy_init)
                && score < best_score
            {
                best_score = score;
                best = Some((cand.clone(), score));
            }
        }
        best
    }

    pub(in crate::sema) fn is_same_class_arg(&self, class_name: &str, arg_types: &[Type]) -> bool {
        arg_types.len() == 1
            && matches!(
                arg_types[0].strip_const().strip_reference(),
                Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(class_name))
            )
    }

    pub(in crate::sema) fn has_member_templates_for(&self, class_name: &str) -> bool {
        let plain = QualifiedName::new(class_name).plain();
        self.member_templates.contains_key(class_name) || self.member_templates.contains_key(plain)
    }

    fn reject_explicit_only_copy(
        &self,
        class_name: &str,
        arg_ty: &Type,
        arg: Option<&Expr>,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let args = arg.map(std::slice::from_ref);
        if !self.has_member_templates_for(class_name)
            && (arg_ty.is_reference() || arg.is_some_and(Expr::is_lvalue))
            && self
                .find_constructor_for(class_name, std::slice::from_ref(arg_ty), args)
                .is_some_and(|sig| sig.is_explicit)
        {
            return Err(CompileError::new(
                format!(
                    "explicit constructor of '{class_name}' cannot be used in copy-initialization"
                ),
                pos.line,
                pos.col,
            ));
        }
        Ok(())
    }

    /// Resolves a non-explicit converting or copy/move constructor (including
    /// member-template constructors) for copy-initialization.
    pub(in crate::sema) fn resolve_copy_init_constructor(
        &mut self,
        target_ty: &Type,
        arg_ty: &Type,
        arg: Option<&Expr>,
        pos: ExprPos,
    ) -> Result<Option<FunctionSig>, CompileError> {
        if matches!(target_ty, Type::Reference(inner) if !inner.is_const()) {
            return Ok(None);
        }
        let Type::Struct(class_name) = target_ty.strip_reference().strip_const() else {
            return Ok(None);
        };
        if target_ty.is_reference()
            && let Type::Struct(arg_cls) = arg_ty.strip_reference().strip_const()
            && self.is_subclass(arg_cls, class_name)
        {
            return Ok(None);
        }
        let arg_types = std::slice::from_ref(arg_ty);
        let args = arg.map(std::slice::from_ref).unwrap_or(&[]);
        let is_same = self.is_same_class_arg(class_name, arg_types);
        let non_tmpl = self.find_constructor_scored(class_name, arg_types, Some(args), false);
        if matches!(&non_tmpl, Some((_, 0))) {
            return Ok(non_tmpl.map(|(s, _)| s));
        }
        if is_same && non_tmpl.is_none() {
            self.reject_explicit_only_copy(class_name, arg_ty, arg, pos)?;
            let short = QualifiedName::new(class_name).class_short_name();
            let copy_key = crate::name::copy_ctor_key(short);
            let copy_blocked = self.deleted_functions.contains(&copy_key)
                || self.struct_layouts.get(class_name).is_some_and(|l| {
                    l.private_members.contains(&copy_key)
                        || l.private_members
                            .contains(&crate::name::explicit_copy_ctor_key(short))
                });
            let has_declared_copy = self
                .functions
                .get(&format!("{class_name}::{short}"))
                .is_some_and(|sigs| {
                    sigs.iter().any(|s| {
                        s.param_types.len() == 2
                            && matches!(
                                s.param_types[1].strip_reference().strip_const(),
                                Type::Struct(p) if QualifiedName::new(p).matches(QualifiedName::new(class_name))
                            )
                    })
                });
            if copy_blocked || !has_declared_copy {
                return Ok(None);
            }
        }
        if !self.has_member_templates_for(class_name) {
            return Ok(non_tmpl.map(|(s, _)| s));
        }
        let tmpl = self.try_instantiate_member_template(
            crate::sema::templates::functions::member_instantiation::MemberTemplateCall {
                class_name,
                method_name: None,
                explicit_args: &[],
                static_only: false,
                receiver: (false, true),
                arg_types,
                args,
                pos,
                report_rejection: false,
                allow_explicit: false,
            },
        )?;
        match (non_tmpl, tmpl) {
            (Some((nt_sig, nt_score)), Some(t_sig)) => {
                let t_score = self
                    .score_constructor_candidate(&t_sig, arg_types, Some(args), is_same)
                    .unwrap_or(usize::MAX);
                Ok(Some(if t_score < nt_score { t_sig } else { nt_sig }))
            }
            (Some((nt_sig, _)), None) => Ok(Some(nt_sig)),
            (None, t) => Ok(t),
        }
    }

    /// Instantiates viable non-explicit converting constructor templates for
    /// struct parameters so overload selection can see user-defined conversions.
    pub(in crate::sema) fn check_constructor_access(
        &self,
        target_ty: &Type,
        sig: &FunctionSig,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let Type::Struct(class_name) = target_ty.strip_reference().strip_const() else {
            return Ok(());
        };
        let cur_clean = self
            .current_class
            .as_deref()
            .map(|c| QualifiedName::new(c).plain());
        let s_clean = QualifiedName::new(class_name).plain();
        if cur_clean.is_some_and(|cur| cur == s_clean || cur.starts_with(&format!("{}::", s_clean)))
        {
            return Ok(());
        }
        if self
            .struct_layouts
            .get(class_name)
            .is_some_and(|l| l.private_members.contains(&sig.mangled_name))
        {
            return Err(CompileError::new(
                format!("calling a private constructor of class '{}'", class_name),
                pos.line,
                pos.col,
            ));
        }
        Ok(())
    }

    pub(in crate::sema) fn complete_adl_pointees(
        &mut self,
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        for arg_ty in arg_types {
            let mut inner = arg_ty.strip_reference().strip_const();
            let mut is_pointer = false;
            while let Type::Pointer(pointee) = inner {
                inner = pointee.strip_const();
                is_pointer = true;
            }
            if is_pointer && matches!(inner, Type::Struct(_)) {
                let mut ty = inner.clone();
                match self.complete_object_type(&mut ty, pos.line, pos.col) {
                    Ok(()) => {}
                    Err(err) if err.kind == crate::diagnostics::ErrorKind::IncompleteType => {}
                    Err(err) => return Err(err),
                }
            }
        }
        Ok(())
    }

    pub(in crate::sema) fn prepare_named_call_candidates(
        &mut self,
        name: &str,
        args: &[Expr],
        arg_types: &[Type],
        (dependent, pos): (bool, ExprPos),
    ) -> Result<Option<Vec<FunctionSig>>, CompileError> {
        let candidates = self.find_call_candidates(name, arg_types, dependent);
        if let Some(cands) = &candidates {
            for cand in cands {
                self.ensure_copy_init_constructors(&cand.param_types, args, arg_types, pos)?;
            }
        }
        Ok(candidates)
    }

    pub(in crate::sema) fn ensure_copy_init_constructors(
        &mut self,
        param_types: &[Type],
        args: &[Expr],
        arg_types: &[Type],
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        for (param_ty, (arg, arg_ty)) in param_types.iter().zip(args.iter().zip(arg_types.iter())) {
            let eff_param_ty = self.complete_maybe_ref_struct(param_ty, pos.line, pos.col)?;
            if let Type::Struct(sname) = eff_param_ty.strip_reference().strip_const()
                && self.has_member_templates_for(sname)
                && !self.can_copy_init_assign(&eff_param_ty, arg_ty, Some(arg))
            {
                let _ =
                    self.resolve_copy_init_constructor(&eff_param_ty, arg_ty, Some(arg), pos)?;
            }
        }
        Ok(())
    }

    /// Evaluates how well a constructor candidate matches the given argument types.
    /// Returns `None` if the candidate cannot accept the arguments.
    pub(in crate::sema) fn score_constructor_candidate(
        &self,
        cand: &FunctionSig,
        arg_types: &[Type],
        args: Option<&[Expr]>,
        is_copy_init: bool,
    ) -> Option<usize> {
        let params = if cand.param_types.is_empty() {
            &[][..]
        } else {
            &cand.param_types[1..]
        };
        let defaults = if cand.default_args.is_empty() {
            &[][..]
        } else {
            &cand.default_args[1..]
        };
        if arg_types.len() > params.len() || defaults.len() < params.len() {
            return None;
        }
        // Every omitted argument needs a default value.
        if !defaults[arg_types.len()..].iter().all(|d| d.is_some()) {
            return None;
        }
        let mut score = 0;
        for (index, arg_ty) in arg_types.iter().enumerate() {
            let param = &params[index];
            if args.and_then(|a| a.get(index)).is_some_and(|e| {
                matches!(e, Expr::InitializerList { .. } | Expr::TypedInitList { .. })
            }) && self.is_initializer_list_type(param)
            {
                continue;
            }
            if is_copy_init {
                score += score_copy_init_param(param, arg_ty, args.and_then(|a| a.get(index)))?;
                continue;
            }
            if param.strip_const() == arg_ty.strip_const() {
                continue;
            }
            if let Some(rank) = self.pointer_conversion_rank(param, arg_ty) {
                score += match rank {
                    crate::sema::PointerConversionRank::Qualification => 1,
                    crate::sema::PointerConversionRank::Conversion => 2,
                };
                continue;
            }
            if param.is_reference() {
                score += self
                    .score_reference_conversion(param, arg_ty, args.and_then(|a| a.get(index)))
                    .ok()?;
                continue;
            }
            let is_null_ptr_const = args
                .and_then(|a| a.get(index))
                .is_some_and(Sema::is_null_pointer_constant);
            if param.decay_array().is_pointer() && is_null_ptr_const {
                score += 2;
                continue;
            }
            if self.can_copy_init_assign(param, arg_ty, args.and_then(|a| a.get(index))) {
                score += 2;
                continue;
            }
            if let Type::Struct(sname) = param.strip_const()
                && self.has_template_converting_ctor(sname, arg_ty)
            {
                score += 4;
                continue;
            }
            return None;
        }
        Some(score)
    }
}

impl Sema {
    /// Returns true when the arguments describe a copy initialization.
    ///
    /// A single argument of the class itself is initialized with the copy
    /// constructor, whether or not the class declares one.
    pub fn is_move_only_struct(&self, sname: &str) -> bool {
        let qname = QualifiedName::new(sname);
        let short = qname.class_short_name();
        let alternate = qname.alternate();
        let mut has_move_ctor = false;
        let mut has_copy_ctor = false;
        for name in [
            format!("{sname}::{short}"),
            format!("{sname}::{sname}"),
            format!("{alternate}::{short}"),
            format!("{alternate}::{alternate}"),
        ] {
            if let Some(sigs) = self.functions.get(&name) {
                for sig in sigs {
                    let params = if sig.param_types.is_empty() {
                        &[][..]
                    } else {
                        &sig.param_types[1..]
                    };
                    if params.len() == 1 {
                        let param_clean = params[0].strip_const();
                        if let Type::RvalueReference(inner) = param_clean
                            && let Type::Struct(s) = inner.strip_const()
                            && QualifiedName::new(s).class_short_name() == short
                        {
                            has_move_ctor = true;
                        } else if let Type::Reference(inner) = param_clean
                            && let Type::Struct(s) = inner.strip_const()
                            && QualifiedName::new(s).class_short_name() == short
                        {
                            has_copy_ctor = true;
                        }
                    }
                }
            }
        }
        has_move_ctor && !has_copy_ctor
    }

    pub(in crate::sema) fn is_copy_initialization(
        &self,
        class_name: &str,
        arg_types: &[Type],
    ) -> bool {
        arg_types.len() == 1
            && matches!(arg_types[0].strip_const(), Type::Struct(other) if *other == class_name)
            && !self.is_move_only_struct(class_name)
    }
}
