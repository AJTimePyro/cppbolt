//! Lowering helpers for function-level and scope-level exception unwinding.

use crate::ast::stmt::Stmt;
use crate::ast::types::Type;
use crate::codegen::*;
use crate::wasm::write_i64;

impl<'a> Codegen<'a> {
    fn cleanup_mask_word_offset(ctx: &FunctionContext, word: usize) -> u32 {
        ctx.cleanup_mask_extra_offsets[word - 1]
    }

    pub(in crate::codegen) fn emit_cleanup_mask_load(
        word: usize,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        if word == 0 {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.cleanup_mask_local);
        } else {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I64_LOAD);
            write_u32(code, 3);
            write_u32(code, Self::cleanup_mask_word_offset(ctx, word));
        }
    }

    fn emit_cleanup_mask_rmw(
        word: usize,
        bit: u64,
        set: bool,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        if word != 0 {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local); // address for the store
        }
        Self::emit_cleanup_mask_load(word, ctx, code);
        code.push(OP_I64_CONST);
        write_i64(code, if set { bit as i64 } else { !(bit as i64) });
        code.push(if set { OP_I64_OR } else { OP_I64_AND });
        if word == 0 {
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.cleanup_mask_local);
        } else {
            code.push(OP_I64_STORE);
            write_u32(code, 3);
            write_u32(code, Self::cleanup_mask_word_offset(ctx, word));
        }
    }

    pub(in crate::codegen) fn emit_mark_cleanup_active(
        &self,
        idx: usize,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let word = idx / 64;
        let bit = 1_u64 << (idx % 64);
        Self::emit_cleanup_mask_rmw(word, bit, true, ctx, code);
    }

    pub(in crate::codegen) fn emit_mark_cleanup_inactive(
        &self,
        idx: usize,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let word = idx / 64;
        let bit = 1_u64 << (idx % 64);
        Self::emit_cleanup_mask_rmw(word, bit, false, ctx, code);
    }

    fn emit_cleanup_entry_raw(
        &self,
        entry: &crate::codegen::functions::frame::CleanupEntry,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let word = entry.index / 64;
        let bit = 1_u64 << (entry.index % 64);
        Self::emit_cleanup_mask_load(word, ctx, code);
        code.push(OP_I64_CONST);
        write_i64(code, bit as i64);
        code.push(OP_I64_AND);
        code.push(OP_I64_EQZ);
        code.push(OP_I32_EQZ);
        code.push(OP_IF);
        code.push(0x40);

        if entry.is_temp {
            match entry.dtor_idx {
                Some(dtor) => self.emit_destroy_and_free_temp(entry.offset, dtor, ctx, code),
                None => {
                    Self::emit_slot_load(entry.offset, ctx.fp_local, code);
                    code.push(OP_CALL);
                    write_u32(code, self.func_indices["free"]);
                    Self::emit_slot_zero(entry.offset, ctx.fp_local, code);
                }
            }
        } else if entry.is_indirect {
            Self::emit_slot_load(entry.offset, ctx.fp_local, code);
            code.push(OP_CALL);
            write_u32(
                code,
                entry.dtor_idx.unwrap_or_else(|| self.func_indices["free"]),
            );
        } else if let Some(dtor) = entry.dtor_idx {
            code.push(OP_LOCAL_GET);
            write_u32(code, if entry.is_subobject { 0 } else { ctx.fp_local });
            if entry.offset != 0 {
                code.push(OP_I32_CONST);
                write_i32(code, entry.offset as i32);
                code.push(OP_I32_ADD);
            }
            code.push(OP_CALL);
            write_u32(code, dtor);
        }

        self.emit_mark_cleanup_inactive(entry.index, ctx, code);

        code.push(OP_END);
    }

    pub(in crate::codegen) fn emit_cleanup_range(
        &self,
        start: usize,
        end: usize,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        if end > ctx.cleanup_entries.len() {
            return;
        }
        let has_prior_temps = ctx.cleanup_entries[..start.min(ctx.cleanup_entries.len())]
            .iter()
            .any(|e| e.is_temp);
        if start >= end && !has_prior_temps {
            return;
        }

        code.push(OP_BLOCK);
        code.push(0x40);
        code.push(OP_BLOCK);
        code.push(if self.exit_guard.is_some() {
            TYPE_EXNREF
        } else {
            0x40
        });
        code.push(OP_TRY_TABLE);
        code.push(0x40);
        code.push(0x01);
        code.push(if self.exit_guard.is_some() {
            0x03
        } else {
            0x02
        });
        write_u32(code, 0);

        for entry in ctx.cleanup_entries[..start.min(ctx.cleanup_entries.len())]
            .iter()
            .rev()
        {
            if entry.is_temp {
                self.emit_cleanup_entry_raw(entry, ctx, code);
            }
        }
        if start < end {
            for entry in ctx.cleanup_entries[start..end].iter().rev() {
                self.emit_cleanup_entry_raw(entry, ctx, code);
            }
        }

        code.push(OP_BR);
        write_u32(code, 2);

        code.push(OP_END);
        code.push(OP_UNREACHABLE);
        code.push(OP_END);
        if let Some(guard) = self.exit_guard {
            code.push(OP_CALL);
            write_u32(code, guard);
        }
        self.emit_terminate_call(code);
        code.push(OP_UNREACHABLE);
        code.push(OP_END);
    }

    pub(in crate::codegen) fn emit_function_unwind_handler(
        &self,
        is_noexcept: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.unwind_exnref_local);
        self.emit_exit_guard(ctx.unwind_exnref_local, code);

        self.emit_cleanup_range(0, ctx.cleanup_entries.len(), ctx, code);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_GLOBAL_SET);
        write_u32(code, 0);

        // [except.terminate]: an exception escaping main calls std::terminate.
        if is_noexcept || ctx.is_main {
            self.emit_terminate_call(code);
            code.push(OP_UNREACHABLE);
        } else {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.unwind_exnref_local);
            code.push(OP_THROW_REF);
        }
    }
}

pub(in crate::codegen) fn stmt_can_throw_or_call(stmt: &Stmt) -> bool {
    super::sites::walk_exception_sites(
        stmt,
        |expr| crate::codegen::program::reachability::expr_has_allocation_or_unwind(expr, true),
        |ty| matches!(ty.strip_const(), Type::Struct(_) | Type::Array(..)),
        true,
    )
}
