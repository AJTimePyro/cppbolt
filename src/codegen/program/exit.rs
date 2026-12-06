use crate::codegen::*;

const EXIT_NAMES: [&str; 4] = ["exit", "::exit", "std::exit", "::std::exit"];

impl Codegen<'_> {
    pub(in crate::codegen) fn is_exit_name(name: &str) -> bool {
        EXIT_NAMES.contains(&name)
    }

    pub(in crate::codegen) fn register_process_exit(&mut self) {
        let exit_func = (self.module.imports.len() + self.module.functions.len()) as u32;
        self.module.tags.extend([self.t_i32_v; 2]);
        self.module.functions.extend([self.t_i32_v; 2]);
        for name in EXIT_NAMES {
            self.func_indices.insert(name.to_owned(), exit_func);
        }
        self.func_indices
            .insert("__cppbolt_exit_immediately_i".to_owned(), exit_func + 1);
        self.func_indices
            .insert("__cppbolt_exit_immediately".to_owned(), exit_func + 1);
        let guard_type = self.module.add_type(vec![TYPE_EXNREF], vec![]);
        self.module.functions.push(guard_type);
        self.exit_guard = Some(exit_func + 2);
    }

    pub(in crate::codegen) fn register_exit_pointer(&mut self, address_taken: &HashSet<String>) {
        if self.exit_guard.is_some() && address_taken.iter().any(|name| Self::is_exit_name(name)) {
            let slot = self.vtable_func_indices.len() as u32;
            self.vtable_func_indices.push(self.func_indices["exit"]);
            for name in EXIT_NAMES {
                self.func_table_indices.insert(name.to_owned(), slot);
            }
        }
    }

    pub(in crate::codegen) fn emit_exit_guard(&self, local: u32, code: &mut Vec<u8>) {
        if let Some(guard) = self.exit_guard {
            code.push(OP_LOCAL_GET);
            write_u32(code, local);
            code.push(OP_CALL);
            write_u32(code, guard);
        }
    }

    pub(in crate::codegen) fn emit_exit_functions(&mut self) {
        if self.exit_guard.is_none() {
            return;
        }
        for tag in [EXIT_TAG_INDEX, ABRUPT_EXIT_TAG_INDEX] {
            let mut exit = vec![OP_LOCAL_GET, 0, OP_THROW];
            write_u32(&mut exit, tag);
            exit.push(OP_END);
            self.module.codes.push((vec![], exit));
        }

        // Propagate process exit without running C++ handlers or local cleanup.
        let mut guard = vec![
            OP_BLOCK,
            TYPE_I32,
            OP_BLOCK,
            TYPE_I32,
            OP_TRY_TABLE,
            0x40,
            3,
            0,
        ];
        write_u32(&mut guard, EXIT_TAG_INDEX);
        guard.extend([0, 0]);
        write_u32(&mut guard, ABRUPT_EXIT_TAG_INDEX);
        guard.extend([
            1,
            0x02,
            2, // Return for exceptions unrelated to process exit.
            OP_LOCAL_GET,
            0,
            OP_THROW_REF,
            OP_END,
            OP_UNREACHABLE,
            OP_END,
            OP_THROW,
        ]);
        write_u32(&mut guard, EXIT_TAG_INDEX);
        guard.extend([OP_END, OP_THROW]);
        write_u32(&mut guard, ABRUPT_EXIT_TAG_INDEX);
        guard.push(OP_END);
        self.module.codes.push((vec![], guard));
    }

    pub(in crate::codegen) fn emit_exit_entry(&mut self) {
        if self.exit_guard.is_none() {
            return;
        }
        let Some(export) = self
            .module
            .exports
            .iter()
            .position(|entry| entry.0 == "main")
        else {
            return;
        };
        let main = self.module.exports[export].2;
        let imports = self.module.imports.len();
        let main_type = self.module.functions[main as usize - imports];
        let params = self.module.types[main_type as usize].0.len() as u32;
        let status = params;
        let scratch = params + 1;

        let mut code = vec![OP_BLOCK, TYPE_I32, OP_TRY_TABLE, TYPE_I32, 1, 0];
        write_u32(&mut code, ABRUPT_EXIT_TAG_INDEX);
        code.push(0);
        code.extend([OP_BLOCK, TYPE_I32, OP_TRY_TABLE, 0x40, 1, 0]);
        write_u32(&mut code, EXIT_TAG_INDEX);
        code.push(0);
        for param in 0..params {
            code.push(OP_LOCAL_GET);
            write_u32(&mut code, param);
        }
        code.push(OP_CALL);
        write_u32(&mut code, main);
        code.extend([OP_RETURN, OP_END, OP_UNREACHABLE, OP_END, OP_LOCAL_SET]);
        write_u32(&mut code, status);

        // Keep main's frame intact for any backing storage used by static destructors.
        // Catch C++ exceptions from that cleanup and route them to terminate.
        code.extend([
            OP_BLOCK,
            0x40,
            OP_BLOCK,
            TYPE_I32,
            OP_TRY_TABLE,
            0x40,
            1,
            0,
            0,
            0,
        ]);
        self.emit_global_destructors(scratch, &mut code);
        code.extend([OP_BR, 2, OP_END, OP_UNREACHABLE, OP_END, OP_DROP]);
        self.emit_terminate_call(&mut code);
        code.extend([OP_UNREACHABLE, OP_END]);
        code.push(OP_LOCAL_GET);
        write_u32(&mut code, status);
        code.extend([OP_END, OP_END]);
        code.push(OP_CALL);
        write_u32(&mut code, HOST_EXIT_INDEX);
        code.extend([OP_UNREACHABLE, OP_END]);

        self.module.exports[export].2 = (imports + self.module.functions.len()) as u32;
        self.module.functions.push(main_type);
        self.module.codes.push((vec![(2, TYPE_I32)], code));
    }
}
