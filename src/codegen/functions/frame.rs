use crate::codegen::*;
use crate::wasm::leb128::write_fixed_u32;

#[derive(Clone, Debug)]
pub struct CleanupEntry {
    pub index: usize,
    pub dtor_idx: Option<u32>,
    pub offset: u32,
    pub is_subobject: bool,
    pub is_temp: bool,
    pub is_indirect: bool,
}

impl FunctionContext {
    pub fn register_cleanup(
        &mut self,
        dtor_idx: u32,
        offset: u32,
        is_subobject: bool,
    ) -> Result<usize, CompileError> {
        self.push_cleanup(Some(dtor_idx), offset, is_subobject, false, false)
    }

    pub fn register_temp_cleanup(
        &mut self,
        dtor_idx: u32,
        offset: u32,
    ) -> Result<usize, CompileError> {
        self.push_cleanup(Some(dtor_idx), offset, false, true, false)
    }

    pub fn register_indirect_cleanup(
        &mut self,
        dtor_idx: u32,
        slot: u32,
    ) -> Result<usize, CompileError> {
        self.push_cleanup(Some(dtor_idx), slot, false, false, true)
    }

    /// Registers a cleanup that only frees the heap object whose address is
    /// stored in `slot`, for buffers whose constructor may throw before
    /// ownership is handed to a temp entry.
    pub fn register_indirect_free_cleanup(&mut self, slot: u32) -> Result<usize, CompileError> {
        self.push_cleanup(None, slot, false, false, true)
    }

    fn push_cleanup(
        &mut self,
        dtor_idx: Option<u32>,
        offset: u32,
        is_subobject: bool,
        is_temp: bool,
        is_indirect: bool,
    ) -> Result<usize, CompileError> {
        let index = self.cleanup_entries.len();
        while self.cleanup_mask_extra_offsets.len() < index / 64 {
            let offset = self.alloc_frame(8, 8)?;
            self.cleanup_mask_extra_offsets.push(offset);
        }
        self.cleanup_entries.push(CleanupEntry {
            index,
            dtor_idx,
            offset,
            is_subobject,
            is_temp,
            is_indirect,
        });
        Ok(index)
    }

    pub fn current_exnref_local(&self) -> u32 {
        self.exnref_local + self.catch_depth.saturating_sub(1) as u32
    }
}

pub(in crate::codegen) fn max_catch_depth(stmt: &Stmt, current: u32) -> u32 {
    let mut max_d = current;
    match &stmt.kind {
        StmtKind::Try { try_body, catches } => {
            let in_try = max_catch_depth(try_body, current);
            max_d = max_d.max(in_try);
            for clause in catches {
                let in_catch = max_catch_depth(&clause.body, current + 1);
                max_d = max_d.max(in_catch);
            }
        }
        StmtKind::Compound(stmts) | StmtKind::VarDeclGroup(stmts) => {
            for s in stmts {
                max_d = max_d.max(max_catch_depth(s, current));
            }
        }
        StmtKind::If {
            branches,
            else_stmt,
            ..
        } => {
            for (_, body) in branches {
                max_d = max_d.max(max_catch_depth(body, current));
            }
            if let Some(else_s) = else_stmt {
                max_d = max_d.max(max_catch_depth(else_s, current));
            }
        }
        StmtKind::While { body, .. } | StmtKind::DoWhile { body, .. } => {
            max_d = max_d.max(max_catch_depth(body, current));
        }
        StmtKind::For { init, body, .. } => {
            if let Some(init_s) = init {
                max_d = max_d.max(max_catch_depth(init_s, current));
            }
            max_d = max_d.max(max_catch_depth(body, current));
        }
        StmtKind::Switch { body, .. } => {
            max_d = max_d.max(max_catch_depth(body, current));
        }
        _ => {}
    }
    max_d
}

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn function_context(
        f: &FunctionDecl,
        class_name: Option<&str>,
        max_depth: u32,
    ) -> (Vec<(u32, u8)>, FunctionContext) {
        // Non-static methods carry the implicit `this` pointer as parameter 0,
        // and a variadic function carries the hidden varargs-block pointer
        // after its fixed parameters.
        let num_params = f.params.len() as u32 + u32::from(f.qualifiers.is_variadic);
        let (fp_local, scratch1, scratch2, ret_temp_i32, last_exn_val_local) = (
            num_params,
            num_params + 1,
            num_params + 2,
            num_params + 3,
            num_params + 4,
        );
        let (scratch_i64, ret_temp_i64, cleanup_mask_local) =
            (num_params + 5, num_params + 6, num_params + 7);
        let (scratch_f64, ret_temp_f64, scratch_f32) =
            (num_params + 8, num_params + 9, num_params + 10);
        let exnref_local = num_params + 11;
        let num_exnrefs = (max_depth + 1).max(1);
        let unwind_exnref_local = exnref_local + max_depth;
        let locals = vec![
            (5, TYPE_I32),
            (3, TYPE_I64),
            (2, TYPE_F64),
            (1, TYPE_F32),
            (num_exnrefs, TYPE_EXNREF),
        ];
        let is_dtor = class_name.is_some_and(|cls| {
            let short = crate::name::QualifiedName::new(cls).class_short_name();
            f.name == format!("~{cls}") || f.name == format!("~{short}")
        });

        let ctx = FunctionContext {
            fp_local,
            scratch1,
            scratch2,
            ret_temp_i32,
            last_exn_val_local,
            scratch_i64,
            ret_temp_i64,
            cleanup_mask_local,
            scratch_f64,
            ret_temp_f64,
            scratch_f32,
            exnref_local,
            unwind_exnref_local,
            max_catch_depth: max_depth,
            current_class: class_name.map(str::to_string),
            current_func_name: f.name.clone(),
            line: f.line,
            col: f.col,
            return_type: f.return_type.clone(),
            is_dtor,
            is_reference_return: f.return_type.is_reference(),
            is_main: f.name == "main",
            ..FunctionContext::default()
        };
        (locals, ctx)
    }
}

impl FunctionContext {
    /// Allocates a checked, aligned slot in the current stack frame.
    pub fn alloc_frame(&mut self, size: u32, align: u32) -> Result<u32, CompileError> {
        let align = align.max(1);
        self.max_frame_align = self.max_frame_align.max(align);
        let offset = self
            .next_local_offset
            .checked_add(align - 1)
            .map(|value| value & !(align - 1))
            .ok_or_else(|| frame_too_large(self.line, self.col))?;
        self.next_local_offset = offset
            .checked_add(size)
            .ok_or_else(|| frame_too_large(self.line, self.col))?;
        Ok(offset)
    }

    /// Emits a fixed-width frame-size immediate that can be patched later.
    ///
    /// The frame size is only known after the body has allocated all locals,
    /// and each function may refer to it in both the prologue and epilogue.
    pub fn emit_frame_size(&mut self, code: &mut Vec<u8>) {
        code.push(OP_I32_CONST);
        self.frame_size_patches.push(code.len());
        code.extend_from_slice(&[0x80, 0x80, 0x80, 0x80, 0x00]);
    }
    pub fn emit_frame_align_mask(&mut self, code: &mut Vec<u8>) {
        code.push(OP_I32_CONST);
        self.frame_align_patches.push(code.len());
        code.extend_from_slice(&[0x80, 0x80, 0x80, 0x80, 0x00]);
    }

    /// Inserts prologue zero-initialization for extra cleanup mask words.
    /// Must run before patching frame sizes so patch offsets are adjusted.
    pub fn insert_cleanup_mask_init(&mut self, code: &mut Vec<u8>) {
        if self.cleanup_mask_extra_offsets.is_empty() || self.prologue_end == 0 {
            return;
        }
        let mut init = Vec::new();
        for &off in &self.cleanup_mask_extra_offsets {
            init.push(OP_LOCAL_GET);
            write_u32(&mut init, self.fp_local);
            init.push(OP_I64_CONST);
            crate::wasm::write_i64(&mut init, 0);
            init.push(OP_I64_STORE);
            write_u32(&mut init, 3);
            write_u32(&mut init, off);
        }
        let pos = self.prologue_end;
        code.splice(pos..pos, init.iter().copied());
        let delta = init.len();
        for p in &mut self.frame_size_patches {
            if *p >= pos {
                *p += delta;
            }
        }
        for p in &mut self.frame_align_patches {
            if *p >= pos {
                *p += delta;
            }
        }
        self.prologue_end += delta;
    }

    /// Inserts prologue zeroing of statement-temporary slots. Cleanup for a
    /// short-circuited branch runs on paths where its temporary never existed,
    /// and the slot must read as null there. Must run before patching frame
    /// sizes so patch offsets are adjusted.
    pub fn insert_temp_slot_init(&mut self, code: &mut Vec<u8>) {
        if self.temp_cleanup_slots.is_empty() || self.prologue_end == 0 {
            return;
        }
        let mut init = Vec::new();
        for &slot in &self.temp_cleanup_slots {
            init.push(OP_LOCAL_GET);
            write_u32(&mut init, self.fp_local);
            init.push(OP_I32_CONST);
            write_i32(&mut init, 0);
            init.push(OP_I32_STORE);
            write_u32(&mut init, 2);
            write_u32(&mut init, slot);
        }
        let pos = self.prologue_end;
        code.splice(pos..pos, init.iter().copied());
        let delta = init.len();
        for p in &mut self.frame_size_patches {
            if *p >= pos {
                *p += delta;
            }
        }
        for p in &mut self.frame_align_patches {
            if *p >= pos {
                *p += delta;
            }
        }
        self.prologue_end += delta;
    }

    /// Patches frame-size and align-mask placeholders.
    pub fn patch_frame_sizes(&self, code: &mut [u8]) -> Result<(), CompileError> {
        let value =
            u32::try_from(self.frame_size).map_err(|_| frame_too_large(self.line, self.col))?;
        let mask = self.max_frame_align.max(16) - 1;
        for (&pos, val) in self
            .frame_size_patches
            .iter()
            .map(|p| (p, value))
            .chain(self.frame_align_patches.iter().map(|p| (p, mask)))
        {
            let imm = code.get_mut(pos..pos.saturating_add(5)).ok_or_else(|| {
                crate::internal_error!(self.line, self.col, "invalid frame patch position")
            })?;
            write_fixed_u32(imm, val);
        }
        Ok(())
    }
}

/// Reports a stack frame that does not fit in the address space.
pub(super) fn frame_too_large(line: usize, col: usize) -> CompileError {
    CompileError::new("stack frame is too large", line, col)
        .with_kind(crate::diagnostics::ErrorKind::Internal)
}
