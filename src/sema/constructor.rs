//! The analysis of a constructor call: the constructor that matches the
//! arguments, the default arguments, and the copy initialization of an object
//! of the class.

use super::constructor_helpers::score_copy_init_param;
use super::template_deduce::{parse_types_list, split_template_call_name};
use super::*;

/// The outcome of a call that names a class.
pub(super) enum ConstructorCall {
    /// The temporary is the argument itself, so the call is that argument.
    Elided(Expr),
    /// A constructor was selected for the arguments.
    Selected,
}

impl Sema {
    /// The class a name refers to, if the name names one.
    pub(super) fn class_named(&mut self, name: &str, line: usize, col: usize) -> Option<String> {
        if self.struct_layouts.contains_key(name) {
            return Some(name.to_string());
        }
        if let Some(cls) = &self.current_class {
            let scoped = format!("{}::{}", cls, name);
            if self.struct_layouts.contains_key(&scoped) {
                return Some(scoped);
            }
        }
        if let Some((base, args_str)) = split_template_call_name(name) {
            let known: Vec<String> = self.class_templates.keys().cloned().collect();
            if let Ok(args) = parse_types_list(args_str, &known)
                && let Ok(inst_name) = self.instantiate_class_template(base, &args, line, col)
            {
                return Some(inst_name);
            }
        }
        let alias = QualifiedName::new(name).alternate();
        if self.struct_layouts.contains_key(alias.as_ref()) {
            Some(alias.into_owned())
        } else {
            None
        }
    }

    /// Analyzes a call that names a class, which is a constructor call.
    pub(super) fn analyze_constructor_call(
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
        match self.find_constructor_for(class_name, arg_types, Some(args)) {
            Some(sig) => {
                // A constructor call may leave out arguments that have
                // default values.
                self.fill_constructor_defaults(&sig, args)?;
                self.instantiate_pending_method(&sig.mangled_name)?;
            }
            None => {
                if let Some(sig) = self
                    .try_instantiate_member_template_constructor(class_name, arg_types, args, pos)?
                {
                    self.fill_constructor_defaults(&sig, args)?;
                    self.instantiate_pending_method(&sig.mangled_name)?;
                } else if !self.is_copy_initialization(class_name, arg_types) {
                    return Err(self.no_matching_constructor(class_name, pos));
                }
            }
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
    /// The constructor overload with the fewest defaulted arguments wins, and
    /// an exact match beats a reference binding, which beats an arithmetic
    /// conversion.
    pub(super) fn find_constructor_for(
        &self,
        class_name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
    ) -> Option<FunctionSig> {
        let qname = QualifiedName::new(class_name);
        let short = qname.class_short_name();
        let alternate = qname.alternate();
        let mut candidates: Vec<FunctionSig> = Vec::new();
        for name in [
            format!("{class_name}::{short}"),
            format!("{class_name}::{class_name}"),
            format!("{alternate}::{short}"),
            format!("{alternate}::{alternate}"),
        ] {
            if let Some(sigs) = self.functions.get(&name) {
                candidates.extend(sigs.iter().cloned());
            }
        }
        if candidates.is_empty() {
            return None;
        }
        let is_copy_init = arg_types.len() == 1
            && matches!(
            arg_types[0].strip_const().strip_reference(),
            Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(class_name))
            );
        let mut best: Option<FunctionSig> = None;
        let mut best_score = usize::MAX;
        for cand in &candidates {
            if let Some(score) =
                self.score_constructor_candidate(cand, arg_types, args, is_copy_init)
                && score < best_score
            {
                best_score = score;
                best = Some(cand.clone());
            }
        }
        best
    }

    /// Evaluates how well a constructor candidate matches the given argument types.
    /// Returns `None` if the candidate cannot accept the arguments.
    fn score_constructor_candidate(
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
            if is_copy_init {
                score += score_copy_init_param(param, arg_ty, args.and_then(|a| a.get(index)))?;
                continue;
            }
            if param.strip_const() == arg_ty.strip_const() {
                continue;
            }
            if self.check_pointer_conversion(param, arg_ty) {
                score += 1;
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
            if self.can_assign(param, arg_ty) {
                score += 2;
                continue;
            }
            return None;
        }
        // Prefer the overload with the fewest defaulted arguments.
        score += (params.len() - arg_types.len()) * 100;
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

    pub(super) fn is_copy_initialization(&self, class_name: &str, arg_types: &[Type]) -> bool {
        arg_types.len() == 1
            && matches!(arg_types[0].strip_const(), Type::Struct(other) if *other == class_name)
            && !self.is_move_only_struct(class_name)
    }

    /// Fills in the default arguments of a constructor call.
    ///
    /// The default expressions are analyzed like ordinary arguments.
    pub(super) fn fill_constructor_defaults(
        &mut self,
        sig: &FunctionSig,
        args: &mut Vec<Expr>,
    ) -> Result<(), CompileError> {
        let given = args.len();
        let last = sig.param_types.len().saturating_sub(1);
        for index in given..last {
            if let Some(Some(default)) = sig.default_args.get(index + 1) {
                args.push(default.clone());
            }
        }
        for arg in args[given..].iter_mut() {
            self.analyze_expr(arg)?;
        }
        Ok(())
    }
}
