use crate::codegen::*;
use crate::sema::{VirtualKey, find_sig};

/// Expands written qualified member-call spellings in `calls` to the aliases
/// of the methods they name, for reachability. `context_class` is the enclosing
/// class of a method body, so alias-qualified callees (`__base::foo`) resolve
/// against it the same way sema resolved them.
pub(in crate::codegen) fn expand_qualified_member_calls(
    sema: &Sema,
    calls: &mut HashSet<String>,
    context_class: Option<&str>,
) {
    let qualified: Vec<String> = calls
        .iter()
        .filter(|call| call.contains("::"))
        .cloned()
        .collect();
    for call in qualified {
        let effective = match context_class {
            Some(ctx) => {
                let (target, member) = sema.resolve_qualified_member_target(ctx, &call);
                format!("{target}::{member}")
            }
            None => call,
        };
        calls.extend(sema.qualified_member_call_aliases(&effective));
    }
}

impl<'a> Codegen<'a> {
    /// Resolves a free-function call, including ADL and the implicit `std`
    /// alias, selecting the lowest-cost overload.
    pub fn find_function(&self, name: &str, arg_types: &[Type]) -> Option<(u32, FunctionSig)> {
        self.find_function_with_args(name, arg_types, None)
    }

    pub fn find_function_with_args(
        &self,
        name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
    ) -> Option<(u32, FunctionSig)> {
        self.find_function_real(name, arg_types, args)
            .or_else(|| self.function_index_fallback(name))
    }

    /// Resolves a call to a declared function by source name, without the
    /// runtime builtin fallback that manufactures a scalar signature.
    pub(in crate::codegen) fn find_function_real(
        &self,
        name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
    ) -> Option<(u32, FunctionSig)> {
        for q in candidate_function_names(name, arg_types) {
            let Some(sigs) = self.sema.functions.get(&q) else {
                continue;
            };
            let mut best_sig = None;
            let mut best_score = usize::MAX;
            for sig in sigs {
                let Some(score) = self.score_overload_params(
                    &sig.param_types,
                    arg_types,
                    args,
                    sig.qualifiers.is_variadic,
                ) else {
                    continue;
                };
                if score < best_score {
                    best_score = score;
                    best_sig = Some(sig.clone());
                }
            }
            if let Some(sig) = best_sig
                && let Some(idx) = self.resolve_signature_index(name, &sig)
            {
                return Some((idx, sig));
            }
        }
        None
    }

    /// Finds a hidden friend by ADL on the class-valued operands. Hidden
    /// friends are registered only under their mangled name and associated
    /// with their enclosing class, so source-name lookup cannot see them.
    pub(in crate::codegen) fn find_adl_friend_operator(
        &self,
        name: &str,
        arg_types: &[Type],
        args: Option<&[Expr]>,
    ) -> Option<(u32, FunctionSig)> {
        let mut best_sig: Option<FunctionSig> = None;
        let mut best_score = usize::MAX;
        for arg in arg_types {
            let Type::Struct(sname) = arg.strip_const().strip_reference() else {
                continue;
            };
            let plain = QualifiedName::new(sname).plain();
            for key in [sname.as_str(), plain] {
                let Some(friends) = self.sema.hidden_friends.get(key) else {
                    continue;
                };
                for sig in friends {
                    if sig.name != name {
                        continue;
                    }
                    let Some(score) = self.score_overload_params(
                        &sig.param_types,
                        arg_types,
                        args,
                        sig.qualifiers.is_variadic,
                    ) else {
                        continue;
                    };
                    if score < best_score {
                        best_score = score;
                        best_sig = Some(sig.clone());
                    }
                }
            }
        }
        best_sig.and_then(|sig| {
            self.resolve_signature_index(&sig.mangled_name, &sig)
                .map(|idx| (idx, sig))
        })
    }

    pub(in crate::codegen) fn find_sig_by_mangled(&self, mangled: &str) -> Option<FunctionSig> {
        let alt = QualifiedName::new(mangled).alternate();
        self.sema
            .functions
            .values()
            .flatten()
            .find(|s| s.mangled_name == mangled || s.mangled_name == alt.as_ref())
            .cloned()
    }

    fn function_index_fallback(&self, name: &str) -> Option<(u32, FunctionSig)> {
        self.func_indices
            .get(name)
            .or_else(|| {
                self.func_indices
                    .get(QualifiedName::new(name).std_name().as_ref())
            })
            .or_else(|| self.func_indices.get(QualifiedName::new(name).plain()))
            .map(|&idx| {
                (
                    idx,
                    self.find_sig_by_mangled(name)
                        .or_else(|| self.variadic_sig_by_name(name))
                        .unwrap_or_else(|| default_signature(name)),
                )
            })
    }

    /// Finds variadic signatures by plain name because their mangled names
    /// include the ellipsis. The ordinary fallback assumes a parameterless
    /// function returning `int`.
    fn variadic_sig_by_name(&self, name: &str) -> Option<FunctionSig> {
        let plain = QualifiedName::new(name).plain();
        self.sema.functions.values().flatten().find_map(|s| {
            (s.qualifiers.is_variadic && (s.name == name || s.name == plain)).then(|| s.clone())
        })
    }

    /// Resolves an allocation call to an emitted user definition by exact
    /// signature. Declaration-only signatures have no mangled index and fall
    /// back to the builtin default implementation.
    pub(in crate::codegen) fn find_user_allocation(
        &self,
        name: &str,
        arg_types: &[Type],
    ) -> Option<(u32, FunctionSig)> {
        let cands = self.sema.functions.get(name)?;
        let mut best: Option<FunctionSig> = None;
        let mut best_score = usize::MAX;
        for sig in cands
            .iter()
            .filter(|s| s.declaring_class.is_none() && !s.name.contains("::"))
        {
            if let Some(score) = self.score_overload_params(
                &sig.param_types,
                arg_types,
                None,
                sig.qualifiers.is_variadic,
            ) && score < best_score
            {
                best_score = score;
                best = Some(sig.clone());
            }
        }
        let sig = best?;
        self.func_indices
            .get(&sig.mangled_name)
            .copied()
            .map(|idx| (idx, sig))
    }

    /// Finds an emitted aligned global allocation function by name.
    pub(in crate::codegen) fn find_user_aligned_alloc(
        &self,
        name: &str,
        arg_types: &[Type],
    ) -> Option<(u32, FunctionSig)> {
        let cands = self.sema.functions.get(name)?;
        for sig in cands.iter().filter(|s| {
            s.declaring_class.is_none()
                && !s.name.contains("::")
                && self.func_indices.contains_key(&s.mangled_name)
        }) {
            if sig.param_types.len() != 2 || !sig.param_types[1].to_c_type().contains("align_val_t")
            {
                continue;
            }
            if self
                .score_overload_params(
                    &sig.param_types,
                    arg_types,
                    None,
                    sig.qualifiers.is_variadic,
                )
                .is_some()
                && let Some(&idx) = self.func_indices.get(&sig.mangled_name)
            {
                return Some((idx, sig.clone()));
            }
        }
        None
    }

    /// Finds an emitted user `operator new[](size_t, align_val_t, nothrow_t)`.
    pub(in crate::codegen) fn find_user_aligned_nothrow_array_new(
        &self,
    ) -> Option<(u32, FunctionSig)> {
        let cands = self.sema.functions.get("operator new[]")?;
        for sig in cands.iter().filter(|s| {
            s.declaring_class.is_none()
                && !s.name.contains("::")
                && self.func_indices.contains_key(&s.mangled_name)
        }) {
            if sig.param_types.len() != 3
                || !sig.param_types[1].to_c_type().contains("align_val_t")
                || !sig.param_types[2].to_c_type().contains("nothrow_t")
            {
                continue;
            }
            if let Some(&idx) = self.func_indices.get(&sig.mangled_name) {
                return Some((idx, sig.clone()));
            }
        }
        None
    }

    /// Finds a class-specific aligned array `operator delete[]`.
    pub(in crate::codegen) fn find_class_aligned_array_delete(
        &self,
        inner: &Type,
        sized: bool,
    ) -> Option<(u32, FunctionSig)> {
        let Type::Struct(sname) = inner.strip_const() else {
            return None;
        };
        let cands = self
            .sema
            .find_method_overloads_in_class(sname, "operator delete[]", false);
        self.find_aligned_array_delete(cands.iter(), sized)
    }

    /// Finds an emitted aligned global `operator delete[]`. When `sized` is
    /// true, only the `(void*, size_t, align_val_t)` overload is accepted.
    pub(in crate::codegen) fn find_user_aligned_array_delete(
        &self,
        sized: bool,
    ) -> Option<(u32, FunctionSig)> {
        let cands = self.sema.functions.get("operator delete[]")?;
        let globals = cands.iter().filter(|sig| !sig.mangled_name.contains("::"));
        self.find_aligned_array_delete(globals, sized)
    }

    fn find_aligned_array_delete<'s>(
        &self,
        candidates: impl Iterator<Item = &'s FunctionSig>,
        sized: bool,
    ) -> Option<(u32, FunctionSig)> {
        let params = if sized { 3 } else { 2 };
        for sig in candidates {
            if sig.param_types.len() == params
                && sig
                    .param_types
                    .iter()
                    .skip(1)
                    .any(|p| p.to_c_type().contains("align_val_t"))
                && let Some(&idx) = self.func_indices.get(&sig.mangled_name)
            {
                return Some((idx, sig.clone()));
            }
        }
        None
    }

    fn resolve_signature_index(&self, name: &str, sig: &FunctionSig) -> Option<u32> {
        if let Some(&idx) = self.func_indices.get(&sig.mangled_name) {
            return Some(idx);
        }
        if let Some(&idx) = self.func_indices.get(name) {
            return Some(idx);
        }
        if let Some(&idx) = self
            .func_indices
            .get(QualifiedName::new(name).std_name().as_ref())
        {
            return Some(idx);
        }
        self.func_indices
            .get(QualifiedName::new(name).plain())
            .copied()
    }

    /// Reports `(vb_owner, inner_vptr_offset)` when a vtable cell in `layout`
    /// lives inside a virtual base subobject and must be reached dynamically
    /// through the vbptr (including non-virtual subclasses of classes with
    /// polymorphic virtual bases).
    pub(in crate::codegen) fn virtual_owner_offset(
        &self,
        layout: &crate::sema::StructLayout,
        owner: &str,
        vptr_offset: usize,
    ) -> Option<(String, u32)> {
        if layout.virtual_bases.iter().any(|vb| vb == owner)
            && let Some((_, standalone)) =
                layout.virtual_base_offsets.iter().find(|(n, _)| n == owner)
        {
            return Some((
                owner.to_string(),
                vptr_offset.saturating_sub(*standalone) as u32,
            ));
        }
        layout.virtual_bases.iter().find_map(|vb| {
            let voff = layout
                .virtual_base_offsets
                .iter()
                .find(|(n, _)| n == vb)
                .map(|(_, o)| *o)?;
            let vb_nv_size = self
                .sema
                .struct_layouts
                .get(vb)
                .map(|l| l.nonvirtual_size)?;
            (vptr_offset >= voff && vptr_offset < voff + vb_nv_size)
                .then(|| (vb.clone(), (vptr_offset - voff) as u32))
        })
    }

    pub(in crate::codegen) fn lookup_struct_dtor(&self, sname: &str) -> Option<u32> {
        let short_sname = QualifiedName::new(sname).class_short_name();
        self.func_indices
            .get(&format!("{sname}_~{sname}"))
            .or_else(|| self.func_indices.get(&format!("{sname}_~{short_sname}")))
            .or_else(|| {
                if self.sema.struct_order.iter().any(|s| s == sname) {
                    return None;
                }
                let alt = QualifiedName::new(sname).alternate();
                self.func_indices
                    .get(&format!("{alt}_~{alt}"))
                    .or_else(|| self.func_indices.get(&format!("{alt}_~{short_sname}")))
            })
            .copied()
    }
    fn direct_base_offsets(&self, cls: &str) -> Vec<(String, usize)> {
        let Some(layout) = self.sema.struct_layouts.get(cls).or_else(|| {
            let alt = QualifiedName::new(cls).alternate();
            self.sema.struct_layouts.get(alt.as_ref())
        }) else {
            return Vec::new();
        };
        layout.direct_base_offsets.clone()
    }

    /// Returns the inheritance path from `cls` (at absolute `cls_offset`) to
    /// the subobject of class `owner` at absolute `target_offset`.
    ///
    /// The path is used to find a slot's final overrider: only classes on this
    /// path can override that specific subobject's virtual function. Repeated
    /// base names are distinguished by their offsets.
    fn inheritance_path(
        &self,
        cls: &str,
        cls_offset: usize,
        owner: &str,
        target_offset: usize,
        depth: usize,
        root_virtuals: &[(String, usize)],
    ) -> Option<Vec<(String, usize)>> {
        if depth > 64 {
            return None;
        }
        if QualifiedName::new(cls).matches(QualifiedName::new(owner)) && cls_offset == target_offset
        {
            return Some(vec![(cls.to_string(), cls_offset)]);
        }
        for (base, base_offset) in self.direct_base_offsets(cls) {
            // A virtual base subobject sits at its complete-object offset
            // in the root class, wherever this path reaches it.
            let base_absolute = root_virtuals
                .iter()
                .find(|(name, _)| QualifiedName::new(name).matches(QualifiedName::new(&base)))
                .map(|(_, off)| *off)
                .unwrap_or(cls_offset + base_offset);
            if let Some(mut rest) = self.inheritance_path(
                &base,
                base_absolute,
                owner,
                target_offset,
                depth + 1,
                root_virtuals,
            ) {
                let mut path = vec![(cls.to_string(), cls_offset)];
                path.append(&mut rest);
                return Some(path);
            }
        }
        None
    }

    /// Finds the class that originally declared a virtual method in `cls`'s
    /// own hierarchy, with its offset relative to `cls`.
    fn declaring_class(
        &self,
        cls: &str,
        key: &VirtualKey,
        depth: usize,
    ) -> Option<(String, usize)> {
        if depth > 64 {
            return None;
        }
        if find_sig(self.sema, cls, key).is_some() {
            return Some((cls.to_string(), 0));
        }
        for (base, offset) in self.direct_base_offsets(cls) {
            if let Some((decl, relative)) = self.declaring_class(&base, key, depth + 1) {
                return Some((decl, offset + relative));
            }
        }
        None
    }

    /// Finds the final overrider of a vtable slot owned by a specific base
    /// subobject. Returns the declaring class and its absolute offset in the
    /// most-derived object.
    pub(in crate::codegen) fn find_final_overrider(
        &self,
        class_name: &str,
        owner: &str,
        vptr_offset: usize,
        key: &VirtualKey,
    ) -> Option<(String, usize)> {
        let root_virtuals = self
            .sema
            .struct_layouts
            .get(class_name)
            .map_or(&[][..], |l| l.virtual_base_offsets.as_slice());
        let path = self.inheritance_path(class_name, 0, owner, vptr_offset, 0, root_virtuals)?;
        for (cls, offset) in &path {
            if find_sig(self.sema, cls, key).is_some() {
                return Some((cls.clone(), *offset));
            }
        }
        // No class on the path overrides this slot. Use the class that
        // originally declared it in the owner's own hierarchy.
        let (decl, relative) = self.declaring_class(owner, key, 0)?;
        // A declaring class that is a virtual base of the root sits at its
        // complete-object offset, not at the standalone relative offset.
        if let Some((_, voff)) = root_virtuals
            .iter()
            .find(|(n, _)| QualifiedName::new(n).matches(QualifiedName::new(&decl)))
        {
            return Some((decl, *voff));
        }
        Some((decl, vptr_offset + relative))
    }

    /// Looks up a virtual method on a class or one of its bases.
    pub fn find_class_vmethod(&self, class_name: &str, key: &VirtualKey) -> Option<u32> {
        if let Some(sig) = find_sig(self.sema, class_name, key)
            && let Some(&idx) = self.func_indices.get(&sig.mangled_name)
        {
            return Some(idx);
        }
        if key.is_destructor()
            && let Some((idx, _)) = self.find_destructor_sig(class_name, "~")
        {
            return Some(idx);
        }
        let alt = QualifiedName::new(class_name).alternate();
        let layout_opt = self
            .sema
            .struct_layouts
            .get(class_name)
            .or_else(|| self.sema.struct_layouts.get(alt.as_ref()));
        if let Some(layout) = layout_opt {
            for b in &layout.base_classes {
                if let Some(idx) = self.find_class_vmethod(b, key) {
                    return Some(idx);
                }
            }
        }
        None
    }
}

pub(in crate::codegen) fn candidate_function_names(name: &str, arg_types: &[Type]) -> Vec<String> {
    let mut candidate_names = vec![
        name.to_string(),
        QualifiedName::new(name).alternate().into_owned(),
    ];
    for arg in arg_types {
        if let Type::Struct(sname) = arg.strip_const().strip_reference()
            && let Some((ns, _)) = sname.rsplit_once("::")
        {
            let adl_name = format!("{}::{}", ns, name);
            if !candidate_names.contains(&adl_name) {
                candidate_names.push(adl_name);
            }
        }
    }
    candidate_names
}

fn default_signature(name: &str) -> FunctionSig {
    FunctionSig {
        qualifiers: FunctionQualifiers::default(),
        name: name.to_string(),
        mangled_name: name.to_string(),
        return_type: Type::Int,
        param_types: vec![],
        default_args: vec![],
        is_static: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        declaring_class: None,
    }
}
