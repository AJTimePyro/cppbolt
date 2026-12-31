use crate::codegen::calls::abi::{wasm_result_types, wasm_value_type};
use crate::codegen::*;

struct VTableEntryTarget<'a> {
    class_name: &'a str,
    owner: &'a str,
    owner_offset: usize,
    vptr_offset: usize,
}

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn emit(&mut self, plan: &Plan) -> Result<(), CompileError> {
        self.declare_functions(plan);
        let deleting_dtor_structs = self.reserve_deleting_dtors();
        self.emit_vtables(plan);
        self.reserve_canonical_what_vtables(plan);
        self.register_address_taken_table(plan);
        self.register_destructors_table();

        if !self.vtable_func_indices.is_empty() {
            let count = self.vtable_func_indices.len() as u32;
            self.module.table = Some((count, Some(count)));
            self.module
                .elements
                .push((0, self.vtable_func_indices.clone()));
        }

        // Emit runtime bodies in the same order their indices were reserved in
        // `prepare`.

        self.emit_runtime_bodies(plan);
        self.compile_reachable_bodies(plan)?;
        self.emit_deleting_dtors(&deleting_dtor_structs);
        self.emit_canonical_what_stubs();
        self.emit_exit_entry();
        self.emit_string_data();

        // Global 0: Stack pointer (starts at 8MB + 64KB = 8454144)
        self.module
            .globals
            .push((TYPE_I32, true, memory_layout::DATA_BASE as i32));
        self.module
            .exports
            .push(("__stack_pointer".to_string(), 3, 0));

        // Global 1: Heap pointer (starts at next_data_offset aligned to 16)
        let heap_start = (self.next_data_offset + 15) & !15;
        self.module
            .globals
            .push((TYPE_I32, true, heap_start as i32));
        self.module.exports.push(("__heap_base".to_string(), 3, 1));

        // Global 2: Free list head pointer (starts at 0)
        self.module.globals.push((TYPE_I32, true, 0));

        // Global 3: count of exceptions thrown but not yet caught
        self.module.globals.push((TYPE_I32, true, 0));

        // Memory export: calculate needed pages covering stack, data, BSS
        let needed_pages =
            memory_layout::pages_for(heap_start).max(memory_layout::DEFAULT_MEMORY_PAGES);
        // WebAssembly32 memories cannot exceed 65536 pages. Clamp user input
        // before it can overflow the page calculation.
        let requested_pages = self.max_memory_mb.saturating_mul(16).min(65_536);
        let max_pages = requested_pages.max(needed_pages).min(65_536);
        self.module.memory_pages = (needed_pages, Some(max_pages));
        self.module.exports.push(("memory".to_string(), 2, 0));
        Ok(())
    }

    fn declare_functions(&mut self, plan: &Plan) {
        for (idx, cand) in plan.candidates.iter().enumerate() {
            if !plan.reachable.contains(&idx) {
                continue;
            }
            match &cand.decl {
                FuncDeclRef::Function(f) => self.declare_function(f),
                FuncDeclRef::Method(name, m) => {
                    if cand.baseobj_variant {
                        self.declare_method_baseobj(name, m, &cand.mangled);
                    } else {
                        self.declare_method(name, m);
                    }
                }
            }
        }
    }

    fn declare_function(&mut self, f: &FunctionDecl) {
        if f.body.is_none() {
            return;
        }
        let mangled = self.sema.mangle_func_decl(f);
        let mut params_wasm = wasm_params(&f.params);
        if f.qualifiers.is_variadic {
            params_wasm.push(TYPE_I32); // hidden varargs block
        }
        let results_wasm = wasm_results(&f.return_type);

        let type_idx = self.module.add_type(params_wasm, results_wasm);
        let func_idx = (self.module.imports.len() + self.module.functions.len()) as u32;
        self.module.functions.push(type_idx);
        for name in [&f.name, &mangled] {
            let alias = QualifiedName::new(name).alternate().into_owned();
            self.func_indices.entry(alias).or_insert(func_idx);
        }
        self.func_indices.insert(mangled.clone(), func_idx);
        self.func_indices.insert(f.name.clone(), func_idx);
        if f.name == "main" {
            self.module.exports.push(("main".to_string(), 0, func_idx));
        }
    }

    fn declare_method(&mut self, name: &str, m: &FunctionDecl) {
        if m.body.is_none() {
            return;
        }
        let params = Sema::method_parameters(name, m);
        let qual_name = format!("{}::{}", name, m.name);
        let mangled = self.sema.mangle_method(
            &qual_name,
            &params,
            m.ref_qualifier,
            m.qualifiers.is_variadic,
        );
        let mut params_wasm = wasm_params(&params);
        if m.qualifiers.is_variadic {
            params_wasm.push(TYPE_I32); // hidden varargs block
        }
        let results_wasm = wasm_results(&m.return_type);

        let type_idx = self.module.add_type(params_wasm, results_wasm);
        let func_idx = (self.module.imports.len() + self.module.functions.len()) as u32;
        self.module.functions.push(type_idx);

        self.func_indices.insert(
            QualifiedName::new(mangled.as_str())
                .alternate()
                .into_owned(),
            func_idx,
        );
        self.func_indices.insert(
            QualifiedName::new(qual_name.as_str())
                .alternate()
                .into_owned(),
            func_idx,
        );
        self.func_indices.insert(mangled, func_idx);
        self.func_indices.insert(qual_name, func_idx);
        self.func_indices
            .insert(format!("{}_{}", name, m.name), func_idx);
        let short_name = QualifiedName::new(name).class_short_name();
        if m.name == *name || m.name == short_name {
            self.func_indices
                .insert(format!("{}_{}", name, name), func_idx);
        }
        if m.name == format!("~{}", name) || m.name == format!("~{}", short_name) {
            self.func_indices
                .insert(format!("{}_~{}", name, name), func_idx);
        }
    }

    /// Declares a base-object ctor/dtor variant under only its mangled
    /// name, so ordinary lookup keeps resolving the complete variant.
    fn declare_method_baseobj(&mut self, name: &str, m: &FunctionDecl, mangled: &str) {
        if m.body.is_none() {
            return;
        }
        let params = Sema::method_parameters(name, m);
        let mut params_wasm = wasm_params(&params);
        if m.qualifiers.is_variadic {
            params_wasm.push(TYPE_I32);
        }
        let results_wasm = wasm_results(&m.return_type);
        let type_idx = self.module.add_type(params_wasm, results_wasm);
        let func_idx = (self.module.imports.len() + self.module.functions.len()) as u32;
        self.module.functions.push(type_idx);
        self.func_indices.insert(mangled.to_string(), func_idx);
        // Destructor lookups go through the "{Class}_~{Class}" alias form
        // (see find_destructor_sig), whose mangled name differs from the
        // candidate's; register the variant under that spelling too.
        let short_name = QualifiedName::new(name).class_short_name();
        if m.name == format!("~{}", name) || m.name == format!("~{}", short_name) {
            self.func_indices
                .insert(format!("{}_~{}__baseobj", name, short_name), func_idx);
        }
    }

    fn reserve_deleting_dtors(&mut self) -> Vec<String> {
        let mut deleting_dtor_structs = Vec::new();
        for name in &self.sema.struct_order {
            if let Some(layout) = self.sema.struct_layouts.get(name)
                && layout
                    .vtables
                    .iter()
                    .any(|t| t.slots.iter().any(|s| s.is_deleting_dtor))
            {
                let type_idx = self.t_i32_v;
                let func_idx = (self.module.imports.len() + self.module.functions.len()) as u32;
                self.module.functions.push(type_idx);
                self.func_indices
                    .insert(format!("{}_deleting_dtor", name), func_idx);
                deleting_dtor_structs.push(name.clone());
            }
        }
        deleting_dtor_structs
    }
    /// Builds one 8-byte vtable entry: the function-table index followed by a
    /// signed `this` adjustment. The adjustment converts the `this` value a
    /// caller holds (pointing at the slot's owning subobject) into the one the
    /// final overrider expects.
    fn vtable_entry(
        &mut self,
        target: VTableEntryTarget<'_>,
        slot: &crate::sema::VTableSlotInfo,
        plan: &Plan,
    ) -> (u32, i32, i32) {
        let VTableEntryTarget {
            class_name,
            owner,
            owner_offset,
            vptr_offset,
        } = target;
        let trap_idx = plan.trap_func_idx.unwrap_or(0);
        if slot.is_deleting_dtor {
            let idx = self
                .func_indices
                .get(&format!("{}_deleting_dtor", class_name))
                .copied()
                .unwrap_or(trap_idx);
            return (idx, -(vptr_offset as i32), 0);
        }
        if slot.key.is_destructor() {
            let idx = self
                .find_destructor_sig(class_name, "~")
                .map(|(idx, _)| idx)
                .unwrap_or(trap_idx);
            return (idx, -(vptr_offset as i32), 0);
        }
        let base_ret =
            crate::sema::find_sig(self.sema, owner, &slot.key).map(|sig| sig.return_type.clone());
        let (func_idx, overrider_offset, ret_adjust) =
            match self.find_final_overrider(class_name, owner, owner_offset, &slot.key) {
                Some((cls, offset)) => {
                    let derived_ret = crate::sema::find_sig(self.sema, &cls, &slot.key)
                        .map(|sig| sig.return_type.clone());
                    let adjust = match (&base_ret, &derived_ret) {
                        (Some(b), Some(d)) => crate::sema::return_adjustment(b, d, self.sema),
                        _ => 0,
                    };
                    (
                        self.find_class_vmethod(&cls, &slot.key).unwrap_or(trap_idx),
                        offset,
                        adjust,
                    )
                }
                None => (trap_idx, owner_offset, 0),
            };
        (
            func_idx,
            (overrider_offset as i64 - vptr_offset as i64) as i32,
            ret_adjust,
        )
    }

    /// RTTI records (see runtime::rtti): per-class type_info-shaped
    /// records with (base id, complete-object offset) pairs, plus a
    /// directory of record addresses indexed by type id.
    fn emit_rtti_records(&mut self) {
        let mut needed: HashSet<String> = HashSet::default();
        for name in &self.sema.struct_order {
            if let Some(layout) = self.sema.struct_layouts.get(name)
                && layout.has_vtable
            {
                needed.insert(name.clone());
                for (base, _) in &layout.base_offsets {
                    needed.insert(base.clone());
                }
                for vb in &layout.virtual_bases {
                    needed.insert(vb.clone());
                }
            }
        }
        let names: Vec<String> = self
            .sema
            .struct_order
            .iter()
            .filter(|name| needed.contains(*name))
            .cloned()
            .collect();
        for (i, name) in names.iter().enumerate() {
            self.rtti_type_ids.insert(name.clone(), i as i32);
        }
        let align4 = |v: &mut u32| *v = (*v + 3) & !3;
        let mut directory: Vec<u8> = Vec::new();
        for (i, name) in names.iter().enumerate() {
            let name_addr = self.next_data_offset;
            let mut name_bytes = name.as_bytes().to_vec();
            name_bytes.push(0);
            self.next_data_offset += name_bytes.len() as u32;
            self.module.data.push((name_addr, name_bytes));
            align4(&mut self.next_data_offset);

            let mut pairs: Vec<(i32, i32)> = Vec::new();
            for (j, base) in names.iter().enumerate() {
                if base == name {
                    pairs.push((j as i32, 0));
                } else if self.sema.base_subobject_path_count(name, base) == 1
                    && let Some(off) = self.sema.base_subobject_offset(name, base)
                {
                    pairs.push((j as i32, off as i32));
                }
            }
            let rec_addr = self.next_data_offset;
            let mut rec: Vec<u8> = Vec::new();
            rec.extend_from_slice(&(name_addr as i32).to_le_bytes());
            rec.extend_from_slice(&(i as i32).to_le_bytes());
            rec.extend_from_slice(&(pairs.len() as i32).to_le_bytes());
            for (b, o) in &pairs {
                rec.extend_from_slice(&b.to_le_bytes());
                rec.extend_from_slice(&o.to_le_bytes());
            }
            self.next_data_offset += rec.len() as u32;
            self.rtti_record_addrs.insert(name.clone(), rec_addr);
            self.module.data.push((rec_addr, rec));
            directory.extend_from_slice(&rec_addr.to_le_bytes());
        }
        self.rtti_next_id = names.len() as i32;
        align4(&mut self.next_data_offset);
        self.rtti_directory_addr = self.next_data_offset;
        self.next_data_offset += directory.len() as u32;
        self.module.data.push((self.rtti_directory_addr, directory));
    }

    /// Emits one vtable's bytes as a data segment and returns its address.
    fn emit_one_vtable(&mut self, name: &str, table: &crate::sema::VTableInfo, plan: &Plan) -> u32 {
        let vtable_addr = self.next_data_offset;
        let mut vtable_bytes = Vec::new();
        for slot in &table.slots {
            let (func_idx, adjustment, ret_adjust) = self.vtable_entry(
                VTableEntryTarget {
                    class_name: name,
                    owner: &table.owner,
                    owner_offset: table.owner_offset,
                    vptr_offset: table.vptr_offset,
                },
                slot,
                plan,
            );

            let table_elem_idx = self.vtable_func_indices.len() as u32;
            self.vtable_func_indices.push(func_idx);

            vtable_bytes.extend_from_slice(&table_elem_idx.to_le_bytes());
            vtable_bytes.extend_from_slice(&adjustment.to_le_bytes());
            vtable_bytes.extend_from_slice(&ret_adjust.to_le_bytes());
        }

        self.module.data.push((vtable_addr, vtable_bytes));
        self.next_data_offset += (table.slots.len() * 12) as u32;
        vtable_addr
    }

    fn emit_vtables(&mut self, plan: &Plan) {
        if self.sema.uses_rtti {
            self.emit_rtti_records();
        }
        let mut rtti_side_pairs: Vec<(u32, i32)> = Vec::new();
        let mut pmf_registry_triples: Vec<(u32, i32, u32)> = Vec::new();
        for name in &self.sema.struct_order {
            let Some(layout) = self.sema.struct_layouts.get(name).cloned() else {
                continue;
            };
            if layout.has_vtable {
                let mut installs = Vec::new();
                for table in &layout.vtables {
                    let vtable_addr = self.next_data_offset;
                    if self.sema.uses_rtti
                        && let Some(tid) = self.rtti_type_ids.get(name).copied()
                    {
                        rtti_side_pairs.push((vtable_addr, tid));
                    }
                    installs.push((table.vptr_offset as u32, vtable_addr));
                    self.emit_one_vtable(name, table, plan);
                }
                // Dropped tables are emitted uninstalled (never in
                // `installs`); the registry maps this class's primary
                // table address to each dropped table by declaring id.
                if let Some(primary_addr) = installs.first().map(|(_, a)| *a) {
                    for dropped in &layout.dropped_vtables {
                        let Some(decl_id) = self.sema.struct_order.iter().position(|n| {
                            QualifiedName::new(n).matches(QualifiedName::new(&dropped.owner))
                        }) else {
                            continue;
                        };
                        let dropped_addr = self.emit_one_vtable(name, dropped, plan);
                        pmf_registry_triples.push((primary_addr, decl_id as i32, dropped_addr));
                    }
                }
                self.vtable_offsets.insert(name.clone(), installs);
            }
            if layout.vbptr_offset.is_some() {
                self.emit_vbptr_blocks(name, &layout);
            }
        }
        if self.sema.uses_rtti {
            self.next_data_offset = (self.next_data_offset + 3) & !3;
            self.rtti_side_addr = self.next_data_offset;
            self.rtti_side_count = rtti_side_pairs.len() as u32;
            let mut bytes: Vec<u8> = Vec::new();
            for (addr, tid) in &rtti_side_pairs {
                bytes.extend_from_slice(&addr.to_le_bytes());
                bytes.extend_from_slice(&tid.to_le_bytes());
            }
            self.next_data_offset += bytes.len() as u32;
            self.module.data.push((self.rtti_side_addr, bytes));
        }
        if !pmf_registry_triples.is_empty() {
            self.next_data_offset = (self.next_data_offset + 3) & !3;
            self.pmf_registry_addr = self.next_data_offset;
            self.pmf_registry_count = pmf_registry_triples.len() as u32;
            let mut bytes: Vec<u8> = Vec::new();
            for (primary, decl_id, secondary) in &pmf_registry_triples {
                bytes.extend_from_slice(&primary.to_le_bytes());
                bytes.extend_from_slice(&decl_id.to_le_bytes());
                bytes.extend_from_slice(&secondary.to_le_bytes());
            }
            self.next_data_offset += bytes.len() as u32;
            self.module.data.push((self.pmf_registry_addr, bytes));
        }
    }

    /// Virtual-base offset blocks: one per subobject carrying a
    /// vbptr, entries relative to that subobject's start.
    fn emit_vbptr_blocks(&mut self, name: &str, layout: &crate::sema::StructLayout) {
        let complete_voff = |vb: &str| -> Option<usize> {
            layout
                .virtual_base_offsets
                .iter()
                .find(|(n, _)| n == vb)
                .map(|(_, o)| *o)
        };
        let mut subobjects: Vec<(String, usize, crate::sema::StructLayout)> =
            vec![(name.to_string(), 0, layout.clone())];
        for (sub_name, sub_off) in &layout.base_offsets {
            if let Some(sl) = self.sema.struct_layouts.get(sub_name) {
                subobjects.push((sub_name.clone(), *sub_off, sl.clone()));
            }
        }
        let mut vb_installs: Vec<(u32, u32, String)> = Vec::new();
        for (owner_name, sub_off, owner_layout) in &subobjects {
            let Some(vbptr_off) = owner_layout.vbptr_offset else {
                continue;
            };
            let mut bytes: Vec<u8> = Vec::new();
            let mut ok = true;
            for vb in &owner_layout.virtual_bases {
                match complete_voff(vb) {
                    Some(voff) => {
                        bytes.extend_from_slice(&((voff as i32 - *sub_off as i32).to_le_bytes()));
                    }
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                continue;
            }
            let addr = self.next_data_offset;
            self.next_data_offset += bytes.len() as u32;
            self.module.data.push((addr, bytes));
            vb_installs.push(((sub_off + vbptr_off) as u32, addr, owner_name.clone()));
        }
        self.vbptr_offsets.insert(name.to_string(), vb_installs);
    }

    fn register_address_taken_table(&mut self, plan: &Plan) {
        self.register_exit_pointer(&plan.address_taken);
        for (idx, cand) in plan.candidates.iter().enumerate() {
            if !plan.reachable.contains(&idx) {
                continue;
            }
            if cand.is_address_taken
                && let Some(&func_idx) = self.func_indices.get(&cand.mangled)
            {
                let table_elem_idx = self.vtable_func_indices.len() as u32;
                self.vtable_func_indices.push(func_idx);
                for a in &cand.aliases {
                    self.func_table_indices.insert(a.clone(), table_elem_idx);
                }
            }
        }
    }

    fn emit_runtime_bodies(&mut self, plan: &Plan) {
        if plan.need_printf {
            // Indices 0, 1, and 2 correspond to print_char, print_int, and print_double
            // imports emitted first in emit_imports, matching hardcoded calls in PRINTF_BODY.
            self.module.codes.push(crate::runtime::emit_printf(0, 1, 2));
        }
        if plan.need_alloc {
            self.module.codes.push(crate::runtime::emit_malloc(1, 2));
            self.module.codes.push(crate::runtime::emit_free(2));
        }
        if plan.need_table {
            self.module
                .codes
                .push(crate::runtime::emit_pure_virtual_trap());
        }
        if self.func_indices.contains_key("__cppbolt_dynamic_cast") {
            self.module.codes.push(crate::runtime::emit_dynamic_cast(
                self.rtti_directory_addr,
                self.rtti_side_addr,
                self.rtti_side_count,
            ));
            self.module.codes.push(crate::runtime::emit_typeid_lookup(
                self.rtti_directory_addr,
                self.rtti_side_addr,
                self.rtti_side_count,
            ));
        }
        if self
            .func_indices
            .contains_key("__cppbolt_pmf_registry_lookup")
        {
            self.module
                .codes
                .push(crate::runtime::emit_pmf_registry_lookup());
        }
        self.emit_can_catch_function();
        self.emit_terminate_function();
        self.emit_exit_functions();
    }

    fn register_destructors_table(&mut self) {
        for name in &self.sema.struct_order.clone() {
            if let Some(dtor_idx) = self.lookup_struct_dtor(name) {
                let table_elem_idx = self.vtable_func_indices.len() as u32;
                self.vtable_func_indices.push(dtor_idx);
                self.dtor_table_indices.insert(name.clone(), table_elem_idx);
            }
        }
    }

    fn compile_reachable_bodies(&mut self, plan: &Plan) -> Result<(), CompileError> {
        for (idx, cand) in plan.candidates.iter().enumerate() {
            if !plan.reachable.contains(&idx) {
                continue;
            }
            match &cand.decl {
                FuncDeclRef::Function(f) => {
                    let Some(body) = &f.body else { continue };
                    let code = self.compile_function(f, body, None, false)?;
                    self.module.codes.push(code);
                }
                FuncDeclRef::Method(name, m) => {
                    if let Some(body) = &m.body {
                        let mut func_decl = (*m).clone();
                        if !m.is_static {
                            let this_inner = if m.is_const {
                                Type::Const(Box::new(Type::Struct(name.to_string())))
                            } else {
                                Type::Struct(name.to_string())
                            };
                            func_decl.params.insert(
                                0,
                                Param {
                                    name: "this".to_string(),
                                    ty: Type::Pointer(Box::new(this_inner)),
                                    default_val: None,
                                    is_pack: false,
                                },
                            );
                        }
                        let code = self.compile_function(
                            &func_decl,
                            body,
                            Some(name.to_string()),
                            cand.baseobj_variant,
                        )?;
                        self.module.codes.push(code);
                    }
                }
            }
        }
        Ok(())
    }

    fn emit_deleting_dtors(&mut self, deleting_dtor_structs: &[String]) {
        for name in deleting_dtor_structs {
            let mut code = Vec::new();
            let dtor_name = format!("{}_~{}", name, name);
            if let Some(&dtor_idx) = self.func_indices.get(&dtor_name) {
                code.push(OP_LOCAL_GET);
                write_u32(&mut code, 0); // this
                code.push(OP_CALL);
                write_u32(&mut code, dtor_idx);
            }
            code.push(OP_LOCAL_GET);
            write_u32(&mut code, 0); // this
            code.push(OP_CALL);
            write_u32(&mut code, self.func_indices["free"]);
            code.push(OP_END);
            self.module.codes.push((vec![], code));
        }
    }

    fn reserve_canonical_what_vtables(&mut self, plan: &Plan) {
        let Some(exc_name) = self
            .sema
            .struct_order
            .iter()
            .find(|name| {
                name.as_str() == "std::exception"
                    || crate::name::QualifiedName::new(name).plain() == "exception"
            })
            .cloned()
        else {
            return;
        };
        let Some(exc_table) = self
            .sema
            .struct_layouts
            .get(&exc_name)
            .and_then(|l| l.vtables.first())
            .cloned()
        else {
            return;
        };
        let need_rtti = self.sema.uses_rtti;
        let need_alloc = plan.need_alloc;
        let specs: [(&str, &str, bool); 4] = [
            ("std::bad_alloc", "std::bad_alloc", need_alloc),
            (
                "std::bad_array_new_length",
                "bad_array_new_length",
                need_alloc,
            ),
            ("std::bad_cast", "std::bad_cast", need_rtti),
            ("std::bad_typeid", "std::bad_typeid", need_rtti),
        ];
        for (class, what_text, needed) in specs {
            if !needed || self.sema.struct_layouts.contains_key(class) {
                continue;
            }
            if let Some(type_id) = self.sema.get_class_type_id(class) {
                let addr = self.emit_canonical_what_vtable(&exc_name, &exc_table, what_text, plan);
                self.canonical_exception_vtables.insert(type_id, addr);
            }
        }
    }

    fn emit_canonical_what_vtable(
        &mut self,
        exc_name: &str,
        exc_table: &crate::sema::VTableInfo,
        what_text: &str,
        plan: &Plan,
    ) -> u32 {
        let str_addr = if let Some(&existing) = self.string_table.get(what_text) {
            existing
        } else {
            let addr = self.next_data_offset;
            let len = what_text.len() as u32 + 1;
            self.next_data_offset = (addr + len + 3) & !3;
            self.string_table.insert(what_text.to_string(), addr);
            addr
        };
        let what_ty = self.module.add_type(vec![TYPE_I32], vec![TYPE_I32]);
        let stub_func_idx = (self.module.imports.len() + self.module.functions.len()) as u32;
        self.module.functions.push(what_ty);
        self.canonical_what_stubs.push(str_addr);

        let vtable_addr = self.next_data_offset;
        let mut vtable_bytes = Vec::new();
        for slot in &exc_table.slots {
            let (func_idx, adjustment, ret_adjust) = if slot.key.name == "what" {
                (stub_func_idx, 0, 0)
            } else {
                self.vtable_entry(
                    VTableEntryTarget {
                        class_name: exc_name,
                        owner: &exc_table.owner,
                        owner_offset: exc_table.owner_offset,
                        vptr_offset: exc_table.vptr_offset,
                    },
                    slot,
                    plan,
                )
            };
            let elem_idx = self.vtable_func_indices.len() as u32;
            self.vtable_func_indices.push(func_idx);
            vtable_bytes.extend_from_slice(&elem_idx.to_le_bytes());
            vtable_bytes.extend_from_slice(&adjustment.to_le_bytes());
            vtable_bytes.extend_from_slice(&ret_adjust.to_le_bytes());
        }
        self.module.data.push((vtable_addr, vtable_bytes));
        self.next_data_offset += (exc_table.slots.len() * 12) as u32;
        vtable_addr
    }

    fn emit_canonical_what_stubs(&mut self) {
        let stubs = std::mem::take(&mut self.canonical_what_stubs);
        for str_addr in stubs {
            let mut code = Vec::new();
            code.push(OP_I32_CONST);
            write_i32(&mut code, str_addr as i32);
            code.push(OP_END);
            self.module.codes.push((vec![], code));
        }
    }

    fn emit_string_data(&mut self) {
        let mut string_entries: Vec<(&String, &u32)> = self.string_table.iter().collect();
        string_entries.sort_by_key(|&(_, offset)| *offset);
        for (s, &offset) in string_entries {
            let mut bytes = s.as_bytes().to_vec();
            bytes.push(0);
            self.module.data.push((offset, bytes));
        }
        let mut func_entries: Vec<&(String, u32)> = self.func_name_table.values().collect();
        func_entries.sort_by_key(|&(_, offset)| *offset);
        for (s, offset) in func_entries {
            let mut bytes = s.as_bytes().to_vec();
            bytes.push(0);
            self.module.data.push((*offset, bytes));
        }
        let mut wide_entries: Vec<(&(u32, String), &u32)> = self.wide_string_table.iter().collect();
        wide_entries.sort_by_key(|&(_, offset)| *offset);
        for ((elem_size, s), &offset) in wide_entries {
            let mut bytes = Vec::new();
            if *elem_size == 2 {
                for unit in crate::ast::expr::utf16_code_units(s) {
                    bytes.extend_from_slice(&unit.to_le_bytes());
                }
            } else {
                for c in s.chars() {
                    bytes.extend_from_slice(&(c as u32).to_le_bytes()[..*elem_size as usize]);
                }
            }
            bytes.resize(bytes.len() + *elem_size as usize, 0);
            self.module.data.push((offset, bytes));
        }
    }
}

pub(crate) fn wasm_params(params: &[Param]) -> Vec<u8> {
    params.iter().map(|p| wasm_value_type(&p.ty)).collect()
}

pub(crate) fn wasm_results(ty: &Type) -> Vec<u8> {
    wasm_result_types(ty)
}
