use super::reachability::{matches_call_alias, strip_nested_std};
use crate::codegen::calls::lookup::expand_qualified_member_calls;
use crate::codegen::*;
impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn prepare<'p>(&mut self, program: &'p Program) -> Plan<'p> {
        // Intern string literals first so their data offsets are stable.
        for decl in &program.declarations {
            self.collect_strings_decl(decl);
        }
        let address_taken = Self::collect_address_taken(program);
        self.lay_out_globals(program);
        let candidates = self.build_candidates(program, &address_taken);
        let mut reachable = Self::compute_reachable(&candidates);
        let has_exceptions = self.mark_exception_destructors_reachable(&candidates, &mut reachable);
        self.mark_instantiated_virtuals_reachable(&candidates, &mut reachable, has_exceptions);
        if has_exceptions {
            Self::mark_terminate_reachable(&candidates, &mut reachable);
        }
        let all_reachable_calls = Self::collect_reachable_calls(&candidates, &reachable);
        let has_deleting_dtors = self.has_deleting_dtors();
        let has_new_or_delete = self.has_new_or_delete(&candidates, &reachable);
        let need_printf = all_reachable_calls
            .iter()
            .any(|c| crate::name::is_printf(c));
        // Synthesized record operations can allocate without an explicit call.
        let need_alloc = all_reachable_calls.contains("malloc")
            || all_reachable_calls.contains("free")
            || has_deleting_dtors
            || has_new_or_delete
            || !self.sema.struct_layouts.is_empty()
            || has_exceptions;
        let has_indirect_calls = self.has_indirect_calls(&candidates, &reachable);
        let has_vtables = self.has_vtables();
        let has_struct_dtors = self
            .sema
            .struct_order
            .iter()
            .any(|name| self.lookup_struct_dtor(name).is_some());
        let need_table =
            has_vtables || !address_taken.is_empty() || has_indirect_calls || has_struct_dtors;
        // Fix the import set before any function index is reserved.
        self.register_math_imports(&all_reachable_calls);
        let trap_func_idx = self.register_runtime_functions(
            need_printf,
            need_alloc,
            need_table,
            self.sema.uses_rtti,
        );
        if has_exceptions
            || all_reachable_calls
                .iter()
                .chain(&address_taken)
                .any(|name| Self::is_exit_name(name) || name == "__cppbolt_exit_immediately")
        {
            self.register_process_exit();
        }
        Plan {
            candidates,
            reachable,
            address_taken,
            need_printf,
            need_alloc,
            need_table,
            trap_func_idx,
        }
    }
    fn collect_address_taken(program: &Program) -> HashSet<String> {
        let mut address_taken = HashSet::default();
        for decl in &program.declarations {
            match decl {
                Decl::Function(f) => {
                    if let Some(body) = &f.body {
                        collect_address_taken_stmt(body, &mut address_taken);
                    }
                }
                Decl::StructDecl { methods, .. } => {
                    for m in methods {
                        if let Some(body) = &m.body {
                            collect_address_taken_stmt(body, &mut address_taken);
                        }
                    }
                }
                Decl::GlobalVar { init: Some(e), .. } => {
                    collect_address_taken_expr(e, &mut address_taken);
                }
                _ => {}
            }
        }
        address_taken
    }
    pub(in crate::codegen) fn layout_global(&mut self, name: &str, ty: &Type) -> u32 {
        let offset = self.reserve_static_storage(ty);
        self.global_offsets.insert(name.to_string(), offset);
        if let Some(alias) = QualifiedName::new(name).implicit_alias() {
            self.global_offsets.insert(alias.into_owned(), offset);
        }
        offset
    }

    /// Reserves zero-initialized static storage and returns its data offset.
    /// Used for globals and for referents whose lifetime must outlive the
    /// function frame that initializes them.
    pub(in crate::codegen) fn reserve_static_storage(&mut self, ty: &Type) -> u32 {
        let align = ty.align_of(&self.sema.struct_aligns).max(1) as u32;
        let offset = (self.next_data_offset + align - 1) & !(align - 1);
        // An undefined unbounded array has no storage yet; do not overflow on
        // its placeholder size.
        let size = u32::try_from(ty.size_of(&self.sema.struct_sizes)).unwrap_or(0);
        self.next_data_offset = offset + ((size + 3) & !3);
        offset
    }
    fn lay_out_globals(&mut self, program: &Program) {
        self.dtor_head_offset = self.layout_global("__cppbolt_dtor_head", &Type::Int);
        for decl in &program.declarations {
            if let Decl::GlobalVar { name, ty, init, .. } = decl {
                self.layout_global(name, ty);
                self.global_inits
                    .push((name.clone(), ty.clone(), init.clone()));
            } else if let Decl::StructDecl {
                name,
                static_fields,
                methods,
                ..
            } = decl
            {
                for (fname, fty, finit) in static_fields {
                    let qual_name = format!("{}::{}", name, fname);
                    // An out-of-line definition completes the type in `global_vars`.
                    let fty = self
                        .sema
                        .global_vars
                        .get(&qual_name)
                        .map_or(fty, |sym| &sym.ty);
                    self.layout_global(&qual_name, fty);
                    self.global_inits
                        .push((qual_name, fty.clone(), finit.clone()));
                }
                for m in methods {
                    if m.template_params.is_empty()
                        && let Some(body) = &m.body
                    {
                        let scope = crate::name::static_local_scope(Some(name), &m.name);
                        self.lay_out_function_statics(body, &scope);
                    }
                }
            } else if let Decl::Function(f) = decl
                && let Some(body) = &f.body
            {
                self.lay_out_function_statics(body, &f.name);
            }
        }
        self.order_global_initializers();
    }

    fn order_global_initializers(&mut self) {
        if self.sema.instantiated_variable_templates.is_empty() {
            return;
        }
        let globals = std::mem::take(&mut self.global_inits);
        let synthesized: HashMap<_, _> = globals
            .iter()
            .enumerate()
            .filter(|(_, (name, _, _))| self.sema.instantiated_variable_templates.contains(name))
            .map(|(index, (name, _, _))| (name.as_str(), index))
            .collect();
        // Only pull synthesized definitions forward. Ordinary declarations
        // must keep their source order even if they read a later global.
        let mut visited = vec![false; globals.len()];
        let mut order = Vec::with_capacity(globals.len());
        let mut work = Vec::new();
        for index in 0..globals.len() {
            work.push((index, false));
            while let Some((index, expanded)) = work.pop() {
                if expanded {
                    order.push(index);
                } else if !std::mem::replace(&mut visited[index], true) {
                    work.push((index, true));
                    if let Some(init) = &globals[index].2 {
                        let mut refs = HashSet::default();
                        collect_expr_calls(init, &mut refs);
                        let mut dependencies: Vec<_> = refs
                            .iter()
                            .filter_map(|name| synthesized.get(name.as_str()).copied())
                            .collect();
                        dependencies.sort_unstable();
                        work.extend(dependencies.into_iter().rev().map(|dep| (dep, false)));
                    }
                }
            }
        }
        let mut globals: Vec<_> = globals.into_iter().map(Some).collect();
        self.global_inits = order
            .into_iter()
            .filter_map(|i| globals[i].take())
            .collect();
    }

    fn build_candidates<'p>(
        &mut self,
        program: &'p Program,
        address_taken: &HashSet<String>,
    ) -> Vec<FuncCandidate<'p>> {
        let mut candidates = Vec::new();
        for decl in &program.declarations {
            if let Decl::Function(f) = decl {
                candidates.push(self.build_function_candidate(f, address_taken));
            } else if let Decl::StructDecl { name, methods, .. } = decl {
                for m in methods {
                    if m.is_pure_virtual {
                        continue;
                    }
                    if let Some(candidate) = self.build_method_candidate(name, m, address_taken) {
                        let wants_variant = (Self::is_constructor_name(&m.name, name)
                            || m.name == format!("~{}", name)
                            || m.name
                                == format!("~{}", QualifiedName::new(name).class_short_name()))
                            && self
                                .sema
                                .struct_layouts
                                .get(name)
                                .is_some_and(|l| !l.virtual_bases.is_empty());
                        if wants_variant {
                            let mangled = format!("{}__baseobj", candidate.mangled);
                            let decl = match &candidate.decl {
                                FuncDeclRef::Function(f) => FuncDeclRef::Function(f),
                                FuncDeclRef::Method(n, mm) => FuncDeclRef::Method(n, mm),
                            };
                            candidates.push(FuncCandidate {
                                decl,
                                baseobj_variant: true,
                                aliases: vec![mangled.clone()],
                                mangled,
                                calls: candidate.calls.clone(),
                                is_root: true,
                                is_address_taken: false,
                            });
                        }
                        candidates.push(candidate);
                    }
                }
            }
        }
        // Lazy instantiation can discover definitions in a different order.
        // Use the linkage name to assign stable Wasm function indices.
        candidates.sort_by(|a, b| a.mangled.cmp(&b.mangled));
        candidates
    }

    /// Builds the reachability candidate of a free function.
    fn build_function_candidate<'p>(
        &mut self,
        f: &'p FunctionDecl,
        address_taken: &HashSet<String>,
    ) -> FuncCandidate<'p> {
        let mangled = self.sema.mangle_func_decl(f);
        let aliases = vec![
            f.name.clone(),
            QualifiedName::new(&f.name).alternate().into_owned(),
            strip_nested_std(&f.name),
            mangled.clone(),
            QualifiedName::new(&mangled).alternate().into_owned(),
            strip_nested_std(&mangled),
        ];
        let mut calls = HashSet::default();
        if let Some(body) = &f.body {
            collect_stmt_calls(body, &mut calls);
            expand_qualified_member_calls(self.sema, &mut calls, None);
        }
        let is_address_taken = aliases.iter().any(|a| address_taken.contains(a));
        // A program-provided replaceable allocation function has no ordinary
        // source reference: builtin-intercepted calls do not name it. Keep its
        // own definition as a root so its identity can still be selected.
        let is_replacement = f.body.is_some()
            && matches!(
                f.name.as_str(),
                "operator new" | "operator new[]" | "operator delete" | "operator delete[]"
            );
        let is_default_alloc = f.name == "__cppbolt_default_allocate"
            || f.name == "__cppbolt_default_allocate_nothrow"
            || f.name == "__cppbolt_default_allocate_aligned"
            || f.name == "__cppbolt_aligned_deallocate"
            || f.name == "__cppbolt_default_allocate_aligned_nothrow";
        let is_root = f.name == "main" || is_address_taken || is_replacement || is_default_alloc;
        if f.name == "main" {
            for (_, gty, ginit) in &self.global_inits {
                collect_type_lifecycle(gty, &mut calls);
                if let Some(init) = ginit {
                    collect_expr_calls(init, &mut calls);
                    expand_qualified_member_calls(self.sema, &mut calls, None);
                }
            }
        }
        FuncCandidate {
            decl: FuncDeclRef::Function(f),
            baseobj_variant: false,
            is_root,
            is_address_taken,
            aliases,
            mangled,
            calls,
        }
    }

    /// Builds the reachability candidate of a class method.
    fn build_method_candidate<'p>(
        &mut self,
        name: &'p String,
        m: &'p FunctionDecl,
        address_taken: &HashSet<String>,
    ) -> Option<FuncCandidate<'p>> {
        if !m.template_params.is_empty() {
            return None;
        }
        let short_name = QualifiedName::new(name).class_short_name();
        let (aliases, mangled) = self.collect_method_aliases(name, m);
        let mut calls = HashSet::default();
        let is_ctor = Self::is_constructor_name(&m.name, name);
        if is_ctor {
            calls.insert(format!("{}_~{}", name, name));
            calls.insert(format!("{}::~{}", name, name));
            calls.insert(format!("{}_~{}", name, short_name));
            calls.insert(format!("{}::~{}", name, short_name));
        }
        if let Some(body) = &m.body {
            collect_stmt_calls(body, &mut calls);
        }
        for (c_name, c_args, _) in &m.ctor_initializers {
            calls.insert(c_name.clone());
            calls.insert(format!("{}_{}", name, c_name));
            // An alias-named initializer still reaches the canonical base's
            // lifecycle methods, which are registered under the resolved name.
            let canonical = self.sema.canonical_class_name(c_name, Some(name));
            if canonical != *c_name {
                calls.insert(canonical.clone());
                calls.insert(format!("{}_{}", name, canonical));
            }
            for arg in c_args {
                collect_expr_calls(arg, &mut calls);
            }
        }

        // A constructor or destructor implicitly calls the lifecycle methods
        // of its bases and members.
        if let Some(layout) = self.sema.struct_layouts.get(name)
            && (is_ctor || m.name == format!("~{}", name) || m.name == format!("~{}", short_name))
        {
            for b in &layout.base_classes {
                collect_type_lifecycle(&Type::Struct(b.clone()), &mut calls);
            }
            for fld in &layout.fields {
                collect_type_lifecycle(&fld.ty, &mut calls);
                if let Some(init) = &fld.default_init {
                    collect_expr_calls(init, &mut calls);
                }
            }
        }

        let is_address_taken = aliases
            .iter()
            .any(|alias| (m.is_static || alias != &m.name) && address_taken.contains(alias));
        let is_implicit_ctor = aliases
            .iter()
            .any(|a| self.sema.implicit_ctor_calls.contains(a));
        let is_root = is_address_taken || is_implicit_ctor;

        expand_qualified_member_calls(self.sema, &mut calls, Some(name));
        Some(FuncCandidate {
            decl: FuncDeclRef::Method(name, m),
            baseobj_variant: false,
            is_root,
            is_address_taken,
            aliases,
            mangled,
            calls,
        })
    }

    fn collect_method_aliases(&self, name: &str, m: &FunctionDecl) -> (Vec<String>, String) {
        let short_name = QualifiedName::new(name).class_short_name();
        let qual_name = format!("{}::{}", name, m.name);
        let mut aliases = vec![
            m.name.clone(),
            qual_name.clone(),
            format!("{}_{}", name, m.name),
        ];
        if Self::is_constructor_name(&m.name, name) {
            let s = short_name;
            aliases.extend([
                name.to_string(),
                s.to_string(),
                format!("{name}_{name}"),
                format!("{name}::{name}"),
                format!("{name}_{s}"),
                format!("{name}::{s}"),
            ]);
        }
        if m.name == format!("~{}", name) || m.name == format!("~{}", short_name) {
            aliases.push(format!("{}_~{}", name, name));
            aliases.push(format!("{}::~{}", name, name));
            aliases.push(format!("{}_~{}", name, short_name));
            aliases.push(format!("{}::~{}", name, short_name));
        }
        let params = Sema::method_parameters(name, m);
        let mangled = self
            .sema
            .mangle_method(&qual_name, &params, m.ref_qualifier, false);
        aliases.push(mangled.clone());
        aliases.push(strip_nested_std(&mangled));
        aliases.push(strip_nested_std(&qual_name));
        (aliases, mangled)
    }

    fn compute_reachable(candidates: &[FuncCandidate<'_>]) -> HashSet<usize> {
        let mut reachable = HashSet::default();
        let mut worklist = Vec::new();
        for (idx, c) in candidates.iter().enumerate() {
            if c.is_root {
                reachable.insert(idx);
                worklist.push(idx);
            }
        }
        Self::propagate_reachability(candidates, &mut reachable, worklist);
        reachable
    }

    /// Rapid Type Analysis: marks virtual methods reachable only for classes
    /// whose constructor is reachable (plus their bases and exception bases),
    /// iterating to a fixpoint as newly reachable virtuals construct more
    /// classes.
    fn mark_instantiated_virtuals_reachable(
        &self,
        candidates: &[FuncCandidate<'_>],
        reachable: &mut HashSet<usize>,
        has_exceptions: bool,
    ) {
        let mut instantiated: HashSet<String> = HashSet::default();
        if has_exceptions {
            instantiated.insert("std::exception".to_string());
            instantiated.insert("exception".to_string());
        }
        loop {
            let prev_count = instantiated.len();
            let mut stack: Vec<String> = Vec::new();
            for &idx in reachable.iter() {
                if let FuncDeclRef::Method(name, m) = &candidates[idx].decl
                    && Self::is_constructor_name(&m.name, name)
                    && instantiated.insert((*name).to_string())
                {
                    stack.push((*name).to_string());
                }
            }
            for cls in &instantiated {
                stack.push(cls.clone());
            }
            while let Some(cls) = stack.pop() {
                if let Some(layout) = self.sema.struct_layouts.get(&cls) {
                    for base in &layout.base_classes {
                        if instantiated.insert(base.clone()) {
                            stack.push(base.clone());
                        }
                    }
                }
            }
            let mut worklist = Vec::new();
            for (idx, cand) in candidates.iter().enumerate() {
                if reachable.contains(&idx) {
                    continue;
                }
                if let FuncDeclRef::Method(name, m) = &cand.decl
                    && instantiated.contains(*name)
                    && self.sema.struct_layouts.get(*name).is_some_and(|layout| {
                        layout
                            .vtable_slots
                            .contains(&crate::sema::VirtualKey::from_decl(self.sema, m))
                    })
                    && reachable.insert(idx)
                {
                    worklist.push(idx);
                }
            }
            if worklist.is_empty() && instantiated.len() == prev_count {
                break;
            }
            if !worklist.is_empty() {
                Self::propagate_reachability(candidates, reachable, worklist);
            }
        }
    }

    pub(in crate::codegen) fn propagate_reachability(
        candidates: &[FuncCandidate<'_>],
        reachable: &mut HashSet<usize>,
        mut worklist: Vec<usize>,
    ) {
        let mut visited_calls = HashSet::default();
        while let Some(idx) = worklist.pop() {
            for call_target in &candidates[idx].calls {
                if !visited_calls.insert(call_target) {
                    continue;
                }
                for (t_idx, t_cand) in candidates.iter().enumerate() {
                    if !reachable.contains(&t_idx)
                        && t_cand
                            .aliases
                            .iter()
                            .any(|alias| matches_call_alias(alias, call_target))
                    {
                        reachable.insert(t_idx);
                        worklist.push(t_idx);
                    }
                }
            }
        }
    }

    /// Runtime termination paths call `std::terminate` directly. It is inline
    /// in the stdlib, so mark it reachable even if the program only installs a
    /// handler and never calls it by name.
    fn mark_terminate_reachable(candidates: &[FuncCandidate<'_>], reachable: &mut HashSet<usize>) {
        let Some(idx) = candidates
            .iter()
            .position(|c| c.aliases.iter().any(|a| a == "std::terminate"))
        else {
            return;
        };
        let mut worklist = Vec::new();
        if reachable.insert(idx) {
            worklist.push(idx);
        }
        Self::propagate_reachability(candidates, reachable, worklist);
    }

    fn collect_reachable_calls(
        candidates: &[FuncCandidate<'_>],
        reachable: &HashSet<usize>,
    ) -> HashSet<String> {
        let mut all_reachable_calls = HashSet::default();
        for &idx in reachable {
            all_reachable_calls.extend(candidates[idx].calls.iter().cloned());
        }
        all_reachable_calls
    }

    fn has_deleting_dtors(&self) -> bool {
        self.sema.struct_order.iter().any(|name| {
            self.sema
                .struct_layouts
                .get(name)
                .map(|l| {
                    l.vtables
                        .iter()
                        .any(|t| t.slots.iter().any(|s| s.is_deleting_dtor))
                })
                .unwrap_or(false)
        })
    }

    fn has_new_or_delete(
        &self,
        candidates: &[FuncCandidate<'_>],
        reachable: &HashSet<usize>,
    ) -> bool {
        reachable.iter().any(|&idx| {
            let body = match &candidates[idx].decl {
                FuncDeclRef::Function(f) => f.body.as_ref(),
                FuncDeclRef::Method(_, m) => m.body.as_ref(),
            };
            body.is_some_and(check_stmt_has_new_delete)
        })
    }

    fn has_indirect_calls(
        &self,
        candidates: &[FuncCandidate<'_>],
        reachable: &HashSet<usize>,
    ) -> bool {
        reachable.iter().any(|&idx| {
            let body = match &candidates[idx].decl {
                FuncDeclRef::Function(f) => f.body.as_ref(),
                FuncDeclRef::Method(_, m) => m.body.as_ref(),
            };
            body.is_some_and(|stmt| self.check_stmt_has_indirect_call(stmt))
        })
    }
}
