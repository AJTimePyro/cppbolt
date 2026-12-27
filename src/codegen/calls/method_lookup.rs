use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// Resolves a method or destructor call on a class, including inherited
    /// methods, selecting the lowest-cost overload.
    ///
    /// Overloads that differ only in `const` are biased toward the non-const
    /// overload; use [`Self::find_method_for_receiver`] when the receiver's
    /// constness is known.
    pub fn find_method(
        &self,
        class_name: &str,
        method_name: &str,
        arg_types: &[Type],
    ) -> Option<(u32, FunctionSig)> {
        self.find_method_filtered(class_name, method_name, arg_types, None, (None, None))
    }

    /// Resolves a method for a receiver whose constness is known.
    ///
    /// A const receiver only considers const-qualified overloads; a non-const
    /// receiver prefers the non-const overload but still accepts a const one.
    pub fn find_method_for_receiver(
        &self,
        class_name: &str,
        method_name: &str,
        arg_types: &[Type],
        receiver_const: bool,
    ) -> Option<(u32, FunctionSig)> {
        self.find_method_filtered(
            class_name,
            method_name,
            arg_types,
            None,
            (Some(receiver_const), None),
        )
    }

    pub fn find_method_for_receiver_category(
        &self,
        class_name: &str,
        method_name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
        receiver: (bool, bool),
    ) -> Option<(u32, FunctionSig)> {
        let (receiver_const, receiver_is_lvalue) = receiver;
        self.find_method_filtered(
            class_name,
            method_name,
            arg_types,
            args,
            (Some(receiver_const), Some(receiver_is_lvalue)),
        )
    }

    fn find_method_filtered(
        &self,
        class_name: &str,
        method_name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
        receiver: (Option<bool>, Option<bool>),
    ) -> Option<(u32, FunctionSig)> {
        if let Some(result) = self.find_destructor_sig(class_name, method_name) {
            return Some(result);
        }
        // The same [class.member.lookup]/3-7 declaration set as sema, so a
        // using-declaration or a base overload resolves like it does there.
        let overloads = self.sema.find_method_overloads_in_class(
            class_name,
            method_name,
            receiver.0.unwrap_or(false),
        );
        if let Some(sig) = self.best_method_overload(&overloads, arg_types, args, receiver)
            && let Some(idx) = self.resolve_method_index(class_name, method_name, &sig)
        {
            return Some((idx, sig));
        }
        self.find_method_in_bases(class_name, method_name, arg_types, args, receiver)
    }

    /// Selects the overload for vtable-key purposes, without requiring an
    /// emitted function (pure virtual methods have none).
    pub(in crate::codegen) fn find_method_sig(
        &self,
        class_name: &str,
        method_name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
        receiver: (bool, bool),
    ) -> Option<FunctionSig> {
        if let Some((_, sig)) = self.find_destructor_sig(class_name, method_name) {
            return Some(sig);
        }
        let overloads =
            self.sema
                .find_method_overloads_in_class(class_name, method_name, receiver.0);
        if let Some(sig) = self.best_method_overload(
            &overloads,
            arg_types,
            args,
            (Some(receiver.0), Some(receiver.1)),
        ) {
            return Some(sig);
        }
        let layout = self.sema.struct_layouts.get(class_name)?;
        for base in &layout.base_classes {
            if let Some(sig) = self.find_method_sig(base, method_name, arg_types, args, receiver) {
                return Some(sig);
            }
        }
        None
    }

    /// Resolves a destructor call, which has no overloads.
    pub(in crate::codegen) fn find_destructor_sig(
        &self,
        class_name: &str,
        method_name: &str,
    ) -> Option<(u32, FunctionSig)> {
        if !method_name.starts_with('~') {
            return None;
        }
        let short_cls = QualifiedName::new(class_name).class_short_name();
        let canonical = format!("{}_~{}", class_name, short_cls);
        let canonical_short = format!("{}_~{}", short_cls, short_cls);
        let dtor_name = format!("{}_{}", class_name, method_name);
        let dtor_name_short = format!("{}_{}", short_cls, method_name);
        let (idx, chosen) = [&canonical, &canonical_short, &dtor_name, &dtor_name_short]
            .into_iter()
            .find_map(|name| self.func_indices.get(name).map(|&idx| (idx, name.clone())))?;
        Some((
            idx,
            FunctionSig {
                qualifiers: FunctionQualifiers::default(),
                name: chosen.clone(),
                mangled_name: chosen,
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

    /// Picks the lowest-cost overload of a method.
    fn best_method_overload(
        &self,
        sigs: &[FunctionSig],
        arg_types: &[Type],
        args: Option<&[Expr]>,
        receiver: (Option<bool>, Option<bool>),
    ) -> Option<FunctionSig> {
        let (receiver_const, receiver_is_lvalue) = receiver;
        let mut best_sig = None;
        let mut best_score = usize::MAX;
        for sig in sigs {
            if !sig.is_static {
                if let Some(r_const) = receiver_const
                    && r_const
                    && !crate::sema::sig_receiver_is_const(sig)
                {
                    continue;
                }
                if let Some(is_lval) = receiver_is_lvalue {
                    if is_lval && sig.ref_qualifier == RefQualifier::RValue {
                        continue;
                    }
                    if !is_lval
                        && sig.ref_qualifier == RefQualifier::LValue
                        && !crate::sema::sig_receiver_is_const(sig)
                    {
                        continue;
                    }
                }
            }
            let params = if sig.is_static {
                &sig.param_types[..]
            } else if !sig.param_types.is_empty() {
                &sig.param_types[1..]
            } else {
                &[]
            };
            let scored =
                self.score_overload_params(params, arg_types, args, sig.qualifiers.is_variadic);
            let Some(score) = scored else {
                continue;
            };
            let receiver_penalty = match receiver_const {
                Some(false) if crate::sema::sig_receiver_is_const(sig) => 1,
                _ => 0,
            };
            let ref_penalty = match (receiver_is_lvalue, sig.ref_qualifier) {
                (Some(_), RefQualifier::None) => 1,
                _ => 0,
            };
            let score = score + receiver_penalty + ref_penalty;
            if score < best_score {
                best_score = score;
                best_sig = Some(sig.clone());
            }
        }
        best_sig
    }

    /// Looks up the Wasm function index of a resolved method signature.
    fn resolve_method_index(
        &self,
        class_name: &str,
        method_name: &str,
        sig: &FunctionSig,
    ) -> Option<u32> {
        if let Some(&idx) = self.func_indices.get(&sig.mangled_name) {
            return Some(idx);
        }
        // The stored mangled name can differ in spelling (e.g. function-pointer
        // parameters); recompute it from the resolved signature. The plain
        // qualified name must not be used as a fallback: it collides across
        // overloads and can return an unrelated function.
        let owner = sig.declaring_class.as_deref().unwrap_or(class_name);
        let qual_name = format!("{}::{}", owner, method_name);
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
            &qual_name,
            &params,
            sig.ref_qualifier,
            sig.qualifiers.is_variadic,
        );
        self.func_indices
            .get(&recomputed)
            .or_else(|| {
                self.func_indices
                    .get(&QualifiedName::new(&recomputed).alternate().into_owned())
            })
            .copied()
    }

    /// Looks for the method in the class's base classes.
    fn find_method_in_bases(
        &self,
        class_name: &str,
        method_name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
        receiver: (Option<bool>, Option<bool>),
    ) -> Option<(u32, FunctionSig)> {
        let layout = self
            .sema
            .struct_layouts
            .get(class_name)
            .or_else(|| {
                self.sema
                    .struct_layouts
                    .get(QualifiedName::new(class_name).std_name().as_ref())
            })
            .or_else(|| {
                self.sema
                    .struct_layouts
                    .get(QualifiedName::new(class_name).plain())
            });
        let layout = layout?;
        for base in &layout.base_classes {
            if let Some(result) =
                self.find_method_filtered(base, method_name, arg_types, args, receiver)
            {
                return Some(result);
            }
        }
        None
    }
}
