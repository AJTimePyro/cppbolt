use crate::codegen::*;

pub(in crate::codegen) struct Plan<'p> {
    pub(in crate::codegen) candidates: Vec<FuncCandidate<'p>>,
    pub(in crate::codegen) reachable: HashSet<usize>,
    pub(in crate::codegen) address_taken: HashSet<String>,
    pub(in crate::codegen) need_printf: bool,
    pub(in crate::codegen) need_alloc: bool,
    pub(in crate::codegen) need_table: bool,
    pub(in crate::codegen) trap_func_idx: Option<u32>,
}

impl<'a> Codegen<'a> {
    pub fn compile_program(mut self, program: &Program) -> Result<Vec<u8>, CompileError> {
        let plan = self.prepare(program);
        self.emit(&plan)?;
        Ok(self.module.encode())
    }
}
